//! Names and pictures of songs. Both come from YouTube's public addresses that need no key:
//! its "oembed" answer for the title and channel, and the video's own still picture.

use crate::gfx::{Color, rgb};
use crate::web::post;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::Urlmon::URLOpenBlockingStreamW;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// A boxed `Found`.
pub const WM_FOUND: u32 = WM_APP + 4;
pub const ART: (u32, u32) = (320, 180);

pub struct Found {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub art: Option<Art>,
}

pub struct Art {
    pub pixels: Vec<u8>,
    /// The picture's main colour, and a light one that goes with it.
    pub main: Color,
    pub accent: Color,
}

/// Starts the helpers; ids sent to them, with whether the name is wanted too, come back as `WM_FOUND`.
pub fn start(hwnd: HWND) -> Sender<(String, bool)> {
    let (tx, rx) = channel::<(String, bool)>();
    let rx = Arc::new(Mutex::new(rx));
    let to = hwnd.0 as isize;
    for _ in 0..4 {
        let rx = rx.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            loop {
                let next = rx.lock().unwrap().recv();
                let Ok((id, name)) = next else { return };
                let about = if !name { None } else { get(&format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}")).ok() };
                let about = about.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let (title, artist) = tidy(&field(&about, "title"), &field(&about, "author_name"));
                let art = get(&format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")).ok().and_then(|b| unsafe { picture(&b) }.ok()).map(paint);
                post(HWND(to as _), WM_FOUND, Found { id, title, artist, art });
            }
        });
    }
    tx
}

fn get(url: &str) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut buf = [0u8; 16384];
    unsafe {
        let mut s: Option<IStream> = None;
        URLOpenBlockingStreamW(None, &HSTRING::from(url), &mut s, 0, None)?;
        let s = s.ok_or(E_FAIL)?;
        loop {
            let mut n = 0;
            let r = s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n));
            r.ok()?;
            if n == 0 || out.len() > 4_000_000 {
                return Ok(out);
            }
            out.extend(&buf[..n as usize]);
        }
    }
}

/// Reads one text value out of a flat JSON answer.
fn field(json: &str, name: &str) -> String {
    let Some(at) = json.find(&format!("\"{name}\"")) else { return String::new() };
    let rest = json[at + name.len() + 2..].trim_start_matches([' ', ':']);
    let Some(rest) = rest.strip_prefix('"') else { return String::new() };
    let mut units: Vec<u16> = vec![];
    let mut it = rest.chars();
    while let Some(c) = it.next() {
        let mut b = [0; 2];
        match c {
            '"' => break,
            '\\' => match it.next() {
                Some('u') => units.extend(u16::from_str_radix(&it.by_ref().take(4).collect::<String>(), 16)),
                Some('n' | 't' | 'r') => units.push(32),
                Some(c) => units.extend(c.encode_utf16(&mut b).iter()),
                None => break,
            },
            c => units.extend(c.encode_utf16(&mut b).iter()),
        }
    }
    String::from_utf16_lossy(&units)
}

/// "Artist - Song (Official Video) | Label" is more than a list needs.
pub fn tidy(title: &str, channel: &str) -> (String, String) {
    const NOISE: [&str; 9] = ["official", "video", "lyric", "audio", "visuali", "4k", "hd", "full song", "teaser"];
    let mut t = String::new();
    let mut rest = title;
    while let Some(a) = rest.find(['(', '[']) {
        let Some(b) = rest[a..].find([')', ']']) else { break };
        t += &rest[..a];
        let part = &rest[a..=a + b];
        if !NOISE.iter().any(|n| part.to_lowercase().contains(n)) {
            t += part;
        }
        rest = &rest[a + b + 1..];
    }
    t += rest;
    // Labels write the song first, then "|" and everything about the film.
    let first = t.split(['|', '｜']).map(str::trim).find(|p| !p.is_empty()).unwrap_or("").to_string();
    let first = first.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut song = first.trim_matches([' ', '-', ':', '–', ',']).to_string();
    for (n, plain) in [(" - Full Video", ""), (" Full Video", ""), (" Official Video", ""), (" Official Music Video", ""), ("Full Video: ", ""), ("Lyrical: ", ""), ("LYRICAL: ", "")] {
        song = song.replace(n, plain);
    }
    let artist = channel.trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string();
    (if song.is_empty() { title.trim().to_string() } else { song }, artist)
}

