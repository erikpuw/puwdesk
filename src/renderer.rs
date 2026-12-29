use crate::{
    bridge_renderer::{BridgeGpu, BridgeTarget},
    island_renderer::{IslandGpu, IslandTarget},
    loading::Loading,
};
use puwdesk::theme_pack::{self, Format, Pack, Texture};
use puwdesk::themes::{
    Scene, ThemeId,
    floating_garden::{self as garden, scene::SceneUniform},
};
use puwdesk::{settings::Wallpaper, video::VideoPlayer};
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
};
use windows::{
    Win32::{
        Foundation::{DXGI_STATUS_OCCLUDED, E_FAIL, E_INVALIDARG, HMODULE, HWND},
        Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::Common::*, Dxgi::*},
    },
    core::{Error, Interface, Result},
};

const WALLPAPER_GPU_PRIORITY: i32 = -7;
static THEME_LOAD_GATE: Mutex<()> = Mutex::new(());

pub(crate) fn required<T>(value: Option<T>, name: &str) -> Result<T> {
    value.ok_or_else(|| Error::new(E_FAIL, format!("Direct3D did not return {name}")))
}

pub(crate) struct Program {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
}
impl Program {
    pub(crate) fn new(
        device: &ID3D11Device,
        pack: &Pack,
        vertex: &str,
        pixel: &str,
    ) -> Result<Self> {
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
    pub(crate) fn set(&self, ctx: &ID3D11DeviceContext) {
        unsafe {
            ctx.VSSetShader(&self.vertex, None);
            ctx.PSSetShader(&self.pixel, None);
        }
    }
}

pub(crate) fn viewport(ctx: &ID3D11DeviceContext, size: [u32; 2]) {
    unsafe {
        ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
            Width: size[0] as f32,
            Height: size[1] as f32,
            MaxDepth: 1.,
            ..Default::default()
        }]));
    }
}
pub(crate) fn write(ctx: &ID3D11DeviceContext, buffer: &ID3D11Buffer, data: &[u8]) -> Result<()> {
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        if mapped.pData.is_null() {
            ctx.Unmap(buffer, 0);
            return Err(Error::new(E_FAIL, "Cannot map scene data"));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), mapped.pData.cast(), data.len());
        ctx.Unmap(buffer, 0);
        Ok(())
    }
}
pub(crate) fn buffer(
    device: &ID3D11Device,
    bytes: usize,
    bind: D3D11_BIND_FLAG,
) -> Result<ID3D11Buffer> {
    let mut buffer = None;
    unsafe {
        device.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: bytes as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: bind.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut buffer),
        )?;
    }
    required(buffer, "scene buffer")
}
pub(crate) fn sampler(
    device: &ID3D11Device,
    address: D3D11_TEXTURE_ADDRESS_MODE,
) -> Result<ID3D11SamplerState> {
    let mut sampler = None;
    unsafe {
        device.CreateSamplerState(
            &D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: address,
                AddressV: address,
                AddressW: address,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                MaxLOD: f32::MAX,
                ..Default::default()
            },
            Some(&mut sampler),
        )?;
    }
    required(sampler, "sampler")
}
/// The screen for shaders that put out finished colours: the swapchain's own format.
pub(crate) fn plain_target(
    device: &ID3D11Device,
    swapchain: &IDXGISwapChain1,
) -> Result<ID3D11RenderTargetView> {
    unsafe {
        let buffer: ID3D11Texture2D = swapchain.GetBuffer(0)?;
        let mut view = None;
        device.CreateRenderTargetView(&buffer, None, Some(&mut view))?;
        required(view, "swapchain target")
    }
}
/// A picture that one pass draws and a later one reads.
pub(crate) struct Layer {
    pub(crate) size: [u32; 2],
    pub(crate) target: Option<ID3D11RenderTargetView>,
    pub(crate) view: Option<ID3D11ShaderResourceView>,
}
impl Layer {
    pub(crate) fn new(device: &ID3D11Device, size: [u32; 2]) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size[0],
            Height: size[1],
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
            ..Default::default()
        };
        let (mut picture, mut target, mut view) = (None, None, None);
        unsafe {
            device.CreateTexture2D(&desc, None, Some(&mut picture))?;
            let picture: ID3D11Texture2D = required(picture, "layer")?;
            device.CreateRenderTargetView(&picture, None, Some(&mut target))?;
            device.CreateShaderResourceView(&picture, None, Some(&mut view))?;
        }
        Ok(Self { size, target, view })
    }
}

