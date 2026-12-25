//! Draws Fishing Island: the sea in a small picture of its own, the ground in full detail, the
//! pictures over both, then strokes and words by Direct2D on the same surface.

use crate::renderer::{Program, required, upload};
use puwdesk::{
    i18n::Language,
    theme_pack::Pack,
    themes::fishing_island::{
        TEXTURES,
        maps::{self, NOISE_SIDE, SHORE_SIZE},
        view::{Align, Color, Font, Frame, Ink, Kind, Quad, Run, Uniform},
    },
};
use std::mem::size_of;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Error, HSTRING, Interface, Result, s, w},
};
use windows_numerics::{Matrix3x2, Vector2};

const MAX_QUADS: usize = 1024;
/// Texture slots of the shaders; the pack's pictures fill the ones listed here, in order.
const SLOTS: usize = 9;
const PACK_SLOTS: [usize; TEXTURES.len()] = [0, 1, 2, 6, 7, 8];
const NOISE_SLOT: usize = 3;
const SHORE_SLOT: usize = 4;
const WATER_SLOT: usize = 5;

/// What the island needs once per graphics device.
pub struct IslandGpu {
    ground: Program,
    sea: Program,
    spread: Program,
    /// By `Kind`: pond, shade, sprite, glow.
    kinds: [Program; 4],
    textures: [Option<ID3D11ShaderResourceView>; SLOTS],
    samplers: [Option<ID3D11SamplerState>; 2],
    layout: ID3D11InputLayout,
    quads: ID3D11Buffer,
    uniform: ID3D11Buffer,
    /// Straight colours, colours already multiplied by their cover, and light taken away.
    over: ID3D11BlendState,
    cover: ID3D11BlendState,
    multiply: ID3D11BlendState,
    pen: Pen,
}
/// What it needs for each screen; released before the swapchain changes size.
pub struct IslandTarget {
    screen: Option<ID3D11RenderTargetView>,
    page: ID2D1Bitmap1,
    sea_size: [u32; 2],
    sea: Option<ID3D11RenderTargetView>,
    water: Option<ID3D11ShaderResourceView>,
}

impl IslandGpu {
    pub fn create(device: &ID3D11Device, pack: &Pack) -> Result<Self> {
        let mut textures = [const { None }; SLOTS];
        for (name, slot) in TEXTURES.iter().zip(PACK_SLOTS) {
            let texture = pack.texture(name).ok_or_else(|| {
                Error::new(E_INVALIDARG, format!("Theme pack has no texture {name}"))
            })?;
            textures[slot] = Some(upload(device, texture)?);
        }
        let side = [NOISE_SIDE; 2];
        textures[NOISE_SLOT] = Some(numbers(
            device,
            DXGI_FORMAT_R16_UNORM,
            side,
            &maps::noise(),
        )?);
        textures[SHORE_SLOT] = Some(numbers(
            device,
            DXGI_FORMAT_R16_SNORM,
            SHORE_SIZE,
            &maps::shore(),
        )?);
        let full = |pixel| Program::new(device, pack, "vs_full", pixel);
        let quad = |pixel| Program::new(device, pack, "vs_quad", pixel);
        let code = pack
            .shader("vs_quad")
            .ok_or_else(|| Error::new(E_INVALIDARG, "Theme pack has no shader vs_quad"))?;
        let element = |name, format, offset| D3D11_INPUT_ELEMENT_DESC {
            SemanticName: name,
            Format: format,
            AlignedByteOffset: offset,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
            ..Default::default()
        };
        let mut layout = None;
        unsafe {
            device.CreateInputLayout(
                &[
                    element(s!("ORIGIN"), DXGI_FORMAT_R32G32_FLOAT, 0),
                    element(s!("EX"), DXGI_FORMAT_R32G32_FLOAT, 8),
                    element(s!("EY"), DXGI_FORMAT_R32G32_FLOAT, 16),
                    element(s!("RECT"), DXGI_FORMAT_R32G32B32A32_FLOAT, 24),
                    element(s!("TINT"), DXGI_FORMAT_R32G32B32A32_FLOAT, 40),
                ],
                code,
                Some(&mut layout),
            )?;
        }
        Ok(Self {
            ground: full("fs_ground")?,
            sea: full("fs_sea")?,
            spread: full("fs_spread")?,
            kinds: [
                quad("fs_pond")?,
                quad("fs_shade")?,
                quad("fs_sprite")?,
                quad("fs_glow")?,
            ],
            textures,
            samplers: [
                Some(sampler(device, D3D11_TEXTURE_ADDRESS_CLAMP)?),
                Some(sampler(device, D3D11_TEXTURE_ADDRESS_WRAP)?),
            ],
            layout: required(layout, "picture layout")?,
            quads: buffer(
                device,
                MAX_QUADS * size_of::<Quad>(),
                D3D11_BIND_VERTEX_BUFFER,
            )?,
            uniform: buffer(device, size_of::<Uniform>(), D3D11_BIND_CONSTANT_BUFFER)?,
            over: blend(device, D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA)?,
            cover: blend(device, D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA)?,
            multiply: blend(device, D3D11_BLEND_DEST_COLOR, D3D11_BLEND_ZERO)?,
            pen: Pen::new(device)?,
        })
    }

