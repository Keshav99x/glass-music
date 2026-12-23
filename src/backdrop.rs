//! Frosted glass behind the whole window. Windows hands over a blurred picture of the wallpaper, or
//! of whatever is behind the window; its colours are enriched and dimmed so text stays readable.
//! The desktop compositor does the work, so moving the window needs no redraw from this app.

use crate::stats::note;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use windows::core::{implement, s, w, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Color;
use windows::UI::Composition::*;

/// How the picture behind the window is treated: each colour becomes `keep * picture ^ curve + lift`.
/// A curve below 1 brings out dark wallpapers while bright ones stay dimmed enough for white text.
pub struct Look {
    pub saturation: f32,
    pub keep: [f32; 3],
    pub curve: f32,
    pub lift: f32,
}
pub const DARK: Look = Look { saturation: 1.5, keep: [0.36, 0.35, 0.38], curve: 0.65, lift: 0.02 };
/// Where the full treatment isn't possible, a plain see-through layer does the dimming: colour, then opacity.
pub const SHADE_DARK: ([u8; 3], f32) = ([16, 13, 26], 0.66);

/// Passes a result on, noting which step it came from.
pub fn step<T>(name: &str, r: Result<T>) -> Result<T> {
    match &r {
        Ok(_) => note(&format!("{name}: ok")),
        Err(e) => note(&format!("{name}: {:#010x} {}", e.code().0, e.message())),
    }
    r
}

enum P {
    F(f32),
    B(bool),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    props: Vec<P>,
    sources: Vec<IGraphicsEffectSource>,
    name: RefCell<HSTRING>,
}
fn effect(id: GUID, props: Vec<P>, sources: Vec<IGraphicsEffectSource>) -> IGraphicsEffect {
    Effect { id, props, sources, name: RefCell::new(HSTRING::new()) }.into()
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, n: &HSTRING) -> Result<()> {
        *self.name.borrow_mut() = n.clone();
        Ok(())
    }
}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.props.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.props.get(i as usize).ok_or(E_BOUNDS)? {
            P::F(v) => PropertyValue::CreateSingle(*v),
            P::B(v) => PropertyValue::CreateBoolean(*v),
        }?
        .cast()
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.sources.get(i as usize).ok_or(E_BOUNDS)?.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

/// The pictures Windows supplies are already blurred; blurring them again costs a lot of GPU time.
fn recipe(l: &Look) -> Result<IGraphicsEffect> {
    let behind: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(&HSTRING::from("behind"))?.cast()?;
    let rich = effect(CLSID_D2D1Saturation, vec![P::F(l.saturation)], vec![behind]);
    let mut tone = vec![];
    for keep in l.keep {
        tone.extend([P::F(keep), P::F(l.curve), P::F(l.lift), P::B(false)]);
    }
    // Opacity is left alone; the last switch keeps results within range.
    tone.extend([P::F(1.0), P::F(1.0), P::F(0.0), P::B(true), P::B(true)]);
    Ok(effect(CLSID_D2D1GammaTransfer, tone, vec![rich.cast()?]))
}

/// Asks Windows to supply the picture behind the window.
fn allow(hwnd: HWND) -> bool {
    unsafe {
        let on = TRUE;
        if DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&on as *const BOOL).cast(), 4).is_ok() {
            return true;
        }
        // Windows 10 has the same switch only in an older, unlisted function.
        #[repr(C)]
        struct Data {
            attribute: u32,
            data: *const [u32; 4],
            size: usize,
        }
        let Some(f) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return false };
        let set: unsafe extern "system" fn(HWND, *const Data) -> BOOL = std::mem::transmute(f);
        let policy = [5u32, 0, 0, 0];
        set(hwnd, &Data { attribute: 19, data: &policy, size: 16 }).as_bool()
    }
}

