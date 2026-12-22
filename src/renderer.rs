use crate::picture;
use puwdesk::theme_pack::{self, Format, Pack, Texture};
use puwdesk::themes::floating_garden::{
    self as theme,
    scene::{Scene, SceneUniform},
};
use puwdesk::{
    settings::{PictureFit, Wallpaper},
    video::VideoPlayer,
};
use std::{cell::RefCell, mem::size_of, rc::Rc};
use windows::{
    Win32::{
        Foundation::{DXGI_STATUS_OCCLUDED, E_FAIL, E_INVALIDARG, HMODULE, HWND},
        Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::Common::*, Dxgi::*},
    },
    core::{Error, Interface, Result},
};

fn required<T>(value: Option<T>, name: &str) -> Result<T> {
    value.ok_or_else(|| Error::new(E_FAIL, format!("Direct3D did not return {name}")))
}

struct Program {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
}
impl Program {
    fn new(device: &ID3D11Device, pack: &Pack, vertex: &str, pixel: &str) -> Result<Self> {
        let code = |name: &str| {
            pack.shader(name)
                .ok_or_else(|| Error::new(E_INVALIDARG, format!("Theme pack has no shader {name}")))
        };
        unsafe {
            let mut vs = None;
            let mut ps = None;
            device.CreateVertexShader(code(vertex)?, None, Some(&mut vs))?;
            device.CreatePixelShader(code(pixel)?, None, Some(&mut ps))?;
            Ok(Self {
                vertex: required(vs, "vertex shader")?,
                pixel: required(ps, "pixel shader")?,
            })
        }
    }
}

/// The Floating Garden pack on the GPU: its shaders and textures in register order.
struct ThemeGpu {
    scene: Program,
    particles: Program,
    sprites: Program,
    textures: Vec<Option<ID3D11ShaderResourceView>>,
}
impl ThemeGpu {
    fn load(device: &ID3D11Device) -> std::result::Result<Self, String> {
        let path = theme::file(theme_pack::EXTENSION)?;
        let bytes = std::fs::read(&path).map_err(|e| {
            format!(
                "{}
{e}",
                path.display()
            )
        })?;
        let pack = Pack::decode(&bytes).map_err(|e| {
            format!(
                "{}
{e}",
                path.display()
            )
        })?;
        if pack.theme != theme::PACK {
            return Err(format!(
                "{}
This file holds the {} theme",
                path.display(),
                pack.theme
            ));
        }
        Self::create(device, &pack).map_err(|e| {
            format!(
                "{}
{}",
                path.display(),
                e.message()
            )
        })
    }
    fn create(device: &ID3D11Device, pack: &Pack) -> Result<Self> {
        let mut textures = Vec::with_capacity(theme::TEXTURES.len());
        for name in theme::TEXTURES {
            let texture = pack.texture(name).ok_or_else(|| {
                Error::new(E_INVALIDARG, format!("Theme pack has no texture {name}"))
            })?;
            textures.push(Some(upload(device, texture)?));
        }
        Ok(Self {
            scene: Program::new(device, pack, "vs_main", "fs_main")?,
            particles: Program::new(device, pack, "vs_particle", "fs_particle")?,
            sprites: Program::new(device, pack, "vs_sprite", "fs_sprite")?,
            textures,
        })
    }
}

fn upload(device: &ID3D11Device, texture: &Texture) -> Result<ID3D11ShaderResourceView> {
    let initial: Vec<D3D11_SUBRESOURCE_DATA> = texture
        .mips
        .iter()
        .enumerate()
        .map(|(level, data)| D3D11_SUBRESOURCE_DATA {
            pSysMem: data.as_ptr().cast(),
            SysMemPitch: texture
                .format
                .row_pitch(theme_pack::level_extent(texture.width, level))
                as u32,
            SysMemSlicePitch: 0,
        })
        .collect();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: texture.width,
        Height: texture.height,
        MipLevels: texture.mips.len() as u32,
        ArraySize: 1,
        Format: match texture.format {
            Format::Rgba8Srgb => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            Format::Bc7Srgb => DXGI_FORMAT_BC7_UNORM_SRGB,
        },
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    unsafe {
        let mut resource = None;
        device.CreateTexture2D(&desc, Some(initial.as_ptr()), Some(&mut resource))?;
        let resource: ID3D11Texture2D = required(resource, "art texture")?;
        let mut view = None;
        device.CreateShaderResourceView(&resource, None, Some(&mut view))?;
        required(view, "art view")
    }
}

