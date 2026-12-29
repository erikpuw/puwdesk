use crate::settings::{Media, validate_file};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, RECT, S_OK},
        Graphics::{
            Direct3D11::ID3D11Device,
            Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGISurface},
        },
        Media::MediaFoundation::*,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
    },
    core::{BSTR, Error, HRESULT, Interface, Result, implement},
};

struct Foundation;
impl Foundation {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e);
            }
        }
        Ok(Self)
    }
}
impl Drop for Foundation {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Notify {
    error: Arc<AtomicI32>,
}
impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _param1: usize, param2: u32) -> Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.error.store(
                if param2 == 0 { E_FAIL.0 } else { param2 as i32 },
                Ordering::Release,
            );
        }
        Ok(())
    }
}

pub struct VideoPlayer {
    engine: IMFMediaEngine,
    _manager: IMFDXGIDeviceManager,
    error: Arc<AtomicI32>,
    timestamp: Option<i64>,
    running: bool,
    muted: bool,
    pending_seek: Option<f64>,
    _foundation: Foundation,
}
impl VideoPlayer {
    pub fn new(device: &ID3D11Device, path: &Path) -> Result<Self> {
        validate_file(Media::Video, path).map_err(|e| Error::new(E_INVALIDARG, e.to_string()))?;
        let foundation = Foundation::new()?;
        unsafe {
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(|| Error::new(E_FAIL, "No DXGI device manager"))?;
            manager.ResetDevice(device, token)?;
            let error = Arc::new(AtomicI32::new(0));
            let notify: IMFMediaEngineNotify = Notify {
                error: error.clone(),
            }
            .into();
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 3)?;
            let attributes =
                attributes.ok_or_else(|| Error::new(E_FAIL, "No Media Engine attributes"))?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?;
            let player = Self {
                engine,
                _manager: manager,
                error,
                timestamp: None,
                running: false,
                muted: true,
                pending_seek: None,
                _foundation: foundation,
            };
            player.engine.SetMuted(true)?;
            player.engine.SetLoop(true)?;
            player.engine.SetAutoPlay(false)?;
            use std::os::windows::ffi::OsStrExt;
            let path: Vec<u16> = path.as_os_str().encode_wide().collect();
            player.engine.SetSource(&BSTR::from_wide(&path))?;
            player.engine.Load()?;
            Ok(player)
        }
    }
    pub fn position(&self) -> Option<f64> {
        let t = unsafe { self.engine.GetCurrentTime() };
        (t.is_finite() && t > 0.0).then_some(t)
    }
    pub fn seek_on_ready(&mut self, seconds: f64) {
        if seconds.is_finite() && seconds > 0.0 {
            self.pending_seek = Some(seconds);
        }
    }
    pub fn set_running(&mut self, running: bool) -> Result<()> {
        if running != self.running {
            unsafe {
                if running {
                    self.engine.Play()?;
                } else {
                    self.engine.Pause()?;
                }
            }
            self.running = running;
        }
        Ok(())
    }
    pub fn set_muted(&mut self, muted: bool) -> Result<()> {
        if muted != self.muted {
            unsafe {
                self.engine.SetMuted(muted)?;
            }
            self.muted = muted;
        }
        Ok(())
    }
    pub fn frame(&mut self) -> Result<Option<i64>> {
        let error = self.error.load(Ordering::Acquire);
        if error != 0 {
            return Err(Error::new(
                HRESULT(error),
                "Windows could not decode this video",
            ));
        }
        unsafe {
            if let Some(target) = self.pending_seek
                && self.engine.GetReadyState() >= MF_MEDIA_ENGINE_READY_HAVE_METADATA.0 as u16
            {
                let _ = self.engine.SetCurrentTime(target);
                self.pending_seek = None;
            }
            let mut timestamp = 0;
            // Preserve S_FALSE: the generated wrapper treats it as Ok(0), which is also a valid timestamp.
            let result = (Interface::vtable(&self.engine).OnVideoStreamTick)(
                Interface::as_raw(&self.engine),
                &mut timestamp,
            );
            if result == S_OK {
                self.timestamp = Some(timestamp);
            } else {
                result.ok()?;
            }
        }
        Ok(self.timestamp)
    }
    pub fn transfer(&self, surface: &IDXGISurface, width: u32, height: u32) -> Result<()> {
        unsafe {
            let (mut w, mut h) = (0, 0);
            self.engine
                .GetVideoAspectRatio(Some(&mut w), Some(&mut h))?;
            if w == 0 || h == 0 {
                self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h))?;
            }
            let source = cover_rect(w, h, width, height);
            self.engine.TransferVideoFrame(
                surface,
                Some(&source),
                &RECT {
                    left: 0,
                    top: 0,
                    right: width as i32,
                    bottom: height as i32,
                },
                Some(&MFARGB {
                    rgbAlpha: 255,
                    ..Default::default()
                }),
            )
        }
    }
}
impl Drop for VideoPlayer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}

