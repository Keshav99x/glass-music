//! The user's own YouTube library: Google's sign-in in their normal browser, then playlists and liked
//! songs through YouTube's official service, and changes to playlists back. The password never passes through this program,
//! and of what YouTube returns only the ids of songs are kept on disk, which are read again at every start.

use crate::stats::note;
use crate::web::post;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Free, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, ShellExecuteW, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNORMAL, WM_APP};

/// A boxed `News`.
pub const WM_NEWS: u32 = WM_APP + 5;
/// YouTube's name for the list of liked videos.
pub const LIKED: &str = "LL";
const LIKED_MUSIC: &str = "LM";
const SCOPE: &str = "https://www.googleapis.com/auth/youtube";
/// YouTube's category number for music; liked cooking videos stay out.
const MUSIC: &str = "10";
/// Parts of the names of YouTube's music topics, such as `https://en.wikipedia.org/wiki/Hip_hop_music`.
const TOPICS: [&str; 4] = ["music", "jazz", "reggae", "rhythm_and_blues"];

pub enum Ask {
    /// Sign in with the browser.
    Connect,
    /// Read the library again, if signed in; the liked songs only if true, because they take many questions.
    Refresh(bool),
    /// Look up these songs.
    Names(Vec<String>),
    Songs(String),
    /// Look for songs on YouTube. Google allows about a hundred of these a day.
    Search(String),
    /// Put a song in a playlist: the playlist, then the song.
    Add(String, String),
    /// Take an entry out of a playlist: the playlist, then YouTube's name for the entry.
    Remove(String, String),
    Disconnect,
}

pub enum News {
    /// Not signed in; the text says what to do, if anything.
    Out(String),
    Waiting,
    Lists(Vec<Playlist>),
    /// Songs of one playlist, or of `LIKED`, and YouTube's names for a playlist's entries.
    Songs(String, Vec<Track>, Vec<String>),
    /// Whether Google lets this app change playlists. Sign-ins made before 0.4 only allow reading.
    Access(bool),
    /// The playlist, the song, and the new entry; no entry if the song was there already.
    Added(String, String, Option<String>),
    /// What was asked for, and the music among it.
    Names(Vec<String>, Vec<Track>),
    Removed(String, String),
    /// What was looked for, and the songs YouTube found.
    Results(String, Vec<Track>),
    Trouble(String),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub count: usize,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
}

/// Counts sign-ins, so that a second press gives up waiting for the first.
static TRY: AtomicU32 = AtomicU32::new(0);

pub fn folder() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("GlassMusic");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}
pub fn downloads() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}

/// Whether the user has set up their own Google client file. Without one, connecting isn't offered.
pub fn keyed() -> bool {
    folder().is_some_and(|f| f.join("google-client.json").exists())
}
pub fn start(hwnd: HWND) -> Sender<Ask> {
    let (tx, rx) = channel();
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        let hwnd = HWND(to as _);
        let mut me = Session { hwnd, access: None };
        while let Ok(ask) = rx.recv() {
            let r = match ask {
                Ask::Connect => me.connect().and_then(|_| me.library(true)),
                Ask::Refresh(all) if saved().is_some() => me.library(all),
                Ask::Names(ids) => me.names(&ids),
                Ask::Refresh(_) => {
                    post(hwnd, WM_NEWS, News::Out(String::new()));
                    Ok(())
                }
                Ask::Search(what) => me.search(&what).map(|s| post(hwnd, WM_NEWS, News::Results(what, s))),
                Ask::Songs(id) => me.songs(&id).map(|(s, e)| post(hwnd, WM_NEWS, News::Songs(id, s, e))),
                Ask::Add(list, song) => me.add(&list, &song).map(|e| post(hwnd, WM_NEWS, News::Added(list, song, e))),
                Ask::Remove(list, entry) => me.remove(&entry).map(|_| post(hwnd, WM_NEWS, News::Removed(list, entry))),
                Ask::Disconnect => {
                    me.leave();
                    Ok(())
                }
            };
            if let Err(e) = r {
                note(&format!("library: {}", e.log()));
                post(hwnd, WM_NEWS, e.news());
            }
        }
    });
    tx
}

/// Gives up waiting for the browser.
pub fn cancel() {
    TRY.fetch_add(1, Relaxed);
}