/// The compositor needs a message queue object on this thread; it must outlive every window.
pub fn prepare() -> Result<(DispatcherQueueController, Compositor)> {
    unsafe {
        let _ = step("start WinRT", RoInitialize(RO_INIT_SINGLETHREADED));
        // Looked up while running, so the app still starts on a PC that lacks this library.
        type Create = unsafe extern "system" fn(DispatcherQueueOptions, *mut *mut c_void) -> HRESULT;
        let lib = step("load coremessaging", LoadLibraryExW(w!("coremessaging.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32))?;
        let create: Create = std::mem::transmute(GetProcAddress(lib, s!("CreateDispatcherQueueController")).ok_or(E_NOTIMPL)?);
        let make = |apartment| {
            let options = DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: apartment };
            let mut q = std::ptr::null_mut();
            create(options, &mut q).ok()?;
            if q.is_null() { Err(E_POINTER.into()) } else { Ok(DispatcherQueueController::from_raw(q)) }
        };
        let q = step("message queue", make(DQTAT_COM_NONE)).or_else(|_| step("message queue, STA", make(DQTAT_COM_STA)))?;
        Ok((q, step("compositor", Compositor::new())?))
    }
}

/// What shows through the window. The numbers are the saved setting.
pub const WALLPAPER: u32 = 1;
pub const LIVE: u32 = 2;

/// Ways to make the glass, best first: the wallpaper, everything behind, and that with a plain shade.
const WAYS: usize = 3;

pub struct Backdrop {
    compositor: Compositor,
    _target: DesktopWindowTarget,
    glass: SpriteVisual,
    shade: SpriteVisual,
    content: SpriteVisual,
    /// YouTube's video goes here, above everything the app draws.
    video: ContainerVisual,
    way: Cell<usize>,
    /// Ways this PC refused.
    refused: Cell<[bool; WAYS]>,
    factory: RefCell<Option<CompositionEffectFactory>>,
}

impl Backdrop {
    pub fn new(hwnd: HWND, compositor: &Compositor) -> Result<Backdrop> {
        note(&format!("allowed by window: {}", allow(hwnd)));
        let desktop = step("desktop interop", compositor.cast::<ICompositorDesktopInterop>())?;
        let target = step("window target", unsafe { desktop.CreateDesktopWindowTarget(hwnd, false) })?;
        let full = |v: &Visual| v.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 });
        let layers = || -> Result<_> {
            let root = compositor.CreateContainerVisual()?;
            let video = compositor.CreateContainerVisual()?;
            let (glass, shade, content) = (compositor.CreateSpriteVisual()?, compositor.CreateSpriteVisual()?, compositor.CreateSpriteVisual()?);
            full(&root.cast()?)?;
            for v in [&glass, &shade, &content] {
                full(&v.cast()?)?;
                root.Children()?.InsertAtTop(v)?;
            }
            root.Children()?.InsertAtTop(&video)?;
            target.SetRoot(&root)?;
            Ok((glass, shade, content, video))
        };
        let (glass, shade, content, video) = step("layers", layers())?;
        Ok(Backdrop { compositor: compositor.clone(), _target: target, glass, shade, content, video, way: Cell::new(0), refused: Cell::new([false; WAYS]), factory: RefCell::new(None) })
    }

    pub fn video(&self) -> &ContainerVisual {
        &self.video
    }
    /// Moves the video without asking the page inside it to lay itself out again.
    pub fn place_video(&self, x: f32, y: f32, w: f32, h: f32, scale: f32) {
        let _ = self.video.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 });
        let _ = self.video.SetSize(Vector2 { X: w, Y: h });
        let _ = self.video.SetScale(Vector3 { X: scale, Y: scale, Z: 1.0 });
    }

    /// Puts the app's own drawing on top of the glass.
    pub fn attach(&self, chain: &IDXGISwapChain1) -> Result<()> {
        let interop = step("surface interop", self.compositor.cast::<ICompositorInterop>())?;
        let surface = step("surface", unsafe { interop.CreateCompositionSurfaceForSwapChain(chain) })?;
        let brush = self.compositor.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        step("content", self.content.SetBrush(&brush))
    }

    /// Shows the glass for this setting, or hides it. Falls back to other ways when one is refused.
    pub fn show(&self, what: u32) -> Result<()> {
        self.glass.SetIsVisible(false)?;
        self.shade.SetIsVisible(false)?;
        let first = match what {
            WALLPAPER => 0,
            LIVE => 1,
            _ => return Ok(()),
        };
        let mut last = E_NOTIMPL.into();
        for way in first..WAYS {
            if self.refused.get()[way] {
                continue;
            }
            match step(&format!("glass way {way}"), self.make(way)) {
                Ok(()) => {
                    self.way.set(way);
                    self.glass.SetIsVisible(true)?;
                    return self.shade.SetIsVisible(way == 2);
                }
                Err(e) => {
                    self.refuse(way);
                    last = e;
                }
            }
        }
        Err(last)
    }
    fn refuse(&self, way: usize) {
        let mut r = self.refused.get();
        r[way] = true;
        self.refused.set(r);
    }

    fn make(&self, way: usize) -> Result<()> {
        *self.factory.borrow_mut() = None;
        if way == 2 {
            let (tint, opacity) = SHADE_DARK;
            let c = Color { A: (opacity * 255.0).round() as u8, R: tint[0], G: tint[1], B: tint[2] };
            self.shade.SetBrush(&self.compositor.CreateColorBrushWithColor(c)?)?;
            return self.glass.SetBrush(&self.compositor.CreateHostBackdropBrush()?);
        }
        let behind = match way {
            0 => self.compositor.TryCreateBlurredWallpaperBackdropBrush()?,
            _ => self.compositor.CreateHostBackdropBrush()?,
        };
        let factory = self.compositor.CreateEffectFactory(&recipe(&DARK)?)?;
        // Windows may still be preparing the effect here; `settled` looks again a moment later.
        self.usable(&factory)?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&HSTRING::from("behind"), &behind)?;
        *self.factory.borrow_mut() = Some(factory);
        self.glass.SetBrush(&brush)
    }

    fn usable(&self, f: &CompositionEffectFactory) -> Result<()> {
        let s = f.LoadStatus()?;
        note(&format!("effect status {}", s.0));
        if s == CompositionEffectFactoryLoadStatus::Success || s == CompositionEffectFactoryLoadStatus::Pending {
            return Ok(());
        }
        let e = f.ExtendedError()?;
        Err(if e.is_err() { e } else { E_FAIL }.into())
    }

    /// Whether the effect turned out usable. If not, the next `show` picks another way.
    pub fn settled(&self) -> bool {
        let bad = self.factory.borrow().as_ref().is_some_and(|f| self.usable(f).is_err());
        if bad {
            self.refuse(self.way.get());
        }
        !bad
    }
}
