//! Plays what the wallpaper sounds like on the Windows default sound device.

use puwdesk::{
    audio::{Heard, RATE, Synth},
    mood::Mood,
    themes::ThemeId,
};
use std::{
    ptr::{null, null_mut},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::JoinHandle,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    Media::Audio::*,
    System::Threading::{CreateEventW, WaitForSingleObject},
};

/// About 40 ms of sound each: a click is heard at once, and a busy PC does not cause gaps.
const BLOCK: usize = 2048 * 2;
const BLOCKS: usize = 3;
/// Wait before looking for a sound device again.
const RETRY: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Wanted {
    theme: ThemeId,
    mood: Mood,
    heard: Heard,
    quit: bool,
}
impl Wanted {
    fn is_on(&self) -> bool {
        self.mood.music || self.mood.sound
    }
}
#[derive(Default)]
struct Link {
    wanted: Mutex<Wanted>,
    changed: Condvar,
}
impl Link {
    fn lock(&self) -> MutexGuard<'_, Wanted> {
        self.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The thread that plays starts with the first sound, and holds no device while all is quiet.
#[derive(Default)]
pub struct Speaker {
    link: Arc<Link>,
    thread: Option<JoinHandle<()>>,
}
impl Speaker {
    pub fn play(&mut self, theme: ThemeId, mood: Mood, heard: Heard) {
        if !mood.music && !mood.sound {
            return self.hush();
        }
        let mut wanted = self.link.lock();
        let was_on = wanted.is_on();
        wanted.theme = theme;
        wanted.mood = mood;
        wanted.heard.air = heard.air;
        if mood.sound && wanted.heard.cues.len() < 16 {
            wanted.heard.cues.extend(heard.cues);
        }
        drop(wanted);
        if !was_on {
            self.link.changed.notify_one();
        }
        if self.thread.is_none() {
            let link = self.link.clone();
            self.thread = Some(std::thread::spawn(move || run(&link)));
        }
    }
    /// Fades out and then lets go of the sound device.
    pub fn hush(&self) {
        if self.thread.is_some() {
            let mut wanted = self.link.lock();
            wanted.mood = Mood::default();
            wanted.heard.cues.clear();
        }
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        self.link.lock().quit = true;
        self.link.changed.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(link: &Link) {
    let mut synth: Option<Synth> = None;
    loop {
        let wanted = link
            .changed
            .wait_while(link.lock(), |w| !w.quit && !w.is_on())
            .unwrap_or_else(PoisonError::into_inner);
        if wanted.quit {
            return;
        }
        drop(wanted);
        if let Some(mut device) = Device::open() {
            while device.wait() {
                let (theme, mut mood, heard) = {
                    let mut wanted = link.lock();
                    if wanted.quit {
                        return;
                    }
                    let heard = Heard {
                        air: wanted.heard.air,
                        cues: std::mem::take(&mut wanted.heard.cues),
                    };
                    (wanted.theme, wanted.mood, heard)
                };
                let quiet = synth.as_ref().is_none_or(Synth::is_silent);
                if quiet && !mood.music && !mood.sound {
                    break;
                }
                if synth.as_ref().is_none_or(|s| s.theme() != theme) {
                    if quiet {
                        synth = Some(Synth::new(theme));
                    } else {
                        // The theme before this one fades out first.
                        mood = Mood::default();
                    }
                }
                let played = device.write(|block| match &mut synth {
                    Some(synth) => synth.render(mood, &heard, block),
                    None => block.fill(0),
                });
                if !played {
                    break;
                }
            }
        }
        // Reached when all is quiet, or when there is no device to play on.
        let wanted = link.lock();
        if wanted.is_on() && !wanted.quit {
            drop(link.changed.wait_timeout(wanted, RETRY));
        }
    }
}

struct Device {
    out: HWAVEOUT,
    done: HANDLE,
    blocks: [(Box<WAVEHDR>, Box<[i16]>); BLOCKS],
}
impl Device {
    fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            let done = CreateEventW(null(), 0, 0, null());
            if done.is_null() {
                return None;
            }
            let mut out: HWAVEOUT = null_mut();
            // WAVE_MAPPER follows the user when they change the default device.
            if waveOutOpen(
                &mut out,
                WAVE_MAPPER,
                &format,
                done as usize,
                0,
                CALLBACK_EVENT,
            ) != 0
            {
                CloseHandle(done);
                return None;
            }
            let blocks = std::array::from_fn(|_| {
                let mut samples = vec![0i16; BLOCK].into_boxed_slice();
                let mut header: Box<WAVEHDR> = Box::new(std::mem::zeroed());
                header.lpData = samples.as_mut_ptr().cast();
                header.dwBufferLength = (BLOCK * 2) as u32;
                (header, samples)
            });
            let mut device = Self { out, done, blocks };
            for (header, _) in &mut device.blocks {
                if waveOutPrepareHeader(out, &mut **header, HEADER) != 0 {
                    return None;
                }
            }
            Some(device)
        }
    }
    fn free(&self) -> Option<usize> {
        self.blocks.iter().position(|(header, _)| {
            // The driver clears this flag from another thread.
            let flags = unsafe { (&raw const header.dwFlags).read_volatile() };
            flags & WHDR_INQUEUE == 0
        })
    }
    /// Waits for a block to fill; false when the device stopped playing.
    fn wait(&self) -> bool {
        while self.free().is_none() {
            if unsafe { WaitForSingleObject(self.done, 2000) } != WAIT_OBJECT_0 {
                return false;
            }
        }
        true
    }
    fn write(&mut self, fill: impl FnOnce(&mut [i16])) -> bool {
        let Some(index) = self.free() else {
            return true;
        };
        let (header, samples) = &mut self.blocks[index];
        fill(samples);
        unsafe { waveOutWrite(self.out, &mut **header, HEADER) == 0 }
    }
}
const HEADER: u32 = size_of::<WAVEHDR>() as u32;
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.out);
            for (header, _) in &mut self.blocks {
                waveOutUnprepareHeader(self.out, &mut **header, HEADER);
            }
            waveOutClose(self.out);
            CloseHandle(self.done);
        }
    }
}