enum Fault {
    /// The user has to sign in, or set something up first.
    Out(&'static str),
    Say(String),
}
impl Fault {
    fn log(&self) -> &str {
        match self {
            Fault::Out(s) => s,
            Fault::Say(s) => s,
        }
    }
    fn news(self) -> News {
        match self {
            Fault::Out(s) => News::Out(s.into()),
            Fault::Say(s) => News::Trouble(s),
        }
    }
}
type Res<T> = std::result::Result<T, Fault>;
fn say<T>(s: &str) -> Res<T> {
    Err(Fault::Say(s.into()))
}

struct Client {
    id: String,
    secret: String,
}
/// Reads the file Google gives for a desktop app.
fn parse_client(text: &str) -> Option<Client> {
    let v: Value = serde_json::from_str(text).ok()?;
    let v = &v["installed"];
    Some(Client { id: v["client_id"].as_str()?.into(), secret: v["client_secret"].as_str().unwrap_or("").into() })
}
/// The saved file, or the newest one in Downloads, which is then copied beside the app's other data.
fn client(fresh: bool) -> Option<Client> {
    let own = folder()?.join("google-client.json");
    if fresh || !own.exists() {
        let mut found: Vec<_> = std::fs::read_dir(downloads()?)
            .ok()?
            .flatten()
            .filter(|f| {
                let n = f.file_name().to_string_lossy().to_lowercase();
                n.starts_with("client_secret") && n.ends_with(".json")
            })
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
            .collect();
        found.sort();
        if let Some(text) = found.iter().rev().filter_map(|f| std::fs::read_to_string(&f.1).ok()).find(|t| parse_client(t).is_some()) {
            let _ = std::fs::write(&own, text);
        }
    }
    parse_client(&std::fs::read_to_string(own).ok()?)
}

fn random() -> Res<String> {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).or(say("Windows gave no random numbers"))?;
    Ok(base64(&b))
}
/// The URL-safe kind without padding.
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}
pub fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn form(p: &[(&str, &str)]) -> String {
    p.iter().map(|(k, v)| format!("{k}={}", escape(v))).collect::<Vec<_>>().join("&")
}
/// One value out of the first line of a browser's request, such as `GET /?code=... HTTP/1.1`.
fn query(line: &str, name: &str) -> Option<String> {
    let path = line.split(' ').nth(1)?;
    path.split_once('?')?.1.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name).map(|p| unescape(p.1))
}

// ---- the lasting permission, encrypted by Windows for this user ----

fn sealed(data: &[u8], open: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if open { CryptUnprotectData(&from, None, None, None, None, 0, &mut to) } else { CryptProtectData(&from, w!("Glass Music"), None, None, None, 0, &mut to) }.ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        HLOCAL(to.pbData.cast()).free();
        Some(out)
    }
}
fn saved() -> Option<String> {
    String::from_utf8(sealed(&std::fs::read(folder()?.join("google-sign-in")).ok()?, true)?).ok()
}
fn save(token: &str) -> Option<()> {
    std::fs::write(folder()?.join("google-sign-in"), sealed(token.as_bytes(), false)?).ok()
}

struct Session {
    hwnd: HWND,
    /// The short-lived key and when it runs out.
    access: Option<(String, Instant)>,
}

