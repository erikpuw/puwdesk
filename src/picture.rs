//! Still pictures, decoded by the Windows Imaging Component to the size of a wallpaper window.

use puwdesk::settings::PictureFit;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::GENERIC_READ,
        Graphics::Imaging::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, StructuredStorage::PROPVARIANT},
            Variant::VT_UI2,
        },
    },
    core::{HSTRING, Interface, Result, w},
};

/// Crops `full` to cover `window` like Windows Fill: centered horizontally, 1/3 from top vertically.
fn fill_crop((w, h): (i32, i32), (width, height): (i32, i32)) -> (i32, i32, i32, i32) {
    if i64::from(w) * i64::from(height) > i64::from(h) * i64::from(width) {
        let cw = ((i64::from(h) * i64::from(width) / i64::from(height)) as i32).max(1);
        ((w - cw) / 2, 0, cw, h)
    } else {
        let ch = ((i64::from(w) * i64::from(height) / i64::from(width)) as i32).max(1);
        (0, (h - ch) / 3, w, ch)
    }
}

/// The part of a `full` sized picture to show and the size to show it at, centered in `window`.
fn place(
    fit: PictureFit,
    full: (i32, i32),
    window: (i32, i32),
) -> ((i32, i32, i32, i32), (i32, i32)) {
    let whole = (0, 0, full.0, full.1);
    match fit {
        PictureFit::Fill => (fill_crop(full, window), window),
        PictureFit::Stretch => (whole, window),
        PictureFit::Fit => {
            let scale = (f64::from(window.0) / f64::from(full.0))
                .min(f64::from(window.1) / f64::from(full.1));
            let side = |full: i32| (f64::from(full) * scale).round().max(1.) as i32;
            (whole, (side(full.0), side(full.1)))
        }
        PictureFit::Center => {
            let (w, h) = (full.0.min(window.0), full.1.min(window.1));
            (((full.0 - w) / 2, (full.1 - h) / 2, w, h), (w, h))
        }
    }
}

/// `width`x`height` opaque BGRA pixels, black where the picture does not reach.
/// COM must be initialized on the calling thread.
pub fn load(path: &Path, width: u32, height: u32, fit: PictureFit) -> Result<Vec<u8>> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
            .GetFrame(0)?;
        let turn = turn(orientation(&frame));
        // A quarter turn swaps the sides, so the picture is fitted to the window lying down.
        let sideways = turn.0 & WICBitmapTransformRotate90.0 != 0;
        let (w, h) = if sideways {
            (height, width)
        } else {
            (width, height)
        };
        let converted = factory.CreateFormatConverter()?;
        converted.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let (mut full_w, mut full_h) = (0, 0);
        converted.GetSize(&mut full_w, &mut full_h)?;
        let ((x, y, crop_w, crop_h), (shown_w, shown_h)) =
            place(fit, (full_w as i32, full_h as i32), (w as i32, h as i32));
        let (shown_w, shown_h) = (shown_w as u32, shown_h as u32);
        let cropped = factory.CreateBitmapClipper()?;
        cropped.Initialize(
            &converted,
            &WICRect {
                X: x,
                Y: y,
                Width: crop_w,
                Height: crop_h,
            },
        )?;
        let scaled = factory.CreateBitmapScaler()?;
        scaled.Initialize(&cropped, shown_w, shown_h, WICBitmapInterpolationModeFant)?;
        let mut picture: IWICBitmapSource = scaled.cast()?;
        if turn != WICBitmapTransformRotate0 {
            // Turning reads by column, which would decode the file over and over without this copy.
            let copy = factory.CreateBitmapFromSource(&picture, WICBitmapCacheOnLoad)?;
            let turned = factory.CreateBitmapFlipRotator()?;
            turned.Initialize(&copy, turn)?;
            picture = turned.cast()?;
        }
        let mut pixels = vec![0; width as usize * height as usize * 4];
        let (shown_w, shown_h) = if sideways {
            (shown_h, shown_w)
        } else {
            (shown_w, shown_h)
        };
        let (left, top) = ((width - shown_w) / 2, (height - shown_h) / 2);
        let start = (top as usize * width as usize + left as usize) * 4;
        picture.CopyPixels(std::ptr::null(), width * 4, &mut pixels[start..])?;
        // Colors are premultiplied, so this shows transparent parts on black.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(pixels)
    }
}

/// The EXIF orientation that cameras store in JPEG files; 1 is upright.
fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    unsafe {
        let mut value = PROPVARIANT::default();
        let found = frame
            .GetMetadataQueryReader()
            .and_then(|reader| reader.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut value));
        let value = &value.Anonymous.Anonymous;
        if found.is_ok() && value.vt == VT_UI2 {
            value.Anonymous.uiVal
        } else {
            1
        }
    }
}

