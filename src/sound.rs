//! Listens to what the video box is playing, and only that, for the light visualiser.
//! Nothing is recorded: each short stretch of sound becomes 40 levels and is thrown away.

use crate::stats::note;
use std::f32::consts::PI;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{implement, Interface, Result, HRESULT, PROPVARIANT};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;

pub const BANDS: usize = 40;
const RATE: u32 = 48_000;
const N: usize = 2048;
/// How often the levels are worked out, in samples: about 60 times a second.
const HOP: usize = 800;

static LEVELS: Mutex<[f32; BANDS]> = Mutex::new([0.0; BANDS]);
/// Each start or stop counts up, which ends the listener before it.
static TURN: AtomicU32 = AtomicU32::new(0);

pub fn levels() -> [f32; BANDS] {
    *LEVELS.lock().unwrap()
}

pub fn stop() {
    TURN.fetch_add(1, Relaxed);
    *LEVELS.lock().unwrap() = [0.0; BANDS];
}

pub fn start(pid: u32) {
    stop();
    let turn = TURN.load(Relaxed);
    std::thread::spawn(move || match unsafe { listen(pid, turn) } {
        Ok(()) => note("sound: stopped listening"),
        Err(e) => note(&format!("sound: {:#010x} {}", e.code().0, e.message())),
    });
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(HANDLE);
impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Option<&IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        unsafe { SetEvent(self.0) }
    }
}

/// A PROPVARIANT that points at a block of bytes, laid out as Windows expects it.
#[repr(C)]
struct Blob {
    kind: u16,
    pad: [u16; 3],
    size: u32,
    data: *const u8,
}

unsafe fn listen(pid: u32, turn: u32) -> Result<()> {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    let params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE },
        },
    };
    const { assert!(std::mem::size_of::<Blob>() == std::mem::size_of::<PROPVARIANT>()) };
    let blob = Blob { kind: 65, pad: [0; 3], size: std::mem::size_of_val(&params) as u32, data: (&params as *const AUDIOCLIENT_ACTIVATION_PARAMS).cast() };
    // SAFETY: same size and layout, checked above. It borrows `params`, so it must never be cleared.
    let blob: ManuallyDrop<PROPVARIANT> = ManuallyDrop::new(std::mem::transmute(blob));

    let ready = CreateEventW(None, false, false, None)?;
    let handler: IActivateAudioInterfaceCompletionHandler = Ready(ready).into();
    let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*blob), &handler)?;
    if WaitForSingleObject(ready, 5000) != WAIT_OBJECT_0 {
        return Err(E_FAIL.into());
    }
    let (mut code, mut found) = (HRESULT(0), None);
    op.GetActivateResult(&mut code, &mut found)?;
    code.ok()?;
    let client: IAudioClient = found.ok_or(E_POINTER)?.cast()?;
    let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
    client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 200_000, 0, &format, None)?;
    let more = CreateEventW(None, false, false, None)?;
    client.SetEventHandle(more)?;
    let capture: IAudioCaptureClient = client.GetService()?;
    client.Start()?;
    note("sound: listening to the video box");

    let mut ear = Ear::new();
    let mut heard = false;
    while TURN.load(Relaxed) == turn {
        if WaitForSingleObject(more, 200) != WAIT_OBJECT_0 {
            ear.push(&[0.0; HOP]);
        }
        while capture.GetNextPacketSize()? > 0 {
            let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            capture.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
            let mono: Vec<f32> = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                vec![0.0; n as usize]
            } else {
                std::slice::from_raw_parts(data as *const i16, n as usize * 2).chunks(2).map(|s| (s[0] as f32 + s[1] as f32) / 65536.0).collect()
            };
            capture.ReleaseBuffer(n)?;
            ear.push(&mono);
        }
        let now = ear.bands;
        if !heard && now.iter().any(|v| *v > 0.2) {
            heard = true;
            note("sound: real levels are arriving");
        }
        if TURN.load(Relaxed) == turn {
            *LEVELS.lock().unwrap() = now;
        }
    }
    client.Stop()
}

/// Turns sound into levels.
struct Ear {
    ring: Vec<f32>,
    at: usize,
    since: usize,
    window: Vec<f32>,
    /// The loudest band lately. Levels are relative to it, so the volume slider doesn't dim the light.
    peak: f32,
    bands: [f32; BANDS],
}

impl Ear {
    fn new() -> Ear {
        Ear { ring: vec![0.0; N], at: 0, since: 0, window: (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect(), peak: 0.0, bands: [0.0; BANDS] }
    }
    fn push(&mut self, s: &[f32]) {
        for v in s {
            self.ring[self.at] = *v;
            self.at = (self.at + 1) % N;
            self.since += 1;
            if self.since == HOP {
                self.since = 0;
                self.measure();
            }
        }
    }
    fn measure(&mut self) {
        let mut re: Vec<f32> = (0..N).map(|i| self.ring[(self.at + i) % N] * self.window[i]).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        let bin = |hz: f32| hz * N as f32 / RATE as f32;
        let edge = |i: usize| 45.0 * (11_000.0f32 / 45.0).powf(i as f32 / BANDS as f32);
        let mut raw = [0.0f32; BANDS];
        for (i, out) in raw.iter_mut().enumerate() {
            let a = bin(edge(i)).round().max(1.0) as usize;
            let b = (bin(edge(i + 1)).round() as usize).max(a + 1);
            let power = (a..b).map(|k| re[k] * re[k] + im[k] * im[k]).fold(0.0f32, f32::max);
            // High notes carry far less energy; lift them so the whole width moves.
            *out = power.sqrt() * (edge(i) / 200.0).max(0.6).powf(0.55);
        }
        let top = raw.iter().fold(0.0f32, |a, b| a.max(*b));
        self.peak = (self.peak * 0.997).max(top);
        for (out, v) in self.bands.iter_mut().zip(raw) {
            *out = if self.peak > 0.02 { (v / self.peak).powf(0.75) } else { 0.0 };
        }
    }
}

/// In-place fast Fourier transform; the length is a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-2.0 * PI / len as f32).sin_cos();
        for i in (0..n).step_by(len) {
            let (mut c, mut s) = (1.0f32, 0.0f32);
            for k in i..i + len / 2 {
                let m = k + len / 2;
                let (x, y) = (re[m] * c - im[m] * s, re[m] * s + im[m] * c);
                (re[m], im[m]) = (re[k] - x, im[k] - y);
                (re[k], im[k]) = (re[k] + x, im[k] + y);
                (c, s) = (c * wc - s * ws, c * ws + s * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, loud: f32) -> [f32; BANDS] {
        let mut e = Ear::new();
        e.push(&(0..RATE as usize / 4).map(|i| (2.0 * PI * hz * i as f32 / RATE as f32).sin() * loud).collect::<Vec<_>>());
        e.bands
    }
    fn top(b: &[f32; BANDS]) -> usize {
        (0..BANDS).max_by(|a, c| b[*a].total_cmp(&b[*c])).unwrap()
    }
    #[test]
    fn low_notes_left_high_notes_right() {
        let at: Vec<usize> = [80.0, 400.0, 2000.0, 9000.0].map(|h| top(&tone(h, 0.5))).to_vec();
        assert!(at.windows(2).all(|p| p[0] < p[1]), "{at:?}");
    }
    #[test]
    fn volume_does_not_change_the_light() {
        let (a, b) = (tone(400.0, 0.8), tone(400.0, 0.1));
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 0.02));
    }
    #[test]
    fn silence_is_dark() {
        assert!(tone(400.0, 0.0).iter().all(|v| *v == 0.0));
    }
}
