use puwdesk::themes::floating_garden::{
    self as theme,
    scene::{Scene, SceneUniform},
};
use puwdesk::{settings::Wallpaper, video::VideoPlayer};
use std::{cell::RefCell, mem::size_of, rc::Rc};
use windows::{
    Win32::{
        Foundation::{DXGI_STATUS_OCCLUDED, E_FAIL, E_INVALIDARG, HMODULE, HWND},
        Graphics::{
            Direct3D::Fxc::*, Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::Common::*,
            Dxgi::*,
        },
    },
    core::{Error, Interface, PCSTR, Result},
};

fn required<T>(value: Option<T>, name: &str) -> Result<T> {
    value.ok_or_else(|| Error::new(E_FAIL, format!("Direct3D did not return {name}")))
}

fn compile(entry: &[u8], target: &[u8]) -> Result<ID3DBlob> {
    unsafe {
        let source = theme::SHADER;
        let mut code = None;
        let mut errors = None;
        if let Err(error) = D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            windows::core::s!("puwdesk"),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut errors),
        ) {
            let detail = errors
                .map(|blob| {
                    String::from_utf8_lossy(std::slice::from_raw_parts(
                        blob.GetBufferPointer().cast(),
                        blob.GetBufferSize().min(4096),
                    ))
                    .trim_end_matches('\0')
                    .to_owned()
                })
                .unwrap_or_else(|| error.to_string());
            return Err(Error::new(error.code(), detail));
        }
        required(code, "shader bytecode")
    }
}

struct Program {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
}
impl Program {
    fn new(device: &ID3D11Device, vertex: &[u8], pixel: &[u8]) -> Result<Self> {
        unsafe {
            let vs = compile(vertex, b"vs_5_0\0")?;
            let ps = compile(pixel, b"ps_5_0\0")?;
            let mut vertex = None;
            let mut pixel = None;
            device.CreateVertexShader(
                std::slice::from_raw_parts(vs.GetBufferPointer().cast(), vs.GetBufferSize()),
                None,
                Some(&mut vertex),
            )?;
            device.CreatePixelShader(
                std::slice::from_raw_parts(ps.GetBufferPointer().cast(), ps.GetBufferSize()),
                None,
                Some(&mut pixel),
            )?;
            Ok(Self {
                vertex: required(vertex, "vertex shader")?,
                pixel: required(pixel, "pixel shader")?,
            })
        }
    }
}

struct Gpu {
    wallpaper: RefCell<Wallpaper>,
    video: RefCell<Option<VideoPlayer>>,
    factory: IDXGIFactory2,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    composition: IDCompositionDevice,
    scene: Program,
    particles: Program,
    sprites: Program,
    textures: Vec<Option<ID3D11ShaderResourceView>>,
    samplers: [Option<ID3D11SamplerState>; 2],
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    name: String,
}
impl Gpu {
    fn new() -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let adapter: IDXGIAdapter1 = if let Ok(modern) = factory.cast::<IDXGIFactory6>() {
                modern.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)?
            } else {
                factory.EnumAdapters1(0)?
            };
            let desc = adapter.GetDesc1()?;
            let name = String::from_utf16_lossy(
                &desc.Description[..desc
                    .Description
                    .iter()
                    .position(|x| *x == 0)
                    .unwrap_or(desc.Description.len())],
            );
            let raw: IDXGIAdapter = adapter.cast()?;
            let mut device = None;
            let mut context = None;
            // Media Foundation uses this device on decoder threads as well as the render thread.
            D3D11CreateDevice(
                &raw,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = required(device, "device")?;
            let context = required(context, "immediate context")?;
            let multithread: ID3D11Multithread = context.cast()?;
            let _ = multithread.SetMultithreadProtected(true);
            let dxgi: IDXGIDevice = device.cast()?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let scene = Program::new(&device, b"vs_main\0", b"fs_main\0")?;
            let particles = Program::new(&device, b"vs_particle\0", b"fs_particle\0")?;
            let sprites = Program::new(&device, b"vs_sprite\0", b"fs_sprite\0")?;
            let mut textures = Vec::with_capacity(theme::TEXTURES.len());
            for bytes in theme::TEXTURES {
                let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                    .map_err(|e| Error::new(E_INVALIDARG, e.to_string()))?
                    .into_rgba8();
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: image.width(),
                    Height: image.height(),
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                let initial = D3D11_SUBRESOURCE_DATA {
                    pSysMem: image.as_raw().as_ptr().cast(),
                    SysMemPitch: image.width() * 4,
                    SysMemSlicePitch: 0,
                };
                let mut texture = None;
                device.CreateTexture2D(&desc, Some(&initial), Some(&mut texture))?;
                let texture: ID3D11Texture2D = required(texture, "art texture")?;
                let mut view = None;
                device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
                textures.push(Some(required(view, "art view")?));
            }
            // s0 clamps the painted layers; s1 mirrors horizontally so the cloud bank tiles endlessly.
            let mut samplers = [None, None];
            for (slot, address_u) in samplers
                .iter_mut()
                .zip([D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE_ADDRESS_MIRROR])
            {
                let mut sampler = None;
                device.CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                        AddressU: address_u,
                        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                        MaxAnisotropy: 1,
                        ComparisonFunc: D3D11_COMPARISON_NEVER,
                        MaxLOD: f32::MAX,
                        ..Default::default()
                    },
                    Some(&mut sampler),
                )?;
                *slot = Some(required(sampler, "sampler")?);
            }
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend))?;
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            Ok(Self {
                wallpaper: RefCell::new(Wallpaper::Theme),
                video: RefCell::new(None),
                factory,
                device,
                context,
                composition,
                scene,
                particles,
                sprites,
                textures,
                samplers,
                blend: required(blend, "particle blending")?,
                raster: required(raster, "rasterizer")?,
                name,
            })
        }
    }
}