/// A theme's pack on the GPU.
enum ThemeArt {
    Garden(GardenGpu),
    Bridge(BridgeGpu),
    Island(Box<IslandGpu>),
}
impl ThemeArt {
    fn theme(&self) -> ThemeId {
        match self {
            Self::Garden(_) => ThemeId::FloatingGarden,
            Self::Bridge(_) => ThemeId::BaNaHills,
            Self::Island(_) => ThemeId::FishingIsland,
        }
    }
    fn load(
        device: &ID3D11Device,
        theme: ThemeId,
        cancel: &AtomicBool,
    ) -> std::result::Result<Self, String> {
        let path = theme.file(theme_pack::EXTENSION)?;
        let pack = {
            let bytes = std::fs::read(&path).map_err(|e| {
                format!(
                    "{}
{e}",
                    path.display()
                )
            })?;
            if cancel.load(Ordering::Acquire) {
                return Err("Cancelled".into());
            }
            Pack::decode(&bytes).map_err(|e| {
                format!(
                    "{}
{e}",
                    path.display()
                )
            })?
        };
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        if pack.theme != theme.pack() {
            return Err(format!(
                "{}
This file holds the {} theme",
                path.display(),
                pack.theme
            ));
        }
        let art = match theme {
            ThemeId::FloatingGarden => GardenGpu::create(device, &pack).map(Self::Garden),
            ThemeId::BaNaHills => BridgeGpu::create(device, &pack).map(Self::Bridge),
            ThemeId::FishingIsland => {
                IslandGpu::create(device, &pack).map(|art| Self::Island(Box::new(art)))
            }
        };
        art.map_err(|e| {
            format!(
                "{}
{}",
                path.display(),
                e.message()
            )
        })
    }
}

