//! What was played, and what was liked, in this app. Google gives apps no listening history, so older
//! plays come from the file the user downloads at Google Takeout.

use crate::account::{downloads, folder, Track};
use crate::songs::tidy;
use crate::taste::Play;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};

pub const MOST: usize = 5000;

#[derive(Default, PartialEq, Debug)]
pub struct Saved {
    /// Newest first, each song once. The names are empty for songs played here; they are looked up.
    pub plays: Vec<Track>,
    pub likes: Vec<String>,
    /// Liked on YouTube but taken out here.
    pub unliked: Vec<String>,
    /// Liked on YouTube when last read; read again at every start.
    pub loved: Vec<String>,
    pub volume: Option<f32>,
    /// The playlists made here: name for the app, title, songs.
    pub lists: Vec<(String, String, Vec<String>)>,
    /// Every play with its time in seconds since 1970, newest first.
    pub log: Vec<(String, i64)>,
}

/// What is in the user's export.
#[derive(Default, PartialEq, Debug)]
pub struct Export {
    /// Newest first, each song once.
    pub songs: Vec<Track>,
    /// Every single play.
    pub plays: Vec<Play>,
}

fn file() -> Option<PathBuf> {
    Some(folder()?.join("library.json"))
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}
fn read(s: &str) -> Saved {
    let v: Value = serde_json::from_str(s).unwrap_or_default();
    let ids = |k: &str| v[k].as_array().into_iter().flatten().map(text).collect();
    Saved {
        plays: v["plays"].as_array().into_iter().flatten().map(|p| Track { id: text(&p[0]), title: text(&p[1]), artist: text(&p[2]) }).filter(|t| !t.id.is_empty()).collect(),
        likes: ids("likes"),
        unliked: ids("unliked"),
        loved: ids("loved"),
        lists: v["lists"].as_array().into_iter().flatten().map(|l| (text(&l[0]), text(&l[1]), l[2].as_array().into_iter().flatten().map(text).collect())).filter(|l| !l.0.is_empty()).collect(),
        log: v["log"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_i64()?))).collect(),
        volume: v["volume"].as_f64().map(|v| (v as f32).clamp(0.0, 1.0)),
    }
}
fn write(s: &Saved) -> String {
    json!({
        "plays": s.plays.iter().take(MOST).map(|t| json!([t.id, t.title, t.artist])).collect::<Vec<_>>(),
        "likes": s.likes, "unliked": s.unliked, "loved": s.loved, "volume": s.volume, "lists": s.lists,
        "log": s.log.iter().take(MOST).map(|(i, t)| json!([i, t])).collect::<Vec<_>>(),
    })
    .to_string()
}
pub fn load() -> Saved {
    let Some((f, s)) = file().and_then(|f| Some((f.clone(), std::fs::read_to_string(f).ok()?))) else { return Saved::default() };
    // A damaged file is put aside, because the next save would replace it, playlists and all.
    if serde_json::from_str::<Value>(&s).is_err() {
        let _ = std::fs::rename(&f, f.with_extension("damaged"));
    }
    read(&s)
}
/// Writes beside the old file first, so a crash never leaves half a library.
pub fn save(s: &Saved) {
    if let Some(f) = file() {
        let new = f.with_extension("new");
        if std::fs::write(&new, write(s)).is_ok() {
            let _ = std::fs::rename(new, f);
        }
    }
}