impl Session {
    fn connect(&mut self) -> Res<()> {
        let turn = TRY.fetch_add(1, Relaxed) + 1;
        let Some(c) = client(true) else {
            return Err(Fault::Out("No Google client file in Downloads yet. It is called client_secret….json"));
        };
        let door = TcpListener::bind("127.0.0.1:0").or(say("Windows didn't allow the sign-in answer to reach the app"))?;
        let port = door.local_addr().map(|a| a.port()).unwrap_or(0);
        let _ = door.set_nonblocking(true);
        let back = format!("http://127.0.0.1:{port}");
        let (state, proof) = (random()?, random()?);
        let url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?{}",
            form(&[
                ("client_id", &c.id),
                ("redirect_uri", &back),
                ("response_type", "code"),
                ("scope", SCOPE),
                ("access_type", "offline"),
                ("code_challenge", &base64(&Sha256::digest(proof.as_bytes()))),
                ("code_challenge_method", "S256"),
                ("state", &state),
            ])
        );
        post(self.hwnd, WM_NEWS, News::Waiting);
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
        let begun = Instant::now();
        let code = loop {
            if TRY.load(Relaxed) != turn {
                return Err(Fault::Out(""));
            }
            if begun.elapsed() > Duration::from_secs(600) {
                return Err(Fault::Out("The sign-in page wasn't finished in time"));
            }
            match door.accept() {
                Ok((s, _)) => {
                    if let Some(r) = answer(s, &state) {
                        break r.map_err(|e| Fault::Out(if e == "access_denied" { "Google wasn't given permission" } else { "Google refused the sign-in" }))?;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        let v = token(&[("client_id", &c.id), ("client_secret", &c.secret), ("code", &code), ("code_verifier", &proof), ("grant_type", "authorization_code"), ("redirect_uri", &back)])?;
        let Some(keep) = v["refresh_token"].as_str() else { return say("Google gave no lasting permission. Try once more") };
        if save(keep).is_none() {
            note("library: the sign-in could not be saved");
        }
        self.keep(&v);
        Ok(())
    }
    fn keep(&mut self, v: &Value) {
        let given = v["scope"].as_str().unwrap_or("").split(' ').any(|s| s == SCOPE);
        post(self.hwnd, WM_NEWS, News::Access(given));
        let secs = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(120);
        self.access = v["access_token"].as_str().map(|t| (t.into(), Instant::now() + Duration::from_secs(secs)));
    }
    fn key(&mut self) -> Res<String> {
        if let Some((k, _)) = self.access.as_ref().filter(|a| a.1 > Instant::now()) {
            return Ok(k.clone());
        }
        let (Some(c), Some(old)) = (client(false), saved()) else { return Err(Fault::Out("")) };
        let v = token(&[("client_id", &c.id), ("client_secret", &c.secret), ("refresh_token", &old), ("grant_type", "refresh_token")])?;
        self.keep(&v);
        self.access.as_ref().map(|a| a.0.clone()).ok_or(Fault::Say("Google gave no key".into()))
    }
    fn leave(&mut self) {
        if let Some(t) = saved() {
            let _ = http("POST", "oauth2.googleapis.com", "/revoke", None, Some(&form(&[("token", &t)])));
        }
        self.access = None;
        if let Some(f) = folder() {
            let _ = std::fs::remove_file(f.join("google-sign-in"));
        }
        post(self.hwnd, WM_NEWS, News::Out(String::new()));
    }

    /// Every page of one of YouTube's lists.
    fn pages(&mut self, path: &str, most: usize, mut each: impl FnMut(&Value)) -> Res<()> {
        let mut next = String::new();
        for _ in 0..most {
            let key = self.key()?;
            let at = if next.is_empty() { String::new() } else { format!("&pageToken={}", escape(&next)) };
            let (code, body) = http("GET", "www.googleapis.com", &format!("/youtube/v3/{path}&maxResults=50{at}"), Some(&key), None)?;
            let v: Value = serde_json::from_slice(&body).unwrap_or_default();
            if code != 200 {
                return Err(refusal(code, &v));
            }
            v["items"].as_array().into_iter().flatten().for_each(&mut each);
            match v["nextPageToken"].as_str() {
                Some(n) => next = n.into(),
                None => break,
            }
        }
        Ok(())
    }
    fn library(&mut self, all: bool) -> Res<()> {
        let mut lists = vec![];
        self.pages("playlists?part=snippet,contentDetails&mine=true", 10, |v| lists.extend(playlist(v)))?;
        note(&format!("library: {} playlists", lists.len()));
        post(self.hwnd, WM_NEWS, News::Lists(lists));
        if !all {
            return Ok(());
        }
        let (liked, _) = self.songs(LIKED)?;
        note(&format!("library: {} liked songs", liked.len()));
        post(self.hwnd, WM_NEWS, News::Songs(LIKED.into(), liked, vec![]));
        Ok(())
    }
    fn songs(&mut self, id: &str) -> Res<(Vec<Track>, Vec<String>)> {
        if id == LIKED {
            let mut out = vec![];
            // YouTube Music's own list first. It isn't documented, so without it the liked videos are sorted here.
            let theirs = self.pages(&format!("playlistItems?part=snippet&playlistId={LIKED_MUSIC}"), 100, |v| out.extend(item(v)));
            note(&format!("library: YouTube Music's own list {}, {} songs", if theirs.is_ok() { "opened" } else { "refused" }, out.len()));
            if theirs.is_err() || out.is_empty() {
                out.clear();
                let mut all = 0;
                self.pages("videos?part=snippet,topicDetails&myRating=like", 100, |v| {
                    all += 1;
                    out.extend(liked(v));
                })?;
                note(&format!("library: {} of {all} liked videos are music", out.len()));
            }
            return Ok((out, vec![]));
        }
        let mut both = vec![];
        self.pages(&format!("playlistItems?part=snippet&playlistId={}", escape(id)), 60, |v| both.extend(item(v).zip(entry(v))))?;
        Ok(both.into_iter().unzip())
    }
    fn search(&mut self, what: &str) -> Res<Vec<Track>> {
        let mut out = vec![];
        self.pages(&format!("search?part=snippet&type=video&videoCategoryId={MUSIC}&videoEmbeddable=true&q={}", escape(what)), 1, |v| out.extend(hit(v)))?;
        note(&format!("search: {} songs", out.len()));
        Ok(out)
    }
    fn names(&mut self, ids: &[String]) -> Res<()> {
        for some in ids.chunks(50) {
            let mut found = vec![];
            self.pages(&format!("videos?part=snippet,topicDetails&id={}", some.join(",")), 1, |v| found.extend(liked(v)))?;
            post(self.hwnd, WM_NEWS, News::Names(some.to_vec(), found));
        }
        Ok(())
    }
    fn add(&mut self, list: &str, song: &str) -> Res<Option<String>> {
        // It may have been added on the website in the meantime.
        let mut there = false;
        self.pages(&format!("playlistItems?part=id&playlistId={}&videoId={}", escape(list), escape(song)), 1, |_| there = true)?;
        if there {
            return Ok(None);
        }
        let body = json!({"snippet": {"playlistId": list, "resourceId": {"kind": "youtube#video", "videoId": song}}}).to_string();
        let v = self.change("POST", "playlistItems?part=snippet", Some(&body))?;
        entry(&v).map(Some).ok_or(Fault::Say("YouTube didn't confirm the change. Refresh to see the playlist".into()))
    }
    fn remove(&mut self, entry: &str) -> Res<()> {
        self.change("DELETE", &format!("playlistItems?id={}", escape(entry)), None).map(|_| ())
    }
    fn change(&mut self, verb: &str, path: &str, body: Option<&str>) -> Res<Value> {
        let key = self.key()?;
        let (code, body) = http(verb, "www.googleapis.com", &format!("/youtube/v3/{path}"), Some(&key), body)?;
        let v: Value = serde_json::from_slice(&body).unwrap_or_default();
        note(&format!("library: {verb} answered {code}"));
        if (200..300).contains(&code) { Ok(v) } else { Err(refusal(code, &v)) }
    }
}

fn track(id: &str, title: &str, artist: &str) -> Track {
    let (title, artist) = crate::songs::tidy(title, artist);
    Track { id: id.into(), title, artist }
}
fn playlist(v: &Value) -> Option<Playlist> {
    Some(Playlist { id: v["id"].as_str()?.into(), title: v["snippet"]["title"].as_str()?.into(), count: v["contentDetails"]["itemCount"].as_u64().unwrap_or(0) as usize })
}
fn liked(v: &Value) -> Option<Track> {
    let s = &v["snippet"];
    // Many music videos are filed under entertainment or people; YouTube's topics still say music.
    let topics = v["topicDetails"]["topicCategories"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let music = s["categoryId"].as_str() == Some(MUSIC) || topics.into_iter().any(|t| TOPICS.iter().any(|m| t.to_lowercase().contains(m)));
    music.then_some(())?;
    Some(track(v["id"].as_str()?, s["title"].as_str()?, s["channelTitle"].as_str().unwrap_or("")))
}
/// A search result. Only here does YouTube write names the way web pages do.
fn hit(v: &Value) -> Option<Track> {
    let s = &v["snippet"];
    let plain = |v: &Value| Some(v.as_str()?.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"));
    Some(track(v["id"]["videoId"].as_str()?, &plain(&s["title"])?, &plain(&s["channelTitle"])?))
}
fn entry(v: &Value) -> Option<String> {
    Some(v["id"].as_str()?.into())
}
/// Private and deleted videos stay in a playlist without an owner; they can't be played.
fn item(v: &Value) -> Option<Track> {
    let s = &v["snippet"];
    Some(track(s["resourceId"]["videoId"].as_str()?, s["title"].as_str()?, s["videoOwnerChannelTitle"].as_str()?))
}
fn refusal(code: u32, v: &Value) -> Fault {
    let why = v["error"]["errors"][0]["reason"].as_str().or(v["error"]["status"].as_str()).unwrap_or("");
    note(&format!("library: YouTube answered {code} {why}"));
    match why {
        "accessNotConfigured" | "SERVICE_DISABLED" => Fault::Say("Turn on YouTube Data API v3 in your Google project, then refresh".into()),
        "quotaExceeded" | "dailyLimitExceeded" => Fault::Say("YouTube's daily limit is used up. It starts again tomorrow".into()),
        "insufficientPermissions" | "ACCESS_TOKEN_SCOPE_INSUFFICIENT" => Fault::Say("Google hasn't allowed that. Disconnect the library, then connect it again".into()),
        "playlistItemsNotAccessible" | "playlistForbidden" | "forbidden" => Fault::Say("YouTube doesn't allow changes to this playlist".into()),
        "playlistContainsMaximumNumberOfVideos" => Fault::Say("This playlist is full".into()),
        "videoNotFound" | "playlistItemNotFound" => Fault::Say("YouTube can't find this song any more".into()),
        "playlistNotFound" => Fault::Say("YouTube can't find this playlist any more".into()),
        _ if code == 401 => Fault::Out("Google's permission ran out. Connect again"),
        _ => Fault::Say(format!("YouTube didn't answer properly (error {code}). Try again")),
    }
}

/// Reads the browser's request. None if it wasn't Google's answer, such as a request for an icon.
fn answer(mut s: TcpStream, state: &str) -> Option<std::result::Result<String, String>> {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let (mut head, mut b) = (vec![], [0u8; 2048]);
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16_384 {
        match s.read(&mut b) {
            Ok(n) if n > 0 => head.extend(&b[..n]),
            _ => break,
        }
    }
    let head = String::from_utf8_lossy(&head);
    let line = head.lines().next().unwrap_or("");
    let ours = query(line, "state").as_deref() == Some(state);
    let got = if ours { query(line, "code").map(Ok).or(query(line, "error").map(Err)) } else { None };
    let text = match &got {
        Some(Ok(_)) => "Signed in. You can close this tab and go back to the music app.",
        Some(Err(_)) => "The sign-in didn't go through. Go back to the music app to try again.",
        None => "",
    };
    let page = format!("<!doctype html><meta charset=utf-8><title>Glass Music</title><body style=\"font:18px system-ui;display:grid;place-items:center;height:90vh;margin:0;background:#1b1630;color:#fbf9ff\">{text}");
    let status = if got.is_some() { "200 OK" } else { "404 Not Found" };
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
    got
}

fn token(p: &[(&str, &str)]) -> Res<Value> {
    let (code, body) = http("POST", "oauth2.googleapis.com", "/token", None, Some(&form(p)))?;
    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
    if code == 200 {
        return Ok(v);
    }
    let why = v["error"].as_str().unwrap_or("");
    note(&format!("library: Google answered {code} {why}"));
    Err(match why {
        "invalid_grant" => Fault::Out("Google's permission ran out. Connect again"),
        "invalid_client" => Fault::Out("Google doesn't know this client file. Download it again"),
        _ => Fault::Say(format!("Google's sign-in failed (error {code})")),
    })
}

struct Handle(*mut std::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
fn http(verb: &str, host: &str, path: &str, key: Option<&str>, body: Option<&str>) -> Res<(u32, Vec<u8>)> {
    let go = || -> windows::core::Result<(u32, Vec<u8>)> {
        let open = |h: *mut std::ffi::c_void| if h.is_null() { Err(windows::core::Error::from_win32()) } else { Ok(Handle(h)) };
        unsafe {
            // Kept for as long as the app runs, so that Windows can use a connection again.
            static OPEN: OnceLock<usize> = OnceLock::new();
            let s = *OPEN.get_or_init(|| WinHttpOpen(w!("GlassMusic"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0) as usize);
            let c = open(WinHttpConnect(s as *mut _, &HSTRING::from(host), 443, 0))?;
            let r = open(WinHttpOpenRequest(c.0, &HSTRING::from(verb), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            let mut head = String::from("Accept: application/json\r\n");
            if let Some(k) = key {
                head += &format!("Authorization: Bearer {k}\r\n");
            }
            if let Some(b) = body {
                let kind = if b.starts_with('{') { "json" } else { "x-www-form-urlencoded" };
                head += &format!("Content-Type: application/{kind}\r\n");
            }
            let head: Vec<u16> = head.encode_utf16().collect();
            let b = body.unwrap_or("").as_bytes();
            WinHttpSendRequest(r.0, Some(&head), (!b.is_empty()).then_some(b.as_ptr().cast()), b.len() as u32, b.len() as u32, 0)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some((&mut code as *mut u32).cast()), &mut n, std::ptr::null_mut())?;
            let (mut out, mut buf) = (vec![], [0u8; 16384]);
            loop {
                let mut n = 0;
                WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)?;
                if n == 0 || out.len() > 8_000_000 {
                    return Ok((code, out));
                }
                out.extend(&buf[..n as usize]);
            }
        }
    };
    go().map_err(|e| {
        note(&format!("library: {host} {:#010x}", e.code().0));
        Fault::Say("Google can't be reached. Check the internet connection".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_matches_the_standard_pkce_example() {
        // RFC 7636, appendix B.
        assert_eq!(base64(&Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!((base64(b"a"), base64(b"ab"), base64(b"abc")), ("YQ".into(), "YWI".into(), "YWJj".into()));
    }
    #[test]
    fn reads_the_browsers_answer() {
        let l = "GET /?state=ab-c&code=4%2F0Ax_y&scope=x HTTP/1.1";
        assert_eq!(query(l, "code").as_deref(), Some("4/0Ax_y"));
        assert_eq!(query(l, "state").as_deref(), Some("ab-c"));
        assert_eq!(query("GET /favicon.ico HTTP/1.1", "code"), None);
        assert_eq!(escape("http://127.0.0.1:80 é"), "http%3A%2F%2F127.0.0.1%3A80%20%C3%A9");
        assert_eq!(unescape("50%"), "50%");
    }
    #[test]
    fn only_googles_own_answer_counts() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        let ask = |path: &'static str| {
            let t = std::thread::spawn(move || {
                let mut s = TcpStream::connect(at).unwrap();
                write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut out = String::new();
                let _ = s.read_to_string(&mut out);
                out
            });
            let got = answer(door.accept().unwrap().0, "right");
            (got, t.join().unwrap())
        };
        assert!(ask("/?state=wrong&code=abc").0.is_none());
        let (got, page) = ask("/?state=right&code=abc");
        assert_eq!(got, Some(Ok("abc".into())));
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Signed in"));
        assert_eq!(ask("/?state=right&error=access_denied").0, Some(Err("access_denied".into())));
    }
    #[test]
    fn reads_youtubes_lists() {
        let v: Value = serde_json::from_str(r#"{"id":"PL1","snippet":{"title":"Road"},"contentDetails":{"itemCount":12}}"#).unwrap();
        assert_eq!(playlist(&v), Some(Playlist { id: "PL1".into(), title: "Road".into(), count: 12 }));
        let v: Value = serde_json::from_str(r#"{"id":"E1","snippet":{"title":"Song (Official Video)","videoOwnerChannelTitle":"A - Topic","resourceId":{"videoId":"abc"}}}"#).unwrap();
        assert_eq!(item(&v), Some(Track { id: "abc".into(), title: "Song".into(), artist: "A".into() }));
        assert_eq!(entry(&v).as_deref(), Some("E1"));
        let gone: Value = serde_json::from_str(r#"{"snippet":{"title":"Deleted video","resourceId":{"videoId":"abc"}}}"#).unwrap();
        assert_eq!(item(&gone), None);
        let cook: Value = serde_json::from_str(r#"{"id":"x","snippet":{"title":"Dosa","categoryId":"26"}}"#).unwrap();
        assert_eq!(liked(&cook), None);
        let clip: Value = serde_json::from_str(r#"{"id":"y","snippet":{"title":"Live","categoryId":"24"},"topicDetails":{"topicCategories":["https://en.wikipedia.org/wiki/Pop_music"]}}"#).unwrap();
        assert!(liked(&clip).is_some());
    }
    #[test]
    fn reads_search_results() {
        let v = json!({"id": {"videoId": "abc"}, "snippet": {"title": "Rock &amp; Roll &#39;n&#39; more (Official Video)", "channelTitle": "Mira - Topic"}});
        assert_eq!(hit(&v), Some(Track { id: "abc".into(), title: "Rock & Roll 'n' more".into(), artist: "Mira".into() }));
        assert_eq!(hit(&json!({"id": {"channelId": "c"}, "snippet": {}})), None);
    }
    #[test]
    fn reads_googles_client_file() {
        let c = parse_client(r#"{"installed":{"client_id":"i","client_secret":"s"}}"#).unwrap();
        assert_eq!((c.id.as_str(), c.secret.as_str()), ("i", "s"));
        assert!(parse_client(r#"{"web":{"client_id":"i"}}"#).is_none());
    }
    #[test]
    fn the_saved_sign_in_is_not_readable() {
        let s = sealed(b"secret-token", false).unwrap();
        assert!(!s.windows(6).any(|w| w == b"secret"));
        assert_eq!(sealed(&s, true).unwrap(), b"secret-token");
    }
}
