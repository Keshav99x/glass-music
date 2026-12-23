//! Direct2D drawing: device set-up, text, shapes, pictures and icons.

use crate::backdrop::{step, Backdrop};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use windows::core::{w, Interface, Result, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub type Color = [f32; 4];

pub const fn rgb(h: u32) -> Color {
    rgba(h, 1.0)
}
pub const fn rgba(h: u32, a: f32) -> Color {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a]
}
pub fn alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], (c[3] * a).min(1.0)]
}
fn d2(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn inset(&self, dx: f32, dy: f32) -> R {
        r(self.x + dx, self.y + dy, self.w - 2.0 * dx, self.h - 2.0 * dy)
    }
    /// The part of `o` that lies inside this one.
    pub fn cut(&self, o: R) -> R {
        let (x, y) = (o.x.max(self.x), o.y.max(self.y));
        r(x, y, (o.x + o.w).min(self.x + self.w) - x, (o.y + o.h).min(self.y + self.h) - y)
    }
    fn d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}
fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Body,
    Bold,
    Big,
    Title,
    Huge,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Right,
}

/// One stroke of a 20x20 line icon.
pub enum S {
    L(&'static [f32]),
    C(f32, f32, f32),
    B(&'static [f32]),
    Box(f32, f32, f32, f32, f32),
    /// A filled shape with straight sides.
    Fill(&'static [f32]),
    /// A closed outline of curves; the flag says whether it is filled.
    Curve(&'static [f32], bool),
}

struct Target {
    chain: IDXGISwapChain1,
    bitmap: Option<ID2D1Bitmap1>,
}

/// What the app draws on.
pub enum Ground<'a> {
    /// The live blur.
    Glass(&'a Backdrop),
    Solid,
}

pub struct Gfx {
    factory: ID2D1Factory1,
    dw: IDWriteFactory,
    dc: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    target: Target,
    fonts: HashMap<Font, IDWriteTextFormat>,
    tabular: IDWriteTypography,
    layouts: HashMap<u64, (IDWriteTextLayout, u32)>,
    frame: u32,
    icons: HashMap<usize, ID2D1Bitmap1>,
    pub transparent: bool,
    scale: f32,
    size: (u32, u32),
    origin: (f32, f32),
}

impl Gfx {
    pub fn new(hwnd: HWND, size: (u32, u32), scale: f32, ground: Ground) -> Result<Gfx> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            // Prefer the low-power graphics chip: this app needs very little, and it keeps a gaming GPU asleep.
            let adapter: Option<IDXGIAdapter> = CreateDXGIFactory1::<IDXGIFactory6>()
                .and_then(|f| f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER))
                .ok();
            let make = |a: Option<&IDXGIAdapter>, t: D3D_DRIVER_TYPE| {
                let mut d: Option<ID3D11Device> = None;
                D3D11CreateDevice(
                    a,
                    t,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d),
                    None,
                    None,
                )
                .map(|_| d.unwrap())
            };
            let d3d = match &adapter {
                Some(a) => make(Some(a), D3D_DRIVER_TYPE_UNKNOWN),
                None => Err(E_FAIL.into()),
            }
            .or_else(|_| make(None, D3D_DRIVER_TYPE_HARDWARE))
            .or_else(|_| make(None, D3D_DRIVER_TYPE_WARP))?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            if let Ok(d) = dxgi.cast::<IDXGIDevice1>() {
                let _ = d.SetMaximumFrameLatency(1);
            }
            let dc = factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_DIPS);

            let dxf: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let mut desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0.max(1),
                Height: size.1.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let chain = match &ground {
                Ground::Glass(b) => {
                    let chain = step("swap chain", dxf.CreateSwapChainForComposition(&dxgi, &desc, None))?;
                    b.attach(&chain)?;
                    chain
                }
                Ground::Solid => {
                    desc.AlphaMode = DXGI_ALPHA_MODE_IGNORE;
                    desc.Scaling = DXGI_SCALING_NONE;
                    dxf.CreateSwapChainForHwnd(&d3d, hwnd, &desc, None, None)?
                }
            };

            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;

            let mut fonts_col = None;
            dw.GetSystemFontCollection(&mut fonts_col, false)?;
            let col = fonts_col.unwrap();
            let family = ["Segoe UI Variable Text", "Segoe UI", "Inter", "Open Sans"]
                .into_iter()
                .map(HSTRING::from)
                .find(|f| {
                    let (mut i, mut yes) = (0, FALSE);
                    col.FindFamilyName(f, &mut i, &mut yes).is_ok() && yes.as_bool()
                })
                .unwrap_or_else(|| HSTRING::from("Tahoma"));
            let mut fonts = HashMap::new();
            for (f, weight, size, line) in [
                (Font::Body, DWRITE_FONT_WEIGHT_NORMAL, 14.0, 20.0),
                (Font::Bold, DWRITE_FONT_WEIGHT_SEMI_BOLD, 14.0, 20.0),
                (Font::Big, DWRITE_FONT_WEIGHT_SEMI_BOLD, 18.0, 24.0),
                (Font::Title, DWRITE_FONT_WEIGHT_SEMI_BOLD, 20.0, 28.0),
                (Font::Huge, DWRITE_FONT_WEIGHT_SEMI_BOLD, 28.0, 36.0),
            ] {
                let t = dw.CreateTextFormat(&family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
                t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                t.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, line * 0.77)?;
                let sign = dw.CreateEllipsisTrimmingSign(&t)?;
                t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &sign)?;
                fonts.insert(f, t);
            }
            // Every digit gets the same width, so changing numbers never jiggle.
            let tabular = dw.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;

