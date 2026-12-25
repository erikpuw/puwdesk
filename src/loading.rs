//! What a screen shows while a theme is being opened: the app's icon and a turning ring of dots.

use std::{f32::consts::TAU, time::Instant};
use windows::{
    Win32::{
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D11::ID3D11Device,
            Dxgi::{
                Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice, IDXGISurface, IDXGISwapChain1,
            },
            Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, *},
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            LibraryLoader::GetModuleHandleW,
        },
        UI::WindowsAndMessaging::{DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW},
    },
    core::{Interface, PCWSTR, Result},
};
use windows_numerics::Vector2;

/// The app's icon in its resources.
const ICON: usize = 101;
/// Sizes on a screen 1080 pixels high.
const SIDE: f32 = 104.;
const RING: f32 = 92.;
const DOTS: usize = 12;
/// Seconds of one turn.
const TURN: f32 = 1.1;

pub struct Loading {
    context: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    icon: ID2D1Bitmap,
    since: Instant,
}
impl Loading {
    /// COM must be initialized on the calling thread.
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let context = factory
                .CreateDevice(&device.cast::<IDXGIDevice>()?)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let module = GetModuleHandleW(None)?;
            let name = PCWSTR(ICON as *const u16);
            let icon = LoadImageW(
                Some(module.into()),
                name,
                IMAGE_ICON,
                256,
                256,
                LR_DEFAULTCOLOR,
            )?;
            let icon = HICON(icon.0);
            let picture = picture(&context, icon);
            let _ = DestroyIcon(icon);
            Ok(Self {
                brush: context.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?,
                icon: picture?,
                context,
                since: Instant::now(),
            })
        }
    }
    pub fn draw(&self, swapchain: &IDXGISwapChain1, size: [u32; 2]) -> Result<()> {
        let ctx = &self.context;
        let scale = size[0].min(size[1]) as f32 / 1080.;
        let [x, y] = size.map(|v| v as f32 / 2.);
        unsafe {
            // Made anew each time, so that nothing holds the surface when the screen changes size.
            let page = ctx.CreateBitmapFromDxgiSurface(
                &swapchain.GetBuffer::<IDXGISurface>(0)?,
                Some(&D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                    ..Default::default()
                }),
            )?;
            ctx.SetTarget(&page);
            ctx.BeginDraw();
            ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.043,
                g: 0.075,
                b: 0.098,
                a: 1.,
            }));
            let half = SIDE * scale / 2.;
            ctx.DrawBitmap(
                &self.icon,
                Some(&D2D_RECT_F {
                    left: x - half,
                    top: y - half,
                    right: x + half,
                    bottom: y + half,
                }),
                1.,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
            let turned = self.since.elapsed().as_secs_f32() / TURN;
            for i in 0..DOTS {
                let place = i as f32 / DOTS as f32;
                // The brightest dot leads; those behind it fade out.
                let tail = (turned - place).rem_euclid(1.);
                self.brush.SetColor(&D2D1_COLOR_F {
                    r: 0.45,
                    g: 0.86,
                    b: 0.95,
                    a: 0.12 + 0.88 * (1. - tail).powi(2),
                });
                let (sin, cos) = (place * TAU).sin_cos();
                let radius = (3.4 + 2.2 * (1. - tail)) * scale;
                let dot = D2D1_ELLIPSE {
                    point: Vector2 {
                        X: x + sin * RING * scale,
                        Y: y - cos * RING * scale,
                    },
                    radiusX: radius,
                    radiusY: radius,
                };
                ctx.FillEllipse(&dot, &self.brush);
            }
            let ended = ctx.EndDraw(None, None);
            ctx.SetTarget(None);
            ended
        }
    }
}
fn picture(context: &ID2D1DeviceContext, icon: HICON) -> Result<ID2D1Bitmap> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let converted = factory.CreateFormatConverter()?;
        converted.Initialize(
            &factory.CreateBitmapFromHICON(icon)?,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        ID2D1RenderTarget::CreateBitmapFromWicBitmap(context, &converted, None)
    }
}
