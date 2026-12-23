//! The box with YouTube's own player. The page in it is one small file from this program, shown under
//! the app's own address so YouTube knows which app is asking. Everything else in the window is ours.

use crate::stats::note;
use std::os::windows::ffi::OsStrExt;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{s, w, Interface, Result, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;

/// The web view is ready: a boxed `Web`.
pub const WM_WEB: u32 = WM_APP + 1;
/// A line from the player page: a boxed `String`.
pub const WM_SAID: u32 = WM_APP + 2;
/// The web view can't be used: a boxed `String` saying why.
pub const WM_FAULT: u32 = WM_APP + 3;
/// Separates the values of a line; no song title contains it.
pub const CUT: char = '\u{1f}';

const HOME: PCWSTR = w!("https://com.keshav99x.glassmusic/");
const PAGE: &[u8] = include_bytes!("page.html");
const LOADER: &[u8] = include_bytes!("../res/WebView2Loader.dll");

pub fn post<T>(hwnd: HWND, msg: u32, what: T) {
    let p = Box::into_raw(Box::new(what));
    if unsafe { PostMessageW(hwnd, msg, WPARAM(0), LPARAM(p as isize)) }.is_err() {
        // SAFETY: the message wasn't queued, so nobody else has this pointer.
        drop(unsafe { Box::from_raw(p) });
    }
}

fn fault(hwnd: HWND, what: &str, e: &windows::core::Error) {
    note(&format!("{what}: {:#010x} {}", e.code().0, e.message()));
    post(hwnd, WM_FAULT, format!("{what} ({:#010x})", e.code().0));
}

pub struct Web {
    comp: ICoreWebView2CompositionController,
    ctl: ICoreWebView2Controller,
    core: ICoreWebView2,
    /// The process that plays the sound, for the visualiser.
    pub pid: u32,
}

impl Web {
    /// Asks Windows for a web view. The answer arrives later as `WM_WEB` or `WM_FAULT`.
    pub fn start(hwnd: HWND) {
        if let Err(e) = unsafe { create(hwnd) } {
            fault(hwnd, "Windows' web view didn't start", &e);
        }
    }

    pub fn attach(&self, hwnd: HWND, at: &ContainerVisual, scale: f64) -> Result<()> {
        unsafe {
            self.comp.SetRootVisualTarget(at)?;
            let c3: ICoreWebView2Controller3 = self.ctl.cast()?;
            c3.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
            c3.SetShouldDetectMonitorScaleChanges(false)?;
            c3.SetRasterizationScale(scale)?;
            let s = self.core.Settings()?;
            s.SetAreDevToolsEnabled(false)?;
            s.SetIsStatusBarEnabled(false)?;
            s.SetIsZoomControlEnabled(false)?;

            // Our page is answered from memory; nothing is looked up on the network for it.
            let env = self.core.cast::<ICoreWebView2_2>()?.Environment()?;
            let mut t = Default::default();
            self.core.AddWebResourceRequestedFilter(&HSTRING::from(format!("{}*", HOME.to_string()?)), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            self.core.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                    let Some(a) = a else { return Ok(()) };
                    let page = SHCreateMemStream(Some(PAGE));
                    let r = env.CreateWebResourceResponse(page.as_ref(), 200, w!("OK"), w!("Content-Type: text/html; charset=utf-8\r\nReferrer-Policy: strict-origin-when-cross-origin"))?;
                    a.SetResponse(&r)
                })),
                &mut t,
            )?;
            self.core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                    let mut p = PWSTR::null();
                    if let Some(a) = a {
                        a.TryGetWebMessageAsString(&mut p)?;
                        post(hwnd, WM_SAID, take_pwstr(p));
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            // YouTube's own links, such as the title in the video, open in the normal browser.
            self.core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let mut p = PWSTR::null();
                        a.Uri(&mut p)?;
                        let to = take_pwstr(p);
                        a.SetHandled(true)?;
                        if to.starts_with("https://") {
                            ShellExecuteW(hwnd, w!("open"), &HSTRING::from(to), None, None, SW_SHOWNORMAL);
                        }
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            self.core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                    let mut kind = Default::default();
                    if let Some(a) = a {
                        a.ProcessFailedKind(&mut kind)?;
                    }
                    note(&format!("web view process failed: {}", kind.0));
                    post(hwnd, WM_SAID, format!("crash{CUT}{}", kind.0));
                    Ok(())
                })),
                &mut t,
            )?;
            self.core.Navigate(HOME)
        }
    }

    /// Signs the player out by dropping this app's own cookies, together with the library.
    /// The normal browser isn't touched.
    pub fn forget(&self) {
        let _ = unsafe { self.core.cast::<ICoreWebView2_2>().and_then(|c| c.CookieManager()).and_then(|m| m.DeleteAllCookies()) };
    }
    pub fn reload(&self) {
        let _ = unsafe { self.core.Navigate(HOME) };
    }
    pub fn tell(&self, line: &str) {
        let _ = unsafe { self.core.PostWebMessageAsString(&HSTRING::from(line)) };
    }
    /// Where the video sits in the window, in pixels.
    pub fn bounds(&self, r: RECT) {
        let _ = unsafe { self.ctl.SetBounds(r) };
    }
    pub fn scale(&self, k: f64) {
        if let Ok(c) = self.ctl.cast::<ICoreWebView2Controller3>() {
            let _ = unsafe { c.SetRasterizationScale(k) };
        }
    }
    pub fn visible(&self, on: bool) {
        let _ = unsafe { self.ctl.SetIsVisible(on) };
    }
    pub fn moved(&self) {
        let _ = unsafe { self.ctl.NotifyParentWindowPositionChanged() };
    }
    /// Passes a mouse message on to the video. The keyboard stays with the app. `x` and `y` count from its corner.
    pub fn mouse(&self, msg: u32, wp: WPARAM, x: i32, y: i32) {
        let data = if msg == WM_MOUSEWHEEL { (wp.0 >> 16) as i16 as i32 as u32 } else { 0 };
        unsafe {
            let _ = self.comp.SendMouseInput(COREWEBVIEW2_MOUSE_EVENT_KIND(msg as i32), COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS((wp.0 & 0xffff) as i32), data, POINT { x, y });
        }
    }
    pub fn cursor(&self) -> Option<HCURSOR> {
        let mut c = HCURSOR::default();
        unsafe { self.comp.Cursor(&mut c) }.ok()?;
        Some(c)
    }
    pub fn close(&self) {
        let _ = unsafe { self.ctl.Close() };
    }
}

