use crate::{
    desktop::wide,
    thumbnail::{self, Loaded, Preview},
};
use puwdesk::{
    i18n::{Language, TextKey, text},
    mood::{Sky, TimeOfDay},
    settings::{
        Known, Media, PictureFit, Settings, Wallpaper, folder_files, save_settings, validate_file,
    },
    themes::ThemeId,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};
use windows::{
    Win32::{
        Foundation::RECT as WinRect,
        Graphics::{
            Direct2D::{
                Common::{D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND,
                D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
                D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget,
                ID2D1Factory, ID2D1SolidColorBrush, ID2D1StrokeStyle,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
                DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
                DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
                DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC as WinHdc,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::{
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
            SIGDN_FILESYSPATH,
        },
    },
    core::{HRESULT, HSTRING, w},
};
use windows_numerics::Vector2;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{
            DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        },
        Gdi::*,
    },
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount},
    UI::{
        Controls::{Dialogs::*, *},
        HiDpi::*,
        Input::KeyboardAndMouse::{
            EnableWindow, GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus,
            VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F4, VK_HOME, VK_LBUTTON, VK_RETURN, VK_SPACE,
            VK_UP,
        },
        Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW},
        WindowsAndMessaging::*,
    },
};

const HEADING: i32 = 100;
const LANG_LABEL: i32 = 101;
const LANG: i32 = 102;
const EXIT: i32 = 106;
const HINT: i32 = 107;
const STARTUP: i32 = 108;
const ADD: i32 = 110;
const REMOVE: i32 = 111;
const FILES: i32 = 112;
const EMPTY: i32 = 113;
const SCROLL: i32 = 115;
const FIT_LABEL: i32 = 116;
const FIT: i32 = 117;
const ADD_FOLDER: i32 = 118;
const VERSION: i32 = 119;
const WIN_WALLPAPER: i32 = 124;
const VIDEO_SOUND: i32 = 151;
const ABOUT: i32 = 152;
const LINK_GITHUB: i32 = 153;
const LINK_WEBSITE: i32 = 154;
const GITHUB_URL: &str = "https://github.com/erikpuw/puwdesk";
const WEBSITE_URL: &str = "https://erikpuw.github.io";
const THEME_SCROLL: i32 = 141;

unsafe fn open_url(hwnd: HWND, url: &str) {
    unsafe {
        ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
/// One navigation button per page, in page order.
const NAV: [(i32, TextKey); 4] = [
    (120, TextKey::Video),
    (121, TextKey::Image),
    (122, TextKey::Theme),
    (123, TextKey::General),
];
const VIDEO_PAGE: usize = 0;
const IMAGE_PAGE: usize = 1;
const THEME_PAGE: usize = 2;
/// A theme's row: its picture button and its own options.
struct ThemeCard {
    theme: ThemeId,
    tile: i32,
    interaction: i32,
    reduced: i32,
    /// What its interaction option says.
    interact: TextKey,
    /// Whether its old man looks for work by himself.
    auto_work: Option<i32>,
    /// Engine label shown below the theme name, when applicable.
    engine: Option<&'static str>,
    mood: MoodControls,
}
/// Dropdowns with their labels, and the two sound checkboxes.
struct MoodControls {
    time_label: i32,
    time: i32,
    sky_label: i32,
    sky: i32,
    music: i32,
    sound: i32,
}
impl MoodControls {
    /// Six controls numbered from `first`.
    const fn new(first: i32) -> Self {
        Self {
            time_label: first,
            time: first + 1,
            sky_label: first + 2,
            sky: first + 3,
            music: first + 4,
            sound: first + 5,
        }
    }
}
const GARDEN: MoodControls = MoodControls::new(128);
const ISLAND: MoodControls = MoodControls::new(134);
const AUTO_WORK: i32 = 140;
const BRIDGE: MoodControls = MoodControls::new(145);
const CARDS: [ThemeCard; ThemeId::ALL.len()] = [
    ThemeCard {
        theme: ThemeId::FloatingGarden,
        tile: 114,
        interaction: 103,
        reduced: 104,
        interact: TextKey::Interaction,
        auto_work: None,
        engine: None,
        mood: GARDEN,
    },
    ThemeCard {
        theme: ThemeId::BaNaHills,
        tile: 142,
        interaction: 143,
        reduced: 144,
        interact: TextKey::BridgeInteraction,
        auto_work: None,
        engine: None,
        mood: BRIDGE,
    },
    ThemeCard {
        theme: ThemeId::FishingIsland,
        tile: 125,
        interaction: 126,
        reduced: 127,
        interact: TextKey::IslandInteraction,
        auto_work: Some(AUTO_WORK),
        engine: Some("puw3D-engine"),
        mood: ISLAND,
    },
];
impl ThemeCard {
    fn owns(&self, id: i32) -> bool {
        self.has_checkbox(id) || [self.tile, self.mood.time, self.mood.sky].contains(&id)
    }
    fn has_checkbox(&self, id: i32) -> bool {
        self.auto_work == Some(id)
            || [
                self.interaction,
                self.reduced,
                self.mood.music,
                self.mood.sound,
            ]
            .contains(&id)
    }
}
fn is_dropdown(id: i32) -> bool {
    matches!(id, LANG | FIT) || CARDS.iter().any(|c| c.mood.time == id || c.mood.sky == id)
}
fn is_mood_label(id: i32) -> bool {
    CARDS
        .iter()
        .any(|c| c.mood.time_label == id || c.mood.sky_label == id)
}
fn time_name(time: TimeOfDay) -> TextKey {
    match time {
        TimeOfDay::Clock => TextKey::TimeClock,
        TimeOfDay::Morning => TextKey::TimeMorning,
        TimeOfDay::Noon => TextKey::TimeNoon,
        TimeOfDay::Afternoon => TextKey::TimeAfternoon,
        TimeOfDay::Evening => TextKey::TimeEvening,
        TimeOfDay::Night => TextKey::TimeNight,
    }
}
fn sky_name(sky: Sky) -> TextKey {
    match sky {
        Sky::Auto => TextKey::SkyAuto,
        Sky::Clear => TextKey::SkyClear,
        Sky::Windy => TextKey::SkyWindy,
        Sky::Fog => TextKey::SkyFog,
        Sky::Rain => TextKey::SkyRain,
        Sky::Storm => TextKey::SkyStorm,
    }
}
fn theme_name(theme: ThemeId, language: Language) -> &'static str {
    match theme {
        ThemeId::FloatingGarden => text(TextKey::FloatingGarden, language),
        ThemeId::BaNaHills => text(TextKey::BaNaHills, language),
        ThemeId::FishingIsland => text(TextKey::FishingIsland, language),
    }
}
const GENERAL_PAGE: usize = 3;
const PICKER_DONE: u32 = WM_APP + 40;
const PREVIEW_READY: u32 = WM_APP + 41;

// Static control styles, which windows-sys does not carry.
const SS_OWNERDRAW: u32 = 0xD;
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
// Layout in pixels at 96 DPI.
const CLIENT: (i32, i32) = (660, 468);
const NAV_WIDTH: i32 = 148;
const FILE_TILE: (i32, i32) = (144, 81);
const THEME_TILE: (i32, i32) = (204, 115);
/// Left, top, width and height of the full-width row of the theme at `index`, before scrolling.
fn card_rect(index: usize) -> (i32, i32, i32, i32) {
    const HEIGHTS: [i32; CARDS.len()] = [180, 180, 211];
    let top = 50 + HEIGHTS[..index].iter().map(|h| h + 12).sum::<i32>();
    (
        NAV_WIDTH + 20,
        top,
        CLIENT.0 - NAV_WIDTH - 40,
        HEIGHTS[index],
    )
}
/// How tall the theme page is; the window shows a part of it.
fn theme_page_height() -> i32 {
    let (_, top, _, height) = card_rect(CARDS.len() - 1);
    top + height + 12
}
/// How far one notch of the mouse wheel scrolls it.
const WHEEL_STEP: i32 = 60;
const HEADING_RECT: (i32, i32, i32, i32) = (NAV_WIDTH + 20, 14, 160, 26);
const fn tile_size(card: &ThemeCard) -> (i32, i32) {
    let extra = if card.engine.is_some() { SUBTITLE } else { 0 };
    (
        THEME_TILE.0 + 2 * TILE_BORDER,
        THEME_TILE.1 + 2 * TILE_BORDER + CAPTION + extra,
    )
}
/// Everything on the theme page that scrolls, with its place before scrolling.
fn theme_controls() -> impl Iterator<Item = (i32, i32, i32, i32, i32)> {
    let cards = CARDS.iter().enumerate().flat_map(|(index, card)| {
        let (x, y, w, h) = card_rect(index);
        // The options sit right of the picture, which is centered on their height.
        let (tile_w, tile_h) = tile_size(card);
        let (left, list) = (x + 10 + tile_w + 16, x + w - 152);
        let (label, wide) = (list - left - 8, x + w - 12 - left);
        let m = &card.mood;
        [
            (card.tile, x + 10, y + (h - tile_h) / 2, tile_w, tile_h),
            (m.time_label, left, y + 14, label, 24),
            (m.time, list, y + 12, 140, 200),
            (m.sky_label, left, y + 50, label, 24),
            (m.sky, list, y + 48, 140, 200),
            (card.interaction, left, y + 82, wide, 30),
            (m.music, left, y + 113, 110, 30),
            (m.sound, left + 112, y + 113, 110, 30),
            (card.reduced, left, y + h - 36, wide, 30),
        ]
        .into_iter()
        .chain(card.auto_work.map(|id| (id, left, y + 144, wide, 30)))
    });
    let (x, y, w, h) = HEADING_RECT;
    std::iter::once((HEADING, x, y, w, h)).chain(cards)
}
const WIN_TILE: (i32, i32) = (160, 90);
const TILE_BORDER: i32 = 3;
const CAPTION: i32 = 24;
const SUBTITLE: i32 = 16;
/// How many tiles fit side by side, and how many rows are visible at once.
const COLUMNS: usize = 3;
const ROWS: usize = 3;

const fn rgb(hex: u32) -> COLORREF {
    (hex >> 16) | (hex & 0xff00) | ((hex & 0xff) << 16)
}
const BACKGROUND: COLORREF = rgb(0x1f2321);
const NAV_BACKGROUND: COLORREF = rgb(0x181b1a);
const NAV_SELECTED: COLORREF = rgb(0x263a2f);
const SURFACE: COLORREF = rgb(0x2b312e);
const HOVER: COLORREF = rgb(0x37403b);
const LINE: COLORREF = rgb(0x47514c);
const TEXT: COLORREF = rgb(0xe8ecea);
const MUTED: COLORREF = rgb(0xa6b0ab);
const ACCENT: COLORREF = rgb(0x2f7d4f);
const ACCENT_HOVER: COLORREF = rgb(0x27693f);
const ACCENT_LIGHT: COLORREF = rgb(0x5cc48a);
const WHITE: COLORREF = rgb(0xffffff);

enum Picked {
    File(PathBuf),
    /// The files to add, or why there are none.
    Folder(PathBuf, Result<Vec<PathBuf>, TextKey>),
}
type PickResult = Result<Option<Picked>, String>;
type PendingPicker = (usize, Media, Receiver<PickResult>, Arc<AtomicBool>);

struct PickerOwner(HWND);
impl PickerOwner {
    fn new(bounds: RECT) -> Result<Self, String> {
        unsafe {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
            };
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                wide("puwdesk").as_ptr(),
                WS_POPUP,
                bounds.left,
                bounds.top,
                (bounds.right - bounds.left).max(1),
                (bounds.bottom - bounds.top).max(1),
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                let error = format!("File picker window: {}", GetLastError());
                CoUninitialize();
                return Err(error);
            }
            Ok(Self(hwnd))
        }
    }
}
impl Drop for PickerOwner {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}