fn render_target(
    device: &ID3D11Device,
    swapchain: &IDXGISwapChain1,
) -> Result<ID3D11RenderTargetView> {
    unsafe {
        let buffer: ID3D11Texture2D = swapchain.GetBuffer(0)?;
        let desc = D3D11_RENDER_TARGET_VIEW_DESC {
            Format: DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
            ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_RTV { MipSlice: 0 },
            },
        };
        let mut view = None;
        device.CreateRenderTargetView(&buffer, Some(&desc), Some(&mut view))?;
        required(view, "swapchain target")
    }
}

pub struct Renderer {
    source: Wallpaper,
    video_timestamp: Option<i64>,
    gpu: Rc<Gpu>,
    swapchain: IDXGISwapChain1,
    target: Option<ID3D11RenderTargetView>,
    composition_target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    uniform: ID3D11Buffer,
    width: u32,
    height: u32,
    pub adapter_name: String,
    pub frames: u64,
}
impl Renderer {
    /// # Safety
    /// HWND must stay valid on this event-loop thread until the renderer is dropped.
    pub unsafe fn new(hwnd: isize, width: u32, height: u32, shared: Option<&Self>) -> Result<Self> {
        unsafe {
            if hwnd == 0 {
                return Err(Error::new(E_INVALIDARG, "Null wallpaper window"));
            }
            let gpu = if let Some(r) = shared {
                r.gpu.clone()
            } else {
                Rc::new(Gpu::new()?)
            };
            let (width, height) = (width.max(1), height.max(1));
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swapchain = gpu
                .factory
                .CreateSwapChainForComposition(&gpu.device, &desc, None)?;
            let target = Some(render_target(&gpu.device, &swapchain)?);
            let visual = gpu.composition.CreateVisual()?;
            visual.SetContent(&swapchain)?;
            let composition_target = gpu
                .composition
                .CreateTargetForHwnd(HWND(hwnd as *mut _), true)?;
            composition_target.SetRoot(&visual)?;
            gpu.composition.Commit()?;
            let mut uniform = None;
            gpu.device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<SceneUniform>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut uniform),
            )?;
            let adapter_name = gpu.name.clone();
            Ok(Self {
                source: Wallpaper::Theme,
                video_timestamp: None,
                gpu,
                swapchain,
                target,
                composition_target,
                _visual: visual,
                uniform: required(uniform, "scene constants")?,
                width,
                height,
                adapter_name,
                frames: 0,
            })
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        self.video_timestamp = None;
        unsafe {
            self.gpu.context.OMSetRenderTargets(None, None);
            self.target.take();
            self.gpu.context.Flush();
            self.width = width.max(1);
            self.height = height.max(1);
            self.swapchain.ResizeBuffers(
                0,
                self.width,
                self.height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
            self.target = Some(render_target(&self.gpu.device, &self.swapchain)?);
            Ok(())
        }
    }

