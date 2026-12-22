//! Preview pictures for the settings window, made by the Windows shell (the same ones Explorer shows).

use crate::desktop::wide;
use std::{
    path::PathBuf,
    ptr::null_mut,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};
use windows::Win32::{
    Foundation::SIZE,
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
        SIIGBF_THUMBNAILONLY,
    },
};
use windows_sys::Win32::{
    Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::PostMessageW,
};

/// A GDI bitmap handle that frees itself. GDI bitmaps may move between threads.
pub struct Bitmap(HBITMAP);
unsafe impl Send for Bitmap {}
impl Bitmap {
    pub fn handle(&self) -> HBITMAP {
        self.0
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}

pub enum Preview {
    Image(Bitmap),
    Unavailable,
    Missing,
}

pub struct Loaded {
    pub path: PathBuf,
    pub size: (i32, i32),
    pub preview: Preview,
}

/// Loads previews on a worker thread, because the settings thread also draws the wallpaper.
/// `message` is posted to `owner` after each result.
pub fn load(
    paths: Vec<PathBuf>,
    size: (i32, i32),
    owner: HWND,
    message: u32,
    send: Sender<Loaded>,
    cancel: Arc<AtomicBool>,
) -> std::io::Result<()> {
    let owner = owner as isize;
    std::thread::Builder::new()
        .name("puwdesk-thumbnails".into())
        .spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            for path in paths {
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let preview = if !path.is_file() {
                    Preview::Missing
                } else {
                    shell_image(&path, size).map_or(Preview::Unavailable, Preview::Image)
                };
                if send
                    .send(Loaded {
                        path,
                        size,
                        preview,
                    })
                    .is_err()
                {
                    break;
                }
                PostMessageW(owner as HWND, message, 0, 0);
            }
            if com {
                CoUninitialize();
            }
        })
        .map(|_| ())
}

/// The shell's thumbnail, cropped from the center to fill `size` exactly.
fn shell_image(path: &std::path::Path, (width, height): (i32, i32)) -> Option<Bitmap> {
    unsafe {
        let name = wide(path.to_str()?);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(windows::core::PCWSTR(name.as_ptr()), None).ok()?;
        let side = width.max(height) * 2;
        let source = Bitmap(
            factory
                .GetImage(
                    SIZE { cx: side, cy: side },
                    SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
                )
                .ok()?
                .0,
        );
        let mut info: BITMAP = std::mem::zeroed();
        if GetObjectW(source.0, size_of::<BITMAP>() as i32, (&raw mut info).cast()) == 0 {
            return None;
        }
        let (x, y, w, h) = cover(info.bmWidth, info.bmHeight, width, height);
        let screen = GetDC(null_mut());
        let (from, to) = (CreateCompatibleDC(screen), CreateCompatibleDC(screen));
        let target = Bitmap(CreateCompatibleBitmap(screen, width, height));
        let (old_from, old_to) = (SelectObject(from, source.0), SelectObject(to, target.0));
        SetStretchBltMode(to, HALFTONE);
        SetBrushOrgEx(to, 0, 0, null_mut());
        let drawn = StretchBlt(to, 0, 0, width, height, from, x, y, w, h, SRCCOPY);
        SelectObject(from, old_from);
        SelectObject(to, old_to);
        DeleteDC(from);
        DeleteDC(to);
        ReleaseDC(null_mut(), screen);
        (drawn != 0).then_some(target)
    }
}

/// The largest centered part of a `w`x`h` picture with the shape of `width`x`height`.
pub fn cover(w: i32, h: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
    let (cw, ch) = if w * height > h * width {
        ((h * width / height).max(1), h)
    } else {
        (w, (w * height / width).max(1))
    };
    ((w - cw) / 2, (h - ch) / 2, cw, ch)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_crop_wide_and_tall_pictures_from_the_center() {
        assert_eq!(cover(320, 180, 144, 81), (0, 0, 320, 180));
        assert_eq!(cover(400, 81, 144, 81), (128, 0, 144, 81));
        assert_eq!(cover(144, 256, 144, 81), (0, 87, 144, 81));
    }
    #[test]
    fn a_missing_file_is_reported_as_missing() {
        let (send, receive) = std::sync::mpsc::channel();
        let path = std::env::temp_dir().join("puwdesk-no-such-clip.mp4");
        load(
            vec![path.clone()],
            (144, 81),
            null_mut(),
            0,
            send,
            Arc::default(),
        )
        .unwrap();
        let loaded = receive
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!((loaded.path, loaded.size), (path, (144, 81)));
        assert!(matches!(loaded.preview, Preview::Missing));
    }
}