            let brush = dc.CreateSolidColorBrush(&d2([0.0; 4]), None)?;
            let mut g = Gfx {
                factory,
                dw,
                dc,
                brush,
                round: round.into(),
                target: Target { chain, bitmap: None },
                fonts,
                tabular,
                layouts: HashMap::new(),
                frame: 0,
                icons: HashMap::new(),
                transparent: !matches!(ground, Ground::Solid),
                scale,
                size,
                origin: (0.0, 0.0),
            };
            // One frame waits at most, so a click shows on the very next one.
            if let Ok(d) = g.target.chain.GetDevice::<IDXGIDevice1>() {
                let _ = d.SetMaximumFrameLatency(1);
            }
            g.bind()?;
            Ok(g)
        }
    }

    fn bind(&mut self) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = self.target.chain.GetBuffer(0)?;
            let props = self.props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, if self.transparent { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE });
            let b = self.dc.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.dc.SetTarget(&b);
            self.dc.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            // ClearType needs an opaque surface; greyscale looks right on every surface and while moving.
            self.dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.target.bitmap = Some(b);
        }
        Ok(())
    }

    fn props(&self, options: D2D1_BITMAP_OPTIONS, a: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
        D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: a },
            dpiX: 96.0 * self.scale,
            dpiY: 96.0 * self.scale,
            bitmapOptions: options,
            ..Default::default()
        }
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) -> Result<()> {
        if (w, h) == self.size && scale == self.scale || w == 0 || h == 0 {
            return Ok(());
        }
        if scale != self.scale {
            self.layouts.clear();
        }
        self.size = (w, h);
        self.scale = scale;
        unsafe {
            self.dc.SetTarget(None);
            self.target.bitmap = None;
            self.target.chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
        }
        self.bind()
    }

    pub fn begin(&mut self, clear: Color) {
        self.frame += 1;
        self.origin = (0.0, 0.0);
        unsafe {
            self.dc.BeginDraw();
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.Clear(Some(&d2(clear)));
        }
        #[cfg(feature = "preview")]
        if let Some(px) = std::env::var_os("BACKDROP").and_then(|f| std::fs::read(f).ok()).filter(|p| p.len() == 265 * 180 * 4) {
            let mut p = self.props(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_IGNORE);
            (p.dpiX, p.dpiY) = (96.0, 96.0);
            if let Ok(b) = unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: 265, height: 180 }, Some(px.as_ptr().cast()), 265 * 4, &p) } {
                unsafe { self.dc.DrawBitmap(&b, Some(&r(0.0, 0.0, self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale).d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
            }
        }
    }

    /// Finishes the frame. `wait` is how many screen refreshes it stays up, which paces animations.
    pub fn end(&mut self, wait: u32) -> Result<()> {
        unsafe {
            self.dc.EndDraw(None, None)?;
            self.target.chain.Present(wait, DXGI_PRESENT(0)).ok()?;
        }
        if self.frame % 128 == 0 {
            let f = self.frame;
            self.layouts.retain(|_, l| f - l.1 < 128);
        }
        Ok(())
    }

    pub fn shift(&mut self, x: f32, y: f32) {
        self.origin = (x, y);
        self.place(1.0, 0.0, 0.0);
    }
    /// Scales what follows around a point, on top of the current shift.
    pub fn place(&mut self, s: f32, cx: f32, cy: f32) {
        let m = Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: self.origin.0 + cx * (1.0 - s), M32: self.origin.1 + cy * (1.0 - s) };
        unsafe { self.dc.SetTransform(&m) };
    }
    pub fn clip(&self, a: R) {
        unsafe { self.dc.PushAxisAlignedClip(&a.d(), D2D1_ANTIALIAS_MODE_ALIASED) };
    }
    pub fn unclip(&self) {
        unsafe { self.dc.PopAxisAlignedClip() };
    }

    fn ink(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&d2(c)) };
        &self.brush
    }
    pub fn rect(&self, a: R, c: Color) {
        unsafe { self.dc.FillRectangle(&a.d(), self.ink(c)) };
    }
    pub fn rrect(&self, a: R, rad: f32, c: Color) {
        unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d(), radiusX: rad, radiusY: rad }, self.ink(c)) };
    }
    pub fn outline(&self, a: R, rad: f32, c: Color, width: f32) {
        let a = a.inset(width / 2.0, width / 2.0);
        unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d(), radiusX: rad, radiusY: rad }, self.ink(c), width, None) };
    }
    /// A pane of glass: lighter at one end than the other, with a bright edge.
    pub fn glass(&self, a: R, rad: f32, top: Color, low: Color, edge: Color) {
        // Thin bands instead of a gradient brush: Wine draws see-through gradients as solid ones.
        let n = (a.h / 4.0).clamp(2.0, 14.0) as usize;
        let edge_y = |i: usize| (a.y + a.h * i as f32 / n as f32).round();
        for i in 0..n {
            let k = i as f32 / (n - 1) as f32;
            let (y0, y1) = (if i == 0 { a.y } else { edge_y(i) }, if i + 1 == n { a.y + a.h } else { edge_y(i + 1) });
            self.clip(r(a.x, y0, a.w, y1 - y0));
            self.rrect(a, rad, std::array::from_fn(|c| top[c] + (low[c] - top[c]) * k));
            self.unclip();
        }
        self.outline(a, rad, edge, 1.0);
    }
    /// Everything until `unfade` is drawn at this opacity.
    pub fn fade(&self, opacity: f32) {
        let p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
            maskTransform: Matrix3x2::identity(),
            opacity,
            ..Default::default()
        };
        unsafe { self.dc.PushLayer(&p, None) };
    }
    pub fn unfade(&self) {
        unsafe { self.dc.PopLayer() };
    }

    pub fn icon(&self, strokes: &[S], x: f32, y: f32, size: f32, c: Color) {
        let k = size / 20.0;
        let p = |a: f32, b: f32| pt(x + a * k, y + b * k);
        let width = 1.5 * k;
        for s in strokes {
            unsafe {
                match s {
                    S::L(v) => {
                        for q in v.chunks(2).collect::<Vec<_>>().windows(2) {
                            self.dc.DrawLine(p(q[0][0], q[0][1]), p(q[1][0], q[1][1]), self.ink(c), width, &self.round);
                        }
                    }
                    S::C(cx, cy, cr) => self.dc.DrawEllipse(&D2D1_ELLIPSE { point: p(*cx, *cy), radiusX: cr * k, radiusY: cr * k }, self.ink(c), width, None),
                    S::Box(a, b, w, h, rad) => {
                        let q = r(x + a * k, y + b * k, w * k, h * k);
                        self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d(), radiusX: rad * k, radiusY: rad * k }, self.ink(c), width, None)
                    }
                    S::Fill(v) => {
                        let _ = self.path(true, |g| {
                            g.BeginFigure(p(v[0], v[1]), D2D1_FIGURE_BEGIN_FILLED);
                            v[2..].chunks(2).for_each(|q| g.AddLine(p(q[0], q[1])));
                            g.EndFigure(D2D1_FIGURE_END_CLOSED);
                        }, c, 0.0);
                    }
                    S::Curve(v, fill) => {
                        for pass in [true, false] {
                            if pass && !fill {
                                continue;
                            }
                            let _ = self.path(pass, |g| {
                                g.BeginFigure(p(v[0], v[1]), if pass { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                                for q in v[2..].chunks(6) {
                                    g.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(q[0], q[1]), point2: p(q[2], q[3]), point3: p(q[4], q[5]) });
                                }
                                g.EndFigure(D2D1_FIGURE_END_CLOSED);
                            }, c, width);
                        }
                    }
                    S::B(v) => {
                        let _ = self.path(false, |g| {
                            g.BeginFigure(p(v[0], v[1]), D2D1_FIGURE_BEGIN_HOLLOW);
                            for q in v[2..].chunks(6) {
                                g.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(q[0], q[1]), point2: p(q[2], q[3]), point3: p(q[4], q[5]) });
                            }
                            g.EndFigure(D2D1_FIGURE_END_OPEN);
                        }, c, width);
                    }
                }
            }
        }
    }

    unsafe fn path(&self, fill: bool, f: impl FnOnce(&ID2D1GeometrySink), c: Color, width: f32) -> Result<()> {
        let g = self.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        f(&s);
        s.Close()?;
        if fill {
            self.dc.FillGeometry(&g, self.ink(c), None);
        } else {
            self.dc.DrawGeometry(&g, self.ink(c), width, &self.round);
        }
        Ok(())
    }

    /// Fills under a smooth curve through `tops`, spread over the width of `a`. Each value is a height.
    pub fn wave(&self, a: R, tops: &[f32], c: Color) {
        let n = tops.len();
        if n < 3 {
            return;
        }
        let at = |i: usize| pt(a.x + a.w * i as f32 / (n - 1) as f32, a.y + a.h - tops[i].min(a.h));
        let _ = unsafe {
            self.path(true, |g| {
                g.BeginFigure(pt(a.x, a.y + a.h), D2D1_FIGURE_BEGIN_FILLED);
                g.AddLine(at(0));
                for i in 0..n - 1 {
                    let (p, q) = (at(i), at(i + 1));
                    let mid = (p.x + q.x) / 2.0;
                    g.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(mid, p.y), point2: pt(mid, q.y), point3: q });
                }
                g.AddLine(pt(a.x + a.w, a.y + a.h));
                g.EndFigure(D2D1_FIGURE_END_CLOSED);
            }, c, 0.0)
        };
    }
    pub fn ring(&self, x: f32, y: f32, rad: f32, c: Color, width: f32) {
        unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.ink(c), width, None) };
    }
    pub fn disc(&self, x: f32, y: f32, rad: f32, c: Color) {
        unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.ink(c)) };
    }
    /// Half a ring that fades towards its ends, opening down (`dir` -1) or up (1).
    pub fn arc(&self, x: f32, y: f32, rad: f32, dir: f32, c: Color, width: f32) {
        let n = 18;
        let at = |i: usize| (i as f32 / n as f32 * std::f32::consts::PI).sin_cos();
        for i in 0..n {
            let ((s0, c0), (s1, c1)) = (at(i), at(i + 1));
            let k = ((s0 + s1) / 2.0 - 0.15).max(0.0) / 0.85;
            unsafe { self.dc.DrawLine(pt(x - c0 * rad, y + dir * s0 * rad), pt(x - c1 * rad, y + dir * s1 * rad), self.ink(alpha(c, k)), width, None) };
        }
    }
    /// Keeps what follows inside a rounded box, until `unfade`.
    pub fn within(&self, a: R, rad: f32) {
        let mask = unsafe { self.factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: a.d(), radiusX: rad, radiusY: rad }) };
        let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: a.d(), maskTransform: Matrix3x2::identity(), opacity: 1.0, ..Default::default() };
        p.geometricMask = std::mem::ManuallyDrop::new(mask.ok().and_then(|m| m.cast().ok()));
        unsafe { self.dc.PushLayer(&p, None) };
        // The layer keeps its own hold on the shape.
        drop(std::mem::ManuallyDrop::into_inner(p.geometricMask));
    }
    /// Soft light around a rounded box, strongest at its edge.
    pub fn glow(&self, a: R, rad: f32, reach: f32, c: Color) {
        let n = (reach / 2.0) as usize;
        for i in 0..n {
            let k = 1.0 - i as f32 / n as f32;
            let d = i as f32 * 2.0;
            self.outline(a.inset(-d - 2.0, -d - 2.0), rad + d + 2.0, alpha(c, k * k), 2.0);
        }
    }

    fn layout(&mut self, s: &str, f: Font, width: f32) -> Option<IDWriteTextLayout> {
        let mut h = DefaultHasher::new();
        (s, f, width.to_bits()).hash(&mut h);
        let key = h.finish();
        let now = self.frame;
        if let Some(l) = self.layouts.get_mut(&key) {
            l.1 = now;
            return Some(l.0.clone());
        }
        let text: Vec<u16> = s.encode_utf16().collect();
        let l = unsafe {
            let l = self.dw.CreateTextLayout(&text, &self.fonts[&f], width.max(0.0), 40.0).ok()?;
            let _ = l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 });
            l
        };
        self.layouts.insert(key, (l.clone(), now));
        Some(l)
    }
    pub fn width(&mut self, s: &str, f: Font) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(l) = self.layout(s, f, 4000.0) {
            let _ = unsafe { l.GetMetrics(&mut m) };
        }
        m.widthIncludingTrailingWhitespace
    }
    /// One line of text, vertically centred in `a`, cut with an ellipsis if it does not fit.
    pub fn text(&mut self, s: &str, f: Font, a: R, al: Align, c: Color) {
        let Some(l) = self.layout(s, f, a.w) else { return };
        let mut m = DWRITE_TEXT_METRICS::default();
        let mut x = a.x;
        if al != Align::Left {
            let _ = unsafe { l.GetMetrics(&mut m) };
            x += (a.w - m.width).max(0.0);
        }
        // Whole pixels keep the letters crisp.
        let snap = |v: f32| (v * self.scale).round() / self.scale;
        unsafe { self.dc.DrawTextLayout(pt(snap(x), snap(a.y + a.h / 2.0 - 20.0)), &l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_CLIP) };
    }

    /// Lets go of an uploaded picture.
    pub fn forget(&mut self, key: usize) {
        self.icons.remove(&key);
    }
    /// The middle of a picture as a round disc, turned by `angle`.
    #[allow(clippy::too_many_arguments)]
    pub fn record(&mut self, key: usize, px: &[u8], size: (u32, u32), x: f32, y: f32, rad: f32, angle: f32) {
        let k = rad * 2.0 / size.1 as f32;
        let (s, c) = angle.sin_cos();
        let (hw, hh) = (size.0 as f32 / 2.0, size.1 as f32 / 2.0);
        let m = Matrix3x2 { M11: c * k, M12: s * k, M21: -s * k, M22: c * k, M31: x - (hw * c - hh * s) * k, M32: y - (hw * s + hh * c) * k };
        if let Some(brush) = self.picture(key, px, size, m) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, &brush) };
        }
    }
    /// Draws a picture filling `a`, with round corners. The pixels are uploaded once per key.
    pub fn image(&mut self, key: usize, px: &[u8], size: (u32, u32), a: R, rad: f32) {
        let m = Matrix3x2 { M11: a.w / size.0 as f32, M12: 0.0, M21: 0.0, M22: a.h / size.1 as f32, M31: a.x, M32: a.y };
        if let Some(brush) = self.picture(key, px, size, m) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d(), radiusX: rad, radiusY: rad }, &brush) };
        }
    }
    /// The middle of a wide picture, filling a square. That is where an album's cover sits.
    pub fn square(&mut self, key: usize, px: &[u8], size: (u32, u32), a: R, rad: f32) {
        let k = a.h / size.1 as f32;
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: a.x - (size.0 as f32 * k - a.w) / 2.0, M32: a.y };
        if let Some(brush) = self.picture(key, px, size, m) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d(), radiusX: rad, radiusY: rad }, &brush) };
        }
    }
    fn picture(&mut self, key: usize, px: &[u8], size: (u32, u32), transform: Matrix3x2) -> Option<ID2D1BitmapBrush1> {
        if !self.icons.contains_key(&key) {
            let mut p = self.props(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_PREMULTIPLIED);
            (p.dpiX, p.dpiY) = (96.0, 96.0);
            if let Ok(b) = unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: size.0, height: size.1 }, Some(px.as_ptr().cast()), size.0 * 4, &p) } {
                self.icons.insert(key, b);
            }
        }
        unsafe {
            self.dc.CreateBitmapBrush(
                self.icons.get(&key)?,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR }),
                Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform }),
            )
        }
        .ok()
    }
}