unsafe fn create(hwnd: HWND) -> Result<()> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(E_FAIL)?).join("GlassMusic");
    std::fs::create_dir_all(&dir)?;
    let dll = dir.join("WebView2Loader.dll");
    if std::fs::read(&dll).ok().as_deref() != Some(LOADER) {
        std::fs::write(&dll, LOADER)?;
    }
    let wide = |p: &std::path::Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let lib = LoadLibraryW(PCWSTR(wide(&dll).as_ptr()))?;
    type Create = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut std::ffi::c_void, *mut std::ffi::c_void) -> HRESULT;
    let make: Create = std::mem::transmute(GetProcAddress(lib, s!("CreateCoreWebView2EnvironmentWithOptions")).ok_or(E_NOTIMPL)?);

    // A song starts from a click in our own controls, which the page itself can't see as a click.
    let options = CoreWebView2EnvironmentOptions::default();
    options.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required".into());
    // Otherwise YouTube's player inside our page may not learn who is signed in, and so about Premium.
    options.set_enable_tracking_prevention(false);
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |code, env| {
        let next = || -> Result<()> {
            code?;
            let env = env.ok_or(E_POINTER)?;
            let mut v = PWSTR::null();
            if env.BrowserVersionString(&mut v).is_ok() {
                note(&format!("web view {}", take_pwstr(v)));
            }
            env.cast::<ICoreWebView2Environment3>()?.CreateCoreWebView2CompositionController(
                hwnd,
                &CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |code, comp| {
                    let web = || -> Result<Web> {
                        code?;
                        let comp = comp.ok_or(E_POINTER)?;
                        let ctl: ICoreWebView2Controller = comp.cast()?;
                        let core = ctl.CoreWebView2()?;
                        let mut pid = 0;
                        core.BrowserProcessId(&mut pid)?;
                        Ok(Web { comp, ctl, core, pid })
                    };
                    match web() {
                        Ok(web) => post(hwnd, WM_WEB, web),
                        Err(e) => fault(hwnd, "The video box didn't open", &e),
                    }
                    Ok(())
                })),
            )
        };
        if let Err(e) = next() {
            fault(hwnd, "Windows' web view didn't start", &e);
        }
        Ok(())
    }));
    make(PCWSTR::null(), PCWSTR(wide(&dir.join("web")).as_ptr()), options.as_raw(), done.as_raw()).ok()
}
