#![windows_subsystem = "windows"]

mod account;
mod app;
mod backdrop;
mod clip;
mod gfx;
mod history;
mod motion;
mod songs;
mod sound;
mod stats;
mod taste;
mod web;

use account::{Ask, News};
use app::{App, Id, LEAST};
use gfx::{Gfx, Ground, R};
use stats::note;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::Instant;
use web::Web;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Looks at the glass again shortly after it was set up.
const SETTLE: usize = 1;
/// Lets the page catch up with a new size even if it never says so.
const FIT: usize = 2;
/// Steps of the self-test.
const TOUR: usize = 3;
/// Another start of this program asks the open window to come to the front.
const WM_SHOW: u32 = WM_APP + 9;
const CLASS: PCWSTR = w!("GlassMusic");
/// The user's Google Takeout export has been read: a boxed result.
const WM_IMPORTED: u32 = WM_APP + 10;
const WM_PICK: u32 = WM_APP + 11;

struct Window {
    app: App,
    gfx: Option<Gfx>,
    glass: Option<backdrop::Backdrop>,
    web: Option<Web>,
    wanted: Sender<(String, bool)>,
    library: Sender<Ask>,
    scale: f32,
    /// Screen refreshes per frame while only the visualiser moves, about 60 frames a second.
    calm: u32,
    tracking: bool,
    /// Whether the window is being moved or resized by hand.
    moving: bool,
    /// Whether the mouse was last over the video.
    on_video: bool,
    /// The size the page has been given, the size it has really drawn, and when it was given.
    given: RECT,
    drawn: (i32, i32),
    since: Instant,
    /// The music was stopped because the window was hidden, so it goes on when it's back.
    hushed: bool,
    /// Seconds into the self-test.
    /// The first half of a letter that Windows sends in two.
    half: Option<u16>,
    toured: u32,
    before_tour: u32,
}

fn read(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut n)) }.is_ok().then_some(v)
}

impl Window {
    fn system(&mut self) {
        let mut on = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        self.app.motion = on.as_bool();
    }