unsafe extern "system" fn picker_hook(hwnd: HWND, msg: u32, _: WPARAM, param: LPARAM) -> usize {
    unsafe {
        if msg == WM_INITDIALOG {
            let dialog = &*(param as *const OPENFILENAMEW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dialog.lCustData);
            SetTimer(hwnd, 1, 50, None);
        } else if msg == WM_TIMER {
            let cancel = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtomicBool;
            // The worker owns the Arc until GetOpenFileNameW returns and destroys the hook window.
            if !cancel.is_null() && (*cancel).load(Ordering::Acquire) {
                PostMessageW(GetParent(hwnd), WM_CLOSE, 0, 0);
            }
        }
    }
    0
}
thread_local! {
    /// The owner of the folder dialog open on this thread, and whether the dialog should close.
    static FOLDER_DIALOG: RefCell<Option<(HWND, Arc<AtomicBool>)>> = const { RefCell::new(None) };
}
unsafe extern "system" fn folder_timer(_: HWND, _: u32, _: usize, _: u32) {
    let canceled = FOLDER_DIALOG.with_borrow(|open| {
        open.as_ref()
            .filter(|(_, cancel)| cancel.load(Ordering::Acquire))
            .map(|(owner, _)| *owner)
    });
    if let Some(owner) = canceled {
        unsafe {
            let dialog = GetWindow(owner, GW_ENABLEDPOPUP);
            if !dialog.is_null() && dialog != owner {
                PostMessageW(dialog, WM_CLOSE, 0, 0);
            }
        }
    }
}
/// Asks for a folder; `None` when the dialog is canceled.
fn pick_folder(
    owner: &PickerOwner,
    title: &str,
    cancel: Arc<AtomicBool>,
) -> windows::core::Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        FOLDER_DIALOG.set(Some((owner.0, cancel)));
        let timer = SetTimer(null_mut(), 0, 50, Some(folder_timer));
        let shown = dialog.Show(Some(windows::Win32::Foundation::HWND(owner.0)));
        KillTimer(null_mut(), timer);
        FOLDER_DIALOG.set(None);
        match shown {
            Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED) => return Ok(None),
            shown => shown?,
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.0 as *const _));
        Ok(Some(path))
    }
}
/// The three text sizes the window uses, in the font of its language.
#[derive(Clone, Copy)]
struct Fonts {
    body: HFONT,
    small: HFONT,
    heading: HFONT,
}
impl Fonts {
    fn new(dpi: i32, language: Language) -> Self {
        let family = wide(language.font());
        let font = |size: i32, weight: u32| unsafe {
            CreateFontW(
                -size * dpi / 96,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                DEFAULT_PITCH as u32,
                family.as_ptr(),
            )
        };
        Self {
            body: font(14, FW_NORMAL),
            small: font(12, FW_NORMAL),
            heading: font(18, FW_SEMIBOLD),
        }
    }
    fn delete(self) {
        for font in [self.body, self.small, self.heading] {
            unsafe {
                DeleteObject(font);
            }
        }
    }
}

unsafe fn fill(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, rect, GetStockObject(DC_BRUSH) as HBRUSH);
    }
}

fn d2d_color(color: COLORREF) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (color & 0xff) as f32 / 255.0,
        g: ((color >> 8) & 0xff) as f32 / 255.0,
        b: ((color >> 16) & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

fn make_text_format(
    dwrite: &IDWriteFactory,
    family: &HSTRING,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    wrap: bool,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        let format = dwrite.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )?;
        format.SetWordWrapping(if wrap {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        format.SetParagraphAlignment(if wrap {
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
        } else {
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
        })?;
        if !wrap {
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = format.SetTrimming(&trimming, None);
        }
        Ok(format)
    }
}

struct D2dUi {
    dwrite: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    round_stroke: ID2D1StrokeStyle,
    body: IDWriteTextFormat,
    small: IDWriteTextFormat,
    small_wrap: IDWriteTextFormat,
    heading: IDWriteTextFormat,
    icon: IDWriteTextFormat,
    dpi: i32,
    language: Language,
}
impl D2dUi {
    fn new(dpi: i32, language: Language) -> windows::core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let target = factory.CreateDCRenderTarget(&props)?;
            target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&d2d_color(TEXT), None)?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let round_stroke = factory.CreateStrokeStyle(&stroke_props, None)?;
            let scale = dpi as f32 / 96.0;
            let family = HSTRING::from(language.font());
            let body = make_text_format(
                &dwrite,
                &family,
                14.0 * scale,
                DWRITE_FONT_WEIGHT_NORMAL,
                false,
            )?;
            let small = make_text_format(
                &dwrite,
                &family,
                12.0 * scale,
                DWRITE_FONT_WEIGHT_NORMAL,
                false,
            )?;
            let small_wrap = make_text_format(
                &dwrite,
                &family,
                12.0 * scale,
                DWRITE_FONT_WEIGHT_NORMAL,
                true,
            )?;
            let heading = make_text_format(
                &dwrite,
                &family,
                18.0 * scale,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                false,
            )?;
            let icon = dwrite.CreateTextFormat(
                w!("Segoe MDL2 Assets"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                15.0 * scale,
                w!(""),
            )?;
            icon.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            icon.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                dwrite,
                target,
                brush,
                round_stroke,
                body,
                small,
                small_wrap,
                heading,
                icon,
                dpi,
                language,
            })
        }
    }
    fn bind(&self, dc: HDC, rect: RECT) -> bool {
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return false;
        }
        unsafe {
            let win_rect = WinRect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            };
            if self.target.BindDC(WinHdc(dc), &win_rect).is_err() {
                return false;
            }
            self.target.BeginDraw();
            true
        }
    }
    fn end(&self) {
        unsafe {
            let _ = self.target.EndDraw(None, None);
        }
    }
    fn fill_rect(&self, rect: D2D_RECT_F, color: COLORREF) {
        unsafe {
            self.brush.SetColor(&d2d_color(color));
            self.target.FillRectangle(&rect, &self.brush);
        }
    }
    fn fill_rounded(&self, rect: D2D_RECT_F, radius: f32, color: COLORREF) {
        unsafe {
            self.brush.SetColor(&d2d_color(color));
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                },
                &self.brush,
            );
        }
    }
    fn stroke_rounded(&self, rect: D2D_RECT_F, radius: f32, width: f32, color: COLORREF) {
        unsafe {
            self.brush.SetColor(&d2d_color(color));
            self.target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                },
                &self.brush,
                width,
                Some(&self.round_stroke),
            );
        }
    }
    fn draw_checkmark(&self, left: f32, top: f32, scale: f32, color: COLORREF) {
        unsafe {
            self.brush.SetColor(&d2d_color(color));
            let p0 = Vector2 {
                X: left + 4.5 * scale,
                Y: top + 9.2 * scale,
            };
            let p1 = Vector2 {
                X: left + 7.8 * scale,
                Y: top + 12.6 * scale,
            };
            let p2 = Vector2 {
                X: left + 13.5 * scale,
                Y: top + 5.4 * scale,
            };
            let stroke = 2.0 * scale;
            self.target
                .DrawLine(p0, p1, &self.brush, stroke, Some(&self.round_stroke));
            self.target
                .DrawLine(p1, p2, &self.brush, stroke, Some(&self.round_stroke));
        }
    }
    fn draw_text(
        &self,
        text: &[u16],
        rect: D2D_RECT_F,
        format: &IDWriteTextFormat,
        align: DWRITE_TEXT_ALIGNMENT,
        color: COLORREF,
    ) {
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        let slice = &text[..end];
        if slice.is_empty() {
            return;
        }
        unsafe {
            let _ = format.SetTextAlignment(align);
            self.brush.SetColor(&d2d_color(color));
            self.target.DrawText(
                slice,
                format,
                &rect,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn measure_text_width(&self, text: &[u16], format: &IDWriteTextFormat) -> f32 {
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        let slice = &text[..end];
        if slice.is_empty() {
            return 0.0;
        }
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(slice, format, 1000.0, 100.0) else {
                return 0.0;
            };
            let mut metrics = std::mem::zeroed();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.width
            } else {
                0.0
            }
        }
    }
}

fn d2d_rect(r: RECT) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left as f32,
        top: r.top as f32,
        right: r.right as f32,
        bottom: r.bottom as f32,
    }
}

fn inset_rect(r: D2D_RECT_F, amount: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left + amount,
        top: r.top + amount,
        right: r.right - amount,
        bottom: r.bottom - amount,
    }
}
unsafe fn window_text(hwnd: HWND) -> Vec<u16> {
    unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(hwnd) as usize + 1];
        GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
        buffer
    }
}
unsafe fn shows_focus(hwnd: HWND) -> bool {
    unsafe {
        GetFocus() == hwnd && SendMessageW(hwnd, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0
    }
}

fn current_windows_wallpaper() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            buf.as_mut_ptr().cast(),
            0,
        )
    };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if len == 0 {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&buf[..len]));
    path.is_file().then_some(path)
}