/// What makes a picture with this EXIF orientation upright.
fn turn(orientation: u16) -> WICBitmapTransformOptions {
    let (rotate, flip) = (WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal);
    match orientation {
        2 => flip,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | flip.0),
        6 => rotate,
        7 => WICBitmapTransformOptions(rotate.0 | flip.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    /// Writes a 32-bit BMP whose pixels are gray levels, top row first.
    fn picture(name: &str, width: usize, gray: &[u8]) -> std::path::PathBuf {
        let height = gray.len() / width;
        let mut file = b"BM".to_vec();
        for value in [54 + gray.len() * 4, 0, 54, 40, width] {
            file.extend((value as u32).to_le_bytes());
        }
        file.extend((-(height as i32)).to_le_bytes());
        file.extend([1, 0, 32, 0]);
        file.extend([0; 24]);
        for &level in gray {
            file.extend([level, level, level, 255]);
        }
        let path = std::env::temp_dir().join(format!("puwdesk-{}-{name}", std::process::id()));
        std::fs::write(&path, file).unwrap();
        path
    }

    #[test]
    fn a_picture_is_cropped_from_the_center_and_opaque() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let path = picture("crop.bmp", 4, &[10, 20, 30, 40, 50, 60, 70, 80]);
        let pixels = load(&path, 2, 2, PictureFit::Fill);
        std::fs::remove_file(&path).unwrap();
        let expected = [20, 30, 60, 70].map(|v| [v, v, v, 255]).concat();
        assert_eq!(pixels.unwrap(), expected);
        assert!(load(&path, 2, 2, PictureFit::Fill).is_err());
    }

    #[test]
    fn each_fit_places_the_picture_in_the_window() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let path = picture("fit.bmp", 4, &[10, 20, 30, 40, 50, 60, 70, 80]);
        let gray = |width, height, fit| {
            let pixels = load(&path, width, height, fit).unwrap();
            assert!(pixels.iter().skip(3).step_by(4).all(|alpha| *alpha == 255));
            pixels.into_iter().step_by(4).collect::<Vec<u8>>()
        };
        let fit = gray(4, 4, PictureFit::Fit);
        let small = gray(6, 4, PictureFit::Center);
        let large = gray(2, 1, PictureFit::Center);
        let stretched = gray(4, 4, PictureFit::Stretch);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            fit,
            [0, 0, 0, 0, 10, 20, 30, 40, 50, 60, 70, 80, 0, 0, 0, 0]
        );
        assert_eq!(
            small,
            [
                0, 0, 0, 0, 0, 0, 0, 10, 20, 30, 40, 0, 0, 50, 60, 70, 80, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(large, [20, 30]);
        assert_eq!(
            (&stretched[..4], &stretched[12..]),
            (&[10, 20, 30, 40][..], &[50, 60, 70, 80][..])
        );
    }

    #[test]
    fn fill_crops_tall_pictures_at_one_third_from_top_like_windows() {
        assert_eq!(fill_crop((3000, 2000), (1920, 1080)), (0, 104, 3000, 1687));
        assert_eq!(fill_crop((4000, 1000), (1920, 1080)), (1111, 0, 1777, 1000));
    }

    #[test]
    fn fit_keeps_proportions_and_never_vanishes() {
        let whole = |w, h| (0, 0, w, h);
        let fit = |full, window| place(PictureFit::Fit, full, window);
        assert_eq!(
            fit((4000, 3000), (1920, 1080)),
            (whole(4000, 3000), (1440, 1080))
        );
        assert_eq!(fit((100, 50), (1920, 1080)), (whole(100, 50), (1920, 960)));
        assert_eq!(fit((9000, 1), (100, 100)), (whole(9000, 1), (100, 1)));
    }

    #[test]
    fn every_exif_orientation_is_turned_upright() {
        // Upright, the picture reads 1 2 3 / 4 5 6. These are the pixels a camera stores for it.
        let stored: [(u32, [u8; 6]); 8] = [
            (3, [1, 2, 3, 4, 5, 6]),
            (3, [3, 2, 1, 6, 5, 4]),
            (3, [6, 5, 4, 3, 2, 1]),
            (3, [4, 5, 6, 1, 2, 3]),
            (2, [1, 4, 2, 5, 3, 6]),
            (2, [3, 6, 2, 5, 1, 4]),
            (2, [6, 3, 5, 2, 4, 1]),
            (2, [4, 1, 5, 2, 6, 3]),
        ];
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            for (index, (width, pixels)) in stored.into_iter().enumerate() {
                let source = factory
                    .CreateBitmapFromMemory(
                        width,
                        6 / width,
                        &GUID_WICPixelFormat8bppGray,
                        width,
                        &pixels,
                    )
                    .unwrap();
                let turned = factory.CreateBitmapFlipRotator().unwrap();
                turned.Initialize(&source, turn(index as u16 + 1)).unwrap();
                let mut upright = [0; 6];
                turned
                    .CopyPixels(std::ptr::null(), 3, &mut upright)
                    .unwrap();
                assert_eq!(upright, [1, 2, 3, 4, 5, 6], "orientation {}", index + 1);
            }
        }
    }
}