unsafe fn picture(bytes: &[u8]) -> Result<Vec<u8>> {
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let s = SHCreateMemStream(Some(bytes)).ok_or(E_OUTOFMEMORY)?;
    let f = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let scaled = wic.CreateBitmapScaler()?;
    scaled.Initialize(&f, ART.0, ART.1, WICBitmapInterpolationModeFant)?;
    let c = wic.CreateFormatConverter()?;
    c.Initialize(&scaled, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u8; (ART.0 * ART.1 * 4) as usize];
    c.CopyPixels(std::ptr::null(), ART.0 * 4, &mut px)?;
    Ok(px)
}

/// Finds the colours. Pixels vote for their hue, strong colours louder than grey ones.
pub fn paint(pixels: Vec<u8>) -> Art {
    let mut votes = [[0.0f32; 4]; 24];
    let mut grey = [0.0f32; 4];
    for p in pixels.chunks(4).step_by(7) {
        let c = [p[2], p[1], p[0]].map(|v| v as f32 / 255.0);
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = hi - lo;
        for i in 0..3 {
            grey[i] += c[i];
        }
        grey[3] += 1.0;
        if d < 0.08 || hi < 0.12 {
            continue;
        }
        let h = if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
        let v = &mut votes[(h * 4.0) as usize % 24];
        let weight = d * d;
        for i in 0..3 {
            v[i] += c[i] * weight;
        }
        v[3] += weight;
    }
    let of = |i: usize| (0..4).map(|k| votes[(i + 23) % 24][k] * 0.5 + votes[i][k] + votes[(i + 1) % 24][k] * 0.5).collect::<Vec<_>>();
    let best = (0..24).map(of).max_by(|a, b| a[3].total_cmp(&b[3])).unwrap();
    let sum = if best[3] > grey[3] * 0.004 { best } else { grey.to_vec() };
    let c: [f32; 3] = std::array::from_fn(|i| sum[i] / sum[3].max(0.001));
    let lum = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    // Middle brightness for tinting, light enough for small text for the accent.
    let k = (0.36 / lum(&c).max(0.05)).clamp(0.5, 1.8);
    let main = c.map(|v| (v * k).min(1.0));
    let hi = c[0].max(c[1]).max(c[2]).max(0.01);
    let mut accent = c.map(|v| v / hi);
    while lum(&accent) < 0.66 {
        accent = accent.map(|v| v + (1.0 - v) * 0.08);
    }
    let full = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
    Art { pixels, main: full(main), accent: full(accent) }
}

pub const MAIN: Color = rgb(0x7a5aa0);
pub const ACCENT: Color = rgb(0xffb7a0);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_answer() {
        let j = r#"{"title":"Caf\u00e9 \"Live\" \ud83c\udfb5","author_name":"A \/ B","type":"video"}"#;
        assert_eq!(field(j, "title"), "Café \"Live\" 🎵");
        assert_eq!(field(j, "author_name"), "A / B");
        assert_eq!(field(j, "none"), "");
    }
    #[test]
    fn tidies_titles() {
        assert_eq!(tidy("Someone - Song (Official Video)", "SomeoneVEVO"), ("Someone - Song".into(), "Someone".into()));
        assert_eq!(tidy("Tere Bina (Full Video) | Film | Label", "Label"), ("Tere Bina".into(), "Label".into()));
        assert_eq!(tidy("Song (feat. Friend) [4K]", "X - Topic"), ("Song (feat. Friend)".into(), "X".into()));
        assert_eq!(tidy("(Official Video)", "X").0, "(Official Video)");
    }
    #[test]
    fn finds_colours() {
        let blue = |n: usize| [200u8, 60, 20, 255].repeat(n);
        let a = paint([blue(4000), [128u8, 128, 128, 255].repeat(20000)].concat());
        assert!(a.main[2] > a.main[0] && a.accent[2] > a.accent[0], "{:?}", a.main);
        let g = paint([90u8, 90, 90, 255].repeat(1000));
        assert!(g.accent[0] > 0.6);
    }
}