struct UiState {
    settings: Rc<RefCell<Settings>>,
    path: PathBuf,
    controller: HWND,
    fonts: Cell<Option<Fonts>>,
    d2d: RefCell<Option<D2dUi>>,
    dpi: Cell<i32>,
    page: Cell<usize>,
    /// How far the theme page is scrolled, in pixels.
    theme_scroll: Cell<i32>,
    startup: Cell<bool>,
    /// The language the choices in dropdowns are listed in.
    list_language: Cell<Option<Language>>,
    picker: RefCell<Option<PendingPicker>>,
    close_pending: Cell<bool>,
    /// The files the list control currently holds, in order.
    listed: RefCell<Vec<PathBuf>>,
    /// By place in `CARDS`.
    theme_previews: [Option<PathBuf>; CARDS.len()],
    windows_wallpaper: Option<PathBuf>,
    previews: RefCell<HashMap<PathBuf, Preview>>,
    /// How many previews the worker thread still owes.
    awaited: Cell<usize>,
    loaded: (Sender<Loaded>, Receiver<Loaded>),
    loading: Arc<AtomicBool>,
}
impl UiState {
    fn new(
        settings: Rc<RefCell<Settings>>,
        path: PathBuf,
        controller: HWND,
        startup: bool,
    ) -> Self {
        Self {
            settings,
            path,
            controller,
            fonts: Cell::new(None),
            d2d: RefCell::new(None),
            dpi: Cell::new(96),
            page: Cell::new(VIDEO_PAGE),
            theme_scroll: Cell::new(0),
            startup: Cell::new(startup),
            list_language: Cell::new(None),
            picker: RefCell::new(None),
            close_pending: Cell::new(false),
            listed: RefCell::default(),
            theme_previews: CARDS.map(|card| card.theme.file("png").ok()),
            windows_wallpaper: current_windows_wallpaper(),
            previews: RefCell::default(),
            awaited: Cell::new(0),
            loaded: mpsc::channel(),
            loading: Arc::default(),
        }
    }
    /// The kind of files on the open page.
    fn media(&self) -> Option<Media> {
        match self.page.get() {
            VIDEO_PAGE => Some(Media::Video),
            IMAGE_PAGE => Some(Media::Image),
            _ => None,
        }
    }
    fn scale(&self, value: i32) -> i32 {
        value * self.dpi.get() / 96
    }
    fn scaled(&self, (w, h): (i32, i32)) -> (i32, i32) {
        (self.scale(w), self.scale(h))
    }
    fn refresh(&self, hwnd: HWND) {
        unsafe {
            let s = self.settings.borrow().clone();
            let page = self.page.get();
            let media = self.media();
            let (add, none) = if media == Some(Media::Image) {
                (TextKey::AddImage, TextKey::NoImages)
            } else {
                (TextKey::AddVideo, TextKey::NoVideos)
            };
            SetWindowTextW(hwnd, wide(text(TextKey::Title, s.language)).as_ptr());
            for (id, key) in NAV.into_iter().chain([
                (HEADING, NAV[page].1),
                (EMPTY, none),
                (ADD, add),
                (ADD_FOLDER, TextKey::AddFolder),
                (REMOVE, TextKey::RemoveFile),
                (LANG_LABEL, TextKey::Language),
                (FIT_LABEL, TextKey::PictureFit),
                (VIDEO_SOUND, TextKey::VideoSound),
                (STARTUP, TextKey::StartWithWindows),
                (HINT, TextKey::Hint),
                (ABOUT, TextKey::About),
                (LINK_WEBSITE, TextKey::Website),
                (EXIT, TextKey::Exit),
            ]) {
                SetWindowTextW(GetDlgItem(hwnd, id), wide(text(key, s.language)).as_ptr());
            }
            SetWindowTextW(GetDlgItem(hwnd, LINK_GITHUB), wide("GitHub").as_ptr());
            let listed = self.list_language.replace(Some(s.language));
            let relist = listed != Some(s.language);
            if relist && listed.is_some() {
                // Another language may need another font.
                self.layout(hwnd);
            }
            // Lists `names` in a dropdown when the language changed, and picks the one in use.
            let choose = |id: i32, names: &mut dyn Iterator<Item = (TextKey, bool)>| {
                let list = GetDlgItem(hwnd, id);
                if relist {
                    SendMessageW(list, CB_RESETCONTENT, 0, 0);
                }
                for (index, (name, chosen)) in names.enumerate() {
                    if relist {
                        let name = wide(text(name, s.language));
                        SendMessageW(list, CB_ADDSTRING, 0, name.as_ptr() as isize);
                    }
                    if chosen {
                        SendMessageW(list, CB_SETCURSEL, index, 0);
                    }
                }
            };
            for card in CARDS {
                let options = s.options(card.theme);
                let (controls, mood) = (card.mood, options.mood);
                choose(
                    controls.time,
                    &mut TimeOfDay::ALL
                        .iter()
                        .map(|t| (time_name(*t), *t == mood.time)),
                );
                choose(
                    controls.sky,
                    &mut (card.theme.skies().iter()).map(|k| (sky_name(*k), *k == mood.sky)),
                );
                let show = if page == THEME_PAGE {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                };
                for id in [controls.time, controls.sky] {
                    ShowWindow(GetDlgItem(hwnd, id), show);
                }
                let labels = [
                    (card.tile, theme_name(card.theme, s.language)),
                    (controls.time_label, text(TextKey::TimeOfDay, s.language)),
                    (controls.sky_label, text(TextKey::Sky, s.language)),
                ];
                let checks = [
                    (Some(card.interaction), card.interact, options.interaction),
                    (Some(controls.music), TextKey::Music, mood.music),
                    (Some(controls.sound), TextKey::Sound, mood.sound),
                    (card.auto_work, TextKey::AutoWork, options.auto_work),
                    (
                        Some(card.reduced),
                        TextKey::ReducedMotion,
                        options.reduced_motion,
                    ),
                ]
                .into_iter()
                .filter_map(|(id, key, on)| Some((id?, text(key, s.language), on)));
                for (id, _, on) in checks.clone() {
                    let state = if on { BST_CHECKED } else { BST_UNCHECKED };
                    SendMessageW(GetDlgItem(hwnd, id), BM_SETCHECK, state as usize, 0);
                }
                for (id, words) in labels
                    .into_iter()
                    .chain(checks.map(|(id, words, _)| (id, words)))
                {
                    let control = GetDlgItem(hwnd, id);
                    SetWindowTextW(control, wide(words).as_ptr());
                    ShowWindow(control, show);
                }
            }
            let version = format!(
                "{} v{}",
                text(TextKey::Version, s.language),
                env!("CARGO_PKG_VERSION")
            );
            SetWindowTextW(GetDlgItem(hwnd, VERSION), wide(&version).as_ptr());
            SendMessageW(GetDlgItem(hwnd, LANG), CB_SETCURSEL, s.language as usize, 0);
            choose(
                FIT,
                &mut PictureFit::ALL
                    .iter()
                    .map(|fit| (fit_name(*fit), *fit == s.picture_fit)),
            );
            for (id, on) in [
                (STARTUP, self.startup.get()),
                (VIDEO_SOUND, s.video_sound),
                (NAV[0].0, page == 0),
                (NAV[1].0, page == 1),
                (NAV[2].0, page == 2),
                (NAV[3].0, page == 3),
            ] {
                let state = if on { BST_CHECKED } else { BST_UNCHECKED };
                SendMessageW(GetDlgItem(hwnd, id), BM_SETCHECK, state as usize, 0);
            }
            if let Some(media) = media {
                self.refresh_files(hwnd, &s, media);
            } else if (page == THEME_PAGE
                && self
                    .theme_previews
                    .iter()
                    .flatten()
                    .any(|p| !self.previews.borrow().contains_key(p)))
                || (page == GENERAL_PAGE
                    && self
                        .windows_wallpaper
                        .as_ref()
                        .is_some_and(|p| !self.previews.borrow().contains_key(p)))
            {
                self.load_previews(hwnd);
            }
            let files = media.is_some();
            let empty = media.is_some_and(|media| s.files(media).is_empty());
            for (id, visible) in [
                (FILES, files && !empty),
                (SCROLL, files && !empty),
                (THEME_SCROLL, page == THEME_PAGE),
                (EMPTY, files && empty),
                (ADD, files),
                (ADD_FOLDER, files),
                (REMOVE, files),
                (FIT_LABEL, page == IMAGE_PAGE),
                (FIT, page == IMAGE_PAGE),
                (VIDEO_SOUND, page == VIDEO_PAGE),
                (LANG_LABEL, page == GENERAL_PAGE),
                (LANG, page == GENERAL_PAGE),
                (STARTUP, page == GENERAL_PAGE),
                (HINT, page == GENERAL_PAGE),
                (WIN_WALLPAPER, page == GENERAL_PAGE),
                (ABOUT, page == GENERAL_PAGE),
                (LINK_GITHUB, page == GENERAL_PAGE),
                (LINK_WEBSITE, page == GENERAL_PAGE),
                (EXIT, page == GENERAL_PAGE),
                (VERSION, page == GENERAL_PAGE),
            ] {
                let show = if visible { SW_SHOWNA } else { SW_HIDE };
                ShowWindow(GetDlgItem(hwnd, id), show);
            }
            RedrawWindow(
                hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }
    fn refresh_files(&self, hwnd: HWND, settings: &Settings, media: Media) {
        unsafe {
            let files = settings.files(media);
            let list = GetDlgItem(hwnd, FILES);
            if *self.listed.borrow() != files {
                SendMessageW(list, WM_SETREDRAW, 0, 0);
                SendMessageW(list, LVM_DELETEALLITEMS, 0, 0);
                *self.listed.borrow_mut() = files.to_vec();
                for (index, path) in files.iter().enumerate() {
                    let mut name = wide(&title(path));
                    let item = LVITEMW {
                        mask: LVIF_TEXT,
                        iItem: index as i32,
                        pszText: name.as_mut_ptr(),
                        ..std::mem::zeroed()
                    };
                    SendMessageW(list, LVM_INSERTITEMW, 0, &raw const item as isize);
                }
                SendMessageW(list, WM_SETREDRAW, 1, 0);
                self.load_previews(hwnd);
                if self.awaited.get() == 0 {
                    crate::desktop::clear_ram();
                }
            }
            if let Some((_, path)) = settings.wallpaper.file()
                && let Some(index) = files.iter().position(|file| file == path)
            {
                let state = LVIS_SELECTED | LVIS_FOCUSED;
                let item = LVITEMW {
                    state,
                    stateMask: state,
                    ..std::mem::zeroed()
                };
                SendMessageW(list, LVM_SETITEMSTATE, index, &raw const item as isize);
            }
            self.update_remove(hwnd);
        }
    }
    /// Asks for the previews near the visible rows and drops the ones scrolled far away.
    fn load_previews(&self, hwnd: HWND) {
        // One batch at a time, so fast scrolling skips the rows it passes.
        if self.awaited.get() > 0 {
            return;
        }
        let row = self.scale(FILE_TILE.1 + CAPTION + 7);
        let position = unsafe { thumb_of(GetDlgItem(hwnd, SCROLL)) }.map_or(0, |(_, at)| at);
        let near: Vec<PathBuf> = {
            let files = self.listed.borrow();
            preview_order((position.max(0) / row) as usize, files.len())
                .into_iter()
                .map(|index| files[index].clone())
                .collect()
        };
        let theme: Vec<_> = self.theme_previews.iter().flatten().cloned().collect();
        let win: Vec<_> = self.windows_wallpaper.iter().cloned().collect();
        let mut previews = self.previews.borrow_mut();
        previews
            .retain(|path, _| near.contains(path) || theme.contains(path) || win.contains(path));
        for (paths, size) in [(near, FILE_TILE), (theme, THEME_TILE), (win, WIN_TILE)] {
            let mut paths = paths;
            paths.retain(|path| !previews.contains_key(path));
            paths.truncate(COLUMNS * ROWS);
            let count = paths.len();
            if count == 0 {
                continue;
            }
            match thumbnail::load(
                paths,
                self.scaled(size),
                hwnd,
                PREVIEW_READY,
                self.loaded.0.clone(),
                self.loading.clone(),
            ) {
                Ok(()) => self.awaited.set(self.awaited.get() + count),
                Err(error) => eprintln!("Previews: {error}"),
            }
        }
    }
    fn previews_ready(&self, hwnd: HWND) {
        for loaded in self.loaded.1.try_iter() {
            self.awaited.set(self.awaited.get().saturating_sub(1));
            let theme = self
                .theme_previews
                .iter()
                .flatten()
                .any(|p| *p == loaded.path);
            let win = Some(&loaded.path) == self.windows_wallpaper.as_ref();
            let size = self.scaled(if theme {
                THEME_TILE
            } else if win {
                WIN_TILE
            } else {
                FILE_TILE
            });
            // A DPI change or a removal may have overtaken this result.
            if loaded.size == size && (theme || win || self.listed.borrow().contains(&loaded.path))
            {
                self.previews
                    .borrow_mut()
                    .insert(loaded.path, loaded.preview);
            }
        }
        self.load_previews(hwnd);
        if self.awaited.get() == 0 {
            crate::desktop::clear_ram();
        }
        for id in [FILES, WIN_WALLPAPER]
            .into_iter()
            .chain(CARDS.map(|card| card.tile))
        {
            unsafe {
                InvalidateRect(GetDlgItem(hwnd, id), null(), 0);
            }
        }
    }
    fn selected_file(&self, hwnd: HWND) -> Option<PathBuf> {
        let index = unsafe {
            SendMessageW(
                GetDlgItem(hwnd, FILES),
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_SELECTED as isize,
            )
        };
        self.listed
            .borrow()
            .get(usize::try_from(index).ok()?)
            .cloned()
    }
    fn update_remove(&self, hwnd: HWND) {
        let enabled = self.selected_file(hwnd).is_some();
        unsafe {
            EnableWindow(GetDlgItem(hwnd, REMOVE), i32::from(enabled));
        }
    }
    fn layout(&self, hwnd: HWND) {
        unsafe {
            self.dpi.set(GetDpiForWindow(hwnd).max(96) as i32);
            let dpi = self.dpi.get();
            let language = self.settings.borrow().language;
            {
                let mut d2d = self.d2d.borrow_mut();
                if d2d
                    .as_ref()
                    .is_none_or(|ui| (ui.dpi, ui.language) != (dpi, language))
                    && let Ok(ui) = D2dUi::new(dpi, language)
                {
                    *d2d = Some(ui);
                }
            }
            let fonts = Fonts::new(dpi, language);
            let left = NAV_WIDTH + 20;
            let width = CLIENT.0 - left - 20;
            self.theme_scroll.set(0);
            // The row of buttons along the bottom edge.
            let bottom = CLIENT.1 - 48;
            let others = [
                (NAV[0].0, 8, 12, NAV_WIDTH - 16, 36),
                (NAV[1].0, 8, 52, NAV_WIDTH - 16, 36),
                (NAV[2].0, 8, 92, NAV_WIDTH - 16, 36),
                (NAV[3].0, 8, 132, NAV_WIDTH - 16, 36),
                (FIT_LABEL, left + width - 290, 12, 120, 24),
                (FIT, left + width - 160, 10, 160, 160),
                (VIDEO_SOUND, left + width - 160, 12, 160, 26),
                // The list is wide enough to push its own scroll bar out of the window; SCROLL replaces it.
                (FILES, left - 8, 46, CLIENT.0 - left + 8, 338),
                (SCROLL, CLIENT.0 - 14, 46, 10, 338),
                (THEME_SCROLL, CLIENT.0 - 14, 8, 10, CLIENT.1 - 16),
                (EMPTY, left, 50, width, 326),
                (ADD, left, bottom, 130, 32),
                (ADD_FOLDER, left + 138, bottom, 150, 32),
                (REMOVE, left + 296, bottom, 160, 32),
                (LANG_LABEL, left, 62, 200, 24),
                (LANG, left + width - 180, 58, 180, 160),
                (STARTUP, left, 96, width, 44),
                (HINT, left, 154, width, 40),
                (WIN_WALLPAPER, left, 212, width, 114),
                (ABOUT, left + 12, 348, width - 208, 50),
                (LINK_GITHUB, left + width - 186, 357, 82, 32),
                (LINK_WEBSITE, left + width - 96, 357, 84, 32),
                (EXIT, left, bottom, 130, 32),
                (VERSION, left + 140, bottom + 6, width - 140, 20),
            ];
            for (id, x, y, w, h) in others.into_iter().chain(theme_controls()) {
                let child = GetDlgItem(hwnd, id);
                let [x, y, mut w, h] = [x, y, w, h].map(|v| self.scale(v));
                if id == FILES {
                    w += GetSystemMetricsForDpi(SM_CXVSCROLL, self.dpi.get() as u32);
                }
                MoveWindow(child, x, y, w, h, 1);
                let font = match id {
                    HEADING => fonts.heading,
                    HINT | VERSION => fonts.small,
                    _ => fonts.body,
                };
                SendMessageW(child, WM_SETFONT, font as usize, 1);
            }
            if let Some(old) = self.fonts.replace(Some(fonts)) {
                old.delete();
            }
            // Tiles are drawn by `draw_file`; the empty image list only tells the control their size.
            let list = GetDlgItem(hwnd, FILES);
            let (w, h) = self.scaled(FILE_TILE);
            let old = SendMessageW(
                list,
                LVM_SETIMAGELIST,
                LVSIL_NORMAL as usize,
                ImageList_Create(w, h, ILC_COLOR, 0, 1),
            );
            if old != 0 {
                ImageList_Destroy(old as HIMAGELIST);
            }
            // Three whole rows fit the list; more files scroll vertically.
            let (cell_w, cell_h) = self.scaled((FILE_TILE.0 + 12, FILE_TILE.1 + CAPTION + 7));
            SendMessageW(
                list,
                LVM_SETICONSPACING,
                0,
                (cell_h << 16 | cell_w) as isize,
            );
            SendMessageW(list, LVM_ARRANGE, LVA_DEFAULT as usize, 0);
            self.previews.borrow_mut().clear();
            self.load_previews(hwnd);
            if self.awaited.get() == 0 {
                crate::desktop::clear_ram();
            }
        }
    }
    /// Scrolls the theme page so that `position` pixels of it are above the window.
    fn scroll_themes(&self, hwnd: HWND, position: i32) {
        let hidden = self.scale(theme_page_height()) - self.scale(CLIENT.1);
        let position = position.clamp(0, hidden.max(0));
        if self.theme_scroll.replace(position) == position {
            return;
        }
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe {
            let mut moves = BeginDeferWindowPos(CARDS.len() as i32 * 10 + 1);
            for (id, x, y, ..) in theme_controls() {
                let (x, y) = (self.scale(x), self.scale(y) - position);
                moves = DeferWindowPos(moves, GetDlgItem(hwnd, id), null_mut(), x, y, 0, 0, flags);
            }
            EndDeferWindowPos(moves);
            InvalidateRect(GetDlgItem(hwnd, THEME_SCROLL), null(), 0);
            // The frames around the cards are the window's own.
            InvalidateRect(hwnd, null(), 1);
            UpdateWindow(hwnd);
        }
    }
    /// Brings a control of the theme page into view when the keyboard reaches it.
    fn reveal(&self, hwnd: HWND, id: i32) {
        let clicked = unsafe { GetKeyState(VK_LBUTTON as i32) } < 0;
        let Some(card) = CARDS.iter().position(|card| card.owns(id)) else {
            return;
        };
        if clicked || self.page.get() != THEME_PAGE {
            return;
        }
        let (_, top, _, height) = card_rect(card);
        let above = self.scale(if card == 0 { 0 } else { top - 12 });
        let below = self.scale(top + height + 12) - self.scale(CLIENT.1);
        let position = self.theme_scroll.get();
        self.scroll_themes(hwnd, position.max(below).min(above));
    }
    fn erase(&self, hwnd: HWND, dc: HDC) {
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            fill(dc, &rect, BACKGROUND);
            let nav = RECT {
                right: self.scale(NAV_WIDTH),
                ..rect
            };
            fill(dc, &nav, NAV_BACKGROUND);
            if self.page.get() == GENERAL_PAGE {
                for y in [95, 141, 200] {
                    let line = RECT {
                        left: self.scale(NAV_WIDTH + 20),
                        top: self.scale(y),
                        right: self.scale(CLIENT.0 - 20),
                        bottom: self.scale(y) + 1,
                    };
                    fill(dc, &line, LINE);
                }
                let d2d_ref = self.d2d.borrow();
                if let Some(d2d) = d2d_ref.as_ref() {
                    let card = RECT {
                        left: self.scale(NAV_WIDTH + 20),
                        top: self.scale(338),
                        right: self.scale(CLIENT.0 - 20),
                        bottom: self.scale(408),
                    };
                    if d2d.bind(dc, card) {
                        let scale = self.dpi.get() as f32 / 96.0;
                        let edge = D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: (card.right - card.left) as f32,
                            bottom: (card.bottom - card.top) as f32,
                        };
                        d2d.stroke_rounded(inset_rect(edge, 0.5 * scale), 8.0 * scale, scale, LINE);
                        d2d.end();
                    }
                }
            } else if self.page.get() == THEME_PAGE {
                let d2d_ref = self.d2d.borrow();
                let Some(d2d) = d2d_ref.as_ref() else {
                    return;
                };
                for index in 0..CARDS.len() {
                    let (x, y, w, h) = card_rect(index);
                    let scrolled = self.theme_scroll.get();
                    let card = RECT {
                        left: self.scale(x),
                        top: self.scale(y) - scrolled,
                        right: self.scale(x + w),
                        bottom: self.scale(y + h) - scrolled,
                    };
                    if d2d.bind(dc, card) {
                        let scale = self.dpi.get() as f32 / 96.0;
                        let edge = D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: (card.right - card.left) as f32,
                            bottom: (card.bottom - card.top) as f32,
                        };
                        d2d.stroke_rounded(inset_rect(edge, 0.5 * scale), 8.0 * scale, scale, LINE);
                        d2d.end();
                    }
                }
            }
        }
    }
    fn draw(&self, info: &NMCUSTOMDRAW) -> LRESULT {
        if info.hdr.idFrom as i32 == FILES {
            return match info.dwDrawStage {
                CDDS_PREPAINT => {
                    // The list repaints whenever it scrolls, so the thumb and the previews follow from here.
                    unsafe {
                        let window = GetParent(info.hdr.hwndFrom);
                        InvalidateRect(GetDlgItem(window, SCROLL), null(), 0);
                        self.load_previews(window);
                    }
                    CDRF_NOTIFYITEMDRAW as isize
                }
                CDDS_ITEMPREPAINT => {
                    self.draw_file(info);
                    CDRF_SKIPDEFAULT as isize
                }
                _ => CDRF_DODEFAULT as isize,
            };
        }
        if info.dwDrawStage != CDDS_PREPAINT {
            return CDRF_DODEFAULT as isize;
        }
        let id = info.hdr.idFrom as i32;
        if let Some(index) = CARDS.iter().position(|card| card.tile == id) {
            let theme = CARDS[index].theme;
            let (in_use, language) = {
                let settings = self.settings.borrow();
                (
                    settings.wallpaper.theme_id() == Some(theme),
                    settings.language,
                )
            };
            unsafe {
                fill(info.hdc, &info.rc, BACKGROUND);
                self.draw_tile(
                    info.hdc,
                    (info.rc.left, info.rc.top),
                    THEME_TILE,
                    self.theme_previews[index].as_deref(),
                    theme_name(theme, language),
                    CARDS[index].engine,
                    in_use,
                    info.uItemState & CDIS_HOT != 0,
                    shows_focus(info.hdr.hwndFrom),
                );
            }
        } else {
            unsafe { self.draw_button(id, info) }
        }
        CDRF_SKIPDEFAULT as isize
    }
    unsafe fn draw_button(&self, id: i32, info: &NMCUSTOMDRAW) {
        unsafe {
            let (dc, rect) = (info.hdc, info.rc);
            let control = info.hdr.hwndFrom;
            let is = |flag: u32| info.uItemState & flag != 0;
            let hot = is(CDIS_HOT) || is(CDIS_SELECTED);
            let checked = SendMessageW(control, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            let words = window_text(control);
            let scale = self.dpi.get() as f32 / 96.0;
            let d2d_ref = self.d2d.borrow();
            let Some(d2d) = d2d_ref.as_ref() else {
                return;
            };
            if !d2d.bind(dc, rect) {
                return;
            }
            let r = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: (rect.right - rect.left) as f32,
                bottom: (rect.bottom - rect.top) as f32,
            };
            if NAV.iter().any(|(nav, _)| *nav == id) {
                d2d.fill_rect(r, NAV_BACKGROUND);
                let (pill, ink) = match (checked, hot) {
                    (true, _) => (Some(NAV_SELECTED), ACCENT_LIGHT),
                    (false, true) => (Some(SURFACE), TEXT),
                    _ => (None, TEXT),
                };
                if let Some(back) = pill {
                    let pr = D2D_RECT_F {
                        left: 2.0 * scale,
                        top: 2.0 * scale,
                        right: r.right - 2.0 * scale,
                        bottom: r.bottom - 2.0 * scale,
                    };
                    d2d.fill_rounded(pr, 6.0 * scale, back);
                }
                let glyph = if id == NAV[0].0 {
                    "\u{E714}"
                } else if id == NAV[1].0 {
                    "\u{EB9F}"
                } else if id == NAV[2].0 {
                    "\u{E790}"
                } else {
                    "\u{E713}"
                };
                let icon_ink = if checked {
                    ACCENT_LIGHT
                } else if hot {
                    TEXT
                } else {
                    MUTED
                };
                let icon_rect = D2D_RECT_F {
                    left: 12.0 * scale,
                    right: 30.0 * scale,
                    ..r
                };
                d2d.draw_text(
                    &wide(glyph),
                    icon_rect,
                    &d2d.icon,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    icon_ink,
                );
                let inner = D2D_RECT_F {
                    left: 36.0 * scale,
                    right: r.right - 10.0 * scale,
                    ..r
                };
                d2d.draw_text(&words, inner, &d2d.body, DWRITE_TEXT_ALIGNMENT_LEADING, ink);
            } else if id == STARTUP
                || id == VIDEO_SOUND
                || CARDS.iter().any(|card| card.has_checkbox(id))
            {
                d2d.fill_rect(r, BACKGROUND);
                let side = 18.0 * scale;
                let right = id == STARTUP || id == VIDEO_SOUND;
                let left = if right {
                    r.right - side - 2.0 * scale
                } else {
                    2.0 * scale
                };
                let top = (r.bottom - side) * 0.5;
                let square = D2D_RECT_F {
                    left,
                    top,
                    right: left + side,
                    bottom: top + side,
                };
                let back = match (checked, hot) {
                    (true, false) => ACCENT,
                    (true, true) => ACCENT_HOVER,
                    (false, true) => HOVER,
                    _ => SURFACE,
                };
                d2d.fill_rounded(square, 4.0 * scale, back);
                d2d.stroke_rounded(
                    inset_rect(square, 0.5 * scale),
                    4.0 * scale,
                    1.0 * scale,
                    if checked { ACCENT_LIGHT } else { MUTED },
                );
                if checked {
                    d2d.draw_checkmark(left, top, scale, WHITE);
                }
                let inner = if right {
                    D2D_RECT_F {
                        right: left - 10.0 * scale,
                        ..r
                    }
                } else {
                    D2D_RECT_F {
                        left: left + side + 10.0 * scale,
                        ..r
                    }
                };
                let ink = if is(CDIS_DISABLED) { MUTED } else { TEXT };
                let align = if id == VIDEO_SOUND {
                    DWRITE_TEXT_ALIGNMENT_TRAILING
                } else {
                    DWRITE_TEXT_ALIGNMENT_LEADING
                };
                d2d.draw_text(&words, inner, &d2d.body, align, ink);
            } else {
                let disabled = is(CDIS_DISABLED);
                let (back, ink, edge) = match (id == ADD && !disabled, hot) {
                    (true, false) => (ACCENT, WHITE, ACCENT),
                    (true, true) => (ACCENT_HOVER, WHITE, ACCENT_HOVER),
                    _ if disabled => (BACKGROUND, MUTED, LINE),
                    (false, true) => (HOVER, TEXT, LINE),
                    _ => (SURFACE, TEXT, LINE),
                };
                d2d.fill_rect(r, BACKGROUND);
                let btn = inset_rect(r, 0.5 * scale);
                d2d.fill_rounded(btn, 6.0 * scale, back);
                d2d.stroke_rounded(btn, 6.0 * scale, 1.0 * scale, edge);
                d2d.draw_text(&words, r, &d2d.body, DWRITE_TEXT_ALIGNMENT_CENTER, ink);
            }
            if shows_focus(control) {
                d2d.stroke_rounded(inset_rect(r, 1.0 * scale), 6.0 * scale, 1.5 * scale, TEXT);
            }
            d2d.end();
        }
    }
    fn draw_static(&self, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID as i32;
        if id == WIN_WALLPAPER {
            self.draw_windows_wallpaper(item);
            return;
        }
        let words = unsafe { window_text(item.hwndItem) };
        let d2d_ref = self.d2d.borrow();
        let Some(d2d) = d2d_ref.as_ref() else {
            return;
        };
        if !d2d.bind(item.hDC, item.rcItem) {
            return;
        }
        let r = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: (item.rcItem.right - item.rcItem.left) as f32,
            bottom: (item.rcItem.bottom - item.rcItem.top) as f32,
        };
        d2d.fill_rect(r, BACKGROUND);
        match id {
            HEADING => d2d.draw_text(&words, r, &d2d.heading, DWRITE_TEXT_ALIGNMENT_LEADING, TEXT),
            id if id == LANG_LABEL || is_mood_label(id) => {
                d2d.draw_text(&words, r, &d2d.body, DWRITE_TEXT_ALIGNMENT_LEADING, TEXT)
            }
            FIT_LABEL => d2d.draw_text(&words, r, &d2d.body, DWRITE_TEXT_ALIGNMENT_TRAILING, TEXT),
            HINT => d2d.draw_text(
                &words,
                r,
                &d2d.small_wrap,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                MUTED,
            ),
            ABOUT => {
                let scale = self.dpi.get() as f32 / 96.0;
                let title = D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: r.right,
                    bottom: 20.0 * scale,
                };
                let desc = D2D_RECT_F {
                    left: 0.0,
                    top: 22.0 * scale,
                    right: r.right,
                    bottom: r.bottom,
                };
                d2d.draw_text(
                    &wide("puwdesk"),
                    title,
                    &d2d.body,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    TEXT,
                );
                d2d.draw_text(
                    &words,
                    desc,
                    &d2d.small_wrap,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    MUTED,
                );
            }
            EMPTY => d2d.draw_text(&words, r, &d2d.body, DWRITE_TEXT_ALIGNMENT_CENTER, MUTED),
            VERSION => d2d.draw_text(&words, r, &d2d.small, DWRITE_TEXT_ALIGNMENT_TRAILING, MUTED),
            _ => {}
        }
        d2d.end();
    }
    fn draw_windows_wallpaper(&self, item: &DRAWITEMSTRUCT) {
        let scale = self.dpi.get() as f32 / 96.0;
        let rect = item.rcItem;
        let dc = item.hDC;
        let total_w = (rect.right - rect.left) as f32;
        let total_h = (rect.bottom - rect.top) as f32;
        let pad = 12.0 * scale;
        let (pw, ph) = self.scaled(WIN_TILE);
        let pic_x = rect.left + pad.round() as i32;
        let pic_y = rect.top + ((rect.bottom - rect.top - ph) / 2);
        let language = self.settings.borrow().language;
        let previews = self.previews.borrow();
        let state = self
            .windows_wallpaper
            .as_deref()
            .and_then(|path| previews.get(path));
        let has_image = matches!(state, Some(Preview::Image(_)));

        let d2d_ref = self.d2d.borrow();
        let Some(d2d) = d2d_ref.as_ref() else {
            return;
        };
        if d2d.bind(dc, rect) {
            let r = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: total_w,
                bottom: total_h,
            };
            d2d.fill_rect(r, BACKGROUND);
            let card = inset_rect(r, 0.5 * scale);
            d2d.fill_rounded(card, 8.0 * scale, SURFACE);
            d2d.stroke_rounded(card, 8.0 * scale, 1.0 * scale, LINE);
            d2d.end();
        }
        if let Some(Preview::Image(bitmap)) = state {
            unsafe {
                let memory = CreateCompatibleDC(dc);
                let old = SelectObject(memory, bitmap.handle());
                BitBlt(dc, pic_x, pic_y, pw, ph, memory, 0, 0, SRCCOPY);
                SelectObject(memory, old);
                DeleteDC(memory);
            }
        }
        if d2d.bind(dc, rect) {
            let pic_r = D2D_RECT_F {
                left: (pic_x - rect.left) as f32,
                top: (pic_y - rect.top) as f32,
                right: (pic_x - rect.left + pw) as f32,
                bottom: (pic_y - rect.top + ph) as f32,
            };
            if !has_image {
                d2d.fill_rounded(pic_r, 4.0 * scale, BACKGROUND);
                d2d.draw_text(
                    &wide(text(TextKey::NoPreview, language)),
                    pic_r,
                    &d2d.small,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    MUTED,
                );
            }
            d2d.stroke_rounded(
                inset_rect(pic_r, 0.5 * scale),
                4.0 * scale,
                1.0 * scale,
                LINE,
            );
            let text_left = pic_r.right + 14.0 * scale;
            let text_right = total_w - pad;
            let heading_r = D2D_RECT_F {
                left: text_left,
                top: pic_r.top + 2.0 * scale,
                right: text_right,
                bottom: pic_r.top + 24.0 * scale,
            };
            d2d.draw_text(
                &wide(text(TextKey::WindowsWallpaper, language)),
                heading_r,
                &d2d.body,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                TEXT,
            );
            let note_r = D2D_RECT_F {
                left: text_left,
                top: pic_r.top + 28.0 * scale,
                right: text_right,
                bottom: pic_r.bottom - 20.0 * scale,
            };
            d2d.draw_text(
                &wide(text(TextKey::WindowsWallpaperNote, language)),
                note_r,
                &d2d.small_wrap,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                MUTED,
            );
            if let Some(path) = &self.windows_wallpaper {
                let name_r = D2D_RECT_F {
                    left: text_left,
                    top: pic_r.bottom - 20.0 * scale,
                    right: text_right,
                    bottom: pic_r.bottom,
                };
                d2d.draw_text(
                    &wide(&title(path)),
                    name_r,
                    &d2d.small,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    MUTED,
                );
            }
            d2d.end();
        }
    }
    fn draw_file(&self, info: &NMCUSTOMDRAW) {
        let list = info.hdr.hwndFrom;
        let index = info.dwItemSpec;
        let Some(path) = self.listed.borrow().get(index).cloned() else {
            return;
        };
        let in_use = self
            .settings
            .borrow()
            .wallpaper
            .file()
            .is_some_and(|(_, current)| current == path);
        unsafe {
            let mut icon = RECT {
                left: LVIR_ICON as i32,
                ..std::mem::zeroed()
            };
            SendMessageW(list, LVM_GETITEMRECT, index, &raw mut icon as isize);
            let states = SendMessageW(
                list,
                LVM_GETITEMSTATE,
                index,
                (LVIS_SELECTED | LVIS_FOCUSED) as isize,
            ) as u32;
            let border = self.scale(TILE_BORDER);
            let left = (icon.left + icon.right - self.scale(FILE_TILE.0)) / 2 - border;
            self.draw_tile(
                info.hdc,
                (left, icon.top),
                FILE_TILE,
                Some(&path),
                &title(&path),
                None,
                in_use,
                info.uItemState & CDIS_HOT != 0 || states & LVIS_SELECTED != 0,
                states & LVIS_FOCUSED != 0 && shows_focus(list),
            );
        }
    }
    /// A preview with its name below; the wallpaper in use gets a colored border and a tag.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_tile(
        &self,
        dc: HDC,
        (x, y): (i32, i32),
        size: (i32, i32),
        preview: Option<&Path>,
        name: &str,
        subtitle: Option<&str>,
        in_use: bool,
        highlighted: bool,
        focused: bool,
    ) {
        unsafe {
            let (w, h) = self.scaled(size);
            let border = self.scale(TILE_BORDER);
            let extra = if subtitle.is_some() { SUBTITLE } else { 0 };
            let scale = self.dpi.get() as f32 / 96.0;
            let outer = RECT {
                left: x,
                top: y,
                right: x + w + 2 * border,
                bottom: y + h + 2 * border,
            };
            let total = RECT {
                left: x,
                top: y,
                right: outer.right,
                bottom: outer.bottom + self.scale(CAPTION - 2 + extra),
            };
            let picture = RECT {
                left: x + border,
                top: y + border,
                right: x + border + w,
                bottom: y + border + h,
            };
            fill(dc, &total, BACKGROUND);
            let language = self.settings.borrow().language;
            let previews = self.previews.borrow();
            let state = preview.and_then(|path| previews.get(path));
            let has_image = matches!(state, Some(Preview::Image(_)));
            if let Some(Preview::Image(bitmap)) = state {
                let memory = CreateCompatibleDC(dc);
                let old = SelectObject(memory, bitmap.handle());
                BitBlt(dc, picture.left, picture.top, w, h, memory, 0, 0, SRCCOPY);
                SelectObject(memory, old);
                DeleteDC(memory);
            }
            let d2d_ref = self.d2d.borrow();
            let Some(d2d) = d2d_ref.as_ref() else {
                return;
            };
            if !d2d.bind(dc, total) {
                return;
            }
            let pic_r = D2D_RECT_F {
                left: (picture.left - total.left) as f32,
                top: (picture.top - total.top) as f32,
                right: (picture.right - total.left) as f32,
                bottom: (picture.bottom - total.top) as f32,
            };
            let outer_r = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: (outer.right - total.left) as f32,
                bottom: (outer.bottom - total.top) as f32,
            };
            if !has_image {
                d2d.fill_rounded(pic_r, 4.0 * scale, SURFACE);
                let key = match state {
                    Some(Preview::Missing) if size == FILE_TILE => Some(TextKey::FileMissing),
                    Some(_) => Some(TextKey::NoPreview),
                    None => None,
                };
                if let Some(key) = key {
                    let words = wide(text(key, language));
                    d2d.draw_text(
                        &words,
                        pic_r,
                        &d2d.small,
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                        MUTED,
                    );
                }
            }
            if in_use {
                let bw = border as f32;
                d2d.stroke_rounded(inset_rect(outer_r, bw * 0.5), 6.0 * scale, bw, ACCENT_LIGHT);
                let words = wide(text(TextKey::InUse, language));
                let tw = d2d.measure_text_width(&words, &d2d.small);
                let tag = D2D_RECT_F {
                    left: pic_r.left + 4.0 * scale,
                    top: pic_r.bottom - (4.0 + 18.0) * scale,
                    right: pic_r.left + (4.0 + 12.0) * scale + tw,
                    bottom: pic_r.bottom - 4.0 * scale,
                };
                d2d.fill_rounded(tag, 4.0 * scale, ACCENT);
                d2d.draw_text(&words, tag, &d2d.small, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE);
            } else if highlighted {
                d2d.stroke_rounded(
                    inset_rect(outer_r, 1.0 * scale),
                    6.0 * scale,
                    2.0 * scale,
                    MUTED,
                );
            }
            if focused {
                d2d.stroke_rounded(
                    inset_rect(pic_r, 1.0 * scale),
                    4.0 * scale,
                    2.0 * scale,
                    WHITE,
                );
            }
            let caption_bottom = outer_r.bottom + self.scale(CAPTION - 2) as f32;
            let caption = D2D_RECT_F {
                left: pic_r.left,
                top: outer_r.bottom,
                right: pic_r.right,
                bottom: caption_bottom,
            };
            d2d.draw_text(
                &wide(name),
                caption,
                &d2d.small,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                TEXT,
            );
            if let Some(sub) = subtitle {
                let sub_rect = D2D_RECT_F {
                    left: pic_r.left,
                    top: caption_bottom - 2.0 * scale,
                    right: pic_r.right,
                    bottom: (total.bottom - total.top) as f32,
                };
                d2d.draw_text(
                    &wide(sub),
                    sub_rect,
                    &d2d.small,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    MUTED,
                );
            }
            d2d.end();
        }
    }
    fn changed(&self, hwnd: HWND, id: i32) {
        unsafe {
            if let Some(page) = NAV.iter().position(|(nav, _)| *nav == id) {
                if self.page.replace(page) != page {
                    self.scroll_themes(hwnd, 0);
                    if matches!(page, GENERAL_PAGE | THEME_PAGE) {
                        let win = self.windows_wallpaper.as_ref();
                        self.previews.borrow_mut().retain(|path, _| {
                            Some(path) == win
                                || self.theme_previews.iter().flatten().any(|p| p == path)
                        });
                    }
                    self.refresh(hwnd);
                    crate::desktop::clear_ram();
                }
                return;
            }
            let checked =
                SendMessageW(GetDlgItem(hwnd, id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            let mut settings = self.settings.borrow().clone();
            match id {
                ADD | ADD_FOLDER => return self.begin_picker(hwnd, id == ADD_FOLDER),
                REMOVE => return self.remove_selected(hwnd),
                STARTUP => {
                    if let Err(error) = puwdesk::autostart::set_enabled(checked) {
                        self.show_error(hwnd, TextKey::StartupFailed, &error.to_string());
                    } else {
                        self.startup.set(checked);
                    }
                    return self.refresh(hwnd);
                }
                LANG => {
                    let index = SendMessageW(GetDlgItem(hwnd, LANG), CB_GETCURSEL, 0, 0);
                    let Some(language) = Language::ALL.get(index as usize) else {
                        return;
                    };
                    settings.language = *language;
                }
                FIT => {
                    let index = SendMessageW(GetDlgItem(hwnd, FIT), CB_GETCURSEL, 0, 0);
                    let Some(fit) = PictureFit::ALL.get(index as usize) else {
                        return;
                    };
                    settings.picture_fit = *fit;
                }
                VIDEO_SOUND => settings.video_sound = checked,
                _ => {
                    let Some(card) = CARDS.iter().find(|card| card.owns(id)) else {
                        return;
                    };
                    let mut options = settings.options(card.theme);
                    let picked =
                        |id: i32| SendMessageW(GetDlgItem(hwnd, id), CB_GETCURSEL, 0, 0) as usize;
                    if id == card.tile {
                        settings.wallpaper = Wallpaper::theme(card.theme);
                    } else if id == card.interaction {
                        options.interaction = checked;
                    } else if id == card.reduced {
                        options.reduced_motion = checked;
                    } else if card.auto_work == Some(id) {
                        options.auto_work = checked;
                    } else {
                        let (controls, mood) = (&card.mood, &mut options.mood);
                        if id == controls.time {
                            mood.time = TimeOfDay::ALL.get(picked(id)).copied().unwrap_or_default();
                        } else if id == controls.music {
                            mood.music = checked;
                        } else if id == controls.sound {
                            mood.sound = checked;
                        } else {
                            let skies = card.theme.skies();
                            mood.sky = skies.get(picked(id)).copied().unwrap_or_default();
                        }
                    }
                    settings.set_options(card.theme, options);
                }
            }
            self.apply(hwnd, settings);
        }
    }
    fn use_selected(&self, hwnd: HWND) {
        let (Some(media), Some(path)) = (self.media(), self.selected_file(hwnd)) else {
            return;
        };
        if let Err(error) = validate_file(media, &path) {
            return self.file_error(hwnd, media, &error.to_string());
        }
        let mut settings = self.settings.borrow().clone();
        settings.use_file(media, path);
        self.apply(hwnd, settings);
    }
    fn remove_selected(&self, hwnd: HWND) {
        let (Some(media), Some(path)) = (self.media(), self.selected_file(hwnd)) else {
            return;
        };
        let mut settings = self.settings.borrow().clone();
        settings.remove_file(media, &path);
        // The button is about to be disabled, so keyboard focus moves on first.
        let next = if settings.files(media).is_empty() {
            ADD
        } else {
            FILES
        };
        unsafe {
            SetFocus(GetDlgItem(hwnd, next));
        }
        self.apply(hwnd, settings);
    }
    fn apply(&self, hwnd: HWND, settings: Settings) {
        *self.settings.borrow_mut() = settings.clone();
        self.refresh(hwnd);
        unsafe {
            PostMessageW(self.controller, WM_APP + 1, 0, 0);
        }
        if let Err(e) = save_settings(&self.path, &settings) {
            self.show_error(
                hwnd,
                TextKey::SaveFailed,
                &format!("{}\n{e}", self.path.display()),
            );
        }
    }
    fn enable_adding(&self, hwnd: HWND, enabled: bool) {
        for id in [ADD, ADD_FOLDER] {
            unsafe {
                EnableWindow(GetDlgItem(hwnd, id), i32::from(enabled));
            }
        }
    }
    fn begin_picker(&self, hwnd: HWND, folder: bool) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        if self.picker.borrow().is_some() {
            return;
        }
        let Some(media) = self.media() else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let token = NEXT.fetch_add(1, Ordering::Relaxed);
        let owner = hwnd as isize;
        let mut bounds: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowRect(hwnd, &mut bounds);
        }
        let (key, kind) = match media {
            Media::Video => (TextKey::AddVideo, TextKey::Video),
            Media::Image => (TextKey::AddImage, TextKey::Image),
        };
        let language = self.settings.borrow().language;
        let key = if folder { TextKey::AddFolder } else { key };
        let title = text(key, language).to_owned();
        let patterns = media
            .extensions()
            .iter()
            .map(|e| format!("*.{e}"))
            .collect::<Vec<_>>()
            .join(";");
        let filter = wide(&format!(
            "{} ({patterns})\0{patterns}\0",
            text(kind, language)
        ));
        let listed = self.settings.borrow().files(media).to_vec();
        let spawned = std::thread::Builder::new()
            .name("puwdesk-file-picker".into())
            .spawn(move || {
                let result = (|| unsafe {
                    // Own the modal dialog and its COM apartment on the same worker thread.
                    let dialog_owner = PickerOwner::new(bounds)?;
                    let cancel = worker_cancel;
                    if folder {
                        let Some(path) = pick_folder(&dialog_owner, &title, cancel.clone())
                            .map_err(|e| e.to_string())?
                        else {
                            return Ok(None);
                        };
                        let mut files = folder_files(media, &path).map_err(|e| e.to_string())?;
                        let empty = files.is_empty();
                        let mut known = Known::new(&listed);
                        files.retain(|file| !cancel.load(Ordering::Acquire) && known.add(file));
                        let files = match (empty, files.is_empty()) {
                            (true, _) => Err(TextKey::EmptyFolder),
                            (false, true) => Err(TextKey::NothingNew),
                            _ => Ok(files),
                        };
                        return Ok(Some(Picked::Folder(path, files)));
                    }
                    let mut file = vec![0u16; 32768];
                    let title = wide(&title);
                    let mut dialog: OPENFILENAMEW = std::mem::zeroed();
                    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
                    dialog.hwndOwner = dialog_owner.0;
                    dialog.lpstrFilter = filter.as_ptr();
                    dialog.lpstrFile = file.as_mut_ptr();
                    dialog.nMaxFile = file.len() as u32;
                    dialog.lpstrTitle = title.as_ptr();
                    dialog.lpfnHook = Some(picker_hook);
                    dialog.lCustData = Arc::as_ptr(&cancel) as isize;
                    dialog.Flags = OFN_ENABLEHOOK
                        | OFN_FILEMUSTEXIST
                        | OFN_PATHMUSTEXIST
                        | OFN_NOCHANGEDIR
                        | OFN_EXPLORER;
                    if GetOpenFileNameW(&mut dialog) != 0 {
                        let end = file.iter().position(|v| *v == 0).unwrap_or(file.len());
                        let path = PathBuf::from(OsString::from_wide(&file[..end]));
                        validate_file(media, &path)
                            .map(|_| {
                                // A copy of a listed file uses the listed one.
                                let known = Known::new(&listed);
                                let used = known.copy_of(&path).map(Path::to_path_buf);
                                Some(Picked::File(used.unwrap_or(path)))
                            })
                            .map_err(|e| e.to_string())
                    } else {
                        let error = CommDlgExtendedError();
                        if error == 0 {
                            Ok(None)
                        } else {
                            Err(format!("File dialog error: {error}"))
                        }
                    }
                })();
                let _ = send.send(result);
                unsafe {
                    PostMessageW(owner as HWND, PICKER_DONE, token, 0);
                }
            });
        match spawned {
            Ok(_) => {
                *self.picker.borrow_mut() = Some((token, media, receive, cancel));
                self.enable_adding(hwnd, false);
            }
            Err(e) => self.file_error(hwnd, media, &e.to_string()),
        }
    }
    fn picked(&self, hwnd: HWND, token: usize) {
        if !self
            .picker
            .borrow()
            .as_ref()
            .is_some_and(|(pending, ..)| *pending == token)
        {
            return;
        }
        let Some((_, media, receive, _)) = self.picker.borrow_mut().take() else {
            return;
        };
        if self.close_pending.get() {
            unsafe {
                DestroyWindow(hwnd);
            }
            return;
        }
        self.enable_adding(hwnd, true);
        match receive.try_recv() {
            Ok(Ok(Some(Picked::Folder(folder, Err(why))))) => {
                self.show_error(hwnd, why, &folder.display().to_string());
            }
            Ok(Ok(Some(Picked::Folder(_, Ok(files))))) => {
                let mut settings = self.settings.borrow().clone();
                settings.add_files(media, files);
                self.apply(hwnd, settings);
            }
            Ok(Ok(Some(Picked::File(path)))) => {
                let mut settings = self.settings.borrow().clone();
                settings.use_file(media, path);
                self.apply(hwnd, settings);
            }
            Ok(Err(e)) => self.file_error(hwnd, media, &e),
            _ => self.refresh(hwnd),
        }
        crate::desktop::clear_ram();
    }
    fn file_error(&self, hwnd: HWND, media: Media, error: &str) {
        let key = match media {
            Media::Video => TextKey::VideoFailed,
            Media::Image => TextKey::ImageFailed,
        };
        self.show_error(hwnd, key, error);
        self.refresh(hwnd);
    }
    fn show_error(&self, hwnd: HWND, key: TextKey, detail: &str) {
        let language = self.settings.borrow().language;
        unsafe {
            MessageBoxW(
                hwnd,
                wide(&format!("{}\n\n{detail}", text(key, language))).as_ptr(),
                wide(text(TextKey::Error, language)).as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    fn notify(&self, hwnd: HWND, l: LPARAM) -> LRESULT {
        unsafe {
            let header = &*(l as *const NMHDR);
            if header.code == NM_CUSTOMDRAW {
                return self.draw(&*(l as *const NMCUSTOMDRAW));
            }
            if header.idFrom as i32 == FILES {
                match header.code {
                    NM_CLICK if (*(l as *const NMITEMACTIVATE)).iItem >= 0 => {
                        self.use_selected(hwnd)
                    }
                    LVN_KEYDOWN => match (*(l as *const NMLVKEYDOWN)).wVKey {
                        VK_SPACE => self.use_selected(hwnd),
                        VK_DELETE => self.remove_selected(hwnd),
                        _ => {}
                    },
                    LVN_ITEMCHANGED => self.update_remove(hwnd),
                    _ => {}
                }
            }
            0
        }
    }
}
/// Where the scroll thumb is, in pixels of its scroll bar, and how the content scrolls with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Thumb {
    top: i32,
    height: i32,
    travel: i32,
    range: i32,
}
impl Thumb {
    /// `None` when everything fits and there is nothing to scroll.
    fn new(position: i32, page: i32, total: i32, track: i32, shortest: i32) -> Option<Self> {
        let range = total - page;
        if range <= 0 || page <= 0 || track <= shortest {
            return None;
        }
        let height = (track * page / total).max(shortest);
        let travel = track - height;
        Some(Self {
            top: position.clamp(0, range) * travel / range,
            height,
            travel,
            range,
        })
    }
    /// The position that puts the top of the thumb at `top`.
    fn position(&self, top: i32) -> i32 {
        top.clamp(0, self.travel) * self.range / self.travel.max(1)
    }
}
/// The thumb of a scroll bar, and the current position of what it scrolls.
unsafe fn thumb_of(scroll: HWND) -> Option<(Thumb, i32)> {
    unsafe {
        let (position, page, total) = if GetDlgCtrlID(scroll) == THEME_SCROLL {
            let data = GetWindowLongPtrW(GetParent(scroll), GWLP_USERDATA) as *const UiState;
            let data = data.as_ref()?;
            let page = data.scale(CLIENT.1);
            let total = data.scale(theme_page_height());
            (data.theme_scroll.get(), page, total)
        } else {
            list_extent(GetDlgItem(GetParent(scroll), FILES))?
        };
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(scroll, &mut rect);
        let shortest = 24 * GetDpiForWindow(scroll).max(96) as i32 / 96;
        Thumb::new(position, page, total, rect.bottom, shortest).map(|thumb| (thumb, position))
    }
}
/// Position, visible height and full height of the file list.
unsafe fn list_extent(list: HWND) -> Option<(i32, i32, i32)> {
    unsafe {
        let mut info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL,
            ..std::mem::zeroed()
        };
        (GetScrollInfo(list, SB_VERT, &mut info) != 0).then(|| {
            let total = info.nMax - info.nMin + 1;
            (info.nPos - info.nMin, info.nPage as i32, total)
        })
    }
}
struct DropdownState {
    combo: HWND,
    owner: HWND,
    items: Vec<String>,
    selected: usize,
    hovered: Option<usize>,
    scroll: usize,
    visible: usize,
    row_h: i32,
    pad: i32,
}
thread_local! {
    static LAST_DROPDOWN_CLOSE: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
}
unsafe fn open_instant_dropdown(combo: HWND) {
    unsafe {
        let count = SendMessageW(combo, CB_GETCOUNT, 0, 0);
        if count <= 0 {
            return;
        }
        let mut items = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = SendMessageW(combo, CB_GETLBTEXTLEN, i as usize, 0);
            if len < 0 {
                items.push(String::new());
                continue;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let got = SendMessageW(combo, CB_GETLBTEXT, i as usize, buf.as_mut_ptr() as isize);
            if got >= 0 {
                buf.truncate(got as usize);
                items.push(String::from_utf16_lossy(&buf));
            } else {
                items.push(String::new());
            }
        }
        let selected = (SendMessageW(combo, CB_GETCURSEL, 0, 0).max(0) as usize)
            .min(items.len().saturating_sub(1));
        let owner = GetParent(combo);
        let dpi = GetDpiForWindow(owner).max(96) as i32;
        let scale = |v: i32| v * dpi / 96;
        let row_h = scale(28);
        let pad = scale(4);
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(combo, &mut rc);
        let width = rc.right - rc.left;
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        let monitor = MonitorFromWindow(combo, MONITOR_DEFAULTTONEAREST);
        let work = if GetMonitorInfoW(monitor, &mut info) != 0 {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: rc.right + width,
                bottom: rc.bottom + row_h * 11 + pad * 2,
            }
        };
        let max_rows = ((work.bottom - work.top - pad * 2) / row_h).max(1) as usize;
        let visible = items.len().min(11).min(max_rows);
        let height = visible as i32 * row_h + pad * 2;
        let gap = scale(2);
        let y = if rc.bottom + gap + height <= work.bottom {
            rc.bottom + gap
        } else {
            (rc.top - height - gap).max(work.top)
        };
        let max_scroll = items.len().saturating_sub(visible);
        let scroll = selected.saturating_sub(visible / 2).min(max_scroll);
        let state = Box::new(DropdownState {
            combo,
            owner,
            items,
            selected,
            hovered: Some(selected),
            scroll,
            visible,
            row_h,
            pad,
        });
        let popup = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            wide("PuwDesk.Dropdown").as_ptr(),
            wide("").as_ptr(),
            WS_POPUP,
            rc.left,
            y,
            width,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            Box::into_raw(state).cast(),
        );
        if popup.is_null() {
            return;
        }
        let disable: u32 = 1;
        DwmSetWindowAttribute(
            popup,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&raw const disable).cast(),
            size_of::<u32>() as u32,
        );
        ShowWindow(popup, SW_SHOW);
        UpdateWindow(popup);
    }
}
unsafe fn commit_dropdown(hwnd: HWND, state: &DropdownState, index: usize) {
    unsafe {
        if index < state.items.len() {
            SendMessageW(state.combo, CB_SETCURSEL, index, 0);
            let id = GetDlgCtrlID(state.combo) as usize;
            SendMessageW(
                state.owner,
                WM_COMMAND,
                ((CBN_SELCHANGE as usize) << 16) | id,
                state.combo as isize,
            );
        }
        DestroyWindow(hwnd);
        SetFocus(state.combo);
    }
}
unsafe extern "system" fn dropdown_popup_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(l as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return 1;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
        if msg == WM_NCDESTROY {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, w, l);
        }
        let state = &mut *ptr;
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                let data = GetWindowLongPtrW(state.owner, GWLP_USERDATA) as *const UiState;
                let mut drew_d2d = false;
                if !data.is_null() {
                    let d2d_ref = (*data).d2d.borrow();
                    if let Some(d2d) = d2d_ref.as_ref()
                        && d2d.bind(dc, rect)
                    {
                        let scale = (*data).dpi.get() as f32 / 96.0;
                        let full = D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: rect.right as f32,
                            bottom: rect.bottom as f32,
                        };
                        d2d.fill_rect(full, SURFACE);
                        let end = (state.scroll + state.visible).min(state.items.len());
                        for (row, idx) in (state.scroll..end).enumerate() {
                            let top = (state.pad + row as i32 * state.row_h) as f32;
                            let row_r = D2D_RECT_F {
                                left: 4.0 * scale,
                                top,
                                right: full.right - 4.0 * scale,
                                bottom: top + state.row_h as f32,
                            };
                            if idx == state.selected {
                                d2d.fill_rounded(row_r, 4.0 * scale, NAV_SELECTED);
                                let bar = D2D_RECT_F {
                                    left: row_r.left,
                                    top: row_r.top + 6.0 * scale,
                                    right: row_r.left + 3.0 * scale,
                                    bottom: row_r.bottom - 6.0 * scale,
                                };
                                d2d.fill_rounded(bar, 1.5 * scale, ACCENT_LIGHT);
                            } else if state.hovered == Some(idx) {
                                d2d.fill_rounded(row_r, 4.0 * scale, HOVER);
                            }
                            let text_r = D2D_RECT_F {
                                left: row_r.left + 10.0 * scale,
                                top: row_r.top,
                                right: row_r.right - 8.0 * scale,
                                bottom: row_r.bottom,
                            };
                            d2d.draw_text(
                                &wide(&state.items[idx]),
                                text_r,
                                &d2d.body,
                                DWRITE_TEXT_ALIGNMENT_LEADING,
                                TEXT,
                            );
                        }
                        d2d.stroke_rounded(inset_rect(full, 0.5), 4.0 * scale, 1.0, LINE);
                        d2d.end();
                        drew_d2d = true;
                    }
                }
                if !drew_d2d {
                    fill(dc, &rect, SURFACE);
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_MOUSEMOVE => {
                let y = (l >> 16) as i16 as i32;
                let hovered = if y >= state.pad {
                    let idx = state.scroll + ((y - state.pad) / state.row_h) as usize;
                    (idx < state.items.len() && idx < state.scroll + state.visible).then_some(idx)
                } else {
                    None
                };
                if hovered != state.hovered {
                    state.hovered = hovered;
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_LBUTTONDOWN => {
                let y = (l >> 16) as i16 as i32;
                if y >= state.pad {
                    let idx = state.scroll + ((y - state.pad) / state.row_h) as usize;
                    if idx < state.items.len() && idx < state.scroll + state.visible {
                        commit_dropdown(hwnd, state, idx);
                    }
                }
                0
            }
            WM_MOUSEWHEEL => {
                let max_scroll = state.items.len().saturating_sub(state.visible);
                if max_scroll > 0 {
                    let delta = (w >> 16) as i16 as i32;
                    let step = if delta > 0 { -2 } else { 2 };
                    let next = (state.scroll as i32 + step).clamp(0, max_scroll as i32) as usize;
                    if next != state.scroll {
                        state.scroll = next;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                0
            }
            WM_KEYDOWN => {
                let cur = state.hovered.unwrap_or(state.selected);
                let last = state.items.len().saturating_sub(1);
                let next = match w as u16 {
                    VK_ESCAPE => {
                        let combo = state.combo;
                        DestroyWindow(hwnd);
                        SetFocus(combo);
                        return 0;
                    }
                    VK_RETURN | VK_SPACE => {
                        commit_dropdown(hwnd, state, cur);
                        return 0;
                    }
                    VK_UP => cur.saturating_sub(1),
                    VK_DOWN => (cur + 1).min(last),
                    VK_HOME => 0,
                    VK_END => last,
                    _ => return DefWindowProcW(hwnd, msg, w, l),
                };
                state.hovered = Some(next);
                if next < state.scroll {
                    state.scroll = next;
                } else if next >= state.scroll + state.visible {
                    state.scroll = next + 1 - state.visible;
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_ACTIVATE => {
                if (w & 0xffff) as u32 == WA_INACTIVE {
                    LAST_DROPDOWN_CLOSE.set((state.combo as isize, GetTickCount()));
                    DestroyWindow(hwnd);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
/// All dropdowns open an instant dark popup (no Win32 slide animation). Theme dropdowns also pass
/// mouse wheel events to the page when closed so scrolling does not change settings by accident.
unsafe extern "system" fn dropdown_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEWHEEL => {
                let id = GetDlgCtrlID(hwnd);
                if CARDS.iter().any(|c| c.mood.time == id || c.mood.sky == id) {
                    return SendMessageW(GetParent(hwnd), msg, w, l);
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (last_hwnd, tick) = LAST_DROPDOWN_CLOSE.get();
                if last_hwnd == hwnd as isize && GetTickCount().wrapping_sub(tick) < 200 {
                    LAST_DROPDOWN_CLOSE.set((0, 0));
                    return 0;
                }
                SetFocus(hwnd);
                open_instant_dropdown(hwnd);
                return 0;
            }
            WM_KEYDOWN if w == VK_F4 as usize || w == VK_SPACE as usize => {
                open_instant_dropdown(hwnd);
                return 0;
            }
            WM_SYSKEYDOWN if w == VK_DOWN as usize || w == VK_UP as usize => {
                open_instant_dropdown(hwnd);
                return 0;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
/// A slim scroll bar without a visible track, for the file list and the theme page. While dragging, the window's user
/// data holds how far below the top of the thumb it was grabbed.
unsafe extern "system" fn scroll_procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let y = (l >> 16) as i16 as i32;
        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                let thumb = thumb_of(hwnd);
                let data = GetWindowLongPtrW(GetParent(hwnd), GWLP_USERDATA) as *const UiState;
                let drew_d2d = if !data.is_null() {
                    let d2d_ref = (*data).d2d.borrow();
                    if let Some(d2d) = d2d_ref.as_ref()
                        && d2d.bind(dc, rect)
                    {
                        d2d.fill_rect(d2d_rect(rect), BACKGROUND);
                        if let Some((thumb, _)) = thumb {
                            let inset = rect.right as f32 / 5.0;
                            let bar = D2D_RECT_F {
                                left: inset,
                                top: thumb.top as f32,
                                right: rect.right as f32 - inset,
                                bottom: (thumb.top + thumb.height) as f32,
                            };
                            let radius = (bar.right - bar.left) * 0.5;
                            let dragging = GetCapture() == hwnd;
                            d2d.fill_rounded(bar, radius, if dragging { MUTED } else { LINE });
                        }
                        d2d.end();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !drew_d2d {
                    fill(dc, &rect, BACKGROUND);
                    if let Some((thumb, _)) = thumb {
                        let inset = rect.right / 5;
                        let bar = RECT {
                            left: inset,
                            top: thumb.top,
                            right: rect.right - inset,
                            bottom: thumb.top + thumb.height,
                        };
                        let dragging = GetCapture() == hwnd;
                        fill(dc, &bar, if dragging { MUTED } else { LINE });
                    }
                }
                EndPaint(hwnd, &paint);
                return 0;
            }
            WM_LBUTTONDOWN => {
                if let Some((thumb, _)) = thumb_of(hwnd) {
                    let inside = y - thumb.top;
                    let grab = if (0..thumb.height).contains(&inside) {
                        inside
                    } else {
                        thumb.height / 2
                    };
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, grab as isize);
                    SetCapture(hwnd);
                    SendMessageW(hwnd, WM_MOUSEMOVE, w, l);
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_MOUSEMOVE if GetCapture() == hwnd => {
                if let Some((thumb, position)) = thumb_of(hwnd) {
                    let grab = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as i32;
                    let wanted = thumb.position(y - grab);
                    let window = GetParent(hwnd);
                    if GetDlgCtrlID(hwnd) == THEME_SCROLL {
                        let data = GetWindowLongPtrW(window, GWLP_USERDATA) as *const UiState;
                        (*data).scroll_themes(window, wanted);
                    } else {
                        let list = GetDlgItem(window, FILES);
                        SendMessageW(list, LVM_SCROLL, 0, (wanted - position) as isize);
                    }
                }
                return 0;
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                return 0;
            }
            WM_CAPTURECHANGED => {
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            // The page gets the wheel anyway, from `DefWindowProcW`.
            WM_MOUSEWHEEL if GetDlgCtrlID(hwnd) == SCROLL => {
                let list = GetDlgItem(GetParent(hwnd), FILES);
                return SendMessageW(list, msg, w, l);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}
/// The files whose previews are kept: the visible rows first, then a screenful below and above.
fn preview_order(first_row: usize, count: usize) -> Vec<usize> {
    let row = |row: usize| row * COLUMNS;
    let above = row(first_row.saturating_sub(ROWS))..row(first_row);
    (row(first_row)..row(first_row + 2 * ROWS))
        .chain(above)
        .filter(|index| *index < count)
        .collect()
}
fn fit_name(fit: PictureFit) -> TextKey {
    match fit {
        PictureFit::Fill => TextKey::FitFill,
        PictureFit::Fit => TextKey::FitWhole,
        PictureFit::Stretch => TextKey::FitStretch,
        PictureFit::Center => TextKey::FitCenter,
    }
}
fn title(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
impl Drop for UiState {
    fn drop(&mut self) {
        self.loading.store(true, Ordering::Release);
        if let Some((.., cancel)) = self.picker.get_mut().as_ref() {
            cancel.store(true, Ordering::Release);
        }
        if let Some(fonts) = self.fonts.get() {
            fonts.delete();
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const UiState };
    match msg {
        PICKER_DONE if !data.is_null() => {
            unsafe {
                (*data).picked(hwnd, w);
            }
            0
        }
        WM_CLOSE => {
            unsafe {
                let pending = if data.is_null() {
                    None
                } else {
                    (*data)
                        .picker
                        .borrow()
                        .as_ref()
                        .map(|(.., cancel)| cancel.clone())
                };
                if let Some(cancel) = pending {
                    (*data).close_pending.set(true);
                    cancel.store(true, Ordering::Release);
                } else {
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        WM_MOUSEWHEEL if !data.is_null() => {
            unsafe {
                let data = &*data;
                if data.page.get() == THEME_PAGE {
                    let turned = (w >> 16) as i16 as i32;
                    let step = data.scale(WHEEL_STEP) * turned / WHEEL_DELTA as i32;
                    data.scroll_themes(hwnd, data.theme_scroll.get() - step);
                }
            }
            0
        }
        WM_COMMAND if !data.is_null() => {
            let id = (w & 0xffff) as i32;
            let (acts, focused) = if is_dropdown(id) {
                (CBN_SELCHANGE, CBN_SETFOCUS)
            } else {
                (BN_CLICKED, BN_SETFOCUS)
            };
            if id == IDCANCEL {
                unsafe {
                    SendMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            } else if id == EXIT {
                unsafe {
                    PostQuitMessage(0);
                }
            } else if id == LINK_GITHUB {
                unsafe {
                    open_url(hwnd, GITHUB_URL);
                }
            } else if id == LINK_WEBSITE {
                unsafe {
                    open_url(hwnd, WEBSITE_URL);
                }
            } else if id == IDOK {
                unsafe {
                    if GetFocus() == GetDlgItem(hwnd, FILES) {
                        (*data).use_selected(hwnd);
                    }
                }
            } else if (w >> 16) as u32 == acts {
                unsafe {
                    (*data).changed(hwnd, id);
                }
            } else if (w >> 16) as u32 == focused {
                unsafe {
                    (*data).reveal(hwnd, id);
                }
            }
            0
        }
        PREVIEW_READY if !data.is_null() => {
            unsafe {
                (*data).previews_ready(hwnd);
            }
            0
        }
        WM_NOTIFY if !data.is_null() => unsafe { (*data).notify(hwnd, l) },
        WM_DRAWITEM if !data.is_null() => {
            unsafe {
                let item = &*(l as *const DRAWITEMSTRUCT);
                (*data).draw_static(item);
            }
            1
        }
        WM_ERASEBKGND if !data.is_null() => {
            unsafe {
                (*data).erase(hwnd, w as HDC);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => unsafe {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as HWND);
            let back = if msg == WM_CTLCOLORLISTBOX {
                SURFACE
            } else {
                BACKGROUND
            };
            SetTextColor(
                dc,
                if id == HINT || id == EMPTY || id == VERSION {
                    MUTED
                } else {
                    TEXT
                },
            );
            SetBkColor(dc, back);
            SetDCBrushColor(dc, back);
            GetStockObject(DC_BRUSH) as LRESULT
        },
        WM_SETFOCUS if !data.is_null() => {
            unsafe {
                SetFocus(GetDlgItem(hwnd, NAV[(*data).page.get()].0));
            }
            0
        }
        WM_DPICHANGED if !data.is_null() => {
            unsafe {
                let r = &*(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                (*data).layout(hwnd);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    data: Box<UiState>,
}
impl SettingsWindow {
    pub fn new(
        settings: Rc<RefCell<Settings>>,
        path: PathBuf,
        controller: HWND,
    ) -> Result<Self, String> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("PuwDesk.Settings");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                hIcon: LoadIconW(instance, 101usize as *const u16),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err("Cannot register settings window".into());
            }
            let scroll = wide("PuwDesk.Scroll");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(scroll_procedure),
                hInstance: instance,
                lpszClassName: scroll.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err("Cannot register settings scroll bar".into());
            }
            let dropdown = wide("PuwDesk.Dropdown");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(dropdown_popup_proc),
                hInstance: instance,
                lpszClassName: dropdown.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err("Cannot register settings dropdown".into());
            }
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES,
            });
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                class.as_ptr(),
                wide("puwdesk").as_ptr(),
                STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CLIENT.0,
                CLIENT.1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(format!("Settings window: {}", GetLastError()));
            }
            let dark = 1i32;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark).cast(),
                size_of::<i32>() as u32,
            );
            let dpi = GetDpiForWindow(hwnd).max(96);
            let mut bounds = RECT {
                left: 0,
                top: 0,
                right: CLIENT.0 * dpi as i32 / 96,
                bottom: CLIENT.1 * dpi as i32 / 96,
            };
            AdjustWindowRectExForDpi(&mut bounds, STYLE, 0, WS_EX_CONTROLPARENT, dpi);
            let ww = bounds.right - bounds.left;
            let wh = bounds.bottom - bounds.top;
            let mut cursor = POINT { x: 0, y: 0 };
            let monitor = if GetCursorPos(&mut cursor) != 0 {
                MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY)
            } else {
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY)
            };
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            let (x, y) = if GetMonitorInfoW(monitor, &mut info) != 0 {
                let w = info.rcWork;
                (
                    w.left + ((w.right - w.left) - ww) / 2,
                    w.top + ((w.bottom - w.top) - wh) / 2,
                )
            } else {
                (0, 0)
            };
            SetWindowPos(
                hwnd,
                null_mut(),
                x,
                y,
                ww,
                wh,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let startup = puwdesk::autostart::enabled();
            let enabled = startup.as_ref().copied().unwrap_or(false);
            let state = Self {
                hwnd,
                data: Box::new(UiState::new(settings, path, controller, enabled)),
            };
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                state.data.as_ref() as *const UiState as isize,
            );
            let nav = (BS_AUTORADIOBUTTON | BS_PUSHLIKE) as u32;
            // Cards ask to be told of the focus, to scroll into view.
            let push = (BS_PUSHBUTTON | BS_NOTIFY) as u32 | WS_TABSTOP;
            let check = (BS_AUTOCHECKBOX | BS_NOTIFY) as u32 | WS_TABSTOP;
            let list = CBS_DROPDOWNLIST as u32 | WS_TABSTOP | WS_VSCROLL;
            let cards = CARDS.iter().flat_map(|card| {
                let m = &card.mood;
                [
                    (card.tile, "BUTTON", push),
                    (m.time_label, "STATIC", SS_OWNERDRAW),
                    (m.time, "COMBOBOX", list),
                    (m.sky_label, "STATIC", SS_OWNERDRAW),
                    (m.sky, "COMBOBOX", list),
                    (card.interaction, "BUTTON", check),
                    (m.music, "BUTTON", check),
                    (m.sound, "BUTTON", check),
                ]
                .into_iter()
                .chain(card.auto_work.map(|id| (id, "BUTTON", check)))
                .chain([(card.reduced, "BUTTON", check)])
            });
            let before = [
                (NAV[0].0, "BUTTON", nav | WS_GROUP | WS_TABSTOP),
                (NAV[1].0, "BUTTON", nav),
                (NAV[2].0, "BUTTON", nav),
                (NAV[3].0, "BUTTON", nav),
                (HEADING, "STATIC", WS_GROUP | SS_OWNERDRAW),
                (FIT_LABEL, "STATIC", SS_OWNERDRAW),
                (FIT, "COMBOBOX", list),
                (VIDEO_SOUND, "BUTTON", check),
                (
                    FILES,
                    "SysListView32",
                    LVS_ICON
                        | LVS_SINGLESEL
                        | LVS_SHOWSELALWAYS
                        | LVS_AUTOARRANGE
                        | WS_TABSTOP
                        | WS_CLIPSIBLINGS,
                ),
                (SCROLL, "PuwDesk.Scroll", 0),
                (EMPTY, "STATIC", SS_OWNERDRAW),
                (ADD, "BUTTON", push),
                (ADD_FOLDER, "BUTTON", push),
                (REMOVE, "BUTTON", push),
            ];
            let after = [
                (THEME_SCROLL, "PuwDesk.Scroll", 0),
                (LANG_LABEL, "STATIC", SS_OWNERDRAW),
                (LANG, "COMBOBOX", list),
                (STARTUP, "BUTTON", check),
                (HINT, "STATIC", SS_OWNERDRAW),
                (WIN_WALLPAPER, "STATIC", SS_OWNERDRAW),
                (ABOUT, "STATIC", SS_OWNERDRAW),
                (LINK_GITHUB, "BUTTON", push),
                (LINK_WEBSITE, "BUTTON", push),
                (EXIT, "BUTTON", push),
                (VERSION, "STATIC", SS_OWNERDRAW),
            ];
            for (id, class, style) in before.into_iter().chain(cards).chain(after) {
                if CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | style,
                    0,
                    0,
                    0,
                    0,
                    hwnd,
                    id as usize as HMENU,
                    instance,
                    null(),
                )
                .is_null()
                {
                    return Err("Cannot create settings controls".into());
                }
            }
            for (id, _) in NAV {
                ShowWindow(GetDlgItem(hwnd, id), SW_SHOWNA);
            }
            ShowWindow(GetDlgItem(hwnd, HEADING), SW_SHOWNA);
            // The scroll bar lies over the right edge of the list.
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(GetDlgItem(hwnd, SCROLL), HWND_TOP, 0, 0, 0, 0, flags);
            let list = GetDlgItem(hwnd, FILES);
            let extended = LVS_EX_DOUBLEBUFFER | LVS_EX_INFOTIP;
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, extended as isize);
            SendMessageW(list, LVM_SETBKCOLOR, 0, BACKGROUND as isize);
            let languages = GetDlgItem(hwnd, LANG);
            let dropdowns = CARDS.iter().flat_map(|c| [c.mood.time, c.mood.sky]);
            for id in [LANG, FIT].into_iter().chain(dropdowns) {
                let control = GetDlgItem(hwnd, id);
                SetWindowSubclass(control, Some(dropdown_proc), 0, 0);
                SetWindowTheme(control, wide("DarkMode_CFD").as_ptr(), null());
            }
            for name in Language::ALL.map(Language::name) {
                SendMessageW(languages, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
            }
            state.data.layout(hwnd);
            state.data.refresh(hwnd);
            state.show();
            if let Err(error) = startup {
                EnableWindow(GetDlgItem(hwnd, STARTUP), 0);
                state
                    .data
                    .show_error(hwnd, TextKey::StartupFailed, &error.to_string());
            }
            Ok(state)
        }
    }
    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_RESTORE);
            SetForegroundWindow(self.hwnd);
        }
    }
    pub fn refresh(&self) {
        self.data.refresh(self.hwnd);
    }
}
impl Drop for SettingsWindow {
    fn drop(&mut self) {
        if let Some((.., cancel)) = self.data.picker.borrow().as_ref() {
            cancel.store(true, Ordering::Release);
        }
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an interactive Windows desktop; opens and automatically cancels a test dialog"]
    fn native_picker_cancel_preserves_settings_and_keeps_owner_responsive() {
        for button in [ADD, ADD_FOLDER] {
            cancel_picker(button);
        }
    }
    fn cancel_picker(button: i32) {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        unsafe {
            let settings = Rc::new(RefCell::new(Settings::default()));
            let ui = SettingsWindow::new(
                settings,
                std::env::temp_dir().join("puwdesk-cancel-must-not-save.json"),
                null_mut(),
            )
            .unwrap();
            let hwnd = ui.hwnd;
            let state = &ui.data;
            state.changed(hwnd, button);
            let start = Instant::now();
            let mut disabled = false;
            let mut done = false;
            while start.elapsed() < Duration::from_secs(5) {
                disabled |= IsWindowEnabled(hwnd) == 0;
                if start.elapsed() >= Duration::from_millis(600)
                    && let Some((.., cancel)) = state.picker.borrow().as_ref()
                {
                    cancel.store(true, Ordering::Release);
                }
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == PICKER_DONE {
                        state.picked(hwnd, msg.wParam);
                        done = true;
                    } else {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if done {
                    break;
                }
                MsgWaitForMultipleObjectsEx(0, null(), 10, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
            assert!(
                done,
                "Cancel did not complete without blocking the owner loop"
            );
            assert_eq!(state.settings.borrow().wallpaper, Wallpaper::default());
            assert!(state.picker.borrow().is_none());
            assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, button)), 0);
            DestroyWindow(hwnd);
            assert!(
                !disabled,
                "A dialog on the worker thread disabled the settings thread's owner"
            );
        }
    }

    fn state(token: usize, receive: Receiver<PickResult>, cancel: Arc<AtomicBool>) -> UiState {
        let state = UiState::new(Rc::default(), PathBuf::new(), null_mut(), false);
        *state.picker.borrow_mut() = Some((token, Media::Video, receive, cancel));
        state
    }

    #[test]
    fn theme_rows_follow_each_other_and_share_no_control() {
        let mut free = HEADING_RECT.1 + HEADING_RECT.3;
        for (index, theme) in ThemeId::ALL.into_iter().enumerate() {
            assert_eq!(CARDS[index].theme, theme);
            let (left, top, width, height) = card_rect(index);
            assert!(top > free && left + width < CLIENT.0 - 14);
            free = top + height;
        }
        assert!(theme_page_height() > free);
        let mut ids: Vec<i32> = theme_controls()
            .map(|(id, ..)| id)
            .chain(NAV.map(|(id, _)| id))
            .chain([WIN_WALLPAPER, SCROLL, THEME_SCROLL])
            .collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
        assert_eq!(count, 1 + CARDS.len() * 9 + 1 + NAV.len() + 3);
    }

    #[test]
    fn the_scroll_thumb_spans_the_list_and_maps_back_to_its_position() {
        assert_eq!(Thumb::new(0, 338, 336, 338, 24), None);
        let start = Thumb::new(0, 338, 1120, 338, 24).unwrap();
        let end = Thumb::new(782, 338, 1120, 338, 24).unwrap();
        assert_eq!(start.top, 0);
        assert_eq!(end.top + end.height, 338);
        assert_eq!(end.position(end.top), 782);
        assert_eq!(end.position(-50), 0);
        assert_eq!(Thumb::new(0, 338, 90000, 338, 24).unwrap().height, 24);
    }

    #[test]
    fn previews_load_from_the_visible_rows_outward_and_stay_few() {
        assert_eq!(preview_order(0, 4), [0, 1, 2, 3]);
        assert!(preview_order(0, 0).is_empty());
        let order = preview_order(10, 5000);
        assert_eq!(order[..9], [30, 31, 32, 33, 34, 35, 36, 37, 38]);
        assert_eq!(
            (order.iter().min(), order.iter().max()),
            (Some(&21), Some(&47))
        );
    }

    #[test]
    fn a_picked_folder_is_listed_without_changing_the_wallpaper() {
        let (send, receive) = mpsc::channel();
        let files: Vec<PathBuf> = vec!["C:/a.mp4".into(), "C:/b.mp4".into()];
        send.send(Ok(Some(Picked::Folder("C:/".into(), Ok(files.clone())))))
            .unwrap();
        let folder = std::env::temp_dir().join(format!("puwdesk-folder-{}", std::process::id()));
        let mut state = state(4, receive, Arc::default());
        state.path = folder.join("settings.json");
        state.picked(null_mut(), 4);
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(state.settings.borrow().videos, files);
        assert_eq!(state.settings.borrow().wallpaper, Wallpaper::default());
    }

    #[test]
    fn stale_picker_result_cannot_consume_a_new_windows_selection() {
        let (_send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let state = state(2, receive, cancel.clone());
        state.picked(null_mut(), 1);
        assert!(state.picker.borrow().is_some());
        drop(state);
        assert!(cancel.load(Ordering::Acquire));
    }

    #[test]
    fn closing_settings_discards_a_completed_video_selection() {
        let (send, receive) = mpsc::channel();
        send.send(Ok(Some(Picked::File("C:/must-not-be-saved.mp4".into()))))
            .unwrap();
        let state = state(3, receive, Arc::new(AtomicBool::new(true)));
        state.close_pending.set(true);
        state.picked(null_mut(), 3);
        assert_eq!(state.settings.borrow().wallpaper, Wallpaper::default());
        assert!(state.picker.borrow().is_none());
    }

    #[test]
    fn video_sound_control_id_is_unique() {
        assert!(!CARDS.iter().any(|card| card.owns(VIDEO_SOUND)));
        assert!(!NAV.iter().any(|(id, _)| *id == VIDEO_SOUND));
        assert!(
            ![
                HEADING,
                LANG_LABEL,
                LANG,
                EXIT,
                HINT,
                STARTUP,
                ADD,
                REMOVE,
                FILES,
                EMPTY,
                SCROLL,
                FIT_LABEL,
                FIT,
                ADD_FOLDER,
                VERSION,
                WIN_WALLPAPER,
                ABOUT,
                LINK_GITHUB,
                LINK_WEBSITE,
                THEME_SCROLL,
            ]
            .contains(&VIDEO_SOUND)
        );
    }
}
