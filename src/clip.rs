//! The clipboard, and the time zone.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

/// Unicode text, as Windows numbers it.
const TEXT: u32 = 13;

pub fn put(hwnd: HWND, s: &str) {
    let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) {
            let p = GlobalLock(m) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                let _ = GlobalUnlock(m);
            }
            // Windows owns the memory from here on, unless it refuses it.
            if p.is_null() || SetClipboardData(TEXT, HANDLE(m.0)).is_err() {
                let _ = GlobalFree(m);
            }
        }
        let _ = CloseClipboard();
    }
}
pub fn get(hwnd: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(hwnd).ok()?;
        let read = || {
            let m = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() {
                return None;
            }
            let w = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
            let s = String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())]);
            let _ = GlobalUnlock(m);
            Some(s)
        };
        let s = read();
        let _ = CloseClipboard();
        s
    }
}
/// How many seconds the clock on the wall is ahead of universal time.
pub fn zone() -> i64 {
    let mut z = TIME_ZONE_INFORMATION::default();
    let kind = unsafe { GetTimeZoneInformation(&mut z) };
    let more = if kind == 2 { z.DaylightBias } else { z.StandardBias };
    -((z.Bias + if kind == 0 { 0 } else { more }) as i64) * 60
}
