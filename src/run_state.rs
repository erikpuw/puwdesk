#[derive(Clone, Copy, Debug)]
pub struct RunInputs {
    pub visible_app: bool,
    pub session_locked: bool,
    pub display_active: bool,
}

pub fn should_animate(inputs: RunInputs) -> bool {
    !inputs.visible_app && !inputs.session_locked && inputs.display_active
}

/// Whether a paused wallpaper stays in memory, so that it moves again the moment the desktop is
/// back. This keeps the graphics card awake, so on battery it is let go and opened anew instead.
pub fn stays_ready(inputs: RunInputs, plugged_in: bool) -> bool {
    inputs.visible_app && !inputs.session_locked && inputs.display_active && plugged_in
}

pub fn notification_blocks_desktop(state: i32) -> bool {
    use windows_sys::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    matches!(
        state,
        QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
    )
}

pub fn needs_live_renderer(running: bool, is_still_image: bool) -> bool {
    running && !is_still_image
}

pub struct WindowState {
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    pub shell: bool,
    pub wallpaper: bool,
    pub intersects_display: bool,
    pub covers_display: bool,
    pub style: u32,
    pub extended_style: u32,
}
pub fn is_passive_overlay(style: u32, extended_style: u32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    extended_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) == WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
        && style & WS_CAPTION == 0
}
pub fn blocks_desktop(window: WindowState) -> bool {
    window.visible
        && !is_passive_overlay(window.style, window.extended_style)
        && !window.minimized
        && !window.cloaked
        && !window.shell
        && !window.wallpaper
        && window.intersects_display
        && (window.style & windows_sys::Win32::UI::WindowsAndMessaging::WS_MAXIMIZE != 0
            || window.covers_display)
}

pub fn covers_rect(window: [i32; 4], display: [i32; 4]) -> bool {
    let w = window.map(i64::from);
    let d = display.map(i64::from);
    w[2] > w[0]
        && w[3] > w[1]
        && d[2] > d[0]
        && d[3] > d[1]
        && w[0] <= d[0] + 2
        && w[1] <= d[1] + 2
        && w[2] >= d[2] - 2
        && w[3] >= d[3] - 2
}