struct Gpu {
    wallpaper: RefCell<Wallpaper>,
    video: RefCell<Option<VideoPlayer>>,
    factory: IDXGIFactory2,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    composition: IDCompositionDevice,
    /// The theme pack, or why it could not be loaded; video and picture wallpapers work either way.
    theme: std::result::Result<ThemeGpu, String>,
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
            let theme = ThemeGpu::load(&device);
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
                theme,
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
    picture_fit: PictureFit,
    /// A still picture is presented once and then stays on screen.
    picture_shown: bool,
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
                picture_fit: PictureFit::Fill,
                picture_shown: false,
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
        self.picture_shown = false;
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
            let ctx = &self.gpu.context;
            if let Wallpaper::Image { path } = &self.source {
                if self.picture_shown {
                    return Ok(());
                }
                let pixels = picture::load(path, self.width, self.height, self.picture_fit)?;
                ctx.OMSetRenderTargets(None, None);
                let buffer: ID3D11Texture2D = self.swapchain.GetBuffer(0)?;
                ctx.UpdateSubresource(&buffer, 0, None, pixels.as_ptr().cast(), self.width * 4, 0);
                let status = self.swapchain.Present(1, DXGI_PRESENT(0));
                status.ok()?;
                self.picture_shown = true;
                if status != DXGI_STATUS_OCCLUDED {
                    self.frames += 1;
                }
                return Ok(());
            }
            let Ok(art) = &self.gpu.theme else {
                // Without the theme pack there is nothing to paint; keep the desktop black.
                if let Some(target) = &self.target {
                    ctx.ClearRenderTargetView(target, &[0., 0., 0., 1.]);
                }
                let status = self.swapchain.Present(1, DXGI_PRESENT(0));
                status.ok()?;
                return Ok(());
            };
            let data = scene.uniform(self.width, self.height);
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
            ctx.PSSetShaderResources(0, Some(&art.textures));
            ctx.PSSetSamplers(0, Some(&self.gpu.samplers));
            ctx.VSSetShader(&art.scene.vertex, None);
            ctx.PSSetShader(&art.scene.pixel, None);
            ctx.Draw(3, 0);
            ctx.OMSetBlendState(&self.gpu.blend, None, u32::MAX);
            ctx.VSSetShader(&art.sprites.vertex, None);
            ctx.PSSetShader(&art.sprites.pixel, None);
            ctx.DrawInstanced(48, theme::habitat::SPRITE_COUNT as u32, 0, 0);
            let particle_instances = data.particle_instances();
            if particle_instances > 0 {
                ctx.OMSetBlendState(&self.gpu.blend, None, u32::MAX);
                ctx.VSSetShader(&art.particles.vertex, None);
                ctx.PSSetShader(&art.particles.pixel, None);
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
    /// Why the theme pack could not be loaded, shown once to the user.
    pub fn theme_error(&self) -> Option<&str> {
        self.gpu.theme.as_ref().err().map(String::as_str)
    }
    pub fn set_picture_fit(&mut self, fit: PictureFit) {
        if self.picture_fit != fit {
            self.picture_fit = fit;
            self.picture_shown = false;
        }
    }
    pub fn set_wallpaper(&mut self, source: &Wallpaper, running: bool) -> Result<()> {
        if &*self.gpu.wallpaper.borrow() != source {
            let player = match source {
                Wallpaper::Theme | Wallpaper::Image { .. } => None,
                Wallpaper::Video { path } => Some(VideoPlayer::new(&self.gpu.device, path)?),
            };
            *self.gpu.video.borrow_mut() = player;
            *self.gpu.wallpaper.borrow_mut() = source.clone();
        }
        if &self.source != source {
            self.source = source.clone();
            self.video_timestamp = None;
            self.picture_shown = false;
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