/// Seconds since 1970 for a time such as `2026-01-02T03:04:05.678Z`.
fn seconds(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // Days since 1970, with years that begin in March.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some(days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}
/// Reads Google's history file. Its newest entry comes first.
pub fn takeout(s: &str) -> Option<Export> {
    let v: Value = serde_json::from_str(s).ok()?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Export::default();
    let mut after = i64::MAX;
    for e in v.as_array()? {
        let at = e["time"].as_str().and_then(seconds);
        let gap = after.saturating_sub(at.unwrap_or(0));
        after = at.unwrap_or(after);
        let url = e["titleUrl"].as_str().unwrap_or("");
        let music = e["header"].as_str() == Some("YouTube Music") || url.contains("music.youtube.com");
        let Some(id) = url.split_once("v=").and_then(|u| u.1.get(..11)).filter(|_| music) else { continue };
        let title = text(&e["title"]);
        let title = title.strip_prefix("Watched ").unwrap_or(&title);
        // A song that was removed has only its address left as its name.
        if title.starts_with("http") {
            continue;
        }
        if let Some(at) = at {
            out.plays.push(Play { id: id.into(), at, skipped: (0..30).contains(&gap) });
        }
        if out.songs.len() < MOST && seen.insert(id.to_string()) {
            let (title, artist) = tidy(title, e["subtitles"][0]["name"].as_str().unwrap_or(""));
            out.songs.push(Track { id: id.into(), title, artist });
        }
    }
    Some(out)
}

pub fn import(path: &Path) -> Result<Export, &'static str> {
    let bad = "That file couldn't be read";
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return takeout(&std::fs::read_to_string(path).or(Err(bad))?).ok_or("That isn't Google's history file. Its name is watch-history.json");
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).or(Err(bad))?).or(Err(bad))?;
    let mut html = false;
    for i in 0..z.len() {
        let mut f = z.by_index(i).or(Err(bad))?;
        let name = f.name().to_lowercase();
        html |= name.ends_with("watch-history.html");
        // Folder and file names are in the user's language, so look at what is inside.
        if name.ends_with(".json") && f.size() < 400_000_000 {
            let mut s = String::new();
            if f.read_to_string(&mut s).is_ok() && s.contains("\"titleUrl\"") && s.contains("watch?v") {
                if let Some(t) = takeout(&s).filter(|t| !t.songs.is_empty()) {
                    return Ok(t);
                }
            }
        }
    }
    Err(if html { "That export has the history as HTML. Choose JSON for history in Google Takeout" } else { "No YouTube Music history in that export" })
}

/// Lets the user pick the export. None if they change their mind.
pub fn pick(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetTitle(w!("Choose your Google Takeout export")).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Google Takeout export"), pszSpec: w!("*.zip;*.json") }]).ok()?;
        if let Some(p) = downloads() {
            if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p.as_os_str()), None) {
                let _ = d.SetDefaultFolder(&i);
            }
        }
        d.Show(hwnd).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = r#"[
      {"header":"YouTube Music","title":"Watched Song (Official Audio)","titleUrl":"https://music.youtube.com/watch?v\u003dabcdefghijk","subtitles":[{"name":"Mira - Topic"}],"time":"2026-01-02T00:00:00Z"},
      {"header":"YouTube","title":"Watched How to cook","titleUrl":"https://www.youtube.com/watch?v\u003dzzzzzzzzzzz"},
      {"header":"YouTube Music","title":"Watched Song (Official Audio)","titleUrl":"https://music.youtube.com/watch?v\u003dabcdefghijk","time":"2026-01-01T23:59:50Z"},
      {"header":"YouTube Music","title":"Watched https://music.youtube.com/watch?v\u003dremovedsong","titleUrl":"https://music.youtube.com/watch?v\u003dremovedsong"},
      {"header":"YouTube Music","title":"Searched for x"}]"#;
    #[test]
    fn takes_only_songs_and_each_once() {
        let t = takeout(T).unwrap();
        assert_eq!(t.songs, [Track { id: "abcdefghijk".into(), title: "Song".into(), artist: "Mira".into() }]);
        assert_eq!(t.plays.len(), 2);
        assert!(!t.plays[0].skipped && t.plays[1].skipped, "the older one was left after ten seconds");
        assert_eq!((t.plays[0].at, seconds("1970-01-01T00:00:00Z"), seconds("2000-03-01T00:00:01.5Z")), (1_767_312_000, Some(0), Some(951_868_801)));
        assert!(takeout("{}").is_none() && takeout("no").is_none());
    }
    #[test]
    fn reads_a_zip_and_explains_html() {
        use std::io::Write;
        let make = |name: &str, body: &str| {
            let p = std::env::temp_dir().join(format!("gm-{}-{}.zip", std::process::id(), name.len()));
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            z.start_file(format!("Takeout/YouTube and YouTube Music/history/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
            z.finish().unwrap();
            let r = import(&p);
            let _ = std::fs::remove_file(p);
            r
        };
        // Google escapes "=" in these files.
        assert_eq!(make("watch-history.json", T).unwrap().songs.len(), 1);
        assert!(make("watch-history.html", "<p>").unwrap_err().contains("JSON"));
    }
    #[test]
    fn saves_and_loads_the_same() {
        let s = Saved { plays: vec![Track { id: "a".into(), title: "é \"q\"".into(), artist: "b".into() }], likes: vec!["a".into()], unliked: vec!["c".into()], loved: vec!["d".into()], lists: vec![("here:1".into(), "Road".into(), vec!["a".into(), "c".into()])], volume: Some(0.5), log: vec![("a".into(), 9), ("a".into(), 5)] };
        assert_eq!(read(&write(&s)), s);
        assert_eq!(read("broken"), Saved::default());
    }
}