/// A theme whose pack is read, decrypted and sent to the GPU on a thread of its own.
struct Opening {
    theme: ThemeId,
    art: Receiver<std::result::Result<ThemeArt, String>>,
    cancel: Arc<AtomicBool>,
    /// Made when a screen first has nothing else to show.
    loading: Option<Loading>,
}
impl Opening {
    fn start(device: &ID3D11Device, theme: ThemeId) -> Self {
        let (sender, art) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let device = device.clone();
        std::thread::spawn(move || {
            if worker_cancel.load(Ordering::Acquire) {
                return;
            }
            let _gate = THEME_LOAD_GATE
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if worker_cancel.load(Ordering::Acquire) {
                return;
            }
            let loaded = ThemeArt::load(&device, theme, &worker_cancel);
            if !worker_cancel.load(Ordering::Acquire) {
                // Nobody listens any more once another wallpaper has been chosen.
                let _ = sender.send(loaded);
            }
        });
        Self {
            theme,
            art,
            cancel,
            loading: None,
        }
    }
}
impl Drop for Opening {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

/// Floating Garden's shaders, and its textures in register order.
struct GardenGpu {
    /// By `scene::Sky`: day, night, and one something rare crosses.
    skies: [Program; 3],
    clouds: Program,
    shafts: Program,
    island: Program,
    bank: Program,
    rain: Program,
    particles: Program,
    sprites: Program,
    textures: Vec<Option<ID3D11ShaderResourceView>>,
}
impl GardenGpu {
    fn create(device: &ID3D11Device, pack: &Pack) -> Result<Self> {
        let mut textures = Vec::with_capacity(garden::TEXTURES.len());
        for name in garden::TEXTURES {
            let texture = pack.texture(name).ok_or_else(|| {
                Error::new(E_INVALIDARG, format!("Theme pack has no texture {name}"))
            })?;
            textures.push(Some(upload(device, texture)?));
        }
        Ok(Self {
            skies: [
                Program::new(device, pack, "vs_main", "fs_day")?,
                Program::new(device, pack, "vs_main", "fs_night")?,
                Program::new(device, pack, "vs_main", "fs_rare")?,
            ],
            clouds: Program::new(device, pack, "vs_cloud", "fs_cloud")?,
            shafts: Program::new(device, pack, "vs_main", "fs_shafts")?,
            island: Program::new(device, pack, "vs_island", "fs_island")?,
            bank: Program::new(device, pack, "vs_main", "fs_bank")?,
            rain: Program::new(device, pack, "vs_main", "fs_rain")?,
            particles: Program::new(device, pack, "vs_particle", "fs_particle")?,
            sprites: Program::new(device, pack, "vs_sprite", "fs_sprite")?,
            textures,
        })
    }
}

pub(crate) fn upload(device: &ID3D11Device, texture: &Texture) -> Result<ID3D11ShaderResourceView> {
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
            Format::Bc7 => DXGI_FORMAT_BC7_UNORM,
            Format::Bc5 => DXGI_FORMAT_BC5_UNORM,
            Format::Rgba8 => DXGI_FORMAT_R8G8B8A8_UNORM,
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
    wallpaper: RefCell<Option<Wallpaper>>,
    video: RefCell<Option<VideoPlayer>>,
    video_sound: Cell<bool>,
    factory: IDXGIFactory2,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    composition: IDCompositionDevice,
    /// The theme pack is loaded lazily only when Theme wallpaper is active.
    theme: RefCell<Option<ThemeArt>>,
    opening: RefCell<Option<Opening>>,
    theme_error: RefCell<Option<(ThemeId, String)>>,
    samplers: [Option<ID3D11SamplerState>; 2],
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    name: String,
}
impl Gpu {
    fn new() -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            // On a laptop this chip drives the screen too. The other card would have to be woken, which
            // takes over a second, and every frame copied back.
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
            // The wallpaper runs behind everything, so it yields the GPU to apps and overlays when they compete.
            let _ = dxgi.SetGPUThreadPriority(WALLPAPER_GPU_PRIORITY);
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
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
                wallpaper: RefCell::new(None),
                video: RefCell::new(None),
                video_sound: Cell::new(false),
                factory,
                device,
                context,
                composition,
                theme: RefCell::new(None),
                opening: RefCell::new(None),
                theme_error: RefCell::new(None),
                samplers,
                blend: required(blend, "particle blending")?,
                raster: required(raster, "rasterizer")?,
                name,
            })
        }
    }
    /// Starts to open the theme, or takes it over once it is there.
    fn ensure_theme(&self, theme: ThemeId) {
        let loaded = self.theme.borrow().as_ref().map(ThemeArt::theme) == Some(theme);
        let failed = self.theme_error.borrow().as_ref().map(|e| e.0) == Some(theme);
        if loaded || failed {
            return;
        }
        let mut opening = self.opening.borrow_mut();
        let Some(current) = opening.as_ref().filter(|o| o.theme == theme) else {
            *self.theme.borrow_mut() = None;
            *opening = Some(Opening::start(&self.device, theme));
            return;
        };
        let art = match current.art.try_recv() {
            Ok(art) => art,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The theme could not be opened".into()),
        };
        *opening = None;
        match art {
            Ok(art) => {
                *self.theme.borrow_mut() = Some(art);
                *self.theme_error.borrow_mut() = None;
                crate::desktop::clear_ram();
            }
            Err(error) => *self.theme_error.borrow_mut() = Some((theme, error)),
        }
    }
    fn trim_gpu(&self) {
        unsafe {
            self.context.OMSetRenderTargets(None, None);
            self.context.Flush();
            if let Ok(dxgi3) = self.device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
        }
        crate::desktop::clear_ram();
    }
    fn release_active(&self) -> bool {
        let had_video = self.video.borrow_mut().take().is_some();
        let had_theme = self.theme.borrow_mut().take().is_some();
        let had_opening = self.opening.borrow_mut().take().is_some();
        self.theme_error.borrow_mut().take();
        self.video_sound.set(false);
        *self.wallpaper.borrow_mut() = None;
        had_video || had_theme || had_opening
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        self.release_active();
        unsafe {
            self.context.ClearState();
            self.context.Flush();
            if let Ok(dxgi3) = self.device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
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
    source: Option<Wallpaper>,
    video_timestamp: Option<i64>,
    gpu: Rc<Gpu>,
    swapchain: IDXGISwapChain1,
    target: Option<ID3D11RenderTargetView>,
    bridge: Option<BridgeTarget>,
    island: Option<IslandTarget>,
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
            let gpu = match shared {
                Some(r) => r.gpu.clone(),
                None => Rc::new(Gpu::new()?),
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
            let uniform = buffer(
                &gpu.device,
                size_of::<SceneUniform>(),
                D3D11_BIND_CONSTANT_BUFFER,
            )?;
            let adapter_name = gpu.name.clone();
            Ok(Self {
                source: None,
                video_timestamp: None,
                gpu,
                swapchain,
                target,
                bridge: None,
                island: None,
                composition_target,
                _visual: visual,
                uniform,
                width,
                height,
                adapter_name,
                frames: 0,
            })
        }
    }

    /// What a theme keeps for this screen besides the screen itself.
    fn release_targets(&mut self) {
        self.bridge = None;
        self.island = None;
    }
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        self.video_timestamp = None;
        unsafe {
            self.gpu.context.OMSetRenderTargets(None, None);
            self.target.take();
            self.release_targets();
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

    /// Paints the scene. While its theme is still being opened the screen shows that, unless it
    /// `resumes`: then the picture the theme left behind stays.
    pub fn draw(&mut self, scene: Option<&Scene>, resumes: bool) -> Result<()> {
        unsafe {
            if let Some(video) = self.gpu.video.borrow_mut().as_mut() {
                let timestamp = video.frame()?;
                if timestamp.is_none() {
                    if self.frames == 0
                        && let Some(target) = &self.target
                    {
                        self.gpu
                            .context
                            .ClearRenderTargetView(target, &[0.043, 0.075, 0.098, 1.0]);
                        self.swapchain.Present(1, DXGI_PRESENT(0)).ok()?;
                    }
                    return Ok(());
                }
                if timestamp == self.video_timestamp {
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
            let Some(scene) = scene else {
                return Ok(());
            };
            let ctx = &self.gpu.context;
            self.gpu.ensure_theme(scene.theme());
            if let Some(opening) = self.gpu.opening.borrow_mut().as_mut() {
                if resumes {
                    return Ok(());
                }
                if opening.loading.is_none() {
                    opening.loading = Some(Loading::new(&self.gpu.device)?);
                }
                if let Some(loading) = &opening.loading {
                    ctx.OMSetRenderTargets(None, None);
                    loading.draw(&self.swapchain, [self.width, self.height])?;
                }
                return self.swapchain.Present(1, DXGI_PRESENT(0)).ok();
            }
            let theme_guard = self.gpu.theme.borrow();
            let Some(art) = theme_guard.as_ref() else {
                // Without the theme pack there is nothing to paint; keep the desktop black.
                if let Some(target) = &self.target {
                    ctx.ClearRenderTargetView(target, &[0., 0., 0., 1.]);
                }
                let status = self.swapchain.Present(1, DXGI_PRESENT(0));
                status.ok()?;
                return Ok(());
            };
            match (art, scene) {
                (ThemeArt::Garden(art), Scene::Garden { scene, .. }) => {
                    self.draw_garden(art, scene)?;
                }
                (ThemeArt::Bridge(art), Scene::Bridge(scene)) => art.draw(
                    &self.gpu.device,
                    ctx,
                    &self.swapchain,
                    &self.gpu.raster,
                    &mut self.bridge,
                    [self.width, self.height],
                    scene,
                )?,
                (ThemeArt::Island(art), Scene::Island(scene)) => art.draw(
                    &self.gpu.device,
                    ctx,
                    &self.swapchain,
                    &self.gpu.raster,
                    &mut self.island,
                    [self.width, self.height],
                    scene.language(),
                    |measure| scene.frame([self.width, self.height], measure),
                )?,
                _ => {} // `ensure_theme` has loaded the scene's own theme.
            }
            let status = self.swapchain.Present(1, DXGI_PRESENT(0));
            status.ok()?;
            if status != DXGI_STATUS_OCCLUDED {
                self.frames += 1;
            }
            Ok(())
        }
    }
    unsafe fn draw_garden(&self, art: &GardenGpu, scene: &garden::scene::Scene) -> Result<()> {
        unsafe {
            let ctx = &self.gpu.context;
            let data = scene.uniform(self.width, self.height);
            write(ctx, &self.uniform, bytemuck::bytes_of(&data))?;
            ctx.OMSetRenderTargets(Some(std::slice::from_ref(&self.target)), None);
            ctx.OMSetBlendState(None, None, u32::MAX);
            ctx.RSSetState(&self.gpu.raster);
            viewport(ctx, [self.width, self.height]);
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            let buffers = [Some(self.uniform.clone())];
            ctx.VSSetConstantBuffers(0, Some(&buffers));
            ctx.PSSetConstantBuffers(0, Some(&buffers));
            ctx.VSSetShaderResources(0, Some(&art.textures));
            ctx.PSSetShaderResources(0, Some(&art.textures));
            ctx.PSSetSamplers(0, Some(&self.gpu.samplers));
            // Back to front; only the sky is opaque.
            art.skies[data.sky() as usize].set(ctx);
            ctx.Draw(3, 0);
            ctx.OMSetBlendState(&self.gpu.blend, None, u32::MAX);
            art.clouds.set(ctx);
            ctx.DrawInstanced(6, garden::sky::SLOTS as u32, 0, 0);
            if data.sun_shafts() {
                art.shafts.set(ctx);
                ctx.Draw(3, 0);
            }
            art.island.set(ctx);
            ctx.Draw(6, 0);
            art.bank.set(ctx);
            ctx.Draw(3, 0);
            if data.raining() {
                art.rain.set(ctx);
                ctx.Draw(3, 0);
            }
            art.sprites.set(ctx);
            ctx.DrawInstanced(48, garden::habitat::SPRITE_COUNT as u32, 0, 0);
            let particle_instances = data.particle_instances();
            if particle_instances > 0 {
                art.particles.set(ctx);
                ctx.DrawInstanced(6, particle_instances, 0, 0);
            }
            Ok(())
        }
    }
    /// Which theme's pack could not be loaded and why, shown once to the user.
    pub fn theme_error(&self) -> Option<(ThemeId, String)> {
        self.gpu.theme_error.borrow().clone()
    }
    /// True once the GPU was reset or removed, which leaves this renderer useless.
    pub fn gpu_lost(&self) -> bool {
        unsafe { self.gpu.device.GetDeviceRemovedReason() }.is_err()
    }
    /// Halts the video; a theme stands still as long as nobody draws it.
    pub fn pause(&self) -> Result<()> {
        match self.gpu.video.borrow_mut().as_mut() {
            Some(video) => video.set_running(false),
            None => Ok(()),
        }
    }
    pub fn video_path(&self) -> Option<&std::path::Path> {
        match self.source.as_ref() {
            Some(Wallpaper::Video { path }) => Some(path.as_path()),
            _ => None,
        }
    }
    pub fn video_position(&self) -> Option<f64> {
        self.gpu
            .video
            .borrow()
            .as_ref()
            .and_then(VideoPlayer::position)
    }
    pub fn capture_still(&mut self, scene: Option<&Scene>) -> Result<Option<(u32, u32, Vec<u8>)>> {
        unsafe {
            match self.source.as_ref() {
                Some(Wallpaper::Video { .. }) => {
                    if self.video_timestamp.is_none() {
                        return Ok(None);
                    }
                    self.gpu.context.OMSetRenderTargets(None, None);
                    let surface: IDXGISurface = self.swapchain.GetBuffer(0)?;
                    if let Some(video) = self.gpu.video.borrow().as_ref() {
                        video.transfer(&surface, self.width, self.height)?;
                    }
                }
                Some(Wallpaper::Theme { .. }) => {
                    if scene.is_none() || self.gpu.theme.borrow().is_none() {
                        return Ok(None);
                    }
                    if self.frames < 2 {
                        self.draw(scene, true)?;
                    }
                }
                Some(Wallpaper::Image { .. }) | None => return Ok(None),
            }
        }
        self.read_back().map(Some)
    }
    /// The picture on the swapchain's current surface, opaque.
    fn read_back(&self) -> Result<(u32, u32, Vec<u8>)> {
        unsafe {
            let buffer: ID3D11Texture2D = self.swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            buffer.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            self.gpu
                .device
                .CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = required(staging, "staging texture")?;
            self.gpu.context.CopyResource(&staging, &buffer);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.gpu
                .context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            if mapped.pData.is_null() {
                self.gpu.context.Unmap(&staging, 0);
                return Err(Error::new(E_FAIL, "Cannot map captured frame"));
            }
            let row_bytes = self.width as usize * 4;
            let pitch = mapped.RowPitch as usize;
            let mut pixels = vec![0u8; row_bytes * self.height as usize];
            for y in 0..self.height as usize {
                let src = (mapped.pData as *const u8).add(y * pitch);
                let dst = &mut pixels[y * row_bytes..(y + 1) * row_bytes];
                std::ptr::copy_nonoverlapping(src, dst.as_mut_ptr(), row_bytes);
                for pixel in dst.as_chunks_mut::<4>().0 {
                    pixel[3] = 255;
                }
            }
            self.gpu.context.Unmap(&staging, 0);
            Ok((self.width, self.height, pixels))
        }
    }
    pub fn matches_wallpaper(&self, source: &Wallpaper, video_sound: bool) -> bool {
        self.source.as_ref() == Some(source)
            && self.gpu.wallpaper.borrow().as_ref() == Some(source)
            && (!matches!(source, Wallpaper::Video { .. })
                || self.gpu.video_sound.get() == video_sound)
    }
    pub fn set_wallpaper(
        &mut self,
        source: &Wallpaper,
        running: bool,
        resume_at: Option<f64>,
        video_sound: bool,
    ) -> Result<()> {
        let same_source = self.gpu.wallpaper.borrow().as_ref() == Some(source);
        let sound_changed =
            matches!(source, Wallpaper::Video { .. }) && self.gpu.video_sound.get() != video_sound;
        if !same_source || sound_changed {
            let resume_at = if same_source && sound_changed {
                self.video_position().or(resume_at)
            } else {
                resume_at
            };
            self.release_targets();
            if self.gpu.release_active() {
                self.gpu.trim_gpu();
            }
            let player = match source {
                Wallpaper::Theme { id } => {
                    self.gpu.ensure_theme(*id);
                    None
                }
                Wallpaper::Image { .. } => None,
                Wallpaper::Video { path } => {
                    let mut p = VideoPlayer::new(&self.gpu.device, path, video_sound)?;
                    if let Some(t) = resume_at {
                        p.seek_on_ready(t);
                    }
                    self.gpu.video_sound.set(video_sound);
                    Some(p)
                }
            };
            *self.gpu.video.borrow_mut() = player;
            *self.gpu.wallpaper.borrow_mut() = Some(source.clone());
        }
        if self.source.as_ref() != Some(source) {
            self.source = Some(source.clone());
            self.video_timestamp = None;
            self.release_targets();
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

#[cfg(test)]
mod tests {
    use super::*;
    use puwdesk::{
        i18n::Language,
        mood::{Mood, Sky, TimeOfDay},
        settings::ThemeOptions,
        themes::{
            ba_na_hills,
            fishing_island::{
                data::FISH,
                game::{Board, Game, Hit, Job, Now, Phase},
                save::Progress,
                terrain as land, view,
            },
            weather::{Kind, Weather},
        },
    };
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
    };

    fn hidden_window() -> windows_sys::Win32::Foundation::HWND {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                64,
                64,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        hwnd
    }

    /// `PUWDESK_PACK` names the pack, `PUWDESK_SHOTS` the folder for raw BGRA pictures.
    #[test]
    #[ignore = "needs a GPU and the built theme pack; writes pictures for a person to look at"]
    fn draw_the_island_through_the_day() {
        let pack = Pack::decode(&std::fs::read(std::env::var("PUWDESK_PACK").unwrap()).unwrap());
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SHOTS").unwrap());
        let hwnd = hidden_window();
        let pack = pack.unwrap();
        for size in [[1920, 1080], [3440, 1440], [1080, 1920]] {
            let mut renderer =
                unsafe { Renderer::new(hwnd as isize, size[0], size[1], None) }.unwrap();
            let gpu = renderer.gpu.clone();
            let art = IslandGpu::create(&gpu.device, &pack).unwrap();
            let paint = |renderer: &mut Renderer, game: &Game| {
                art.draw(
                    &gpu.device,
                    &gpu.context,
                    &renderer.swapchain,
                    &gpu.raster,
                    &mut renderer.island,
                    size,
                    game.language,
                    |measure| view::draw(game, size, measure),
                )
                .unwrap();
            };
            for (name, hour, seconds, sky, board) in [
                ("morning", 9.5, 24., Sky::Clear, None),
                ("noon", 12., 40., Sky::Clear, None),
                ("sunset", 17.8, 50., Sky::Clear, None),
                ("evening", 20., 30., Sky::Clear, None),
                ("night", 23., 30., Sky::Clear, None),
                ("wind", 10., 30., Sky::Windy, None),
                ("rain", 12., 30., Sky::Rain, None),
                // In the light of its first lightning.
                ("storm", 14., 10., Sky::Storm, None),
                ("storm-night", 23., 40., Sky::Storm, None),
                ("fish-board", 10., 200., Sky::Clear, Some(Board::Fish)),
                ("crop-board", 10., 20., Sky::Clear, Some(Board::Goods)),
            ] {
                let now = Now { unix: 0., hour };
                let mut game = Game::new(Progress::default(), now, 5);
                game.sky = sky;
                for _ in 0..(seconds * 30.) as usize {
                    game.update(1. / 30., now);
                }
                while name == "storm" && game.air()[3] < 0.5 {
                    game.update(1. / 30., now);
                }
                game.board = board;
                paint(&mut renderer, &game);
                let (_, _, pixels) = renderer.read_back().unwrap();
                std::fs::write(
                    folder.join(format!("{name}-{}x{}.bgra", size[0], size[1])),
                    pixels,
                )
                .unwrap();
                if matches!(name, "morning" | "storm") {
                    let start = std::time::Instant::now();
                    for _ in 0..60 {
                        paint(&mut renderer, &game);
                    }
                    renderer.read_back().unwrap();
                    let each = start.elapsed().as_secs_f32() * 1000. / 60.;
                    eprintln!(
                        "{}, {size:?}, {name}: {each:.1} ms per frame",
                        renderer.adapter_name
                    );
                }
            }
            if size != [1920, 1080] {
                continue;
            }
            // Both boards full, in every language.
            for language in Language::ALL {
                for (name, board) in [("fish", Board::Fish), ("crop", Board::Goods)] {
                    let mut progress = Progress::default();
                    for (caught, fish) in progress.caught.iter_mut().zip(&FISH) {
                        (caught.count, caught.best) = (12, fish.size[1] as _);
                    }
                    progress.goods.fill(128);
                    let now = Now {
                        unix: 0.,
                        hour: 10.,
                    };
                    let mut game = Game::new(progress, now, 5);
                    game.language = language;
                    game.board = Some(board);
                    paint(&mut renderer, &game);
                    let (_, _, pixels) = renderer.read_back().unwrap();
                    std::fs::write(folder.join(format!("{name}-{language:?}.bgra")), pixels)
                        .unwrap();
                }
            }
        }
        unsafe { DestroyWindow(hwnd) };
    }

    /// Same variables. Waves at the pier, what clicks do by day, and the user's own work at night.
    #[test]
    #[ignore = "needs a GPU and the built theme pack; writes pictures for a person to look at"]
    fn draw_what_the_user_does_on_the_island() {
        let pack = Pack::decode(&std::fs::read(std::env::var("PUWDESK_PACK").unwrap()).unwrap());
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SHOTS").unwrap());
        let hwnd = hidden_window();
        let size = [1920, 1080];
        let mut renderer = unsafe { Renderer::new(hwnd as isize, size[0], size[1], None) }.unwrap();
        let gpu = renderer.gpu.clone();
        let art = IslandGpu::create(&gpu.device, &pack.unwrap()).unwrap();
        let mut shoot = |game: &Game, name: &str| {
            art.draw(
                &gpu.device,
                &gpu.context,
                &renderer.swapchain,
                &gpu.raster,
                &mut renderer.island,
                size,
                game.language,
                |measure| view::draw(game, size, measure),
            )
            .unwrap();
            let (_, _, pixels) = renderer.read_back().unwrap();
            std::fs::write(folder.join(format!("own-{name}.bgra")), pixels).unwrap();
        };
        // Clicks on the dog's bowl, a bed, the sea and the lawn.
        let dog_bowl = land::lift(land::house_at(-60., land::HOUSE.d / 2. + 45.), 0.);
        let clicks = [
            ("bowls", dog_bowl),
            ("bed", [1644., 860.]),
            ("sea", [560., 640.]),
            ("lawn", [1330., 640.]),
        ];
        for (time, hour) in [("day", 10.), ("night", 22.5)] {
            let now = Now { unix: 0., hour };
            let start = || {
                let mut game = Game::new(Progress::default(), now, 5);
                game.set_auto_work(time == "day");
                game.sky = Sky::Clear;
                for _ in 0..90 {
                    game.update(1. / 30., now);
                }
                game
            };
            let mut game = start();
            for i in 0..8 {
                shoot(&game, &format!("{time}-waves{i}"));
                for _ in 0..12 {
                    game.update(1. / 30., now);
                }
            }
            for (name, at) in clicks {
                let mut game = start();
                if name == "bowls" {
                    assert!(matches!(game.hit(at), Hit::Job(Job::Animals(_))), "{at:?}");
                }
                game.press(at);
                if name == "sea" && time == "night" {
                    // Advance until the fish bites, pull it in, then capture the pull and catch card.
                    for _ in 0..30 * 40 {
                        if game.line.on && game.line.phase == Phase::Bite {
                            break;
                        }
                        game.update(1. / 30., now);
                    }
                    assert!(game.line.on && game.line.phase == Phase::Bite);
                    shoot(&game, &format!("{time}-{name}-bite"));
                    game.press(at);
                    for shot in 0..10 {
                        for _ in 0..10 {
                            game.update(1. / 30., now);
                        }
                        shoot(&game, &format!("{time}-{name}{shot:02}"));
                    }
                    continue;
                }
                for shot in 0..12 {
                    for _ in 0..if shot == 0 { 8 } else { 36 } {
                        game.update(1. / 30., now);
                    }
                    if name == "sea" && game.line.on && game.line.phase == Phase::Bite {
                        game.press(at);
                    }
                    shoot(&game, &format!("{time}-{name}{shot:02}"));
                }
            }
            let mut game = start();
            let hen = game.yard.herd[1].body.at;
            game.press([hen[0], hen[1] - 50.]);
            for shot in 0..12 {
                for _ in 0..30 {
                    game.update(1. / 30., now);
                }
                shoot(&game, &format!("{time}-hens{shot:02}"));
            }
        }
        unsafe { DestroyWindow(hwnd) };
    }

    /// Same variables as the island's; also prints what a frame costs each graphics chip.
    #[test]
    #[ignore = "needs a GPU and the built theme pack; writes pictures for a person to look at"]
    fn draw_the_garden_through_the_day() {
        let pack = Pack::decode(&std::fs::read(std::env::var("PUWDESK_PACK").unwrap()).unwrap());
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SHOTS").unwrap());
        let pack = pack.unwrap();
        let hwnd = hidden_window();
        let size = [1920, 1080];
        let renderer = unsafe { Renderer::new(hwnd as isize, size[0], size[1], None) }.unwrap();
        let art = GardenGpu::create(&renderer.gpu.device, &pack).unwrap();
        for (name, time, sky) in [
            ("noon", TimeOfDay::Noon, Sky::Clear),
            ("evening", TimeOfDay::Evening, Sky::Clear),
            ("night", TimeOfDay::Night, Sky::Clear),
            ("rain", TimeOfDay::Noon, Sky::Rain),
            ("storm-night", TimeOfDay::Night, Sky::Storm),
        ] {
            let mut scene = garden::scene::Scene::new();
            scene.set_weather(Weather::starting(1, Kind::Clear));
            scene.mood.time = time;
            scene.mood.sky = sky;
            for _ in 0..200 {
                scene.update(std::time::Duration::from_millis(33), None);
            }
            unsafe { renderer.draw_garden(&art, &scene) }.unwrap();
            let (_, _, pixels) = renderer.read_back().unwrap();
            std::fs::write(folder.join(format!("garden-{name}.bgra")), pixels).unwrap();
            let start = std::time::Instant::now();
            for _ in 0..120 {
                unsafe { renderer.draw_garden(&art, &scene) }.unwrap();
            }
            renderer.read_back().unwrap();
            let each = start.elapsed().as_secs_f32() * 1000. / 120.;
            eprintln!("{}, {name}: {each:.2} ms per frame", renderer.adapter_name);
        }
        unsafe { DestroyWindow(hwnd) };
    }

    /// Same variables. Every hour and weather the user may choose, and what a frame costs.
    #[test]
    #[ignore = "needs a GPU and the built theme pack; writes pictures for a person to look at"]
    fn draw_the_bridge_through_the_day() {
        let pack = Pack::decode(&std::fs::read(std::env::var("PUWDESK_PACK").unwrap()).unwrap());
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SHOTS").unwrap());
        let pack = pack.unwrap();
        let hwnd = hidden_window();
        for size in [[1920, 1080], [3440, 1440], [3840, 2160], [1080, 1920]] {
            let mut renderer =
                unsafe { Renderer::new(hwnd as isize, size[0], size[1], None) }.unwrap();
            let gpu = renderer.gpu.clone();
            let art = BridgeGpu::create(&gpu.device, &pack).unwrap();
            let paint = |renderer: &mut Renderer, scene: &ba_na_hills::Scene| {
                art.draw(
                    &gpu.device,
                    &gpu.context,
                    &renderer.swapchain,
                    &gpu.raster,
                    &mut renderer.bridge,
                    size,
                    scene,
                )
                .unwrap();
            };
            for time in &TimeOfDay::ALL[1..] {
                for sky in &ThemeId::BaNaHills.skies()[1..] {
                    if size != [1920, 1080] && *time != TimeOfDay::Noon {
                        continue;
                    }
                    let options = ThemeOptions {
                        mood: Mood {
                            time: *time,
                            sky: *sky,
                            ..Mood::default()
                        },
                        ..ThemeOptions::default()
                    };
                    let mut scene = ba_na_hills::Scene::new(5);
                    for _ in 0..300 {
                        scene.update(std::time::Duration::from_millis(33), None, options);
                    }
                    // Storms are drawn, and timed, in the light of their first lightning.
                    while *sky == Sky::Storm && scene.take_sounds().cues.is_empty() {
                        scene.update(std::time::Duration::from_millis(80), None, options);
                    }
                    scene.update(std::time::Duration::from_millis(80), None, options);
                    let name = format!("bridge-{time:?}-{sky:?}-{}x{}", size[0], size[1]);
                    paint(&mut renderer, &scene);
                    let (_, _, pixels) = renderer.read_back().unwrap();
                    std::fs::write(folder.join(format!("{name}.bgra")), pixels).unwrap();
                    if *time != TimeOfDay::Noon {
                        continue;
                    }
                    let start = std::time::Instant::now();
                    for _ in 0..30 {
                        paint(&mut renderer, &scene);
                    }
                    renderer.read_back().unwrap();
                    let all = start.elapsed().as_secs_f32();
                    eprintln!("{name}: {:.1} ms per frame", all * 1000. / 30.);
                }
            }
        }
        unsafe { DestroyWindow(hwnd) };
    }
}