    fn target(
        &self,
        device: &ID3D11Device,
        swapchain: &IDXGISwapChain1,
        sea_size: [u32; 2],
    ) -> Result<IslandTarget> {
        unsafe {
            let buffer: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut screen = None;
            // The swapchain's own format: these shaders put out finished colours.
            device.CreateRenderTargetView(&buffer, None, Some(&mut screen))?;
            let page = self.pen.context.CreateBitmapFromDxgiSurface(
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
            let mut picture = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: sea_size[0],
                    Height: sea_size[1],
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
                },
                None,
                Some(&mut picture),
            )?;
            let picture: ID3D11Texture2D = required(picture, "sea texture")?;
            let (mut sea, mut water) = (None, None);
            device.CreateRenderTargetView(&picture, None, Some(&mut sea))?;
            device.CreateShaderResourceView(&picture, None, Some(&mut water))?;
            Ok(IslandTarget {
                screen,
                page,
                sea_size,
                sea,
                water,
            })
        }
    }

    /// `compose` gets a function that measures text and says what to draw.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        swapchain: &IDXGISwapChain1,
        raster: &ID3D11RasterizerState,
        target: &mut Option<IslandTarget>,
        size: [u32; 2],
        language: Language,
        compose: impl FnOnce(&mut dyn FnMut(&str, Font) -> f32) -> Frame,
    ) -> Result<()> {
        let frame = compose(&mut |text, font| self.pen.measure(text, font, language));
        if target.as_ref().is_none_or(|t| t.sea_size != frame.sea) {
            *target = None;
            *target = Some(self.target(device, swapchain, frame.sea)?);
        }
        let Some(target) = target else { return Ok(()) };
        let quads = &frame.quads[..frame.quads.len().min(MAX_QUADS)];
        write(ctx, &self.uniform, bytemuck::bytes_of(&frame.uniform))?;
        write(ctx, &self.quads, bytemuck::cast_slice(quads))?;
        unsafe {
            self.bind(ctx, raster);
            // The sea; its picture must not be bound as a texture meanwhile.
            ctx.PSSetShaderResources(WATER_SLOT as u32, Some(&[None]));
            ctx.OMSetRenderTargets(Some(std::slice::from_ref(&target.sea)), None);
            ctx.OMSetBlendState(None, None, u32::MAX);
            viewport(ctx, frame.sea);
            self.sea.set(ctx);
            ctx.Draw(3, 0);

            ctx.OMSetRenderTargets(Some(std::slice::from_ref(&target.screen)), None);
            ctx.PSSetShaderResources(WATER_SLOT as u32, Some(std::slice::from_ref(&target.water)));
            viewport(ctx, size);
            self.ground.set(ctx);
            ctx.Draw(3, 0);
            ctx.OMSetBlendState(&self.cover, None, u32::MAX);
            self.spread.set(ctx);
            ctx.Draw(3, 0);
            for run in &frame.runs {
                self.run(ctx, *run);
            }
            ctx.OMSetRenderTargets(None, None);
            self.pen.draw(&target.page, &frame, language)?;
            if let Some(pictures) = frame.pictures {
                write(ctx, &self.uniform, bytemuck::bytes_of(&frame.noon))?;
                self.bind(ctx, raster);
                ctx.OMSetRenderTargets(Some(std::slice::from_ref(&target.screen)), None);
                viewport(ctx, size);
                self.run(ctx, pictures);
            }
            ctx.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
    unsafe fn bind(&self, ctx: &ID3D11DeviceContext, raster: &ID3D11RasterizerState) {
        unsafe {
            ctx.RSSetState(raster);
            ctx.IASetInputLayout(&self.layout);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.IASetVertexBuffers(
                0,
                1,
                Some(&Some(self.quads.clone())),
                Some(&(size_of::<Quad>() as u32)),
                Some(&0),
            );
            let uniform = [Some(self.uniform.clone())];
            ctx.VSSetConstantBuffers(0, Some(&uniform));
            ctx.PSSetConstantBuffers(0, Some(&uniform));
            ctx.PSSetShaderResources(0, Some(&self.textures));
            ctx.PSSetSamplers(0, Some(&self.samplers));
        }
    }
    unsafe fn run(&self, ctx: &ID3D11DeviceContext, run: Run) {
        let count = run.count.min((MAX_QUADS as u32).saturating_sub(run.first));
        let (program, blend) = match run.kind {
            Kind::Pond => (&self.kinds[0], &self.over),
            Kind::Shade => (&self.kinds[1], &self.multiply),
            Kind::Sprite => (&self.kinds[2], &self.over),
            Kind::Glow => (&self.kinds[3], &self.over),
        };
        unsafe {
            ctx.OMSetBlendState(blend, None, u32::MAX);
            program.set(ctx);
            ctx.DrawInstanced(6, count, 0, run.first);
        }
    }
}

fn viewport(ctx: &ID3D11DeviceContext, size: [u32; 2]) {
    unsafe {
        ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
            Width: size[0] as f32,
            Height: size[1] as f32,
            MaxDepth: 1.,
            ..Default::default()
        }]));
    }
}
fn write(ctx: &ID3D11DeviceContext, buffer: &ID3D11Buffer, data: &[u8]) -> Result<()> {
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
fn buffer(device: &ID3D11Device, bytes: usize, bind: D3D11_BIND_FLAG) -> Result<ID3D11Buffer> {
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
fn sampler(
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
/// Blends colours by the two factors; the screen itself always stays opaque.
fn blend(
    device: &ID3D11Device,
    source: D3D11_BLEND,
    dest: D3D11_BLEND,
) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: source,
        DestBlend: dest,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ZERO,
        DestBlendAlpha: D3D11_BLEND_ONE,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    let mut state = None;
    unsafe { device.CreateBlendState(&desc, Some(&mut state))? };
    required(state, "blending")
}
/// A texture of plain 16-bit numbers.
fn numbers<T: bytemuck::Pod>(
    device: &ID3D11Device,
    format: DXGI_FORMAT,
    [width, height]: [u32; 2],
    data: &[T],
) -> Result<ID3D11ShaderResourceView> {
    assert_eq!(data.len(), (width * height) as usize);
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let initial = D3D11_SUBRESOURCE_DATA {
        pSysMem: data.as_ptr().cast(),
        SysMemPitch: width * size_of::<T>() as u32,
        SysMemSlicePitch: 0,
    };
    unsafe {
        let mut texture = None;
        device.CreateTexture2D(&desc, Some(&initial), Some(&mut texture))?;
        let texture: ID3D11Texture2D = required(texture, "number texture")?;
        let mut view = None;
        device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
        required(view, "number view")
    }
}

// ---------- Strokes and words ----------

struct Pen {
    factory: ID2D1Factory1,
    context: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    write: IDWriteFactory,
}
impl Pen {
    fn new(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let context = factory
                .CreateDevice(&device.cast::<IDXGIDevice>()?)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // The wallpaper is a layer of its own, where coloured text edges would show.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = context.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let round = stroke(&factory, None)?;
            Ok(Self {
                factory,
                context,
                brush,
                round,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            })
        }
    }
    fn layout(&self, text: &str, font: Font, language: Language) -> Result<IDWriteTextLayout> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self.write.CreateTextFormat(
                &HSTRING::from(language.font()),
                None,
                DWRITE_FONT_WEIGHT(font.weight),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font.size,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            self.write.CreateTextLayout(&text, &format, 0., 0.)
        }
    }
    /// Width and height of a line of text.
    fn extent(layout: &IDWriteTextLayout) -> Result<[f32; 2]> {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut metrics)? };
        Ok([metrics.width, metrics.height])
    }
    fn measure(&self, text: &str, font: Font, language: Language) -> f32 {
        self.layout(text, font, language)
            .and_then(|layout| Self::extent(&layout))
            .map_or(text.chars().count() as f32 * font.size * 0.55, |e| e[0])
    }

    fn draw(&self, page: &ID2D1Bitmap1, frame: &Frame, language: Language) -> Result<()> {
        unsafe {
            let ctx = &self.context;
            ctx.SetTarget(page);
            ctx.BeginDraw();
            ctx.SetTransform(&Matrix3x2 {
                M11: frame.scale,
                M12: 0.,
                M21: 0.,
                M22: frame.scale,
                M31: frame.corner[0],
                M32: frame.corner[1],
            });
            let drawn = frame.ink.iter().try_for_each(|ink| self.ink(ink, language));
            let ended = ctx.EndDraw(None, None);
            ctx.SetTarget(None);
            drawn.and(ended)
        }
    }
    fn paint(&self, color: &Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&tint(color)) };
        &self.brush
    }
    fn path(
        &self,
        start: [f32; 2],
        draw: impl FnOnce(&ID2D1GeometrySink),
    ) -> Result<ID2D1PathGeometry1> {
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(start), D2D1_FIGURE_BEGIN_HOLLOW);
            draw(&sink);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            Ok(path)
        }
    }
    unsafe fn ink(&self, ink: &Ink, language: Language) -> Result<()> {
        let ctx = &self.context;
        unsafe {
            match ink {
                Ink::Curve {
                    points: [from, pull, to],
                    width,
                    color,
                } => {
                    let path = self.path(*from, |sink| {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: at(*pull),
                            point2: at(*to),
                        });
                    })?;
                    ctx.DrawGeometry(&path, self.paint(color), *width, &self.round);
                }
                Ink::Dashes { points, offset } => {
                    const WIDTH: f32 = 2.2;
                    let line: Vec<_> = points[1..].iter().map(|p| at(*p)).collect();
                    let path = self.path(points[0], |sink| sink.AddLines(&line))?;
                    let dashes = stroke(&self.factory, Some(offset / WIDTH))?;
                    let color = [1., 0.98, 0.86, 0.85];
                    ctx.DrawGeometry(&path, self.paint(&color), WIDTH, &dashes);
                }
                Ink::Oval {
                    at: middle,
                    radius,
                    turn,
                    color,
                } => {
                    let mut whole = Matrix3x2::default();
                    ctx.GetTransform(&mut whole);
                    if *turn != 0. {
                        let (s, c) = turn.sin_cos();
                        let [x, y] = *middle;
                        let turned = Matrix3x2 {
                            M11: c,
                            M12: s,
                            M21: -s,
                            M22: c,
                            M31: x - x * c + y * s,
                            M32: y - x * s - y * c,
                        };
                        ctx.SetTransform(&(turned * whole));
                    }
                    ctx.FillEllipse(&oval(*middle, *radius), self.paint(color));
                    ctx.SetTransform(&whole);
                }
                Ink::Ball {
                    at: middle,
                    radius,
                    colors,
                    clip,
                } => {
                    let stops = [0., 1.].map(|position| D2D1_GRADIENT_STOP {
                        position,
                        color: tint(&colors[position as usize]),
                    });
                    let stops = ID2D1RenderTarget::CreateGradientStopCollection(
                        ctx,
                        &stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    )?;
                    let brush = ctx.CreateRadialGradientBrush(
                        &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                            center: at(*middle),
                            gradientOriginOffset: at([-2., -3.]),
                            radiusX: 6.8,
                            radiusY: 6.8,
                        },
                        None,
                        &stops,
                    )?;
                    ctx.PushAxisAlignedClip(&area(clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    ctx.FillEllipse(&oval(*middle, *radius), &brush);
                    ctx.PopAxisAlignedClip();
                }
                Ink::Box {
                    rect,
                    radius,
                    color,
                } => ctx.FillRoundedRectangle(&rounded(rect, *radius), self.paint(color)),
                Ink::Paper {
                    rect,
                    radius,
                    opacity,
                } => {
                    for ring in 0..6 {
                        let grow = 1. + ring as f32 * 1.8;
                        let [l, t, r, b] = *rect;
                        let shadow = [l - grow, t - grow + 4., r + grow, b + grow + 4.];
                        let color = [0.12, 0.09, 0.05, 0.06 * opacity];
                        ctx.FillRoundedRectangle(
                            &rounded(&shadow, radius + grow),
                            self.paint(&color),
                        );
                    }
                    let sheet = rounded(rect, *radius);
                    ctx.FillRoundedRectangle(&sheet, self.paint(&[0.984, 0.945, 0.847, *opacity]));
                    let border = [0.604, 0.427, 0.259, *opacity];
                    ctx.DrawRoundedRectangle(&sheet, self.paint(&border), 2., None);
                }
                Ink::Text {
                    text,
                    at: [x, y],
                    font,
                    align,
                    color,
                } => {
                    let layout = self.layout(text, *font, language)?;
                    let [width, height] = Self::extent(&layout)?;
                    let left = match align {
                        Align::Left => *x,
                        Align::Center => x - width / 2.,
                        Align::Right => x - width,
                    };
                    ctx.DrawTextLayout(
                        at([left, y - height / 2.]),
                        &layout,
                        self.paint(color),
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }
            }
        }
        Ok(())
    }
}
/// Round line ends; with `dashes`, a dashed line that starts so many widths along.
fn stroke(factory: &ID2D1Factory1, dashes: Option<f32>) -> Result<ID2D1StrokeStyle> {
    let round = D2D1_CAP_STYLE_ROUND;
    let (ends, style) = match dashes {
        None => (round, D2D1_DASH_STYLE_SOLID),
        Some(_) => (D2D1_CAP_STYLE_FLAT, D2D1_DASH_STYLE_CUSTOM),
    };
    let desc = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: ends,
        endCap: ends,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 1.,
        dashStyle: style,
        dashOffset: dashes.unwrap_or(0.),
    };
    let pattern = [4.1, 3.2];
    unsafe { ID2D1Factory::CreateStrokeStyle(factory, &desc, dashes.map(|_| &pattern[..])) }
}
fn at([x, y]: [f32; 2]) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn tint([r, g, b, a]: &Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: *r,
        g: *g,
        b: *b,
        a: *a,
    }
}
fn area([left, top, right, bottom]: &[f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left: *left,
        top: *top,
        right: *right,
        bottom: *bottom,
    }
}
fn oval(middle: [f32; 2], [x, y]: [f32; 2]) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: at(middle),
        radiusX: x,
        radiusY: y,
    }
}
fn rounded(rect: &[f32; 4], radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: area(rect),
        radiusX: radius,
        radiusY: radius,
    }
}
