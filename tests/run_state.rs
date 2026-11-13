use puwdesk::run_state::{RunInputs, WindowState, blocks_desktop, covers_rect, should_animate};

#[test]
fn full_screen_and_lifecycle_gate_animation() {
    for (visible_app, session_locked, display_active, expected) in [
        (false, false, true, true),
        (true, false, true, false),
        (false, true, true, false),
        (false, false, false, false),
        (true, true, true, false),
        (true, false, false, false),
        (false, true, false, false),
        (true, true, false, false),
    ] {
        assert_eq!(
            should_animate(RunInputs {
                visible_app,
                session_locked,
                display_active
            }),
            expected
        );
    }
}

#[test]
fn visible_unfocused_app_blocks_but_hidden_foreign_desktop_and_shell_do_not() {
    let ordinary = || WindowState {
        visible: true,
        minimized: false,
        cloaked: false,
        shell: false,
        wallpaper: false,
        intersects_display: true,
        covers_display: false,
        style: 0x15cf0000,
        extended_style: 0,
    };
    assert!(blocks_desktop(ordinary()));
    assert!(!blocks_desktop(WindowState {
        style: 0x14cf0000,
        ..ordinary()
    }));
    assert!(blocks_desktop(WindowState {
        style: 0x90000000,
        covers_display: true,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        style: 0x90000000,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        visible: false,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        minimized: true,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        cloaked: true,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        shell: true,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        wallpaper: true,
        ..ordinary()
    }));
    assert!(!blocks_desktop(WindowState {
        intersects_display: false,
        ..ordinary()
    }));
}

#[test]
fn passive_desktop_widget_is_not_an_app_but_captioned_and_fullscreen_windows_are() {
    use puwdesk::run_state::is_passive_overlay;
    // Actual PuwNotchWindow flags observed on the user's desktop.
    assert!(is_passive_overlay(0x94000000, 0x08200088));
    let widget = || WindowState {
        visible: true,
        minimized: false,
        cloaked: false,
        shell: false,
        wallpaper: false,
        intersects_display: true,
        covers_display: true,
        style: 0x94000000,
        extended_style: 0x08200088,
    };
    assert!(!blocks_desktop(widget()));
    assert!(!is_passive_overlay(0x94c00000, 0x08200088));
    assert!(blocks_desktop(WindowState {
        style: 0x94c00000,
        ..widget()
    }));
    assert!(blocks_desktop(WindowState {
        style: 0x90000000,
        extended_style: 0,
        ..widget()
    }));
    assert!(blocks_desktop(WindowState {
        extended_style: 0x00200088,
        ..widget()
    }));
}

#[test]
fn full_screen_coverage_handles_negative_monitors_and_excludes_small_popups() {
    let left = [-1920, 0, 0, 1080];
    let right = [0, 0, 1920, 1080];
    assert!(covers_rect([-1920, 0, 0, 1080], left));
    assert!(covers_rect([-1919, 1, -1, 1079], left));
    assert!(!covers_rect([-1920, 0, 0, 1080], right));
    assert!(!covers_rect([20, 20, 720, 700], right));
    assert!(!covers_rect([0, 0, 1920, 1040], right));
    assert!(!covers_rect([0, 0, 0, 0], right));
}