fn cover_rect(w: u32, h: u32, width: u32, height: u32) -> MFVideoNormalizedRect {
    let ratio = (w.max(1) as f64 / h.max(1) as f64) / (width.max(1) as f64 / height.max(1) as f64);
    let (x, y) = if ratio > 1. {
        ((1. / ratio) as f32, 1.)
    } else {
        (1., ratio as f32)
    };
    MFVideoNormalizedRect {
        left: (1. - x) * 0.5,
        top: (1. - y) * 0.5,
        right: (1. + x) * 0.5,
        bottom: (1. + y) * 0.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires PUWDESK_TEST_MP4 and a Windows graphics/media device"]
    fn native_mp4_frames_loop_mute_pause_and_resume() {
        use std::time::{Duration, Instant};
        use windows::Win32::{
            Foundation::HMODULE,
            Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
        };
        let path = std::env::var_os("PUWDESK_TEST_MP4")
            .expect("Set PUWDESK_TEST_MP4 to a generated 1-second H.264 MP4");
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .unwrap();
            let device = device.unwrap();
            let context = context.unwrap();
            let _ = context
                .cast::<ID3D11Multithread>()
                .unwrap()
                .SetMultithreadProtected(true);
            let mut video = VideoPlayer::new(&device, Path::new(&path)).unwrap();
            assert!(video.engine.GetMuted().as_bool());
            assert!(video.engine.GetLoop().as_bool());
            let mut texture = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: 160,
                        Height: 90,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut texture),
                )
                .unwrap();
            let texture = texture.unwrap();
            let surface: IDXGISurface = texture.cast().unwrap();
            video.set_running(true).unwrap();
            let start = Instant::now();
            let mut frames = 0;
            let mut last = None;
            let mut looped = false;
            while start.elapsed() < Duration::from_secs(8) {
                if let Some(pts) = video.frame().unwrap()
                    && Some(pts) != last
                {
                    looped |= last.is_some_and(|previous| pts < previous);
                    video.transfer(&surface, 160, 90).unwrap();
                    last = Some(pts);
                    frames += 1;
                }
                if frames > 35 && looped {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(frames > 35 && looped, "Frames={frames}, looped={looped}");
            video.set_running(false).unwrap();
            let paused = video.engine.GetCurrentTime();
            std::thread::sleep(Duration::from_millis(200));
            assert!((video.engine.GetCurrentTime() - paused).abs() < 0.05);
            video.set_running(true).unwrap();
            std::thread::sleep(Duration::from_millis(250));
            assert!((video.engine.GetCurrentTime() - paused).abs() > 0.08);
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut staging = None;
            device
                .CreateTexture2D(&desc, None, Some(&mut staging))
                .unwrap();
            let staging = staging.unwrap();
            context.CopyResource(&staging, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .unwrap();
            let pixels = std::slice::from_raw_parts(
                mapped.pData.cast::<u8>(),
                mapped.RowPitch as usize * 90,
            );
            let colored = pixels
                .chunks(4)
                .filter(|p| p[3] > 200 && (p[0] != p[1] || p[1] != p[2]))
                .count();
            context.Unmap(&staging, 0);
            assert!(colored > 100, "Video transfer produced a blank surface");
        }
    }
    #[test]
    fn cover_crops_wide_or_tall_video_without_stretching() {
        for (w, h, dw, dh) in [
            (1920, 1080, 1080, 1920),
            (1080, 1920, 1920, 1080),
            (1920, 1080, 1920, 1080),
        ] {
            let r = cover_rect(w, h, dw, dh);
            assert!(r.left >= 0. && r.top >= 0. && r.right <= 1. && r.bottom <= 1.);
            let aspect = (r.right - r.left) * w as f32 / ((r.bottom - r.top) * h as f32);
            assert!((aspect - dw as f32 / dh as f32).abs() < 0.00001);
        }
    }
}