    fn backdrop(&mut self, hwnd: HWND) {
        unsafe {
            let dark = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const BOOL).cast(), 4);
            // Keeps the window's shadow although it has no title bar.
            let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
            SetTimer(hwnd, SETTLE, 1500, None);
        }
        let allowed = read(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency")) != Some(0);
        self.app.glass = self.glass.as_ref().is_some_and(|b| b.show(if allowed { backdrop::WALLPAPER } else { 0 }).is_ok() && allowed);
        self.calm = refresh(hwnd);
    }

    fn paint(&mut self, hwnd: HWND) {
        let mut rc = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut rc) };
        let (w, h) = (rc.right as u32, rc.bottom as u32);
        if w == 0 || h == 0 || unsafe { IsIconic(hwnd) }.as_bool() {
            return;
        }
        if self.gfx.is_none() {
            let ground = self.glass.as_ref().map_or(Ground::Solid, Ground::Glass);
            self.gfx = backdrop::step("drawing", Gfx::new(hwnd, (w, h), self.scale, ground)).ok();
        }
        // Without a graphics device the next message tries again.
        let Some(g) = &mut self.gfx else { return };
        (self.app.w, self.app.h) = (w as f32 / self.scale, h as f32 / self.scale);
        self.app.maximized = unsafe { IsZoomed(hwnd) }.as_bool();
        if self.app.lights && !cfg!(feature = "preview") {
            self.app.levels = sound::levels();
        }
        stats::FRAMES.fetch_add(1, Relaxed);
        let ok = g.resize(w, h, self.scale).is_ok() && {
            self.app.draw(g);
            g.end(if self.app.calm { self.calm } else { 1 }).is_ok()
        };
        if !ok {
            // The graphics driver was reset or replaced: start over on the next frame.
            self.gfx = None;
            unsafe { let _ = InvalidateRect(hwnd, None, false); };
        }
        self.video(hwnd);
        let view = match self.app.page {
            app::Page::Now => 1,
            _ => 0,
        };
        stats::VIEW.store(view, Relaxed);
    }

    /// Puts the video where the app wants it. The page is given its final size once; while it glides
    /// there, its picture is only scaled, so the page is not laid out again on every frame.
    fn video(&mut self, hwnd: HWND) {
        let (Some(web), Some(b)) = (&self.web, &self.glass) else { return };
        let px = |a: R| {
            let f = |v: f32| (v * self.scale).round() as i32;
            RECT { left: f(a.x), top: f(a.y), right: f(a.x + a.w), bottom: f(a.y + a.h) }
        };
        let rest = px(self.app.video_rest());
        if rest != self.given {
            if (rest.right - rest.left, rest.bottom - rest.top) != (self.given.right - self.given.left, self.given.bottom - self.given.top) {
                self.since = Instant::now();
                unsafe { SetTimer(hwnd, FIT, 500, None) };
            }
            self.given = rest;
            web.bounds(rest);
        }
        let full = (rest.right - rest.left, rest.bottom - rest.top);
        if self.drawn.0 == 0 || !self.app.ready || self.since.elapsed().as_millis() > 480 {
            self.drawn = full;
        }
        let now = px(self.app.video);
        let k = (now.right - now.left) as f32 / self.drawn.0 as f32;
        b.place_video(now.left as f32, now.top as f32, self.drawn.0 as f32, self.drawn.1 as f32, k);
    }

    /// Does what the last event asked for.
    fn effects(&mut self, hwnd: HWND) {
        for id in self.app.wanted.drain(..) {
            let _ = self.wanted.send(id);
        }
        for ask in self.app.asks.drain(..) {
            // The preview shows made-up lists and never asks Google.
            if cfg!(feature = "preview") {
                continue;
            }
            if matches!(ask, Ask::Connect) {
                account::cancel();
            }
            let _ = self.library.send(ask);
        }
        // The self-test's plays aren't the user's.
        if std::mem::take(&mut self.app.dirty) && !std::env::args().any(|a| a == "--tour") {
            history::save(&self.app.saved());
        }
        if let (Some(web), true) = (&self.web, self.app.ready) {
            self.app.say.drain(..).for_each(|l| if l == "forget" { web.forget() } else { web.tell(&l) });
        }
        stats::PLAYING.store(self.app.playing, Relaxed);
        stats::LIGHTS.store(self.app.lights, Relaxed);
        let fx = std::mem::take(&mut self.app.fx);
        if let Some(on) = fx.lights {
            match &self.web {
                Some(web) if on => sound::start(web.pid),
                _ => sound::stop(),
            }
        }
        unsafe {
            if fx.minimize {
                let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
            }
            if fx.maximize {
                let c = if IsZoomed(hwnd).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
            }
            if let (Some(what), Some(web)) = (fx.browse, &self.web) {
                web.browse(hwnd, &what, self.scale);
            }
            if let Some(t) = fx.copy {
                clip::put(hwnd, &t);
            }
            if fx.paste {
                clip::get(hwnd).unwrap_or_default().chars().filter(|c| !c.is_control()).for_each(|c| self.app.text(c));
            }
            if fx.import {
                let _ = PostMessageW(hwnd, WM_PICK, WPARAM(0), LPARAM(0));
            }
            if fx.close {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

/// `--tour`: plays the first song very quietly and spends a while in each situation, so the report
/// has numbers for all of them, then closes. `--tour <video id>` tries the queue with that song instead.
unsafe fn tour(hwnd: HWND, win: *mut Window) {
    let w = &mut *win;
    w.toured += 1;
    // Nothing to measure until the chart is there; give up after a minute.
    if w.toured == 1 && !w.app.has_songs() {
        w.toured = 0;
        w.before_tour += 1;
        if w.before_tour > 60 {
            note("tour: no songs arrived");
            w.toured = 82;
        }
        return;
    }
    if std::env::args().any(|a| a == "search") && w.toured > 1 {
        w.app.try_search(w.toured);
        if w.toured == 14 {
            Web::try_click();
        }
        w.app.fx.close = w.toured == 46;
        return w.effects(hwnd);
    }
    if let (Some(id), 2..) = (std::env::args().skip_while(|a| a != "--tour").nth(1).filter(|a| a.len() == 11), w.toured) {
        w.app.try_song(&id, w.toured);
        w.app.fx.close = w.toured == 38;
        return w.effects(hwnd);
    }
    match w.toured {
        1 => w.app.quiet(0.04),
        2 => w.app.click(Id::Play, None),
        18 => w.app.click(Id::Lights, None),
        34 => w.app.go(app::Page::Now),
        48 => w.app.go(app::Page::Home),
        62 => {
            w.app.click(Id::Lights, None);
            w.app.pause();
        }
        83 => (*win).app.fx.close = true,
        _ => return,
    }
    note(&format!("tour: second {}", (*win).toured));
    (*win).effects(hwnd);
}

/// Refreshes per frame that come closest to 60 frames a second on this window's screen.
fn refresh(hwnd: HWND) -> u32 {
    unsafe {
        let dc = GetDC(hwnd);
        let hz = GetDeviceCaps(dc, VREFRESH);
        ReleaseDC(hwnd, dc);
        note(&format!("screen {hz} Hz"));
        ((hz as f32 / 60.0).round() as u32).clamp(1, 4)
    }
}

fn xy(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Window;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    // SAFETY: only this thread touches the window state. Some calls below re-enter this
    // function, so nothing borrowed from inside `win` is kept across them.
    let win = &mut *ptr;
    let done = LRESULT(0);
    let at = |l: LPARAM| {
        let (x, y) = xy(l);
        (x as f32 / (*ptr).scale, y as f32 / (*ptr).scale)
    };
    let inside = |l: LPARAM| {
        let (x, y) = xy(l);
        let mut p = POINT { x, y };
        let _ = ScreenToClient(hwnd, &mut p);
        p
    };
    match msg {
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            win.paint(hwnd);
            // While the window is being dragged, Windows runs its own message loop instead of ours.
            if win.app.animating && win.moving {
                let _ = InvalidateRect(hwnd, None, false);
            }
            return done;
        }
        WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
            win.moving = msg == WM_ENTERSIZEMOVE;
            let _ = InvalidateRect(hwnd, None, false);
            return done;
        }
        WM_ERASEBKGND => return LRESULT(1),
        web::WM_WEB => {
            let web = *Box::from_raw(lp.0 as *mut Web);
            match &win.glass {
                Some(b) => match backdrop::step("video box", web.attach(hwnd, b.video(), win.scale as f64)) {
                    Ok(()) => {
                        win.given = RECT::default();
                        win.web = Some(web);
                    }
                    Err(e) => win.app.trouble(format!("The video box didn't open ({:#010x})", e.code().0)),
                },
                None => win.app.trouble("This PC can't show the video box inside the glass window".into()),
            }
            win.effects(hwnd);
            return done;
        }
        web::WM_FAULT => {
            win.app.trouble(*Box::from_raw(lp.0 as *mut String));
            win.effects(hwnd);
            return done;
        }
        web::WM_SAID => {
            let said = *Box::from_raw(lp.0 as *mut String);
            let mut p = said.split(web::CUT);
            match p.next() {
                Some("size") => {
                    let mut n = || p.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                    let (w, h) = (n(), n());
                    let full = (win.given.right - win.given.left, win.given.bottom - win.given.top);
                    win.drawn = if (w - full.0).abs() < 3 && (h - full.1).abs() < 3 { full } else { (w.max(1), h.max(1)) };
                }
                Some("crash") => match p.next() {
                    Some("0") => {
                        win.web = None;
                        win.app.heard(&said);
                        Web::start(hwnd);
                    }
                    Some("1" | "3") => {
                        win.app.heard(&said);
                        if let Some(w) = &win.web {
                            w.reload();
                        }
                    }
                    _ => {}
                },
                _ => {
                    if !said.starts_with("time") {
                        note(&said.replace(web::CUT, " | ").chars().take(160).collect::<String>());
                    }
                    win.app.heard(&said);
                }
            }
            win.effects(hwnd);
            return done;
        }
        songs::WM_FOUND => {
            win.app.found(*Box::from_raw(lp.0 as *mut songs::Found));
            win.effects(hwnd);
            return done;
        }
        WM_SHOW => {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            return done;
        }
        account::WM_NEWS => {
            let news = *Box::from_raw(lp.0 as *mut News);
            // Back from the browser: come to the front again.
            if matches!(news, News::Lists(_)) && win.app.waiting() {
                let _ = SetForegroundWindow(hwnd);
            }
            win.app.news(news);
            win.effects(hwnd);
            return done;
        }
        WM_PICK => {
            // The dialog runs its own message loop, which enters this function again.
            if let Some(p) = history::pick(hwnd) {
                (*ptr).app.trouble("Reading your history".into());
                let to = hwnd.0 as isize;
                std::thread::spawn(move || web::post(HWND(to as _), WM_IMPORTED, history::import(&p)));
            }
            (*ptr).effects(hwnd);
            return done;
        }
        WM_IMPORTED => {
            win.app.imported(*Box::from_raw(lp.0 as *mut std::result::Result<history::Export, &'static str>));
            win.effects(hwnd);
            return done;
        }
        // Another window comes to the front, or Windows is closing: a good moment to save.
        WM_ACTIVATE | WM_ENDSESSION if wp.0 & 0xffff == (msg == WM_ENDSESSION) as usize => {
            if !std::env::args().any(|a| a == "--tour") && !cfg!(feature = "preview") {
                win.app.keep(false);
            }
        }
        WM_ACTIVATE => {
            win.app.back();
            win.effects(hwnd);
        }
        WM_TIMER => {
            if wp.0 == TOUR {
                tour(hwnd, ptr);
                return done;
            }
            let _ = KillTimer(hwnd, wp.0);
            if wp.0 == SETTLE && win.glass.as_ref().is_some_and(|b| !b.settled()) {
                win.backdrop(hwnd);
            }
            let _ = InvalidateRect(hwnd, None, false);
            return done;
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP if !win.app.held() && win.app.over_video(at(lp).0, at(lp).1) => {
            let (x, y) = xy(lp);
            if msg == WM_MOUSEMOVE && !win.on_video {
                win.app.mouse_move(-1.0, -1.0);
                let _ = InvalidateRect(hwnd, None, false);
            }
            if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN {
                win.app.unmenu();
                win.app.typing = false;
                let _ = InvalidateRect(hwnd, None, false);
            }
            win.on_video = true;
            track(hwnd, win);
            if let Some(w) = &win.web {
                w.mouse(msg, wp, x - win.given.left, y - win.given.top);
            }
            return done;
        }
        WM_MOUSEMOVE => {
            track(hwnd, win);
            if std::mem::take(&mut win.on_video) {
                if let Some(w) = &win.web {
                    w.mouse(WM_MOUSELEAVE, WPARAM(0), 0, 0);
                }
            }
            let (x, y) = at(lp);
            if win.app.mouse_move(x, y) {
                win.effects(hwnd);
            }
            return done;
        }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
            win.tracking = false;
            if std::mem::take(&mut win.on_video) {
                if let Some(w) = &win.web {
                    w.mouse(WM_MOUSELEAVE, WPARAM(0), 0, 0);
                }
            }
            if !win.app.held() {
                win.app.mouse_move(-1.0, -1.0);
            }
            let _ = InvalidateRect(hwnd, None, false);
            return done;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(hwnd);
            let (x, y) = at(lp);
            win.app.mouse_down(x, y);
            win.effects(hwnd);
            return done;
        }
        WM_LBUTTONUP => {
            let (x, y) = at(lp);
            win.app.mouse_up(x, y);
            win.effects(hwnd);
            let _ = ReleaseCapture();
            return done;
        }
        WM_RBUTTONUP => {
            let (x, y) = at(lp);
            win.app.right_click(x, y);
            win.effects(hwnd);
            return done;
        }
        WM_CHAR if win.app.typing => {
            // Letters beyond the first 65,536 arrive in two halves.
            let u = wp.0 as u16;
            if let Some(Ok(c)) = char::decode_utf16(win.half.take().into_iter().chain([u])).next() {
                win.app.text(c);
            } else if (0xd800..0xdc00).contains(&u) {
                win.half = Some(u);
            }
            win.effects(hwnd);
            return done;
        }
        WM_CAPTURECHANGED => {
            win.app.cancel();
            let _ = InvalidateRect(hwnd, None, false);
            return done;
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let p = inside(lp);
            let n = (wp.0 >> 16) as i16 as f32 / 120.0;
            let sideways = msg == WM_MOUSEHWHEEL || GetKeyState(VK_SHIFT.0 as i32) < 0;
            win.app.wheel(p.x as f32 / win.scale, p.y as f32 / win.scale, if msg == WM_MOUSEHWHEEL { n } else { -n }, sideways);
            win.effects(hwnd);
            return done;
        }
        WM_KEYDOWN => {
            if win.app.key(wp.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0) {
                win.effects(hwnd);
                return done;
            }
        }
        WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => {
            let c = if win.app.dragging() {
                LoadCursorW(None, IDC_SIZEALL).ok()
            } else if win.on_video {
                win.web.as_ref().and_then(|w| w.cursor())
            } else {
                None
            };
            SetCursor(c.or(LoadCursorW(None, IDC_ARROW).ok()).unwrap_or_default());
            return LRESULT(1);
        }
        // The whole window is ours to draw; keep Windows' own invisible resize edges at the sides.
        WM_NCCALCSIZE if wp.0 != 0 => {
            let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
            let top = p.rgrc[0].top;
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            p.rgrc[0].top = top;
            if IsZoomed(hwnd).as_bool() {
                let dpi = GetDpiForWindow(hwnd);
                p.rgrc[0].top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            }
            return r;
        }
        WM_NCHITTEST => {
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            if r.0 != HTCLIENT as isize {
                return r;
            }
            let win = &*ptr;
            let p = inside(lp);
            let (x, y) = (p.x as f32 / win.scale, p.y as f32 / win.scale);
            let video = win.app.over_video(x, y);
            if y < 6.0 && !IsZoomed(hwnd).as_bool() {
                return LRESULT(HTTOP as isize);
            }
            return LRESULT(match win.app.hit(x, y) {
                Id::Maximize => HTMAXBUTTON, // lets Windows 11 show its snap layouts
                Id::None if !video && y < 52.0 => HTCAPTION,
                _ => HTCLIENT,
            } as isize);
        }
        WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK if wp.0 == HTMAXBUTTON as usize => {
            let p = inside(lp);
            let (x, y) = (p.x as f32 / win.scale, p.y as f32 / win.scale);
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            match msg {
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => win.app.mouse_down(x, y),
                WM_NCLBUTTONUP => win.app.mouse_up(x, y),
                _ => {
                    win.app.mouse_move(x, y);
                }
            }
            win.effects(hwnd);
            return done;
        }
        WM_GETMINMAXINFO => {
            let m = &mut *(lp.0 as *mut MINMAXINFO);
            m.ptMinTrackSize = POINT { x: ((LEAST.0 + 16.0) * win.scale) as i32, y: ((LEAST.1 + 8.0) * win.scale) as i32 };
            return done;
        }
        WM_DPICHANGED => {
            win.scale = (wp.0 & 0xffff) as f32 / 96.0;
            if let Some(w) = &win.web {
                w.scale(win.scale as f64);
            }
            win.backdrop(hwnd);
            let r = *(lp.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return done;
        }
        WM_MOVE => {
            if let Some(w) = &win.web {
                w.moved();
            }
            return done;
        }
        WM_SIZE => {
            // Nothing plays where nobody can see it.
            let hidden = wp.0 == SIZE_MINIMIZED as usize;
            if hidden {
                win.hushed |= win.app.playing;
                win.app.pause();
                win.effects(hwnd);
                stats::VIEW.store(2, Relaxed);
            }
            if let Some(w) = &win.web {
                w.visible(!hidden);
            }
            if !hidden && std::mem::take(&mut win.hushed) && !win.app.playing {
                win.app.click(Id::Play, None);
                win.effects(hwnd);
            }
            let _ = InvalidateRect(hwnd, None, false);
            return done;
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            win.system();
            win.backdrop(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
        WM_DESTROY => {
            sound::stop();
            account::cancel();
            if !std::env::args().any(|a| a == "--tour") && !cfg!(feature = "preview") {
                win.app.keep(true);
                history::save(&win.app.saved());
            }
            if let Some(w) = win.web.take() {
                w.close();
            }
            PostQuitMessage(0);
            return done;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Asks to be told when the mouse leaves the window.
unsafe fn track(hwnd: HWND, win: &mut Window) {
    if !win.tracking {
        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        win.tracking = TrackMouseEvent(&mut t).is_ok();
    }
}

fn main() -> Result<()> {
    unsafe {
        if let Ok(open) = FindWindowW(CLASS, None) {
            let _ = SetForegroundWindow(open);
            let _ = PostMessageW(open, WM_SHOW, WPARAM(0), LPARAM(0));
            return Ok(());
        }
        stats::start();
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(inst, PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let composition = backdrop::prepare();
        let hwnd = CreateWindowExW(
            if composition.is_ok() { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) },
            CLASS,
            w!("Glass Music"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1200,
            800,
            None,
            None,
            inst,
            None,
        )?;
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let glass = composition.as_ref().ok().and_then(|c| backdrop::Backdrop::new(hwnd, &c.1).ok());
        let mut app = App::new();
        if !cfg!(feature = "preview") {
            app.zone = clip::zone();
            app.keyed = account::keyed();
            app.restore(history::load(), taste::Taste::load());
        }
        let win = Window { app, gfx: None, glass, web: None, wanted: songs::start(hwnd), library: account::start(hwnd), scale, calm: 1, tracking: false, moving: false, on_video: false, given: RECT::default(), drawn: (0, 0), since: Instant::now(), hushed: false, half: None, toured: 0, before_tour: 0 };
        let win = Box::into_raw(Box::new(win));
        (*win).system();
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, win as isize);
        (*win).backdrop(hwnd);
        let size = (1200.0, 800.0);
        #[cfg(feature = "preview")]
        let size = std::env::var("SIZE").ok().and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)))).unwrap_or(size);
        // Never larger than the screen it opens on.
        let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
        let (sw, sh) = (m.rcWork.right - m.rcWork.left, m.rcWork.bottom - m.rcWork.top);
        let (w, h) = (((size.0 * scale) as i32).min(sw), ((size.1 * scale) as i32).min(sh));
        let _ = SetWindowPos(hwnd, None, m.rcWork.left + (sw - w) / 2, m.rcWork.top + (sh - h) / 2, w, h, SWP_NOZORDER | SWP_FRAMECHANGED);
        #[cfg(feature = "preview")]
        {
            (*win).app.sample();
            match std::env::var("PAGE").as_deref() {
                Ok("now") => (*win).app.go(app::Page::Now),
                Ok("you") => (*win).app.go(app::Page::You),
                Ok("list") => (*win).app.go(app::Page::List(1)),
                Ok("add") => {
                    (*win).app.go(app::Page::List(1));
                    (*win).app.click(Id::Add(4), None);
                }
                Ok("history") => (*win).app.go(app::Page::Past),
                Ok("search") => {
                    (*win).app.click(Id::Find, None);
                    "sen".chars().for_each(|c| (*win).app.text(c));
                }
                _ => {}
            }
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        if cfg!(feature = "preview") {
            (*win).effects(hwnd);
        } else {
            Web::start(hwnd);
            (*win).effects(hwnd);
        }
        if std::env::args().any(|a| a == "--tour") {
            SetTimer(hwnd, TOUR, 1000, None);
        }
        let mut m = MSG::default();
        loop {
            // Everything that has happened comes first, then the next frame; without movement it sleeps.
            let moving = (*win).app.animating && !IsIconic(hwnd).as_bool();
            if moving {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                (*win).paint(hwnd);
                if (*win).gfx.is_none() {
                    (*win).app.animating = false;
                }
            } else {
                if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                    break;
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    Ok(())
}