    pub fn draw(&mut self, scene: &Scene) -> Result<()> {
        unsafe {
            if let Some(video) = self.gpu.video.borrow_mut().as_mut() {
                let timestamp = video.frame()?;
                if timestamp.is_none() || timestamp == self.video_timestamp {
                    return Ok(());
                }
                self.gpu.context.OMSetRenderTargets(None, None);
                let surface: IDXGISurface = self.swapchain.GetBuffer(0)?;
                video.transfer(&surface, self.width, self.height)?;
                let status = self.swapchain.Present(1, DXGI_PRESENT(0));
                status.ok()?;
                self.video_timestamp = timestamp;
                if status != DXGI_STATUS_OCCLUDED {
                    self.frames += 1;
                }
                return Ok(());
            }
            let data = scene.uniform(self.width, self.height);
            let ctx = &self.gpu.context;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(
                &self.uniform,
                0,
                D3D11_MAP_WRITE_DISCARD,
                0,
                Some(&mut mapped),
            )?;
            if mapped.pData.is_null() {
                ctx.Unmap(&self.uniform, 0);
                return Err(Error::new(E_FAIL, "Cannot map scene constants"));
            }
            std::ptr::copy_nonoverlapping(
                (&data as *const SceneUniform).cast::<u8>(),
                mapped.pData.cast(),
                size_of::<SceneUniform>(),
            );
            ctx.Unmap(&self.uniform, 0);
            ctx.OMSetRenderTargets(Some(std::slice::from_ref(&self.target)), None);
            ctx.OMSetBlendState(None, None, u32::MAX);
            ctx.RSSetState(&self.gpu.raster);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: self.width as f32,
                Height: self.height as f32,
                MaxDepth: 1.,
                ..Default::default()
            }]));
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            let buffers = [Some(self.uniform.clone())];
            ctx.VSSetConstantBuffers(0, Some(&buffers));
            ctx.PSSetConstantBuffers(0, Some(&buffers));
            ctx.PSSetShaderResources(0, Some(&self.gpu.textures));
            ctx.PSSetSamplers(0, Some(&self.gpu.samplers));
            ctx.VSSetShader(&self.gpu.scene.vertex, None);
            ctx.PSSetShader(&self.gpu.scene.pixel, None);
            ctx.Draw(3, 0);
            ctx.OMSetBlendState(&self.gpu.blend, None, u32::MAX);
            ctx.VSSetShader(&self.gpu.sprites.vertex, None);
            ctx.PSSetShader(&self.gpu.sprites.pixel, None);
            ctx.DrawInstanced(48, theme::habitat::SPRITE_COUNT as u32, 0, 0);
            let particle_instances = data.particle_instances();
            if particle_instances > 0 {
                ctx.OMSetBlendState(&self.gpu.blend, None, u32::MAX);
                ctx.VSSetShader(&self.gpu.particles.vertex, None);
                ctx.PSSetShader(&self.gpu.particles.pixel, None);
                ctx.DrawInstanced(6, particle_instances, 0, 0);
            }
            let status = self.swapchain.Present(1, DXGI_PRESENT(0));
            status.ok()?;
            if status != DXGI_STATUS_OCCLUDED {
                self.frames += 1;
            }
            Ok(())
        }
    }
    pub fn set_wallpaper(&mut self, source: &Wallpaper, running: bool) -> Result<()> {
        if &*self.gpu.wallpaper.borrow() != source {
            let player = match source {
                Wallpaper::Theme => None,
                Wallpaper::Video { path } => Some(VideoPlayer::new(&self.gpu.device, path)?),
            };
            *self.gpu.video.borrow_mut() = player;
            *self.gpu.wallpaper.borrow_mut() = source.clone();
        }
        if &self.source != source {
            self.source = source.clone();
            self.video_timestamp = None;
        }
        if let Some(video) = self.gpu.video.borrow_mut().as_mut() {
            video.set_running(running)?;
        }
        Ok(())
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            self.gpu.context.OMSetRenderTargets(None, None);
            let _ = self.composition_target.SetRoot(None);
            let _ = self.gpu.composition.Commit();
        }
    }
}
