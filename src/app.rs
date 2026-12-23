//! What the window shows and what happens on a click. Knows nothing about Windows or the web view:
//! it asks for things through `fx` and `say`.

use crate::account::{Ask, News, Playlist, Track, LIKED as LIKED_LIST};
use crate::gfx::{alpha, r, rgb, rgba, Align, Color, Font, Gfx, R, S};
use crate::history::{Export, Saved, MOST};
use crate::taste::{clock as today, Known, Pick, Taste, Why};
use crate::motion::{ease, near, swing, Button, Scroll, Slider};
use crate::songs::{self, Art, Found};
use crate::sound::BANDS;
use crate::web::CUT;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// YouTube's own "Top songs" chart for India.
const CHART: &str = "PL4fGSI1pDJn5RgLW0Sb_zECecWdH_4zOX";
pub const LEAST: (f32, f32) = (1010.0, 640.0);
/// Pictures kept ready at once; the ones not seen for longest go first.
const PICTURES: usize = 160;

const INK: Color = rgb(0xfbf9ff);
const MUTED: Color = rgb(0xd8d3e6);
const DARK: Color = rgb(0x1a1426);

static HOME: [S; 1] = [S::L(&[3.5, 9.0, 10.0, 3.5, 16.5, 9.0, 16.5, 16.5, 12.0, 16.5, 12.0, 12.0, 8.0, 12.0, 8.0, 16.5, 3.5, 16.5, 3.5, 9.0])];
const HEART: [f32; 26] = [10.0, 16.5, 10.0, 16.5, 3.5, 12.6, 3.5, 8.0, 3.5, 4.5, 8.0, 3.0, 10.0, 6.2, 12.0, 3.0, 16.5, 4.5, 16.5, 8.0, 16.5, 12.6, 10.0, 16.5, 10.0, 16.5];
static LIKE: [S; 1] = [S::Curve(&HEART, false)];
static FULL_HEART: [S; 1] = [S::Curve(&HEART, true)];
const THUMB: [f32; 18] = [7.0, 11.5, 7.0, 3.5, 14.6, 3.5, 15.7, 4.6, 16.7, 9.8, 15.4, 11.5, 11.5, 11.5, 12.1, 14.9, 10.7, 16.5];
static NOPE: [S; 2] = [S::L(&[7.0, 11.5, 7.0, 3.5, 14.6, 3.5, 15.7, 4.6, 16.7, 9.8, 15.4, 11.5, 11.5, 11.5, 12.1, 14.9, 10.7, 16.5, 7.0, 11.5]), S::L(&[7.0, 3.5, 3.5, 3.5, 3.5, 11.5, 7.0, 11.5])];
static NOPED: [S; 2] = [S::Fill(&THUMB), S::Fill(&[6.2, 3.5, 3.5, 3.5, 3.5, 11.5, 6.2, 11.5])];
static STAR: [S; 1] = [S::L(&[10.0, 3.0, 11.9, 8.1, 17.0, 10.0, 11.9, 11.9, 10.0, 17.0, 8.1, 11.9, 3.0, 10.0, 8.1, 8.1, 10.0, 3.0])];
static DISC: [S; 2] = [S::C(10.0, 10.0, 6.5), S::C(10.0, 10.0, 1.8)];
static PLAY: [S; 1] = [S::Fill(&[6.5, 4.2, 6.5, 15.8, 15.8, 10.0])];
static PAUSE: [S; 2] = [S::Fill(&[5.6, 4.6, 8.4, 4.6, 8.4, 15.4, 5.6, 15.4]), S::Fill(&[11.6, 4.6, 14.4, 4.6, 14.4, 15.4, 11.6, 15.4])];
static PREV: [S; 3] = [S::Fill(&[15.0, 5.0, 15.0, 15.0, 7.5, 10.0]), S::L(&[15.0, 5.0, 15.0, 15.0, 7.5, 10.0, 15.0, 5.0]), S::L(&[5.0, 5.0, 5.0, 15.0])];
static NEXT: [S; 3] = [S::Fill(&[5.0, 5.0, 5.0, 15.0, 12.5, 10.0]), S::L(&[5.0, 5.0, 5.0, 15.0, 12.5, 10.0, 5.0, 5.0]), S::L(&[15.0, 5.0, 15.0, 15.0])];
static SHUFFLE: [S; 5] = [S::L(&[3.0, 6.0, 6.0, 6.0, 13.0, 14.0, 17.0, 14.0]), S::L(&[3.0, 14.0, 6.0, 14.0, 8.0, 11.7]), S::L(&[11.0, 8.3, 13.0, 6.0, 17.0, 6.0]), S::L(&[15.0, 4.0, 17.0, 6.0, 15.0, 8.0]), S::L(&[15.0, 12.0, 17.0, 14.0, 15.0, 16.0])];
static SOUND: [S; 3] = [S::L(&[3.5, 8.0, 3.5, 12.0, 6.0, 12.0, 10.0, 15.5, 10.0, 4.5, 6.0, 8.0, 3.5, 8.0]), S::B(&[13.0, 7.5, 14.4, 8.9, 14.4, 11.1, 13.0, 12.5]), S::B(&[15.0, 5.0, 17.8, 7.8, 17.8, 12.2, 15.0, 15.0])];
static LIGHTS: [S; 5] = [S::L(&[3.5, 12.0, 3.5, 14.0]), S::L(&[6.7, 8.5, 6.7, 14.0]), S::L(&[10.0, 5.0, 10.0, 14.0]), S::L(&[13.3, 9.5, 13.3, 14.0]), S::L(&[16.5, 11.5, 16.5, 14.0])];
static UP: [S; 1] = [S::L(&[5.0, 12.5, 10.0, 7.5, 15.0, 12.5])];
static DOWN: [S; 1] = [S::L(&[5.0, 7.5, 10.0, 12.5, 15.0, 7.5])];
static PLUS: [S; 2] = [S::L(&[4.5, 10.0, 15.5, 10.0]), S::L(&[10.0, 4.5, 10.0, 15.5])];
static LESS: [S; 1] = [S::L(&[5.0, 10.0, 15.0, 10.0])];
static MORE: [S; 1] = [S::Box(5.0, 5.0, 10.0, 10.0, 1.5)];
static BACK: [S; 2] = [S::Box(4.5, 7.0, 8.5, 8.5, 1.5), S::L(&[7.5, 4.5, 15.5, 4.5, 15.5, 12.5])];
static LATER: [S; 2] = [S::C(10.0, 10.0, 6.5), S::L(&[10.0, 6.0, 10.0, 10.0, 13.0, 11.8])];
static GLASS: [S; 2] = [S::C(8.8, 8.8, 5.0), S::L(&[12.6, 12.6, 16.5, 16.5])];
static NEXT_UP: [S; 4] = [S::Fill(&[4.0, 3.5, 4.0, 9.5, 8.5, 6.5]), S::L(&[11.0, 6.5, 16.5, 6.5]), S::L(&[4.0, 11.5, 16.5, 11.5]), S::L(&[4.0, 15.5, 16.5, 15.5])];
static QUEUE: [S; 4] = [S::L(&[4.0, 5.0, 16.5, 5.0]), S::L(&[4.0, 9.5, 16.5, 9.5]), S::L(&[4.0, 14.0, 9.0, 14.0]), S::Fill(&[12.0, 11.8, 12.0, 17.0, 16.5, 14.4])];
static LINK: [S; 2] = [S::Box(4.0, 7.0, 9.0, 9.0, 1.5), S::L(&[9.5, 3.8, 16.2, 3.8, 16.2, 10.5])];
static CROSS: [S; 2] = [S::L(&[5.5, 5.5, 14.5, 14.5]), S::L(&[14.5, 5.5, 5.5, 14.5])];
static RELOAD: [S; 2] = [S::B(&[15.0, 7.0, 13.6, 4.8, 11.6, 4.0, 10.0, 4.0, 6.7, 4.0, 4.0, 6.7, 4.0, 10.0, 4.0, 13.3, 6.7, 16.0, 10.0, 16.0, 12.8, 16.0, 15.1, 14.2, 15.8, 11.6]), S::L(&[15.4, 3.6, 15.4, 7.4, 11.6, 7.4])];
static PENCIL: [S; 1] = [S::L(&[4.0, 16.0, 4.6, 12.8, 13.2, 4.2, 15.8, 6.8, 7.2, 15.4, 4.0, 16.0])];
static CHECK: [S; 1] = [S::L(&[4.5, 10.5, 8.5, 14.5, 15.5, 6.0])];
static AHEAD: [S; 1] = [S::L(&[8.0, 5.0, 13.0, 10.0, 8.0, 15.0])];
static BEHIND: [S; 1] = [S::L(&[12.0, 5.0, 7.0, 10.0, 12.0, 15.0])];
static PERSON: [S; 2] = [S::C(10.0, 7.0, 3.2), S::B(&[4.0, 16.5, 4.0, 12.6, 6.5, 11.8, 10.0, 11.8, 13.5, 11.8, 16.0, 12.6, 16.0, 16.5])];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    None,
    Nav(Page),
    Minimize,
    Maximize,
    Close,
    /// Songs by their place in `songs`.
    /// The shelf, then the song.
    Tile(u8, usize),
    /// The row's place on the page, then the song.
    Row(usize, usize),
    Heart(usize),
    Queued(usize),
    Shuffle,
    Prev,
    Play,
    Next,
    Like,
    Dislike,
    Seek,
    Volume,
    Lights,
    Now,
    BigLike,
    BigDislike,
    Radio,
    /// Play or shuffle everything on this page.
    PlayAll,
    MixAll,
    Connect,
    Refresh,
    Import,
    /// Choose a playlist for this song.
    Add(usize),
    /// Put the song in this playlist.
    Into(usize),
    /// Make a playlist, for this song if there is one; the box for its name, and the button that saves it.
    NewList(Option<usize>),
    Name,
    Named,
    /// The menu of the open playlist.
    More,
    /// Open YouTube's own search.
    Browse,
    /// Take a row out of the open playlist.
    Take(usize),
    Return,
    /// The scroll bar of a list.
    Bar(Axis),
    /// Show everything that is liked.
    AllLiked,
    AllYours,
    /// Play a whole shelf, or turn it a page on or back.
    PlayShelf(u8),
    Turn(u8, bool),
    /// The song shown in the player bar.
    Here,
    /// The search box, and the button that empties it.
    Find,
    Empty,
    /// Behind an open menu: a click anywhere else closes it.
    Shade,
    Menu(Do),
}

/// The lines of the right-click menu.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Do {
    Radio,
    PlayNext,
    Queue,
    Unqueue,
    Playlist,
    TakeOut,
    Like,
    Dislike,
    Artist,
    Link,
    Forget,
    Refresh,
    Disconnect,
    Rename,
    Delete,
    DeleteNow,
    Keep,
    Copy,
}
struct Menu {
    /// The menu of the library itself; it has no song.
    library: bool,
    /// The menu of this playlist; it has no song either.
    list: Option<usize>,
    /// Deleting was chosen, and is asked about once more.
    sure: bool,
    song: usize,
    x: f32,
    y: f32,
    /// The row it was opened on, counted from 0.
    row: Option<usize>,
    queued: bool,
    at: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    Home,
    /// Suggestions.
    You,
    Liked,
    /// Every play, by day.
    Past,
    Now,
    Search,
    /// A playlist by its place in the side panel.
    List(usize),
    /// Choosing a playlist for a song.
    Add(usize),
}

#[derive(Default)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    art: Option<Art>,
    /// The picture has been asked for, and the frame it was last drawn in.
    asked: bool,
    seen: u32,
    /// The name came from the user's own export, so it may be kept on disk.
    given: bool,
    like: bool,
    nope: bool,
}

/// Where the connection to the user's library stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Library {
    Unknown,
    Out,
    Waiting,
    In,
}
/// A new playlist, or a new name for one.
struct Naming {
    /// The playlist that gets the name; none makes a new one.
    list: Option<String>,
    /// The song that goes into the new playlist.
    song: Option<usize>,
    text: String,
}
/// Playlists made here live on this computer only. Their names start with this; YouTube's never do.
const HERE: &str = "here:";
struct List {
    about: Playlist,
    /// None until YouTube has sent them.
    songs: Option<Vec<usize>>,
    /// YouTube's names for the entries, one for each song.
    entries: Vec<String>,
}

impl List {
    fn here(&self) -> bool {
        self.about.id.starts_with(HERE)
    }
}

/// What a pasted YouTube address leads to.
#[derive(PartialEq, Debug)]
enum Link {
    Song(String),
    Playlist(String),
}
fn link(s: &str) -> Option<Link> {
    let at = s.find("youtu.be/").or(s.find("youtube.com/"))?;
    let s = &s[at..];
    let word = |after: &str| -> Option<String> { s.split_once(after).map(|p| p.1.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect()) };
    let song = ["?v=", "&v=", "youtu.be/", "/shorts/", "/live/"].iter().find_map(|a| word(a)).filter(|i| i.len() == 11);
    song.map(Link::Song).or(word("list=").filter(|l| l.len() > 11).map(Link::Playlist))
}

/// The shelves on Home.
const RECENT: u8 = 0;
const MIXES: u8 = 1;
const TOP: u8 = 2;
const HEARTS: u8 = 3;
const YOURS: u8 = 4;

/// What the window should do after a click.
#[derive(Default)]
pub struct Fx {
    pub minimize: bool,
    pub maximize: bool,
    pub close: bool,
    /// Let the user choose their Google Takeout export.
    pub import: bool,
    /// Turn the listener for the visualiser on or off.
    pub lights: Option<bool>,
    /// Put this on the clipboard, or type what is there.
    pub copy: Option<String>,
    pub paste: bool,
    /// Show YouTube's own search for these words, so the user can pick a song there.
    pub browse: Option<String>,
}

struct Ripple {
    on: Id,
    x: f32,
    y: f32,
    at: Instant,
}
struct Field {
    on: Id,
    dir: f32,
    at: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    Page,
    Shelf(u8),
    Queue,
    Side,
}
impl Axis {
    fn sideways(self) -> bool {
        matches!(self, Axis::Shelf(_))
    }
}

struct Press {
    x: f32,
    y: f32,
    last: f32,
    at: Instant,
    /// The list being dragged, once the mouse has moved far enough.
    drag: Option<Axis>,
}

pub struct App {
    pub w: f32,
    pub h: f32,
    pub maximized: bool,
    pub motion: bool,
    /// Whether glass shows behind the window.
    pub glass: bool,
    pub fx: Fx,
    /// Lines for the player page.
    pub say: Vec<String>,
    /// Song ids whose picture is wanted, and whether the name is too.
    pub wanted: Vec<(String, bool)>,
    /// Questions for the library.
    pub asks: Vec<Ask>,
    /// Something worth keeping on disk has changed.
    pub dirty: bool,
    pub levels: [f32; BANDS],
    /// More frames are needed right away; `calm` if a slower pace will do.
    pub animating: bool,
    pub calm: bool,
    pub playing: bool,
    pub lights: bool,
    pub page: Page,
    songs: Vec<Song>,
    index: HashMap<String, usize>,
    library: Library,
    /// The user has a Google client file, so their YouTube library can be connected. Nothing needs it.
    pub keyed: bool,
    naming: Option<Naming>,
    /// This YouTube playlist is copied to this computer once its songs are here.
    copying: Option<String>,
    /// The player is reading a pasted playlist.
    reading: bool,
    /// What the library has to say.
    about: String,
    lists: Vec<List>,
    /// Google allows changes to playlists.
    writes: bool,
    /// When the library was last asked for.
    asked: Instant,
    /// The page that was open before choosing a playlist, and where it was scrolled to.
    came: (Page, Scroll),
    /// The entry that goes when its button is pressed once more.
    sure: Option<String>,
    /// Where on the scroll bar's handle the mouse holds it.
    hold: f32,
    /// The liked songs have arrived from YouTube.
    loved_in: bool,
    taste: Taste,
    picks: Vec<(usize, Pick)>,
    /// Something was learned since the suggestions were made.
    stale: bool,
    /// Songs whose radio is still to be read, before the first song plays; and how many were.
    peeks: Vec<String>,
    peeking: bool,
    peeked: usize,
    /// Songs whose names were asked for already.
    looked: HashSet<String>,
    moved: Instant,
    /// When the liked songs were last asked for.
    asked_all: Instant,
    /// When the message disappears by itself.
    fades: Option<Instant>,
    /// Liked on YouTube, liked here, and played, each newest first.
    loved: Vec<usize>,
    likes: Vec<usize>,
    unliked: Vec<usize>,
    recent: Vec<usize>,
    mixes: Vec<usize>,
    chart: Vec<usize>,
    /// What plays next: first the songs the user queued, then the ones that follow by themselves.
    mine: Vec<usize>,
    queue: Vec<usize>,
    /// The song the suggestions in the queue started from; None if the queue is a playlist.
    origin: Option<usize>,
    /// Songs that were played before this one, for the button that goes back.
    before: Vec<usize>,
    /// The player is reading a song's radio and will play the song after that.
    starting: bool,
    picked: Instant,
    /// The current song is in the history.
    logged: bool,
    /// Every play and its time, newest first.
    log: Vec<(usize, i64)>,
    /// Seconds between local time and universal time.
    pub zone: i64,
    menu: Option<Menu>,
    /// The search box: what is typed, whether keys go to it, and the page it was opened from.
    typed: String,
    pub typing: bool,
    under: Page,
    /// Songs found here and on YouTube, and what YouTube was asked for.
    local: Vec<usize>,
    results: Vec<usize>,
    sought: String,
    seeking: bool,
    answers: HashMap<String, Vec<usize>>,
    cur: Option<usize>,
    /// Whether the player page takes orders yet.
    pub ready: bool,
    /// Whether the player holds the current song, or only the app has picked it.
    loaded: bool,
    note: String,
    time: f32,
    length: f32,
    timed: Instant,
    volume: f32,
    shuffle: bool,
    failed: u32,
    seed: u32,

    mouse: (f32, f32),
    hits: Vec<(R, Id)>,
    down: Id,
    press: Option<Press>,
    buttons: HashMap<Id, Button>,
    seek: Slider,
    seek_to: Option<f32>,
    vol: Slider,
    page_scroll: Scroll,
    shelves: [Scroll; 5],
    /// How far one page of a shelf on Home reaches.
    leaf: f32,
    side_scroll: Scroll,
    /// Height of what was last drawn on the page.
    tall: f32,
    frame: u32,
    /// The spinning record: how far it has turned and how fast it goes.
    turn: f32,
    spin: f32,
    queue_scroll: Scroll,
    areas: Vec<(R, Axis)>,
    ripples: Vec<Ripple>,
    fields: Vec<Field>,
    /// Top and bottom of the selection box where it left from, and when.
    chosen: ([f32; 2], Instant),
    turned: Instant,
    /// Where the video is shown, where it came from and when it left.
    pub video: R,
    video_from: R,
    video_to: R,
    video_left: Instant,
    tint: [f32; 3],
    accent: [f32; 3],
    bands: [f32; BANDS],
    glow: f32,
    last: Instant,
    busy: bool,
}

/// Where the playlists begin in the side panel.
const LISTS: f32 = 296.0;
const GONE: std::time::Duration = std::time::Duration::from_secs(9);

fn clock(s: f32) -> String {
    let s = s.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
/// "Today", "Tuesday" or "3 March 2026" for a day counted from 1970.
fn day_name(day: i64, today: i64) -> String {
    match today - day {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"][day.rem_euclid(7) as usize].into(),
        _ => {
            // Years that begin in March put the odd day of February at the end.
            let d = day + 719_468;
            let era = d.div_euclid(146_097);
            let n = d.rem_euclid(146_097);
            let y = (n - n / 1460 + n / 36_524 - n / 146_096) / 365;
            let n = n - (365 * y + y / 4 - y / 100);
            let m = (5 * n + 2) / 153;
            let names = ["March", "April", "May", "June", "July", "August", "September", "October", "November", "December", "January", "February"];
            format!("{} {} {}", n - (153 * m + 2) / 5 + 1, names[m as usize], y + era * 400 + (m >= 10) as i64)
        }
    }
}
fn hour(secs: i64) -> String {
    let m = secs.rem_euclid(86_400) / 60;
    let h = m / 60;
    format!("{}:{:02} {}", (h + 11) % 12 + 1, m % 60, if h < 12 { "AM" } else { "PM" })
}
fn mix(a: Color, b: Color, k: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
fn between(a: R, b: R, k: f32) -> R {
    let f = |a: f32, b: f32| a + (b - a) * k;
    r(f(a.x, b.x), f(a.y, b.y), f(a.w, b.w), f(a.h, b.h))
}
fn line(parts: &[&str]) -> String {
    parts.join(&CUT.to_string())
}

impl App {
    pub fn new() -> App {
        let now = Instant::now();
        let past = now.checked_sub(GONE).unwrap_or(now);
        App {
            w: 1200.0, h: 800.0, maximized: false, motion: true, glass: false, fx: Fx::default(), say: vec![], wanted: vec![], asks: vec![Ask::Refresh(true)], dirty: false,
            levels: [0.0; BANDS], animating: false, calm: false, playing: false, lights: false, page: Page::Home,
            songs: vec![], index: HashMap::new(), library: Library::Unknown, about: String::new(), keyed: false, naming: None, copying: None, reading: false, lists: vec![], writes: true, asked: Instant::now(), came: (Page::Home, Scroll::default()), sure: None, hold: 0.0, loved_in: false, taste: Taste::default(), picks: vec![], stale: false, peeks: vec![], peeking: false, peeked: 0, looked: HashSet::new(), moved: Instant::now(), asked_all: Instant::now(), fades: None, loved: vec![], likes: vec![], unliked: vec![], recent: vec![], mixes: vec![],
            chart: vec![], mine: vec![], queue: vec![], origin: None, before: vec![], starting: false, picked: past, logged: false, log: vec![], zone: 0, menu: None, typed: String::new(), typing: false, under: Page::Home, local: vec![], results: vec![], sought: String::new(), seeking: false, answers: HashMap::new(), cur: None, ready: false, loaded: false, note: "Starting YouTube's player".into(),
            time: 0.0, length: 0.0, timed: now, volume: 0.7, shuffle: false, failed: 0, seed: 0x9e37_79b9,
            mouse: (-1.0, -1.0), hits: vec![], down: Id::None, press: None, buttons: HashMap::new(),
            seek: Slider::default(), seek_to: None, vol: Slider::default(), page_scroll: Scroll::default(), shelves: Default::default(), leaf: 1.0, side_scroll: Scroll::default(), tall: 0.0, frame: 0, turn: 0.0, spin: 0.0, queue_scroll: Scroll::default(),
            areas: vec![], ripples: vec![], fields: vec![], chosen: ([22.0, 66.0], past), turned: past,
            video: R::default(), video_from: R::default(), video_to: R::default(), video_left: past,
            tint: [songs::MAIN[0], songs::MAIN[1], songs::MAIN[2]], accent: [songs::ACCENT[0], songs::ACCENT[1], songs::ACCENT[2]],
            bands: [0.0; BANDS], glow: 0.0, last: now, busy: false,
        }
    }

    // ---- songs and playing ----

    fn find(&mut self, id: &str) -> usize {
        if let Some(i) = self.index.get(id) {
            return *i;
        }
        self.index.insert(id.into(), self.songs.len());
        self.songs.push(Song { id: id.into(), ..Default::default() });
        self.songs.len() - 1
    }
    /// A song whose name is already known.
    fn known(&mut self, t: Track, given: bool) -> usize {
        let i = self.find(&t.id);
        let s = &mut self.songs[i];
        if s.title.is_empty() && !t.title.is_empty() {
            (s.title, s.artist, s.given) = (t.title, t.artist, given);
        }
        i
    }
    pub fn found(&mut self, f: Found) {
        let i = self.find(&f.id);
        let s = &mut self.songs[i];
        if s.title.is_empty() {
            (s.title, s.artist) = (if f.title.is_empty() { "Unknown song".into() } else { f.title }, f.artist);
        }
        s.art = f.art.or(s.art.take());
    }
    /// Asks for the picture, and the name if it is missing, once.
    fn want(&mut self, i: usize) {
        let s = &mut self.songs[i];
        s.seen = self.frame;
        if !s.asked {
            s.asked = true;
            self.wanted.push((s.id.clone(), s.title.is_empty()));
        }
    }

    // ---- the library ----

    pub fn restore(&mut self, s: Saved, taste: Taste) {
        self.taste = taste;
        for id in self.taste.disliked().cloned().collect::<Vec<_>>() {
            let i = self.find(&id);
            self.songs[i].nope = true;
        }
        self.recent = s.plays.into_iter().map(|t| self.known(t, true)).collect();
        self.log = s.log.iter().map(|(id, at)| (self.find(id), *at)).collect();
        if self.log.is_empty() {
            // From before 0.6, which kept no times of its own.
            self.log = self.recent.iter().map(|i| (*i, self.taste.last(&self.songs[*i].id))).collect();
            self.log.sort_by_key(|l| -l.1);
        }
        self.likes = s.likes.iter().map(|i| self.find(i)).collect();
        self.unliked = s.unliked.iter().map(|i| self.find(i)).collect();
        for i in self.likes.clone() {
            self.songs[i].like = true;
        }
        self.volume = s.volume.unwrap_or(self.volume);
        for (id, title, songs) in s.lists {
            let songs: Vec<usize> = songs.iter().map(|i| self.find(i)).collect();
            self.lists.push(List { about: Playlist { id, title, count: songs.len() }, songs: Some(songs), entries: vec![] });
        }
        let loved = s.loved.iter().map(|i| self.find(i)).collect();
        self.love(loved);
    }
    pub fn saved(&self) -> Saved {
        let ids = |v: &[usize]| v.iter().map(|i| self.songs[*i].id.clone()).collect();
        let play = |i: &usize| {
            let s = &self.songs[*i];
            let name = |t: &String| if s.given { t.clone() } else { String::new() };
            Track { id: s.id.clone(), title: name(&s.title), artist: name(&s.artist) }
        };
        let lists = self.lists.iter().filter(|l| l.here()).map(|l| (l.about.id.clone(), l.about.title.clone(), ids(l.songs.as_deref().unwrap_or(&[])))).collect();
        Saved { lists, plays: self.recent.iter().map(play).collect(), likes: ids(&self.likes), unliked: ids(&self.unliked), loved: ids(&self.loved), volume: Some(self.volume), log: self.log.iter().map(|(i, at)| (self.songs[*i].id.clone(), *at)).collect() }
    }
    /// Adds plays from the user's export behind the ones made here.
    pub fn imported(&mut self, r: Result<Export, &'static str>) {
        match r {
            Ok(Export { songs: tracks, plays }) => {
                let had: std::collections::HashSet<usize> = self.recent.iter().copied().collect();
                let n = tracks.len();
                let new = self.taste.import(&plays);
                crate::stats::note(&format!("history: {n} songs, {} plays, {new} of them new", plays.len()));
                let new: Vec<usize> = tracks.into_iter().map(|t| self.known(t, true)).filter(|i| !had.contains(i)).collect();
                self.recent.extend(new);
                let had: HashSet<(usize, i64)> = self.log.iter().copied().collect();
                for p in plays.iter().take(MOST) {
                    let l = (self.find(&p.id), p.at);
                    if !had.contains(&l) {
                        self.log.push(l);
                    }
                }
                self.log.sort_by_key(|l| -l.1);
                self.log.truncate(MOST);
                self.tell(format!("Imported {n} songs you have played"));
                self.dirty = true;
                self.taste.save();
                self.plan_mixes();
                self.suggest();
                self.explore();
            }
            Err(e) => self.tell(e.into()),
        }
    }
    pub fn waiting(&self) -> bool {
        self.library == Library::Waiting
    }
    pub fn news(&mut self, n: News) {
        match n {
            News::Out(why) => {
                if !why.is_empty() {
                    self.tell(why.clone());
                }
                (self.library, self.about) = (Library::Out, why);
                self.loved_in = false;
                self.relist(|l| l.retain(List::here));
                if !self.loved.is_empty() {
                    self.love(vec![]);
                    self.dirty = true;
                }
            }
            News::Waiting => (self.library, self.about) = (Library::Waiting, String::new()),
            News::Trouble(why) => {
                self.library = if self.library == Library::Waiting { Library::Out } else { Library::In };
                self.seeking = false;
                self.about = why;
                // Lets the list be asked for again.
                self.tell(self.about.clone());
            }
            News::Lists(l) => {
                (self.library, self.about) = (Library::In, String::new());
                // The songs already here stay until the new ones arrive.
                self.relist(|lists| {
                    let (mut all, theirs): (Vec<List>, Vec<List>) = std::mem::take(lists).into_iter().partition(List::here);
                    let mut old: HashMap<String, List> = theirs.into_iter().map(|l| (l.about.id.clone(), l)).collect();
                    all.extend(l.into_iter().map(|about| {
                        let had = old.remove(&about.id);
                        let (songs, entries) = had.map_or((None, vec![]), |l| (l.songs, l.entries));
                        List { about, songs, entries }
                    }));
                    *lists = all;
                });
                self.ask_songs();
            }
            News::Results(what, tracks) => {
                let songs: Vec<usize> = tracks.into_iter().map(|t| self.known(t, false)).collect();
                self.answers.insert(what.clone(), songs.clone());
                if what == self.sought {
                    (self.results, self.seeking) = (songs, false);
                }
            }
            News::Names(asked, found) => {
                let ids: HashSet<String> = found.iter().map(|t| t.id.clone()).collect();
                found.into_iter().for_each(|t| {
                    self.known(t, false);
                });
                asked.iter().filter(|i| !ids.contains(*i)).for_each(|i| self.taste.refuse(i));
                self.suggest();
            }
            News::Access(yes) => self.writes = yes,
            News::Added(list, song, entry) => {
                let i = self.find(&song);
                let name = self.names(i).0;
                let Some(l) = self.lists.iter_mut().find(|l| l.about.id == list) else { return };
                let to = l.about.title.clone();
                match entry {
                    Some(e) => {
                        l.about.count += 1;
                        if let Some(s) = &mut l.songs {
                            s.push(i);
                            l.entries.push(e);
                        }
                        self.tell(format!("Added {name} to {to}"));
                    }
                    None => self.tell(format!("{name} is already in {to}")),
                }
            }
            News::Removed(list, entry) => {
                let Some(l) = self.lists.iter_mut().find(|l| l.about.id == list) else { return };
                let to = l.about.title.clone();
                if let (Some(n), Some(s)) = (l.entries.iter().position(|e| *e == entry), &mut l.songs) {
                    l.entries.remove(n);
                    let i = s.remove(n);
                    l.about.count = l.about.count.saturating_sub(1);
                    let name = self.names(i).0;
                    self.tell(format!("Took {name} out of {to}"));
                }
            }
            News::Songs(id, tracks, entries) => {
                let songs: Vec<usize> = tracks.into_iter().map(|t| self.known(t, false)).collect();
                if id == LIKED_LIST {
                    self.loved_in = true;
                    self.love(songs);
                    self.dirty = true;
                    self.explore();
                } else if let Some(l) = self.lists.iter_mut().find(|l| l.about.id == id) {
                    l.about.count = songs.len();
                    (l.songs, l.entries) = (Some(songs), entries);
                    if self.copying.as_ref() == Some(&id) {
                        self.copying = None;
                        self.copy_list(&id);
                    }
                }
            }
        }
    }
    fn love(&mut self, songs: Vec<usize>) {
        for i in std::mem::replace(&mut self.loved, songs) {
            self.songs[i].like = self.likes.contains(&i);
        }
        for i in self.loved.clone() {
            self.songs[i].like |= !self.unliked.contains(&i);
        }
        self.plan_mixes();
        self.suggest();
    }
    /// Songs to start a mix from: spread over what is liked, or else over what was played.
    fn plan_mixes(&mut self) {
        let liked = self.liked();
        let from = if liked.len() >= 4 { liked } else { self.recent.clone() };
        let step = (from.len() / 8).max(1);
        self.mixes = from.into_iter().step_by(step).take(12).collect();
    }
    // ---- suggestions ----

    fn ask_taste<T>(&self, f: impl Fn(&Taste, &Known) -> T) -> T {
        let names = |id: &str| self.index.get(id).map(|i| (self.songs[*i].title.clone(), self.songs[*i].artist.clone())).unwrap_or_default();
        let liked = self.liked().into_iter().map(|i| self.songs[i].id.clone()).collect();
        f(&self.taste, &Known { names: &names, liked: &liked, now: today() })
    }
    /// Works the suggestions out again.
    fn suggest(&mut self) {
        self.stale = false;
        let picks = self.ask_taste(|t, k| t.picks(k));
        let cur = self.cur;
        self.picks = picks.into_iter().map(|p| (self.find(&p.id), p)).filter(|p| Some(p.0) != cur).collect();
        if self.library == Library::In {
            let more: Vec<String> = self.ask_taste(|t, k| t.nameless(k, 400)).into_iter().filter(|i| self.looked.insert(i.clone())).collect();
            if !more.is_empty() {
                self.asks.push(Ask::Names(more));
            }
        }
    }
    /// The current song is over or being left; what was heard of it teaches something.
    fn learn(&mut self) {
        let (Some(i), secs) = (self.cur, self.now()) else { return };
        if self.length <= 0.0 || secs < 3.0 {
            return;
        }
        self.taste.listened(&self.songs[i].id, secs, self.length, today());
        self.stale = true;
        // Not under the user's hand while they are looking at the list.
        if !matches!(self.page, Page::Home | Page::You) || self.moved.elapsed().as_secs() > 15 {
            self.suggest();
        }
    }
    /// Reads the radios of a few favourites. Only while the player has nothing else to do.
    // ---- playlists on this computer ----

    /// Changes the row of playlists; whatever page was open stays open, also when its place moves.
    fn relist(&mut self, change: impl FnOnce(&mut Vec<List>)) {
        let was: Vec<String> = self.lists.iter().map(|l| l.about.id.clone()).collect();
        change(&mut self.lists);
        let now = |p: Page| match p {
            Page::List(i) => was.get(i).and_then(|id| self.lists.iter().position(|l| l.about.id == *id)).map_or(Page::Home, Page::List),
            p => p,
        };
        let (page, came, under) = (now(self.page), now(self.came.0), now(self.under));
        (self.came.0, self.under) = (came, under);
        if let Page::List(_) = page {
            self.page = page;
        } else if page != self.page {
            self.go(page);
        }
    }
    /// Asks for the songs of the open playlist, if it is on YouTube.
    fn ask_songs(&mut self) {
        if let Page::List(i) = self.page {
            if !self.lists[i].here() {
                self.asks.push(Ask::Songs(self.lists[i].about.id.clone()));
            }
        }
    }
    /// Makes a playlist behind the others that are here, and says where it is.
    fn new_list(&mut self, title: &str, songs: Vec<usize>) -> usize {
        // Two made in the same second still get names of their own.
        let mut n = today();
        while self.lists.iter().any(|l| l.about.id == format!("{HERE}{n}")) {
            n += 1;
        }
        let at = self.lists.iter().filter(|l| l.here()).count();
        let mut had = HashSet::new();
        let songs: Vec<usize> = songs.into_iter().filter(|i| had.insert(*i)).collect();
        let about = Playlist { id: format!("{HERE}{n}"), title: title.into(), count: songs.len() };
        self.relist(|l| l.insert(at, List { about, songs: Some(songs), entries: vec![] }));
        self.dirty = true;
        at
    }
    fn copy_list(&mut self, id: &str) {
        let Some(l) = self.lists.iter().find(|l| l.about.id == id) else { return };
        let (title, songs) = (l.about.title.clone(), l.songs.clone().unwrap_or_default());
        self.new_list(&title, songs);
        self.tell(format!("{title} is now on this computer too"));
    }
    fn name_list(&mut self, list: Option<usize>, song: Option<usize>) {
        let about = list.map(|n| self.lists[n].about.clone());
        self.naming = Some(Naming { text: about.as_ref().map(|a| a.title.clone()).unwrap_or_default(), list: about.map(|a| a.id), song });
        self.typing = true;
    }
    fn named(&mut self) {
        self.typing = false;
        let Some(n) = self.naming.take() else { return };
        let title = n.text.trim();
        if title.is_empty() {
            return;
        }
        if let Some(id) = n.list {
            if let Some(l) = self.lists.iter_mut().find(|l| l.about.id == id) {
                l.about.title = title.into();
                self.dirty = true;
            }
            return;
        }
        let at = self.new_list(title, n.song.into_iter().collect());
        match n.song {
            Some(i) => {
                if let Page::Add(_) = self.page {
                    self.go_back();
                }
                self.tell(format!("Added {} to {title}", self.names(i).0));
            }
            None => self.go(Page::List(at)),
        }
    }

    fn explore(&mut self) {
        if self.peeking || self.reading || self.playing || !self.loaded || self.time > 0.0 || self.peeked >= 12 {
            return;
        }
        self.peeks = self.ask_taste(|t, k| t.seeds(k, 6));
        self.peek();
    }
    fn peek(&mut self) {
        match self.peeks.pop() {
            Some(id) => {
                (self.peeking, self.loaded) = (true, false);
                self.peeked += 1;
                self.say.push(line(&["peek", &id]));
            }
            None => {
                self.peeking = false;
                if let Some(i) = self.cur {
                    self.say.push(line(&["cue", &self.songs[i].id]));
                    self.loaded = true;
                }
                self.suggest();
            }
        }
    }
    /// For the app's end: keeps what was learned.
    pub fn keep(&mut self, last: bool) {
        // A song cut off by closing the app wasn't skipped.
        if last && self.length > 0.0 && self.now() / self.length >= 0.5 {
            self.learn();
        }
        let seen: Vec<String> = self.picks.iter().filter(|p| self.songs[p.0].seen > 0).map(|p| p.1.id.clone()).collect();
        self.taste.saw(seen.into_iter(), today());
        self.taste.save();
    }

    /// The songs of the open page.
    fn rows(&self) -> Vec<usize> {
        match self.page {
            Page::Home => self.chart.clone(),
            Page::You => self.picks.iter().map(|p| p.0).collect(),
            Page::Liked => self.liked(),
            Page::List(i) => self.lists.get(i).and_then(|l| l.songs.clone()).unwrap_or_default(),
            Page::Past => self.log.iter().map(|l| l.0).collect(),
            Page::Search => self.local.iter().chain(self.results.iter().filter(|i| !self.local.contains(i))).copied().collect(),
            Page::Now | Page::Add(_) => vec![],
        }
    }
    /// Where a heading stands above a row, and what it says.
    fn heads(&self) -> Vec<(usize, String)> {
        match self.page {
            Page::Past => {
                let now = (today() + self.zone).div_euclid(86_400);
                let day = |at: i64| if at > 0 { (at + self.zone).div_euclid(86_400) } else { -1 };
                let mut out: Vec<(usize, String)> = vec![];
                let mut last = i64::MIN;
                for (n, (_, at)) in self.log.iter().enumerate() {
                    if day(*at) != last {
                        last = day(*at);
                        out.push((n, if last < 0 { "Earlier".into() } else { day_name(last, now) }));
                    }
                }
                out
            }
            Page::Search => [(0, "In your music", self.local.len()), (self.local.len(), "On YouTube", self.results.len())].into_iter().filter(|h| h.2 > 0).map(|h| (h.0, h.1.into())).collect(),
            _ => vec![],
        }
    }
    /// Plays a song and lets songs like it follow.
    fn begin(&mut self, i: usize) {
        self.queue.clear();
        self.choose(i);
        self.queue_from(i, 0.0);
    }
    /// Fills the queue with songs that fit this one. If its radio hasn't been read yet, the player
    /// reads it first, which takes a moment, and plays the song from `at`.
    fn queue_from(&mut self, i: usize, at: f32) {
        let id = self.songs[i].id.clone();
        let known = self.taste.knows(&id, today());
        self.origin = Some(i);
        self.queue.clear();
        self.queue_scroll = Scroll::default();
        self.fill(i);
        if known && at > 0.0 {
            return;
        }
        (self.loaded, self.playing) = (true, true);
        if known {
            self.say.push(line(&["load", &id]));
        } else {
            self.starting = true;
            self.note = "Finding songs like this one".into();
            self.say.push(line(&["start", &id, &format!("{at:.1}")]));
        }
    }
    /// Adds suggestions behind the queue.
    fn fill(&mut self, seed: usize) {
        const LONG: usize = 40;
        let skip: HashSet<String> = self.queue.iter().chain(&self.mine).chain(&self.cur).chain(self.before.iter().rev().take(40)).map(|i| self.songs[*i].id.clone()).collect();
        let id = self.songs[seed].id.clone();
        let more = self.ask_taste(|t, k| t.follow(&id, k, &skip, LONG.saturating_sub(self.queue.len())));
        for id in more {
            let i = self.find(&id);
            self.queue.push(i);
        }
    }
    fn top_up(&mut self) {
        if let (Some(i), true) = (self.cur, self.queue.len() < 12) {
            self.fill(i);
        }
    }
    /// Puts a song before everything the app chose: behind the user's other songs, or first of all.
    fn enqueue(&mut self, i: usize, first: bool) {
        self.mine.retain(|q| *q != i);
        self.queue.retain(|q| *q != i);
        self.mine.insert(if first { 0 } else { self.mine.len() }, i);
        let name = self.names(i).0;
        self.tell(if first { format!("{name} plays next") } else { format!("Added {name} to the queue") });
    }

    pub fn has_songs(&self) -> bool {
        self.ready && self.loaded && self.cur.is_some()
    }
    /// For the self-test: plays one song by its id, then queues another and moves on twice.
    pub fn try_song(&mut self, id: &str, step: u32) {
        match step {
            2 => {
                let i = self.find(id);
                self.begin(i);
            }
            16 => {
                let i = self.chart.get(3).copied().unwrap_or(0);
                self.enqueue(i, false);
                self.click(Id::Next, None);
            }
            26 => self.click(Id::Next, None),
            _ => return,
        }
        let ids = |l: &[usize]| l.iter().take(4).map(|i| self.songs[*i].id.clone()).collect::<Vec<_>>().join(",");
        crate::stats::note(&format!("test: playing {:?}, yours {}, next {} of {}", self.cur.map(|i| &self.songs[i].id), ids(&self.mine), ids(&self.queue), self.queue.len()));
    }
    /// For `--tour search`: a search without an account, then a pasted playlist.
    pub fn try_search(&mut self, step: u32) {
        match step {
            2 => {
                (self.library, self.keyed) = (Library::Out, false);
                self.lists.clear();
                self.click(Id::Find, None);
                self.typed.clear();
                "mellow piano\r".chars().for_each(|c| self.text(c));
            }
            26 => self.pause(),
            28 => {
                self.click(Id::Find, None);
                self.typed.clear();
                format!("https://www.youtube.com/playlist?list={CHART}\r").chars().for_each(|c| self.text(c));
            }
            _ => {}
        }
        if step % 5 == 0 {
            crate::stats::note(&format!("test: page {:?}, song {:?}, playing {}, results {}, lists {:?}, note {}", self.page, self.cur.map(|i| &self.songs[i].id), self.playing, self.results.len(), self.lists.iter().map(|l| (&l.about.title, l.about.count)).collect::<Vec<_>>(), self.note));
        }
    }
    pub fn quiet(&mut self, v: f32) {
        self.volume = v;
        self.say.push(line(&["vol", &(v * 100.0).round().to_string()]));
    }
    /// A message that goes away by itself.
    fn tell(&mut self, what: String) {
        self.note = what;
        self.fades = Some(Instant::now() + Duration::from_secs(6));
    }
    /// The window is in front again: picks up changes made on the website, at most every two minutes.
    pub fn back(&mut self) {
        if self.library == Library::In && self.asked.elapsed().as_secs() > 120 {
            self.asked = Instant::now();
            let all = self.asked_all.elapsed().as_secs() > 1200;
            if all {
                self.asked_all = Instant::now();
            }
            self.asks.push(Ask::Refresh(all));
        }
    }
    pub fn trouble(&mut self, what: String) {
        self.note = what;
    }

    /// A line from the player page.
    pub fn heard(&mut self, said: &str) {
        let p: Vec<&str> = said.split(CUT).collect();
        let at = |i: usize| p.get(i).copied().unwrap_or("");
        match at(0) {
            "ready" => {
                self.ready = true;
                self.say.push(line(&["vol", &(self.volume * 100.0).round().to_string()]));
                match self.cur {
                    Some(i) => {
                        self.loaded = true;
                        self.note.clear();
                        self.say.push(line(&["cue", &self.songs[i].id]));
                    }
                    None => {
                        self.note = "Loading the top songs".into();
                        self.say.push(line(&["chart", CHART]));
                    }
                }
            }
            "list" => {
                let ids: Vec<String> = at(2).split(',').filter(|s| s.len() == 11).map(String::from).collect();
                if let Some(seed) = at(1).strip_prefix("near:") {
                    self.taste.radio(seed, ids, today());
                    if self.peeking {
                        self.peek();
                    }
                    return;
                }
                if let Some(seed) = at(1).strip_prefix("start:") {
                    self.taste.radio(seed, ids, today());
                    if let Some(i) = self.cur.filter(|i| self.songs[*i].id == seed) {
                        (self.starting, self.picked) = (false, Instant::now());
                        self.queue.clear();
                        self.fill(i);
                        self.note.clear();
                    }
                    return;
                }
                if at(1).starts_with("read:") {
                    let songs: Vec<usize> = ids.iter().map(|s| self.find(s)).collect();
                    let n = self.new_list("New playlist", songs);
                    self.go(Page::List(n));
                    self.name_list(Some(n), None);
                    self.tell(format!("{} songs are on this computer now. Give the playlist a name", ids.len()));
                    return self.read_done();
                }
                if at(1) == "chart" {
                    let ids: Vec<usize> = ids.iter().map(|s| self.find(s)).collect();
                    self.note.clear();
                    self.chart = ids;
                    // The player now holds a list of its own; hand it one song, so the app decides what follows.
                    if let (None, Some(&first)) = (self.cur, self.chart.first()) {
                        self.choose(first);
                        self.queue = self.chart[1..].to_vec();
                        self.say.push(line(&["cue", &self.songs[first].id]));
                        self.loaded = true;
                    }
                    self.explore();
                }
            }
            "nolist" if at(1).starts_with("start:") => {
                if self.cur.is_some_and(|i| at(1).ends_with(&self.songs[i].id)) {
                    (self.starting, self.picked) = (false, Instant::now());
                    self.note.clear();
                }
            }
            "nolist" if at(1).starts_with("near:") => {
                if self.peeking {
                    self.peek();
                }
            }
            "nolist" if at(1).starts_with("read:") => {
                self.tell("That playlist can't be read. It has to be public or unlisted".into());
                self.read_done();
            }
            // Chosen in YouTube's own search.
            "picked" if at(1).len() == 11 => self.pick(at(1)),
            "nolist" => self.note = "YouTube's chart didn't load".into(),
            "state" => {
                // What the player still says about the song before this one doesn't count.
                let other = at(2).len() == 11 && self.cur.is_some_and(|i| self.songs[i].id != at(2));
                let late = self.starting || other && self.picked.elapsed().as_secs_f32() < 2.0;
                let code: i32 = at(1).parse().unwrap_or(-1);
                match code {
                    _ if late => {}
                    1 => {
                        self.playing = true;
                        self.failed = 0;
                        if self.note.starts_with("Skipped") {
                            self.note.clear();
                        }
                        if let (Some(i), false) = (self.cur, self.logged) {
                            self.logged = true;
                            self.log.insert(0, (i, today()));
                            self.log.truncate(MOST);
                            self.recent.retain(|r| *r != i);
                            self.recent.insert(0, i);
                            self.dirty = true;
                        }
                    }
                    2 | 5 => self.playing = false,
                    0 => self.next(),
                    _ => {}
                }
                if let (Some(i), false) = (self.cur, at(3).is_empty()) {
                    let s = &mut self.songs[i];
                    if s.title.is_empty() && s.id == at(2) {
                        (s.title, s.artist) = songs::tidy(at(3), at(4));
                    }
                }
            }
            "time" => {
                (self.time, self.length) = (at(1).parse().unwrap_or(0.0), at(2).parse().unwrap_or(0.0));
                self.timed = Instant::now();
            }
            "error" if self.peeking || self.reading => {}
            "error" => {
                if let Some(i) = self.cur {
                    self.taste.refuse(&self.songs[i].id);
                    self.length = 0.0;
                }
                let name = self.cur.map(|i| self.songs[i].title.clone()).unwrap_or_default();
                self.failed += 1;
                if self.failed > 4 {
                    self.playing = false;
                    self.note = format!("YouTube refuses these songs (error {})", at(1));
                } else {
                    self.next();
                    self.note = format!("Skipped {name}: its owner only allows it on YouTube itself");
                }
            }
            "blocked" => {
                self.playing = false;
                self.note = "Press play once more to start the sound".into();
            }
            "offline" => self.note = "YouTube can't be reached. Check the internet connection".into(),
            "crash" => {
                (self.ready, self.playing, self.loaded, self.starting) = (false, false, false, false);
                self.note = "The video box stopped and is starting again".into();
            }
            _ => {}
        }
    }

    /// The player held a playlist to read it; it gets its song back.
    fn read_done(&mut self) {
        self.reading = false;
        if let Some(i) = self.cur {
            self.say.push(line(&["cue", &self.songs[i].id]));
            self.loaded = true;
        }
    }
    /// A song from outside the app: it joins the results, and plays unless something else does.
    fn pick(&mut self, id: &str) {
        crate::stats::note(&format!("search: picked {id}"));
        let i = self.find(id);
        if self.page != Page::Search {
            self.search_box();
        }
        self.typing = false;
        self.sought = self.typed.trim().into();
        self.results.retain(|r| *r != i);
        self.results.insert(0, i);
        if self.playing {
            self.tell("Your song is at the top of the results. Right-click it to queue it".into());
        } else {
            self.begin(i);
        }
    }
    fn choose(&mut self, i: usize) {
        self.learn();
        (self.peeking, self.peeks) = (false, vec![]);
        if let (Some(c), true) = (self.cur.filter(|c| *c != i), self.logged) {
            self.before.push(c);
            if self.before.len() > 200 {
                self.before.remove(0);
            }
        }
        self.mine.retain(|q| *q != i);
        self.queue.retain(|q| *q != i);
        self.cur = Some(i);
        (self.starting, self.logged, self.picked) = (false, false, Instant::now());
        (self.time, self.length, self.timed) = (0.0, 0.0, Instant::now());
        self.seek_to = None;
    }
    fn play(&mut self, i: usize) {
        self.choose(i);
        self.loaded = true;
        self.playing = true;
        self.say.push(line(&["load", &self.songs[i].id]));
    }
    /// Plays a list from this song on; suggestions follow behind it.
    fn play_from(&mut self, list: &[usize], i: usize) {
        let at = list.iter().position(|s| *s == i).unwrap_or(0);
        self.origin = None;
        self.queue_scroll = Scroll::default();
        self.queue.clear();
        self.play(i);
        self.queue = list[(at + 1).min(list.len())..].iter().filter(|q| **q != i && !self.mine.contains(q)).copied().collect();
        self.top_up();
    }
    fn random(&mut self) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as usize
    }
    fn next(&mut self) {
        self.top_up();
        let i = if !self.mine.is_empty() {
            self.mine.remove(0)
        } else if !self.queue.is_empty() {
            let at = if self.shuffle { self.random() % self.queue.len() } else { 0 };
            self.queue.remove(at)
        } else {
            self.playing = false;
            return;
        };
        self.play(i);
    }
    fn prev(&mut self) {
        if self.now() > 4.0 || self.before.is_empty() {
            self.jump(0.0);
            return;
        }
        let i = self.before.pop().unwrap();
        let (now, n) = (self.cur, self.before.len());
        self.play(i);
        self.before.truncate(n);
        if let Some(c) = now.filter(|c| *c != i) {
            let l = if self.mine.is_empty() { &mut self.queue } else { &mut self.mine };
            l.insert(0, c);
        }
    }
    fn toggle(&mut self) {
        let Some(i) = self.cur else { return };
        if !self.loaded {
            return self.play(i);
        }
        self.time = self.now();
        self.timed = Instant::now();
        self.playing = !self.playing;
        self.say.push(if self.playing { "play" } else { "pause" }.into());
    }
    pub fn pause(&mut self) {
        if self.playing {
            self.toggle();
        }
    }
    fn jump(&mut self, to: f32) {
        (self.time, self.timed) = (to, Instant::now());
        self.say.push(line(&["seek", &format!("{to:.2}"), "1"]));
    }
    /// The position, counted on from what the player last said.
    fn now(&self) -> f32 {
        let t = self.time + if self.playing { self.timed.elapsed().as_secs_f32().min(1.0) } else { 0.0 };
        if self.length > 0.0 { t.min(self.length) } else { t }
    }
    fn like(&mut self, i: usize, on: Id, up: bool) {
        let s = &mut self.songs[i];
        if up {
            (s.like, s.nope) = (!s.like, false);
        } else {
            (s.nope, s.like) = (!s.nope, false);
        }
        let (like, nope) = (s.like, s.nope);
        self.taste.dislike(&self.songs[i].id, nope);
        self.picks.retain(|p| p.0 != i || !nope);
        self.queue.retain(|q| *q != i || !nope);
        self.stale = true;
        self.likes.retain(|l| *l != i);
        self.unliked.retain(|l| *l != i);
        if like && !self.loved.contains(&i) {
            self.likes.insert(0, i);
        } else if !like && self.loved.contains(&i) {
            self.unliked.push(i);
        }
        self.dirty = true;
        self.fields.retain(|f| f.on != on);
        self.fields.push(Field { on, dir: if up { -1.0 } else { 1.0 }, at: Instant::now() });
    }

    // ---- mouse and keys ----

    pub fn hit(&self, x: f32, y: f32) -> Id {
        self.hits.iter().rev().find(|h| h.0.has(x, y)).map_or(Id::None, |h| h.1)
    }
    pub fn over_video(&self, x: f32, y: f32) -> bool {
        self.video.has(x, y)
    }
    pub fn dragging(&self) -> bool {
        self.press.as_ref().is_some_and(|p| p.drag.is_some())
    }
    pub fn held(&self) -> bool {
        self.press.is_some()
    }
    fn list(&mut self, a: Axis) -> &mut Scroll {
        match a {
            Axis::Page => &mut self.page_scroll,
            Axis::Shelf(n) => &mut self.shelves[n as usize],
            Axis::Side => &mut self.side_scroll,
            Axis::Queue => &mut self.queue_scroll,
        }
    }
    fn area(&self, x: f32, y: f32, sideways: bool) -> Option<Axis> {
        self.areas.iter().rev().find(|a| a.0.has(x, y) && a.1.sideways() == sideways).map(|a| a.1)
    }
    fn track(&self, a: Axis) -> Option<R> {
        self.hits.iter().find(|h| h.1 == Id::Bar(a)).map(|h| h.0)
    }
    /// Top and height of a scroll bar's handle, and how far it can travel.
    fn handle(s: &Scroll, t: R) -> (f32, f32, f32) {
        let h = (t.h * t.h / (t.h + s.max)).max(36.0);
        let way = (t.h - 12.0 - h).max(1.0);
        (t.y + 6.0 + way * (s.pos / s.max.max(1.0)), h, way)
    }
    fn bar_to(&mut self, a: Axis, y: f32) {
        let Some(t) = self.track(a) else { return };
        let (hold, still) = (self.hold, !self.motion);
        let s = self.list(a);
        let (_, _, way) = App::handle(s, t);
        s.put((y - hold - t.y - 6.0) / way * s.max, still);
    }
    fn slide_to(&mut self, x: f32) {
        let Some(a) = self.hits.iter().find(|h| h.1 == self.down).map(|h| h.0) else { return };
        let v = ((x - a.x - 7.0) / (a.w - 14.0)).clamp(0.0, 1.0);
        if self.down == Id::Seek {
            self.seek_to = Some(v);
        } else if (self.volume - v).abs() > 0.002 {
            self.volume = v;
            self.say.push(line(&["vol", &(v * 100.0).round().to_string()]));
        }
    }

    /// Returns whether anything changed on screen, so that plain mouse movement costs no drawing.
    pub fn mouse_move(&mut self, x: f32, y: f32) -> bool {
        let was = self.hit(self.mouse.0, self.mouse.1);
        self.mouse = (x, y);
        self.moved = Instant::now();
        self.follow(x, y);
        self.press.is_some() || self.hit(x, y) != was
    }
    fn follow(&mut self, x: f32, y: f32) {
        if matches!(self.down, Id::Seek | Id::Volume) {
            return self.slide_to(x);
        }
        if let Id::Bar(a) = self.down {
            return self.bar_to(a, y);
        }
        let Some(p) = &self.press else { return };
        let (dx, dy) = (x - p.x, y - p.y);
        let mut drag = p.drag;
        if drag.is_none() && dx.abs().max(dy.abs()) > 6.0 {
            drag = self.area(p.x, p.y, dx.abs() > dy.abs());
            if let Some(a) = drag {
                self.list(a).grab();
                self.down = Id::None;
                let q = self.press.as_mut().unwrap();
                q.drag = drag;
                q.last = if a.sideways() { x } else { y };
                q.at = Instant::now();
            }
        } else if let Some(a) = drag {
            let still = !self.motion;
            let c = if a.sideways() { x } else { y };
            let q = self.press.as_mut().unwrap();
            let (d, ms) = (q.last - c, q.at.elapsed().as_secs_f32() * 1000.0);
            (q.last, q.at) = (c, Instant::now());
            self.list(a).drag(d, ms, still);
        }
    }
    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        self.down = self.hit(x, y);
        self.typing &= matches!(self.down, Id::Find | Id::Empty | Id::Name | Id::Named);
        if !self.typing && !matches!(self.down, Id::Name | Id::Named) {
            self.naming = None;
        }
        let under: Vec<Axis> = self.areas.iter().filter(|a| a.0.has(x, y)).map(|a| a.1).collect();
        for a in under {
            let s = self.list(a);
            s.grab();
            s.drop(true);
        }
        self.press = Some(Press { x, y, last: 0.0, at: Instant::now(), drag: None });
        match self.down {
            Id::Seek if self.length > 0.0 => {
                self.seek.held = true;
                self.slide_to(x);
            }
            Id::Volume => {
                self.vol.held = true;
                self.slide_to(x);
            }
            Id::Seek => self.down = Id::None,
            Id::Bar(a) => {
                if let Some(t) = self.track(a) {
                    // Beside the handle, the handle comes to the mouse.
                    let (top, h, _) = App::handle(self.list(a), t);
                    self.hold = if y >= top && y <= top + h { y - top } else { h / 2.0 };
                    self.list(a).grab();
                    self.bar_to(a, y);
                }
            }
            _ => {}
        }
    }
    pub fn mouse_up(&mut self, x: f32, y: f32) {
        let down = std::mem::replace(&mut self.down, Id::None);
        (self.seek.held, self.vol.held) = (false, false);
        if let Id::Bar(a) = down {
            self.list(a).drop(true);
        }
        if down == Id::Seek {
            if let Some(v) = self.seek_to.take() {
                self.jump(v * self.length);
            }
        }
        if let Some(p) = self.press.take() {
            if let Some(a) = p.drag {
                self.list(a).drop(p.at.elapsed().as_millis() > 80);
                return;
            }
        }
        if down != Id::None && self.hit(x, y) == down {
            self.click(down, Some((x, y)));
        }
    }
    /// The mouse was taken away in the middle of something.
    pub fn cancel(&mut self) {
        if let Id::Bar(a) = std::mem::replace(&mut self.down, Id::None) {
            self.list(a).drop(true);
        }
        (self.seek.held, self.vol.held, self.seek_to) = (false, false, None);
        if let Some(Press { drag: Some(a), .. }) = self.press.take() {
            self.list(a).drop(true);
        }
    }
    pub fn wheel(&mut self, x: f32, y: f32, notches: f32, sideways: bool) {
        self.menu = None;
        let still = !self.motion;
        if let Some(a) = self.area(x, y, sideways) {
            self.list(a).wheel(notches * 110.0, still);
        } else if !sideways && self.hit(x, y) == Id::Volume {
            self.volume = (self.volume - notches * 0.04).clamp(0.0, 1.0);
            self.say.push(line(&["vol", &(self.volume * 100.0).round().to_string()]));
        }
    }

    pub fn click(&mut self, id: Id, at: Option<(f32, f32)>) {
        if let (Id::Play | Id::Prev | Id::Next, true) = (id, self.motion) {
            let b = self.hits.iter().find(|h| h.1 == id).map_or(R::default(), |h| h.0);
            let (x, y) = at.unwrap_or((b.x + b.w / 2.0, b.y + b.h / 2.0));
            self.ripples.push(Ripple { on: id, x: x - b.x, y: y - b.y, at: Instant::now() });
        }
        match id {
            Id::Nav(p) => self.go(p),
            Id::Now => self.go(if self.page == Page::Now { Page::Home } else { Page::Now }),
            Id::Minimize => self.fx.minimize = true,
            Id::Maximize => self.fx.maximize = true,
            Id::Close => self.fx.close = true,
            Id::Tile(_, i) => self.begin(i),
            Id::Row(_, i) if matches!(self.page, Page::Liked | Page::List(_)) => {
                let list = self.rows();
                self.play_from(&list, i);
            }
            Id::Row(_, i) => self.begin(i),
            Id::PlayAll | Id::MixAll => {
                let mut list = self.rows();
                if id == Id::MixAll {
                    for n in (1..list.len()).rev() {
                        let k = self.random() % (n + 1);
                        list.swap(n, k);
                    }
                }
                if let Some(&first) = list.first() {
                    self.play_from(&list, first);
                }
            }
            Id::Connect => self.asks.push(Ask::Connect),
            Id::Refresh => {
                self.about = "Loading your library".into();
                self.asks.push(Ask::Refresh(true));
            }
            Id::PlayShelf(n) => {
                let list = self.on_shelf(n);
                if let Some(&first) = list.first() {
                    self.play_from(&list, first);
                }
            }
            Id::Turn(n, on) => {
                let (page, still) = (self.leaf, !self.motion);
                self.shelves[n as usize].turn(page, on, still);
            }
            Id::Import => self.fx.import = true,
            Id::Add(i) => {
                let from = (if let Page::Add(_) = self.page { self.came.0 } else { self.page }, if matches!(self.page, Page::Add(_)) { self.came.1 } else { self.page_scroll });
                self.go(Page::Add(i));
                self.came = from;
            }
            Id::Return => self.go_back(),
            Id::Bar(_) => {}
            Id::AllLiked => self.go(Page::Liked),
            Id::AllYours => self.go(Page::You),
            Id::Into(n) => {
                if let (Page::Add(i), Some(l)) = (self.page, self.lists.get_mut(n)) {
                    let (id, title) = (l.about.id.clone(), l.about.title.clone());
                    if l.here() {
                        let songs = l.songs.get_or_insert_with(Vec::new);
                        let new = !songs.contains(&i);
                        if new {
                            songs.push(i);
                            l.about.count = songs.len();
                            self.dirty = true;
                        }
                        self.go_back();
                        let name = self.names(i).0;
                        return self.tell(if new { format!("Added {name} to {title}") } else { format!("{name} is already in {title}") });
                    }
                    self.asks.push(Ask::Add(id, self.songs[i].id.clone()));
                    self.go_back();
                    self.tell(format!("Adding to {title}"));
                }
            }
            Id::Take(n) => {
                let Page::List(p) = self.page else { return };
                let l = &mut self.lists[p];
                if l.here() {
                    let title = l.about.title.clone();
                    if let Some(s) = l.songs.as_mut().filter(|s| n < s.len()) {
                        let i = s.remove(n);
                        l.about.count = s.len();
                        self.dirty = true;
                        self.tell(format!("Took {} out of {title}", self.names(i).0));
                    }
                    return;
                }
                let (Some(e), Some(i)) = (l.entries.get(n).cloned(), l.songs.as_ref().and_then(|s| s.get(n)).copied()) else { return };
                if self.sure.as_ref() == Some(&e) {
                    self.asks.push(Ask::Remove(l.about.id.clone(), e));
                    self.sure = None;
                } else {
                    let to = l.about.title.clone();
                    self.sure = Some(e);
                    self.tell(format!("Press once more to take {} out of {to}", self.names(i).0));
                }
            }
            Id::Queued(i) => self.play(i),
            Id::Heart(i) => self.like(i, id, true),
            Id::Like | Id::BigLike => self.cur.into_iter().for_each(|i| self.like(i, id, true)),
            Id::Dislike | Id::BigDislike => self.cur.into_iter().for_each(|i| self.like(i, id, false)),
            Id::Shuffle => self.shuffle = !self.shuffle,
            Id::Prev => self.prev(),
            Id::Play => self.toggle(),
            Id::Next => {
                let skipped = self.length > 0.0 && self.now() < 30.0 && self.now() / self.length < 0.25;
                self.next();
                // The rest should take the hint, unless it is a list the user chose.
                if let (true, Some(from)) = (skipped, self.origin) {
                    self.queue.clear();
                    self.fill(from);
                }
            }
            Id::Lights => {
                self.lights = !self.lights;
                self.fx.lights = Some(self.lights);
            }
            Id::Radio => {
                if let Some(i) = self.cur {
                    self.queue_from(i, self.now().max(0.1));
                }
            }
            Id::NewList(song) => self.name_list(None, song),
            Id::Name => self.typing = true,
            Id::Named => self.named(),
            Id::More => {
                if let (Page::List(n), (x, y)) = (self.page, at.unwrap_or(self.mouse)) {
                    self.menu = Some(Menu { library: false, list: Some(n), sure: false, song: 0, x, y, row: None, queued: false, at: Instant::now() });
                }
            }
            Id::Browse => self.fx.browse = Some(self.typed.trim().into()),
            Id::Here => self.click(Id::Now, None),
            Id::Find => self.search_box(),
            Id::Empty => {
                self.search_box();
                self.typed.clear();
                self.look();
            }
            Id::Shade => self.menu = None,
            Id::Menu(what) => self.act(what),
            Id::None | Id::Seek | Id::Volume => {}
        }
    }
    // ---- the right-click menu ----

    /// Opens the menu of the song at this point, or closes it.
    pub fn right_click(&mut self, x: f32, y: f32) {
        if self.menu.take().is_some() {
            // The menu hides what lies behind it.
            self.hits.retain(|h| !matches!(h.1, Id::Shade | Id::Menu(_)));
        }
        let ids: Vec<Id> = self.hits.iter().rev().filter(|h| h.0.has(x, y)).map(|h| h.1).collect();
        let row = ids.iter().find_map(|i| if let Id::Row(n, _) = i { Some(*n) } else { None });
        let queued = ids.iter().any(|i| matches!(i, Id::Queued(_)));
        let song = ids.iter().find_map(|i| match i {
            Id::Tile(_, i) | Id::Row(_, i) | Id::Queued(i) => Some(*i),
            Id::Here => self.cur,
            _ => None,
        });
        let list = ids.iter().find_map(|i| if let Id::Nav(Page::List(n)) = i { Some(*n) } else { None });
        let library = self.library == Library::In && ids.contains(&Id::Nav(Page::Liked));
        self.menu = song.or((library || list.is_some()).then_some(0)).map(|song| Menu { library, list, sure: false, song, x, y, row, queued, at: Instant::now() });
    }
    pub fn unmenu(&mut self) {
        self.menu = None;
    }
    fn menu_lines(&self, m: &Menu) -> Vec<(Do, &'static str, &'static [S])> {
        if m.library {
            return vec![(Do::Refresh, "Refresh the library", &RELOAD), (Do::Disconnect, "Disconnect the library", &CROSS)];
        }
        if let Some(n) = m.list {
            return match self.lists[n].here() {
                true if m.sure => vec![(Do::DeleteNow, "Delete it for good", &CROSS), (Do::Keep, "Keep it", &BEHIND)],
                true => vec![(Do::Rename, "Rename", &PENCIL), (Do::Delete, "Delete the playlist", &CROSS)],
                false => vec![(Do::Copy, "Copy to this computer", &PLUS), (Do::Refresh, "Refresh the library", &RELOAD), (Do::Disconnect, "Disconnect the library", &CROSS)],
            };
        }
        let s = &self.songs[m.song];
        let mut l: Vec<(Do, &'static str, &'static [S])> = vec![(Do::Radio, "Start radio", &STAR), (Do::PlayNext, "Play next", &NEXT_UP)];
        if m.queued {
            l.push((Do::Unqueue, "Remove from queue", &LESS));
        }
        if !self.mine.contains(&m.song) {
            l.push((Do::Queue, "Add to queue", &QUEUE));
        }
        l.push((Do::Playlist, "Add to a playlist", &PLUS));
        if let (Page::List(p), Some(n)) = (self.page, m.row) {
            if self.lists[p].here() || self.writes && self.lists[p].entries.len() > n {
                l.push((Do::TakeOut, "Remove from this playlist", &LESS));
            }
        }
        l.push(if s.like { (Do::Like, "Remove from liked", &FULL_HEART) } else { (Do::Like, "Like", &LIKE) });
        l.push(if s.nope { (Do::Dislike, "Suggest it again", &NOPED) } else { (Do::Dislike, "Don't suggest this", &NOPE) });
        if !s.artist.is_empty() {
            l.push((Do::Artist, "More from this artist", &PERSON));
        }
        l.push((Do::Link, "Copy link", &LINK));
        if self.page == Page::Past && m.row.is_some() {
            l.push((Do::Forget, "Remove from history", &CROSS));
        }
        l
    }
    fn act(&mut self, what: Do) {
        let Some(m) = self.menu.take() else { return };
        let i = m.song;
        match what {
            Do::Radio if self.cur == Some(i) => self.click(Id::Radio, None),
            Do::Radio => self.begin(i),
            Do::PlayNext => self.enqueue(i, true),
            Do::Queue => self.enqueue(i, false),
            Do::Unqueue => {
                self.mine.retain(|q| *q != i);
                self.queue.retain(|q| *q != i);
            }
            Do::Refresh => self.click(Id::Refresh, None),
            Do::Disconnect => {
                self.asks.push(Ask::Disconnect);
                // The player's own sign-in goes too.
                self.say.push("forget".into());
            }
            Do::Rename => self.name_list(m.list, None),
            Do::Delete => self.menu = Some(Menu { sure: true, at: Instant::now(), ..m }),
            Do::DeleteNow => {
                if let Some(id) = m.list.map(|n| self.lists[n].about.id.clone()) {
                    self.relist(|l| l.retain(|l| l.about.id != id));
                    self.dirty = true;
                }
            }
            Do::Keep => {}
            Do::Copy => {
                if let Some(l) = m.list.map(|n| &self.lists[n]) {
                    let (id, here) = (l.about.id.clone(), l.songs.is_some());
                    if here {
                        self.copy_list(&id);
                    } else {
                        self.copying = Some(id.clone());
                        self.asks.push(Ask::Songs(id));
                    }
                }
            }
            Do::Playlist => self.click(Id::Add(i), None),
            Do::TakeOut => {
                if let (Page::List(p), Some(e)) = (self.page, m.row) {
                    // Choosing it in the menu is clear enough; no second press.
                    self.sure = self.lists[p].entries.get(e).cloned();
                    self.click(Id::Take(e), None);
                }
            }
            Do::Like => self.like(i, Id::Heart(i), true),
            Do::Dislike => {
                self.like(i, Id::None, false);
                let name = self.names(i).0;
                self.tell(if self.songs[i].nope { format!("{name} won't be suggested") } else { format!("{name} may be suggested again") });
            }
            Do::Artist => {
                self.search_box();
                self.typed = self.songs[i].artist.clone();
                self.look();
                self.search();
                self.typing = false;
            }
            Do::Link => {
                self.fx.copy = Some(format!("https://music.youtube.com/watch?v={}", self.songs[i].id));
                self.tell("Link copied".into());
            }
            Do::Forget => {
                if let Some(n) = m.row.filter(|n| *n < self.log.len()) {
                    self.log.remove(n);
                    if !self.log.iter().any(|l| l.0 == i) {
                        self.recent.retain(|r| *r != i);
                    }
                    self.dirty = true;
                }
            }
        }
    }

    // ---- searching ----

    fn search_box(&mut self) {
        if self.page != Page::Search {
            let from = self.place();
            self.go(Page::Search);
            self.under = from;
        }
        (self.typing, self.naming) = (true, None);
    }
    /// A typed character, as Windows sends it.
    pub fn text(&mut self, c: char) {
        let naming = self.naming.is_some();
        let (t, most) = match &mut self.naming {
            Some(n) => (&mut n.text, 60),
            None => (&mut self.typed, 200),
        };
        match c {
            '\u{8}' => drop(t.pop()),
            '\u{7f}' => {
                let end = t.trim_end().rfind(' ').map_or(0, |n| n + 1);
                t.truncate(end);
            }
            '\r' if naming => return self.named(),
            '\r' => return self.search(),
            '\u{1b}' => {
                (self.typing, self.naming) = (false, None);
                return;
            }
            '\u{16}' => {
                self.fx.paste = true;
                return;
            }
            c if !c.is_control() && t.chars().count() < most => t.push(c),
            _ => return,
        }
        if !naming {
            self.look();
        }
    }
    /// Finds the typed words among the songs the app knows.
    fn look(&mut self) {
        self.page_scroll = Scroll::default();
        let t = self.typed.to_lowercase();
        let words: Vec<&str> = t.split_whitespace().collect();
        self.local.clear();
        if self.typed.trim() != self.sought {
            (self.results, self.sought, self.seeking) = (vec![], String::new(), false);
        }
        if words.is_empty() {
            return;
        }
        // Songs that mean something to the user come first.
        let first = self.recent.iter().copied().chain(self.liked()).chain(0..self.songs.len());
        let mut had = HashSet::new();
        self.local = first
            .filter(|i| had.insert(*i))
            .filter(|i| {
                let s = &self.songs[*i];
                let name = format!("{} {}", s.title, s.artist).to_lowercase();
                !s.title.is_empty() && words.iter().all(|w| name.contains(w))
            })
            .take(8)
            .collect();
    }
    /// Asks YouTube. Google allows few of these a day, so only when Enter is pressed.
    fn search(&mut self) {
        let what = self.typed.trim().to_string();
        match link(&what) {
            Some(Link::Song(id)) => return self.pick(&id),
            Some(Link::Playlist(_)) if self.playing => return self.tell("Pause the song first. The player reads the playlist".into()),
            Some(Link::Playlist(id)) if self.ready => {
                (self.reading, self.peeking, self.loaded) = (true, false, false);
                self.peeks.clear();
                self.tell("Reading the playlist".into());
                return self.say.push(line(&["read", &id]));
            }
            _ => {}
        }
        if !what.is_empty() && self.library != Library::In {
            self.fx.browse = Some(what);
            return;
        }
        if what.is_empty() || what == self.sought {
            return;
        }
        if let Some(a) = self.answers.get(&what) {
            (self.results, self.sought) = (a.clone(), what);
        } else {
            (self.sought, self.seeking) = (what.clone(), true);
            self.asks.push(Ask::Search(what));
        }
    }

    pub fn key(&mut self, k: u16, ctrl: bool) -> bool {
        if self.typing {
            return false;
        }
        match (k, ctrl) {
            (0x1b, _) if self.menu.is_some() => self.menu = None,
            (0x46, true) => self.search_box(),
            (0x1b, _) if self.page == Page::Search => self.go(self.under),
            (0x20, _) => self.click(Id::Play, None),
            (0x25, true) => self.click(Id::Prev, None),
            (0x27, true) => self.click(Id::Next, None),
            (0x25, _) if self.length > 0.0 => self.jump((self.now() - 5.0).max(0.0)),
            (0x27, _) if self.length > 0.0 => self.jump((self.now() + 5.0).min(self.length - 1.0)),
            (0x1b, _) if self.page == Page::Now => self.go(Page::Home),
            (0x1b, _) if matches!(self.page, Page::Add(_)) => self.go_back(),
            _ => return false,
        }
        true
    }

    fn liked(&self) -> Vec<usize> {
        self.likes.iter().chain(self.loved.iter().filter(|i| self.songs[**i].like)).copied().collect()
    }
    pub fn go(&mut self, p: Page) {
        if p == self.page {
            return;
        }
        if self.stale {
            self.suggest();
        }
        let from = self.chosen_now(self.chosen.1.elapsed().as_secs_f32() * 1000.0);
        self.page = p;
        (self.sure, self.menu, self.typing, self.naming) = (None, None, false, None);
        self.page_scroll = Scroll::default();
        self.turned = Instant::now();
        self.chosen = (from, Instant::now());
        // Always asked for again, because it may have changed on the website.
        self.ask_songs();
    }
    /// The page whose tab is lit; choosing a playlist belongs to the page it started from.
    fn place(&self) -> Page {
        match (self.page, self.came.0) {
            (Page::Add(_), Page::Search) | (Page::Search, _) => self.under,
            (Page::Add(_), p) => p,
            (p, _) => p,
        }
    }
    fn go_back(&mut self) {
        let (p, scroll) = self.came;
        self.go(p);
        self.page_scroll = scroll;
    }
    /// Top and bottom of a tab in the side panel.
    fn nav_at(&self, p: Page) -> [f32; 2] {
        let (top, h) = match p {
            Page::Home => (22.0, 44.0),
            Page::You => (68.0, 44.0),
            Page::Liked => (114.0, 44.0),
            Page::Past => (160.0, 44.0),
            Page::Now => (206.0, 44.0),
            Page::List(i) => (LISTS + i as f32 * 42.0 - self.side_scroll.shown(), 40.0),
            Page::Add(_) | Page::Search => return self.nav_at(self.place()),
        };
        [top, top + h]
    }
    /// The edge in front leaves first; the other one catches up and swings a little.
    fn chosen_now(&self, t: f32) -> [f32; 2] {
        let (from, to) = (self.chosen.0, self.nav_at(self.place()));
        let (fast, slow) = (ease(t / 240.0), swing(t / 430.0));
        let k = if to[0] > from[0] { [slow, fast] } else { [fast, slow] };
        [from[0] + (to[0] - from[0]) * k[0], from[1] + (to[1] - from[1]) * k[1]]
    }

    // ---- drawing ----

    /// Moves a button's animation on and says where it is now.
    fn button(&mut self, id: Id, a: R, lift: f32, dt: f32) -> Button {
        self.hits.push((a, id));
        let over = !self.dragging() && matches!(self.down, Id::None) && self.press.is_none() || self.down == id;
        let over = over && self.hit(self.mouse.0, self.mouse.1) == id;
        let still = !self.motion;
        let b = self.buttons.entry(id).or_default();
        self.busy |= b.step(over, over && self.down == id, lift, dt, still);
        *b
    }
    fn hover(g: &Gfx, a: R, rad: f32, k: f32) {
        if k > 0.01 {
            g.glass(a, rad, rgba(0xffffff, 0.30 * k), rgba(0xffffff, 0.12 * k), rgba(0xffffff, 0.34 * k));
        }
    }
    /// A square icon button with everything that can happen on it.
    fn icon(&mut self, g: &mut Gfx, id: Id, a: R, icon: &'static [S], c: Color, lift: f32, dt: f32) {
        let b = self.button(id, a, lift, dt);
        let a = R { y: a.y + b.lift, ..a };
        g.place(1.0 - 0.08 * b.press, a.x + a.w / 2.0, a.y + a.h / 2.0);
        App::hover(g, a, 12.0, b.hover);
        g.icon(icon, a.x + a.w / 2.0 - 10.0, a.y + a.h / 2.0 - 10.0, 20.0, c);
        self.waves(g, id, a, 12.0, INK);
        g.place(1.0, 0.0, 0.0);
        self.push_out(g, id, a.x + a.w / 2.0, a.y + a.h / 2.0);
    }
    /// The ripple from the point of the click.
    fn waves(&mut self, g: &Gfx, id: Id, a: R, rad: f32, c: Color) {
        for p in self.ripples.iter().filter(|p| p.on == id) {
            let t = p.at.elapsed().as_secs_f32() / 0.52;
            let k = ease(t);
            g.within(a, rad);
            g.disc(a.x + p.x, a.y + p.y, 40.0 * k, alpha(c, 0.16 * (1.0 - t).max(0.0)));
            g.ring(a.x + p.x, a.y + p.y, 40.0 * k, alpha(c, 0.75 * (1.0 - t).max(0.0)), 5.0);
            g.unfade();
        }
    }
    /// The small force field of like and dislike.
    fn push_out(&mut self, g: &Gfx, id: Id, x: f32, y: f32) {
        if !self.motion {
            return;
        }
        let c = self.accent();
        for f in self.fields.iter().filter(|f| f.on == id) {
            for i in 0..2 {
                let t = (f.at.elapsed().as_secs_f32() * 1000.0 - i as f32 * 110.0) / 620.0;
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let k = ease(t);
                let show = if t < 0.2 { t / 0.2 } else { (1.0 - t) / 0.8 } * 0.95;
                let (rad, y) = (23.0 * (0.45 + 0.8 * k), y + f.dir * (6.0 + 28.0 * k));
                g.arc(x, y, rad, f.dir, alpha(c, 0.22 * show), 9.0);
                g.arc(x, y, rad, f.dir, alpha(c, show), 3.0);
            }
        }
    }
    fn accent(&self) -> Color {
        [self.accent[0], self.accent[1], self.accent[2], 1.0]
    }
    fn art(&mut self, g: &mut Gfx, i: usize, a: R, rad: f32, glow: bool) {
        self.want(i);
        match &self.songs[i].art {
            Some(p) => {
                if glow {
                    g.glow(a, rad, 22.0, alpha(p.main, 0.15));
                    g.glow(a, rad, 8.0, alpha(p.accent, 0.10));
                }
                g.image(i, &p.pixels, songs::ART, a, rad);
                g.outline(a, rad, alpha(p.accent, 0.26), 1.0);
            }
            None => {
                g.rrect(a, rad, rgba(0xffffff, 0.10));
                g.icon(&DISC, a.x + a.w / 2.0 - 12.0, a.y + a.h / 2.0 - 12.0, 24.0, rgba(0xffffff, 0.35));
            }
        }
    }
    fn names(&self, i: usize) -> (String, String) {
        let s = &self.songs[i];
        (if s.title.is_empty() { "Loading".into() } else { s.title.clone() }, s.artist.clone())
    }

    fn slider(g: &Gfx, s: &Slider, a: R, c: Color) {
        let y = a.y + a.h / 2.0;
        let x = |v: f32| a.x + 7.0 + v * (a.w - 14.0);
        let gap = (x(s.front) - x(s.back)).abs().min(64.0);
        let front = x(s.front);
        let left = if s.front >= s.back { front - gap } else { front } - 7.0;
        let h = 14.0 - (gap * 0.12).min(5.0);
        g.rrect(r(a.x, y - 2.0, a.w, 4.0), 2.0, rgba(0xffffff, 0.3));
        g.rrect(r(a.x, y - 2.0, left + 7.0 - a.x, 4.0), 2.0, c);
        g.rrect(r(left - 1.0, y - h / 2.0, gap + 16.0, h + 2.0), h / 2.0 + 1.0, rgba(0x080418, 0.22));
        g.rrect(r(left, y - h / 2.0, gap + 14.0, h), h / 2.0, rgb(0xffffff));
    }

    pub fn draw(&mut self, g: &mut Gfx) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32() * 1000.0;
        // After a pause in drawing, start from here rather than jump.
        let dt = if self.busy || self.calm { dt.min(50.0) } else { dt.min(8.0) };
        self.last = now;
        if self.fades.is_some_and(|t| t <= now) {
            self.fades = None;
            self.sure = None;
            self.note.clear();
        }
        self.busy = false;
        self.frame += 1;
        self.hits.clear();
        self.areas.clear();
        self.ripples.retain(|p| p.at.elapsed().as_millis() < 520);
        self.fields.retain(|p| p.at.elapsed().as_millis() < 740);

        let art = self.cur.and_then(|i| self.songs[i].art.as_ref());
        let (main, accent) = art.map_or((songs::MAIN, songs::ACCENT), |a| (a.main, a.accent));
        for i in 0..3 {
            self.busy |= near(&mut self.tint[i], main[i], 260.0, dt);
            self.busy |= near(&mut self.accent[i], accent[i], 260.0, dt);
        }
        g.begin(if self.glass { [0.0; 4] } else { rgb(0x1b1630) });
        if let Some(i) = self.cur {
            self.want(i);
        }
        // The record speeds up and slows down like a real one.
        let spinning = near(&mut self.spin, self.playing as u8 as f32, 420.0, dt);
        self.turn = (self.turn + self.spin * dt / 1000.0 * std::f32::consts::TAU / 9.0) % std::f32::consts::TAU;
        self.draw_side(g, dt);
        self.place_video(self.video_goal());
        let t = self.turned.elapsed().as_secs_f32() / 0.32;
        let k = if self.motion { ease(t) } else { 1.0 };
        self.busy |= t < 1.0 && self.motion;
        match self.page {
            Page::Now => self.draw_now(g, dt, k),
            _ => {
                self.draw_main(g, dt, k);
                self.draw_queue(g, r(self.w - 372.0, 264.0, 356.0, self.h - 368.0), dt);
            }
        }
        self.draw_lights(g, dt);
        self.draw_bar(g, dt);
        self.draw_find(g, dt);
        self.draw_buttons(g, dt);
        self.draw_menu(g, dt);
        self.forget(g);
        // Seen only until YouTube's player covers it.
        g.rect(self.video, rgb(0x000000));
        self.busy |= !self.ripples.is_empty() || !self.fields.is_empty();
        let glowing = self.lights && self.playing || self.glow > 0.0 || self.motion && (self.playing || spinning);
        self.animating = self.busy || glowing;
        self.calm = glowing && !self.busy;
    }

    /// Lets go of pictures that haven't been on screen for longest.
    fn forget(&mut self, g: &mut Gfx) {
        if self.frame % 64 != 0 {
            return;
        }
        let mut held: Vec<(u32, usize)> = self.songs.iter().enumerate().filter(|s| s.1.art.is_some()).map(|s| (s.1.seen, s.0)).collect();
        if held.len() > PICTURES {
            held.sort();
            for (seen, i) in &held[..held.len() - PICTURES] {
                if self.frame - seen > 2 {
                    (self.songs[*i].art, self.songs[*i].asked) = (None, false);
                    g.forget(*i);
                }
            }
        }
    }

    fn now_width(&self) -> f32 {
        (self.w - 640.0).min((self.h - 330.0) * 16.0 / 9.0).max(356.0)
    }
    fn video_goal(&self) -> R {
        if self.page == Page::Now {
            let w = self.now_width();
            r(224.0, 60.0, w, w * 9.0 / 16.0)
        } else {
            r(self.w - 372.0, 52.0, 356.0, 200.0)
        }
    }
    /// Lets the video glide to its new place. A resized window moves it at once.
    fn place_video(&mut self, to: R) {
        let turned = self.turned.elapsed().as_secs_f32() < 0.05;
        if to != self.video_to {
            if !turned || !self.motion || self.video_to.w == 0.0 {
                self.video_left = Instant::now().checked_sub(GONE).unwrap_or(self.video_left);
                self.video_from = to;
            } else {
                self.video_left = Instant::now();
                self.video_from = self.video;
            }
            self.video_to = to;
        }
        self.video_now();
    }
    fn video_now(&mut self) {
        let to = self.video_to;
        let t = self.video_left.elapsed().as_secs_f32() / 0.46;
        self.busy |= t < 1.0;
        self.video = if t >= 1.0 { to } else { between(self.video_from, to, ease(t)) };
    }
    /// Where the video will rest, which is the size the page should lay itself out for.
    pub fn video_rest(&self) -> R {
        self.video_to
    }

    fn draw_side(&mut self, g: &mut Gfx, dt: f32) {
        let a = r(12.0, 12.0, 192.0, self.h - 116.0);
        g.glass(a, 14.0, rgba(0xffffff, 0.23), rgba(0xffffff, 0.14), rgba(0xffffff, 0.26));
        // Connecting only shows up while there is something to connect.
        let ask = match self.library {
            _ if !self.keyed => None,
            Library::Out => Some(("Library not connected", "Connect")),
            Library::Waiting => Some(("Finish in your browser", "Open the page again")),
            Library::In if !self.writes => Some(("Playlists can't be changed", "Connect again")),
            _ => None,
        };
        let end = self.h - 112.0 - if ask.is_some() { 84.0 } else { 0.0 };
        if let Some((why, name)) = ask {
            g.text(why, Font::Body, r(a.x + 16.0, end + 6.0, a.w - 24.0, 20.0), Align::Left, MUTED);
            self.pill(g, Id::Connect, name, None, a.x + 10.0, end + 30.0, false, 0.0, dt);
        }
        let shelf = r(a.x, LISTS, a.w, (end - LISTS).max(0.0));
        self.areas.push((shelf, Axis::Side));
        let count = self.lists.len();
        self.busy |= self.side_scroll.step(count as f32 * 42.0 - shelf.h, dt);
        let t = if self.motion { self.chosen.1.elapsed().as_secs_f32() * 1000.0 } else { 1000.0 };
        self.busy |= t < 430.0;
        let [top, low] = self.chosen_now(t);
        // At rest on a playlist, the box scrolls away with it.
        let rest = matches!(self.place(), Page::List(_)) && t >= 430.0;
        if rest {
            g.clip(shelf);
        }
        if !rest || low > shelf.y && top < shelf.y + shelf.h {
            g.glass(r(20.0, top, 176.0, low - top), 10.0, rgba(0xffffff, 0.26), rgba(0xffffff, 0.20), rgba(0xffffff, 0.30));
        }
        if rest {
            g.unclip();
        }
        for (p, name, icon) in [(Page::Home, "Home", &HOME[..]), (Page::You, "For you", &STAR[..]), (Page::Liked, "Liked music", &FULL_HEART[..]), (Page::Past, "History", &LATER[..]), (Page::Now, "Now playing", &DISC[..])] {
            let [y, _] = self.nav_at(p);
            self.tab(g, p, r(20.0, y, 176.0, 44.0), dt);
            g.icon(icon, 32.0, y + 12.0, 20.0, INK);
            g.text(name, if p == self.place() { Font::Bold } else { Font::Body }, r(64.0, y, 124.0, 44.0), Align::Left, INK);
        }
        if let Some(n) = &self.naming {
            let (t, q) = (n.text.clone(), r(18.0, LISTS - 40.0, 180.0, 36.0));
            self.button(Id::Name, q, 0.0, dt);
            g.glass(q, 10.0, rgba(0xffffff, 0.30), rgba(0xffffff, 0.20), rgba(0xffffff, 0.50));
            self.field(g, &t, "Playlist name", r(q.x + 12.0, q.y, q.w - 50.0, q.h), self.typing);
            self.icon(g, Id::Named, r(q.x + q.w - 36.0, q.y, 36.0, 36.0), &CHECK, INK, 0.0, dt);
        } else {
            g.text("Playlists", Font::Bold, r(32.0, LISTS - 34.0, 120.0, 24.0), Align::Left, MUTED);
            self.icon(g, Id::NewList(None), r(162.0, LISTS - 40.0, 36.0, 36.0), &PLUS, INK, 0.0, dt);
        }
        if count == 0 {
            g.text("Make one with +", Font::Body, r(32.0, LISTS + 4.0, 156.0, 24.0), Align::Left, MUTED);
            return;
        }
        g.clip(shelf);
        let first = self.hits.len();
        for i in 0..count {
            let p = Page::List(i);
            let [y, _] = self.nav_at(p);
            if y > shelf.y - 42.0 && y < shelf.y + shelf.h {
                self.tab(g, p, r(20.0, y, 176.0, 40.0), dt);
                let name = self.lists[i].about.title.clone();
                g.text(&name, if p == self.place() { Font::Bold } else { Font::Body }, r(32.0, y, 152.0, 40.0), Align::Left, INK);
            }
        }
        g.unclip();
        for h in &mut self.hits[first..] {
            h.0 = shelf.cut(h.0);
        }
        self.bar(g, Axis::Side, shelf, dt);
    }
    fn tab(&mut self, g: &Gfx, p: Page, q: R, dt: f32) {
        let b = self.button(Id::Nav(p), q, 0.0, dt);
        if p != self.page {
            App::hover(g, q, 10.0, b.hover);
        }
    }

    fn draw_find(&mut self, g: &mut Gfx, dt: f32) {
        let a = r(216.0, 8.0, (self.w - 604.0).min(460.0), 36.0);
        let b = self.button(Id::Find, a, 0.0, dt);
        let k = if self.typing && self.naming.is_none() { 1.0 } else { b.hover.clamp(0.0, 1.0) * 0.5 };
        g.glass(a, 18.0, rgba(0xffffff, 0.16 + 0.12 * k), rgba(0xffffff, 0.10 + 0.08 * k), rgba(0xffffff, 0.20 + 0.30 * k));
        g.icon(&GLASS, a.x + 12.0, a.y + 8.0, 20.0, INK);
        let room = r(a.x + 42.0, a.y, a.w - 84.0, a.h);
        let t = self.typed.clone();
        self.field(g, &t, "Search songs, or paste a YouTube link", room, self.typing && self.naming.is_none());
        if !t.is_empty() {
            self.icon(g, Id::Empty, r(a.x + a.w - 40.0, a.y, 36.0, 36.0), &CROSS, INK, 0.0, dt);
        }
    }
    /// Typed text with its cursor. The end of a long text stays in view.
    fn field(&self, g: &mut Gfx, text: &str, hint: &str, a: R, typing: bool) {
        let mut t = text.to_string();
        while !t.is_empty() && g.width(&t, Font::Body) > a.w - 4.0 {
            t.remove(0);
        }
        g.text(if t.is_empty() { hint } else { &t }, Font::Body, a, Align::Left, if t.is_empty() { MUTED } else { INK });
        if typing {
            let end = if t.is_empty() { 0.0 } else { g.width(&t, Font::Body) + if t.ends_with(' ') { 4.0 } else { 1.0 } };
            g.rrect(r(a.x + end, a.y + 9.0, 2.0, a.h - 18.0), 1.0, self.accent());
        }
    }
    fn draw_menu(&mut self, g: &mut Gfx, dt: f32) {
        let Some(m) = &self.menu else { return };
        let (lines, song, library, list, t) = (self.menu_lines(m), m.song, m.library, m.list, m.at.elapsed().as_secs_f32() / 0.16);
        let (w, h) = (236.0, lines.len() as f32 * 38.0 + 60.0);
        let (mut x, mut y) = (m.x.min(self.w - w - 8.0), m.y.min(self.h - h - 8.0).max(8.0));
        // YouTube's rules: nothing may cover the video.
        let v = self.video;
        if x < v.x + v.w && x + w > v.x && y < v.y + v.h && y + h > v.y {
            if v.y + v.h + 8.0 + h <= self.h {
                y = v.y + v.h + 8.0;
            } else if m.x > v.x + v.w && v.x + v.w + 8.0 + w <= self.w {
                x = v.x + v.w + 8.0;
            } else {
                x = (v.x - w - 8.0).max(8.0);
            }
        }
        self.hits.push((r(0.0, 0.0, self.w, self.h), Id::Shade));
        let k = if self.motion { ease(t) } else { 1.0 };
        self.busy |= t < 1.0 && self.motion;
        g.fade(k);
        g.shift(0.0, -6.0 * (1.0 - k));
        let a = r(x, y, w, h);
        g.glow(a, 14.0, 18.0, rgba(0x05030c, 0.10));
        g.glass(a, 14.0, rgba(0x33284f, 0.98), rgba(0x1f1738, 0.98), rgba(0xffffff, 0.28));
        let (title, artist) = if let Some(l) = list.map(|n| &self.lists[n]) {
            let n = l.about.count;
            (l.about.title.clone(), format!("{n} song{}, {}", if n == 1 { "" } else { "s" }, if l.here() { "on this computer" } else { "on YouTube" }))
        } else if library { ("YouTube Music library".into(), format!("{} playlists, {} liked songs", self.lists.len(), self.loved.len())) } else { self.names(song) };
        g.text(&title, Font::Bold, r(x + 16.0, y + 8.0, w - 32.0, 20.0), Align::Left, INK);
        g.text(&artist, Font::Body, r(x + 16.0, y + 27.0, w - 32.0, 20.0), Align::Left, MUTED);
        let mut y = y + 53.0;
        for (what, name, icon) in lines {
            let q = r(x + 6.0, y, w - 12.0, 38.0);
            let b = self.button(Id::Menu(what), q, 0.0, dt);
            App::hover(g, q, 9.0, b.hover);
            g.icon(icon, x + 16.0, y + 9.0, 20.0, INK);
            g.text(name, Font::Body, r(x + 48.0, y, w - 60.0, 38.0), Align::Left, INK);
            y += 38.0;
        }
        g.shift(0.0, 0.0);
        g.unfade();
    }

    fn draw_buttons(&mut self, g: &mut Gfx, dt: f32) {
        let middle: &'static [S] = if self.maximized { &BACK } else { &MORE };
        for (i, (id, icon)) in [(Id::Minimize, &LESS[..]), (Id::Maximize, middle), (Id::Close, &CROSS[..])].into_iter().enumerate() {
            let a = r(self.w - 144.0 + i as f32 * 46.0, 8.0, 44.0, 36.0);
            let b = self.button(id, a, 0.0, dt);
            if id == Id::Close && b.hover > 0.01 {
                g.glass(a, 9.0, rgba(0xe22636, 0.94 * b.hover), rgba(0xe22636, 0.86 * b.hover), rgba(0xff9aa2, 0.6 * b.hover));
            } else {
                App::hover(g, a, 9.0, b.hover);
            }
            g.icon(icon, a.x + 13.0, a.y + 9.0, 18.0, INK);
        }
    }

    fn draw_main(&mut self, g: &mut Gfx, dt: f32, turn: f32) {
        let a = r(216.0, 52.0, self.w - 604.0, self.h - 156.0);
        g.rrect(a, 14.0, rgba(0x0e0a1e, 0.30));
        g.outline(a, 14.0, rgba(0xffffff, 0.12), 1.0);
        let inner = a.inset(1.0, 1.0);
        self.areas.push((inner, Axis::Page));
        self.busy |= self.page_scroll.step(self.tall - inner.h, dt);
        g.clip(inner);
        g.fade(turn);
        g.shift(28.0 * (1.0 - turn), 0.0);
        let start = a.y + 20.0 - self.page_scroll.shown();
        let (x, w) = (a.x + 24.0, a.w - 48.0);
        let first = self.hits.len();
        let end = match self.page {
            Page::Add(i) => self.draw_add(g, inner, r(x, start, w, 0.0), i, dt),
            _ => self.draw_songs(g, inner, r(x, start, w, 0.0), dt),
        };
        let tall = end - start + 40.0;
        self.busy |= tall != self.tall;
        self.tall = tall;
        g.shift(0.0, 0.0);
        g.unfade();
        g.unclip();
        // Only what is inside the panel can be clicked.
        for h in &mut self.hits[first..] {
            h.0 = inner.cut(h.0);
        }
        self.bar(g, Axis::Page, inner, dt);
    }
    /// Home, liked songs and playlists. Returns where the page ends.
    fn draw_songs(&mut self, g: &mut Gfx, inner: R, at: R, dt: f32) -> f32 {
        let (x, mut y, w) = (at.x, at.y, at.w);
        let rows = self.rows();
        let (mut title, mut say) = (String::from("Home"), self.note.clone());
        let mut waiting = false;
        match self.page {
            Page::You => (title, say) = ("For you".into(), if self.peeking { "Looking for songs you might like".into() } else { "Play or like a few songs, or import your history on the History page".into() }),
            Page::Liked => (title, say) = ("Liked music".into(), if self.library == Library::In && !self.loved_in { "Loading your liked music".into() } else { "Press the heart on a song and it appears here".into() }),
            Page::Past => (title, say) = ("History".into(), "Every song you play appears here".into()),
            Page::Search => (title, say) = ("Search".into(), if self.seeking { "Searching YouTube" } else if self.typed.trim().is_empty() { "Type a song or an artist" } else if self.sought.is_empty() { "Press Enter to search YouTube" } else { "Nothing found" }.into()),
            Page::List(i) => {
                let l = &self.lists[i];
                waiting = l.songs.is_none();
                (title, say) = (l.about.title.clone(), if waiting && self.about.is_empty() { "Loading the songs".into() } else if waiting { self.about.clone() } else if l.here() { "Nothing here yet. Press + on a song to add it".into() } else { "This playlist has no songs that can be played".into() });
            }
            _ => {}
        }
        g.text(&title, Font::Huge, r(x, y, w, 36.0), Align::Left, INK);
        y += 48.0;
        if self.page == Page::Home {
            for (n, name) in [(YOURS, "For you"), (RECENT, "Played recently"), (HEARTS, "Liked music"), (MIXES, "Mixes from your songs"), (TOP, "Top songs in India")] {
                let songs = self.on_shelf(n);
                if !songs.is_empty() {
                    y += self.shelf(g, n, name, &songs, inner, r(x, y, w, 0.0), dt);
                }
            }
            if rows.is_empty() {
                g.text(&say, Font::Body, r(x, y, w, 24.0), Align::Left, MUTED);
                y += 24.0;
            }
            return y;
        } else if self.page == Page::Search {
            if !self.typed.trim().is_empty() {
                let left = x + w - g.width("Look on YouTube", Font::Body) - 40.0;
                self.pill(g, Id::Browse, "Look on YouTube", None, left, y - 50.0, false, 0.0, dt);
            }
            if !rows.is_empty() && (self.seeking || self.sought.is_empty()) {
                g.text(&say, Font::Body, r(x, y - 8.0, w, 20.0), Align::Left, MUTED);
                y += 24.0;
            }
        } else if self.page == Page::Past {
            // Older plays come from the user's own Google Takeout file.
            let left = x + w - g.width("Import from Google Takeout", Font::Body) - 40.0;
            self.pill(g, Id::Import, "Import from Google Takeout", None, left, y - 50.0, false, 0.0, dt);
            if !rows.is_empty() {
                g.text("Right-click a song to remove it from here", Font::Body, r(x, y - 8.0, w, 20.0), Align::Left, MUTED);
                y += 24.0;
            }
        } else if !rows.is_empty() {
            let n = rows.len();
            g.text(&format!("{n} song{}", if n == 1 { "" } else { "s" }), Font::Body, r(x, y - 8.0, w, 20.0), Align::Left, MUTED);
            y += 24.0;
            let next = self.pill(g, Id::PlayAll, "Play", None, x, y, false, 0.0, dt);
            let next = self.pill(g, Id::MixAll, "Shuffle", None, next, y, false, 0.0, dt);
            if let Page::List(_) = self.page {
                self.pill(g, Id::More, "More", None, next, y, false, 0.0, dt);
            }
            y += 60.0;
        }
        if rows.is_empty() {
            g.text(&say, Font::Body, r(x, y, w, 24.0), Align::Left, MUTED);
            y += 24.0;
            if matches!(self.page, Page::List(n) if self.lists[n].here()) {
                self.pill(g, Id::More, "More", None, x, y + 12.0, false, 0.0, dt);
                y += 60.0;
            }
            if waiting && !self.about.is_empty() {
                self.pill(g, Id::Refresh, "Try again", None, x, y + 12.0, false, 0.0, dt);
                y += 60.0;
            }
        }
        let mut heads = self.heads().into_iter().peekable();
        for (n, i) in rows.into_iter().enumerate() {
            if let Some((_, name)) = heads.next_if(|h| h.0 == n) {
                y += if n > 0 { 20.0 } else { 0.0 };
                if y > inner.y - 60.0 && y < inner.y + inner.h {
                    g.text(&name, Font::Big, r(x, y, w, 24.0), Align::Left, INK);
                }
                y += 34.0;
            }
            if y > inner.y - 60.0 && y < inner.y + inner.h {
                self.row(g, n + 1, i, r(x - 12.0, y, w + 24.0, 56.0), dt);
            }
            y += 58.0;
        }
        y
    }
    /// The playlists a song can go into.
    fn draw_add(&mut self, g: &mut Gfx, inner: R, at: R, i: usize, dt: f32) -> f32 {
        let (x, mut y, w) = (at.x, at.y, at.w);
        g.text("Add to a playlist", Font::Huge, r(x, y, w, 36.0), Align::Left, INK);
        y += 52.0;
        let (title, artist) = self.names(i);
        self.art(g, i, r(x, y, 100.0, 56.0), 8.0, true);
        g.text(&title, Font::Bold, r(x + 116.0, y + 8.0, w - 116.0, 20.0), Align::Left, INK);
        g.text(&artist, Font::Body, r(x + 116.0, y + 28.0, w - 116.0, 20.0), Align::Left, MUTED);
        y += 72.0;
        self.pill(g, Id::Return, "Back", None, x, y, false, 0.0, dt);
        y += 60.0;
        let q = r(x - 12.0, y, w + 24.0, 54.0);
        let b = self.button(Id::NewList(Some(i)), q, 0.0, dt);
        App::hover(g, q, 10.0, b.hover);
        g.icon(&PLUS, x + 2.0, y + 17.0, 20.0, self.accent());
        g.text("New playlist", Font::Bold, r(x + 36.0, y, w - 40.0, 54.0), Align::Left, self.accent());
        y += 56.0;
        // YouTube's own playlists only where Google allows changes.
        let theirs = self.library == Library::In && self.writes;
        for n in (0..self.lists.len()).filter(|n| theirs || self.lists[*n].here()).collect::<Vec<_>>() {
            if y > inner.y - 60.0 && y < inner.y + inner.h {
                let q = r(x - 12.0, y, w + 24.0, 54.0);
                let b = self.button(Id::Into(n), q, 0.0, dt);
                App::hover(g, q, 10.0, b.hover);
                let l = &self.lists[n];
                let has = l.songs.as_ref().is_some_and(|s| s.contains(&i));
                g.icon(&PLUS, x + 2.0, y + 17.0, 20.0, if has { MUTED } else { INK });
                g.text(&l.about.title, Font::Bold, r(x + 36.0, y + 7.0, w - 40.0, 20.0), Align::Left, INK);
                let c = l.about.count;
                let about = if has { "Already in this playlist".into() } else { format!("{c} song{}", if c == 1 { "" } else { "s" }) };
                g.text(&about, Font::Body, r(x + 36.0, y + 27.0, w - 40.0, 20.0), Align::Left, MUTED);
            }
            y += 56.0;
        }
        y
    }
    fn on_shelf(&self, n: u8) -> Vec<usize> {
        match n {
            YOURS => self.picks.iter().take(24).map(|p| p.0).collect(),
            RECENT => self.recent.iter().take(24).copied().collect(),
            HEARTS => self.liked().into_iter().take(24).collect(),
            MIXES => self.mixes.clone(),
            _ => self.chart.clone(),
        }
    }
    /// Songs in columns of four that turn like pages. Returns the height it took.
    fn shelf(&mut self, g: &mut Gfx, n: u8, name: &str, songs: &[usize], inner: R, at: R, dt: f32) -> f32 {
        const GAP: f32 = 24.0;
        const DEEP: usize = 4;
        let cols = ((at.w + GAP) / (250.0 + GAP)).floor().clamp(1.0, 5.0);
        let wide = (at.w - GAP * (cols - 1.0)) / cols;
        let step = wide + GAP;
        self.leaf = step * cols;
        let tall = 52.0 + songs.len().min(DEEP) as f32 * 64.0 + 28.0;
        let s = &mut self.shelves[n as usize];
        self.busy |= s.step(songs.len().div_ceil(DEEP) as f32 * step - GAP - at.w, dt);
        if at.y + tall < inner.y || at.y > inner.y + inner.h {
            return tall;
        }
        let (shown, more, goal) = (s.shown(), s.max > 0.0, s.goal());
        let ends = [goal <= 1.0, goal >= s.max - 1.0];
        let mut right = at.x + at.w;
        if more {
            for (on, icon) in [(true, &AHEAD), (false, &BEHIND)] {
                right -= 40.0;
                let end = ends[on as usize];
                self.icon(g, Id::Turn(n, on), r(right, at.y, 40.0, 40.0), icon, if end { rgba(0xffffff, 0.28) } else { INK }, 0.0, dt);
            }
            right -= 8.0;
        }
        right -= g.width("Play all", Font::Body) + 40.0;
        self.pill(g, Id::PlayShelf(n), "Play all", None, right, at.y - 2.0, false, 0.0, dt);
        // A narrow window has no room for it; the side panel leads there too.
        if (n == HEARTS || n == YOURS) && at.w > 460.0 {
            right -= g.width("Show all", Font::Body) + 48.0;
            self.pill(g, if n == HEARTS { Id::AllLiked } else { Id::AllYours }, "Show all", None, right, at.y - 2.0, false, 0.0, dt);
        }
        g.text(name, Font::Big, r(at.x, at.y + 6.0, right - at.x - 8.0, 28.0), Align::Left, INK);
        let y = at.y + 52.0;
        self.areas.push((inner.cut(r(inner.x, y, inner.w, tall - 80.0)), Axis::Shelf(n)));
        for (k, &i) in songs.iter().enumerate() {
            let x = at.x + (k / DEEP) as f32 * step - shown;
            if x > inner.x - wide && x < inner.x + inner.w {
                self.tile(g, Id::Tile(n, i), i, r(x, y + (k % DEEP) as f32 * 64.0, wide, 64.0), dt);
            }
        }
        tall
    }
    /// A rounded button with words. Returns where the next one goes.
    #[allow(clippy::too_many_arguments)]
    fn pill(&mut self, g: &mut Gfx, id: Id, name: &str, icon: Option<&'static [S]>, x: f32, y: f32, on: bool, lift: f32, dt: f32) -> f32 {
        let w = g.width(name, Font::Body) + if icon.is_some() { 68.0 } else { 40.0 };
        let a = r(x, y, w, 44.0);
        let b = self.button(id, a, lift, dt);
        let a = R { y: y + b.lift, ..a };
        let c = if on { self.accent() } else { INK };
        g.place(1.0 - 0.08 * b.press, x + w / 2.0, y + 22.0);
        g.glass(a, 22.0, rgba(0xffffff, 0.20 + 0.14 * b.hover), rgba(0xffffff, 0.15 + 0.10 * b.hover), rgba(0xffffff, 0.24 + 0.14 * b.hover));
        if let Some(icon) = icon {
            g.icon(icon, x + 20.0, a.y + 12.0, 20.0, c);
        }
        g.text(name, Font::Body, r(x + if icon.is_some() { 48.0 } else { 20.0 }, a.y, w, 44.0), Align::Left, c);
        g.place(1.0, 0.0, 0.0);
        self.push_out(g, id, x + 30.0, a.y + 22.0);
        x + w + 8.0
    }
    /// The song's picture as a record. Its glow has two sides and turns with it.
    fn record(&mut self, g: &mut Gfx, i: usize, x: f32, y: f32, rad: f32) {
        self.want(i);
        let Some(p) = &self.songs[i].art else {
            g.disc(x, y, rad, rgba(0xffffff, 0.12));
            return;
        };
        for (side, c) in [(0.0, p.accent), (std::f32::consts::PI, p.main)] {
            let (s, k) = (self.turn + side).sin_cos();
            for n in 0..9 {
                let out = 1.0 - n as f32 / 9.0;
                g.disc(x + k * rad * 0.12, y + s * rad * 0.12, rad * (1.0 + 0.22 * out), alpha(c, 0.055));
            }
        }
        g.record(i, &p.pixels, songs::ART, x, y, rad, self.turn);
        for k in [0.94, 0.72, 0.5] {
            g.ring(x, y, rad * k, rgba(0x000000, 0.16), 1.0);
        }
        g.ring(x, y, rad - 0.5, alpha(p.accent, 0.4), 1.0);
        g.disc(x, y, rad * 0.17, rgba(0x120d20, 0.92));
        g.ring(x, y, rad * 0.17, alpha(p.accent, 0.55), 1.0);
        g.disc(x, y, rad * 0.04, alpha(p.accent, 0.9));
    }
    /// A thin bar that shows how far down a list is. Under the mouse it grows, and it can be dragged.
    fn bar(&mut self, g: &Gfx, a: Axis, area: R, dt: f32) {
        let s = *self.list(a);
        if s.max <= 0.0 {
            return;
        }
        let t = r(area.x + area.w - 16.0, area.y, 16.0, area.h);
        let b = self.button(Id::Bar(a), t, 0.0, dt);
        let k = if self.down == Id::Bar(a) { 1.0 } else { b.hover.clamp(0.0, 1.0) };
        let (top, h, _) = App::handle(&s, t);
        let w = 3.0 + 7.0 * k;
        let x = t.x + t.w - 3.0 - w;
        if k > 0.01 {
            g.rrect(r(x, t.y + 6.0, w, t.h - 12.0), w / 2.0, rgba(0xffffff, 0.08 * k));
        }
        g.rrect(r(x, top, w, h), w / 2.0, rgba(0xffffff, 0.28 + 0.32 * k));
    }

    /// A song on Home: a small square cover with the names beside it.
    fn tile(&mut self, g: &mut Gfx, id: Id, i: usize, a: R, dt: f32) {
        let b = self.button(id, a, 0.0, dt);
        let k = b.hover.clamp(0.0, 1.0);
        App::hover(g, r(a.x - 8.0, a.y + 1.0, a.w + 16.0, a.h - 2.0), 10.0, b.hover);
        let c = r(a.x, a.y + 8.0, 48.0, 48.0).inset(b.press * 1.5 - b.hover, b.press * 1.5 - b.hover);
        self.want(i);
        match &self.songs[i].art {
            Some(p) => {
                g.glow(c, 6.0, 9.0, alpha(p.accent, 0.10));
                g.square(i, &p.pixels, songs::ART, c, 6.0);
                g.outline(c, 6.0, alpha(p.accent, 0.26), 1.0);
            }
            None => {
                g.rrect(c, 6.0, rgba(0xffffff, 0.10));
                g.icon(&DISC, c.x + c.w / 2.0 - 10.0, c.y + c.h / 2.0 - 10.0, 20.0, rgba(0xffffff, 0.35));
            }
        }
        if k > 0.01 {
            g.rrect(c, 6.0, rgba(0x000000, 0.45 * k));
            g.icon(&PLAY, c.x + c.w / 2.0 - 11.0, c.y + c.h / 2.0 - 11.0, 22.0, rgba(0xffffff, k));
        }
        let (title, artist) = self.names(i);
        let (x, w) = (a.x + 62.0, a.w - 62.0);
        g.text(&title, Font::Bold, r(x, a.y + 12.0, w, 20.0), Align::Left, if self.cur == Some(i) { self.accent() } else { INK });
        g.text(&artist, Font::Body, r(x, a.y + 32.0, w, 20.0), Align::Left, MUTED);
    }
    fn row(&mut self, g: &mut Gfx, n: usize, i: usize, a: R, dt: f32) {
        let heart = r(a.x + a.w - 52.0, a.y + 6.0, 44.0, 44.0);
        let b = self.button(Id::Row(n - 1, i), a, 0.0, dt);
        App::hover(g, a, 10.0, b.hover);
        let now = self.cur == Some(i);
        let (title, mut artist) = self.names(i);
        if let (Page::You, Some((_, p))) = (self.page, self.picks.get(n - 1)) {
            let from = self.index.get(&p.from).map(|f| self.songs[*f].title.clone()).unwrap_or_default();
            artist += &match p.why {
                Why::Again => "  ·  worth hearing again".into(),
                Why::Like if !from.is_empty() => format!("  ·  because of {from}"),
                Why::Artist => "  ·  an artist you like".into(),
                Why::Like => String::new(),
            };
        }
        if let (Page::Past, Some((_, at))) = (self.page, self.log.get(n - 1)) {
            if *at > 0 {
                artist += &format!("  ·  {}", hour(at + self.zone));
            }
        }
        // Results and history aren't in an order worth counting.
        let count = if matches!(self.page, Page::Past | Page::Search) { String::new() } else { n.to_string() };
        g.text(&count, Font::Body, r(a.x + 6.0, a.y, 24.0, a.h), Align::Right, if now { self.accent() } else { MUTED });
        self.art(g, i, r(a.x + 44.0, a.y + 8.0, 71.0, 40.0), 6.0, false);
        let mut left = heart.x;
        left -= 44.0;
        self.icon(g, Id::Add(i), r(left, heart.y, 44.0, 44.0), &PLUS, INK, -4.0, dt);
        if let Page::List(p) = self.page {
            if self.lists[p].here() || self.library == Library::In && self.writes {
                left -= 44.0;
                let sure = self.sure.is_some() && self.lists[p].entries.get(n - 1) == self.sure.as_ref();
                self.icon(g, Id::Take(n - 1), r(left, heart.y, 44.0, 44.0), &LESS, if sure { self.accent() } else { INK }, 4.0, dt);
            }
        }
        let w = left - a.x - 140.0;
        g.text(&title, Font::Bold, r(a.x + 129.0, a.y + 8.0, w, 20.0), Align::Left, if now { self.accent() } else { INK });
        g.text(&artist, Font::Body, r(a.x + 129.0, a.y + 28.0, w, 20.0), Align::Left, MUTED);
        let like = self.songs[i].like;
        self.icon(g, Id::Heart(i), heart, if like { &FULL_HEART } else { &LIKE }, if like { self.accent() } else { INK }, -4.0, dt);
    }

    fn draw_queue(&mut self, g: &mut Gfx, a: R, dt: f32) {
        self.areas.push((a, Axis::Queue));
        let (mine, queue) = (self.mine.clone(), self.queue.clone());
        let now = self.page != Page::Now;
        let head = if now { 100.0 } else { 40.0 };
        self.busy |= self.queue_scroll.step(head + (mine.len() + queue.len()) as f32 * 56.0 + if mine.is_empty() { 0.0 } else { 52.0 } - a.h, dt);
        let first = self.hits.len();
        g.clip(a);
        let mut y = a.y - self.queue_scroll.shown();
        if let (true, Some(i)) = (now, self.cur) {
            let (title, artist) = self.names(i);
            g.text(&title, Font::Big, r(a.x, y, a.w, 26.0), Align::Left, INK);
            g.text(&artist, Font::Body, r(a.x, y + 26.0, a.w, 20.0), Align::Left, MUTED);
        }
        y += head - 40.0;
        for (name, list) in [("Your queue", mine), ("Up next", queue)] {
            if list.is_empty() && name != "Up next" {
                continue;
            }
            g.text(name, Font::Big, r(a.x, y, a.w, 24.0), Align::Left, INK);
            y += 40.0;
            for i in list {
                if y > a.y - 56.0 && y < a.y + a.h {
                    let q = r(a.x, y, a.w, 54.0);
                    let b = self.button(Id::Queued(i), q, 0.0, dt);
                    App::hover(g, q, 10.0, b.hover);
                    let (title, artist) = self.names(i);
                    self.art(g, i, r(a.x + 10.0, y + 9.0, 64.0, 36.0), 6.0, false);
                    g.text(&title, Font::Bold, r(a.x + 86.0, y + 7.0, a.w - 98.0, 20.0), Align::Left, INK);
                    g.text(&artist, Font::Body, r(a.x + 86.0, y + 27.0, a.w - 98.0, 20.0), Align::Left, MUTED);
                }
                y += 56.0;
            }
            y += 12.0;
        }
        g.unclip();
        for h in &mut self.hits[first..] {
            h.0 = a.cut(h.0);
        }
        self.bar(g, Axis::Queue, a, dt);
    }

    fn draw_now(&mut self, g: &mut Gfx, dt: f32, turn: f32) {
        let v = self.video_goal();
        g.fade(turn);
        g.shift(28.0 * (1.0 - turn), 0.0);
        let mut y = v.y + v.h + 18.0;
        if let Some(i) = self.cur {
            // As large as the room below the video and beside the buttons allows.
            let rad = ((self.h - 104.0 - y) / 2.0 - 12.0).min((v.w - 226.0) / 2.6).clamp(40.0, 92.0);
            self.record(g, i, v.x + v.w - rad * 1.2, y + 8.0 + rad * 1.1, rad);
            let (title, artist) = self.names(i);
            let w = v.w - rad * 2.6;
            g.text(&title, Font::Huge, r(v.x, y, w, 36.0), Align::Left, INK);
            g.text(&artist, Font::Body, r(v.x, y + 36.0, w, 20.0), Align::Left, MUTED);
            y += 70.0;
            let (like, nope) = (self.songs[i].like, self.songs[i].nope);
            let mut x = self.pill(g, Id::BigLike, "Like", Some(if like { &FULL_HEART } else { &LIKE }), v.x, y, like, -4.0, dt);
            x = self.pill(g, Id::BigDislike, "Dislike", Some(if nope { &NOPED } else { &NOPE }), x, y, nope, 4.0, dt);
            // On a small window the record needs the room; it is on its own line then.
            let wide = g.width("Start radio", Font::Body) + 40.0;
            if x + wide > v.x + w {
                (x, y) = (v.x, y + 52.0);
            }
            self.pill(g, Id::Radio, "Start radio", None, x, y, false, 0.0, dt);
        }
        let x = v.x + v.w + 32.0;
        self.draw_queue(g, r(x, 60.0, self.w - x - 16.0, self.h - 164.0), dt);
        g.shift(0.0, 0.0);
        g.unfade();
    }

    /// Soft light above the player, moved by the real sound.
    fn draw_lights(&mut self, g: &Gfx, dt: f32) {
        let on = self.lights && self.playing;
        let mut sum = 0.0;
        for i in 0..BANDS {
            // Neighbours share a little, so it reads as light rather than bars.
            let l = |k: i32| self.levels[(i as i32 + k).clamp(0, BANDS as i32 - 1) as usize];
            let goal = if on { (l(-1) * 0.25 + l(0) * 0.5 + l(1) * 0.25).max(0.05) } else { 0.0 };
            let v = &mut self.bands[i];
            *v += (goal - *v) * (1.0 - (-dt / if goal > *v { 45.0 } else { 190.0 }).exp());
            sum += *v;
        }
        self.glow = if on || sum > 0.05 { sum } else { 0.0 };
        if self.glow == 0.0 {
            return;
        }
        let a = r(28.0, self.h - 88.0 - 84.0, self.w - 56.0, 92.0);
        let (outer, inner) = ([self.tint[0], self.tint[1], self.tint[2], 1.0], self.accent());
        // Many faint layers of different height make a soft edge without a costly blur.
        const LAYERS: usize = 9;
        for n in 0..LAYERS {
            let k = n as f32 / (LAYERS - 1) as f32;
            let edge = 10.0 * (1.0 - k);
            let tops: Vec<f32> = (0..BANDS + 2)
                .map(|i| if i == 0 || i == BANDS + 1 { 0.0 } else {
                    let side = ((i as f32 / (BANDS + 1) as f32 * std::f32::consts::PI).sin() * 3.0).min(1.0);
                    (8.0 + self.bands[i - 1] * (76.0 * (1.0 - 0.62 * k)) + edge) * side
                })
                .collect();
            g.wave(a, &tops, alpha(mix(outer, inner, k), 0.045 + 0.05 * k));
        }
    }

    fn draw_bar(&mut self, g: &mut Gfx, dt: f32) {
        let a = r(16.0, self.h - 88.0, self.w - 32.0, 72.0);
        let base = |k: f32| {
            let t: Color = std::array::from_fn(|i| if i < 3 { self.tint[i] * 0.55 + rgb(0x161028)[i] * 0.45 } else { 0.70 });
            let c = mix(t, rgb(0xffffff), k);
            [c[0], c[1], c[2], 0.70 + 0.10 * k]
        };
        g.glass(a, 20.0, base(0.14), base(0.02), rgba(0xffffff, 0.26));
        let Some(cur) = self.cur else {
            g.text(&self.note.clone(), Font::Body, r(a.x + 24.0, a.y, a.w - 48.0, a.h), Align::Left, INK);
            return;
        };
        let (title, artist) = self.names(cur);
        let mid = a.y + 36.0;
        let here = r(a.x + 8.0, a.y + 6.0, 200.0, a.h - 12.0);
        let b = self.button(Id::Here, here, 0.0, dt);
        App::hover(g, here, 14.0, b.hover);
        self.record(g, cur, a.x + 42.0, mid, 24.0);
        g.text(&title, Font::Bold, r(a.x + 80.0, mid - 20.0, 124.0, 20.0), Align::Left, INK);
        g.text(&artist, Font::Body, r(a.x + 80.0, mid, 124.0, 20.0), Align::Left, MUTED);
        let (like, nope) = (self.songs[cur].like, self.songs[cur].nope);
        let lit = |on: bool, s: &App| if on { s.accent() } else { INK };
        let mut x = a.x + 212.0;
        let sq = |x: f32| r(x, mid - 22.0, 44.0, 44.0);
        self.icon(g, Id::Shuffle, sq(x), &SHUFFLE, lit(self.shuffle, self), 0.0, dt);
        self.icon(g, Id::Prev, sq(x + 48.0), &PREV, INK, -4.0, dt);
        self.play_button(g, r(x + 96.0, mid - 24.0, 48.0, 48.0), dt);
        self.icon(g, Id::Next, sq(x + 148.0), &NEXT, INK, -4.0, dt);
        self.icon(g, Id::Like, sq(x + 196.0), if like { &FULL_HEART } else { &LIKE }, lit(like, self), -4.0, dt);
        self.icon(g, Id::Dislike, sq(x + 244.0), if nope { &NOPED } else { &NOPE }, lit(nope, self), 4.0, dt);
        x += 306.0;
        self.icon(g, Id::Add(cur), sq(x - 14.0), &PLUS, INK, -4.0, dt);
        x += 44.0;

        let mut e = a.x + a.w - 14.0 - 44.0;
        let now = self.page == Page::Now;
        self.icon(g, Id::Now, sq(e), if now { &DOWN } else { &UP }, INK, -4.0, dt);
        e -= 48.0;
        self.icon(g, Id::Lights, sq(e), &LIGHTS, lit(self.lights, self), -4.0, dt);
        e -= 100.0;
        let still = !self.motion;
        let v = r(e, mid - 14.0, 88.0, 28.0);
        self.hits.push((v, Id::Volume));
        self.busy |= self.vol.step(self.volume, dt, still) || self.vol.held;
        App::slider(g, &self.vol, v, self.accent());
        g.icon(&SOUND, e - 28.0, mid - 10.0, 20.0, INK);
        e -= 46.0;

        let share = if self.length > 0.0 { self.now() / self.length } else { 0.0 };
        let goal = self.seek_to.unwrap_or(share);
        g.text(&clock(goal * self.length), Font::Body, r(x, mid - 12.0, 42.0, 24.0), Align::Right, INK);
        g.text(&clock(self.length), Font::Body, r(e - 42.0, mid - 12.0, 42.0, 24.0), Align::Left, INK);
        let s = r(x + 54.0, mid - 14.0, (e - x - 108.0).max(40.0), 28.0);
        self.hits.push((s, Id::Seek));
        // While a song simply plays, the thumb creeps; that needs no smooth frames.
        let creeping = self.playing && !self.seek.held && (goal - self.seek.front).abs() * s.w < 1.5;
        let moving = self.seek.step(goal, if creeping { 1000.0 } else { dt }, still);
        self.busy |= moving && !creeping || self.seek.held;
        App::slider(g, &self.seek, s, self.accent());

        if !self.note.is_empty() {
            let w = (g.width(&self.note.clone(), Font::Body) + 32.0).min(a.w - 200.0);
            let n = r(216.0, a.y - 48.0, w, 36.0);
            g.glass(n, 18.0, rgba(0x241b3e, 0.94), rgba(0x1c1432, 0.94), rgba(0xffffff, 0.25));
            g.text(&self.note.clone(), Font::Body, r(n.x + 16.0, n.y, w - 32.0, 36.0), Align::Left, INK);
        }
    }
    fn play_button(&mut self, g: &mut Gfx, a: R, dt: f32) {
        let b = self.button(Id::Play, a, -4.0, dt);
        let a = R { y: a.y + b.lift, ..a };
        let c = self.accent();
        g.place(1.0 - 0.08 * b.press, a.x + 24.0, a.y + 24.0);
        if b.hover > 0.01 {
            g.glow(a, 24.0, 14.0, alpha(c, 0.12 * b.hover));
        }
        g.disc(a.x + 24.0, a.y + 24.0, 24.0, c);
        g.icon(if self.playing { &PAUSE } else { &PLAY }, a.x + 13.0, a.y + 13.0, 22.0, DARK);
        self.waves(g, Id::Play, a, 24.0, DARK);
        g.place(1.0, 0.0, 0.0);
    }

    /// Made-up songs for looking at the drawing without the player.
    #[cfg(any(test, feature = "preview"))]
    pub fn sample(&mut self) {
        let names = [("Harbour Lights", "Mira Sen", 0xffb7a0, 0x8a4fa8), ("Monsoon Radio", "The Paper Kites Club", 0xf2a8d8, 0x8a3f76), ("Slow Orbit", "Kavi Rao", 0xa9bcff, 0x4a63b8), ("Amber Street", "Noor and the Night Shift", 0xffc58a, 0xc06a2c), ("Tea at Four", "Lila Fernandes", 0xffc2cf, 0xd0637f), ("Last Local Home", "Mira Sen", 0xffb0b0, 0xb34a52), ("Glasshouse", "Ostrich Theory", 0xffe08f, 0xb8923a), ("Paper Planets", "Kavi Rao", 0xd0c4ff, 0x8a78c4)];
        let ids: Vec<String> = (0..names.len()).map(|i| format!("sample{i:05}")).collect();
        for (id, (title, artist, light, main)) in ids.iter().zip(names) {
            let (l, m): (Color, Color) = (rgb(light), rgb(main));
            let mut px = Vec::with_capacity((songs::ART.0 * songs::ART.1 * 4) as usize);
            for y in 0..songs::ART.1 as i32 {
                for x in 0..songs::ART.0 as i32 {
                    let c = if (x - 220).pow(2) + (y - 60).pow(2) < 900 { l } else { mix(rgb(0x170f33), m, y as f32 / 180.0) };
                    px.extend([c[2], c[1], c[0], 1.0].map(|v| (v * 255.0) as u8));
                }
            }
            self.found(Found { id: id.clone(), title: title.into(), artist: artist.into(), art: Some(songs::paint(px)) });
            let i = self.find(id);
            self.songs[i].asked = true;
        }
        self.heard("ready");
        self.heard(&line(&["list", "chart", &ids.join(",")]));
        self.heard(&line(&["time", "47", "214"]));
        self.wanted.clear();
        self.asks.clear();
        let list = |i: usize, title: &str| Playlist { id: format!("P{i}"), title: title.into(), count: 6 };
        self.lists = ["Late drive", "Exam week", "Morning run", "Old favourites", "Rain on the balcony"].iter().enumerate().map(|(i, t)| List { about: list(i, t), songs: Some(vec![3, 1, 5, 0, 2, 7]), entries: (0..6).map(|n| format!("E{n}")).collect() }).collect();
        self.library = Library::In;
        if !cfg!(test) {
            self.recent = vec![1, 4, 6, 2, 0, 3];
            self.log = [(1, 600), (4, 4000), (1, 9000), (6, 90_000), (2, 93_000), (0, 300_000), (3, 3_000_000)].map(|(i, ago)| (i, today() - ago)).to_vec();
            self.mine = vec![6, 3];
            self.queue.retain(|i| ![6, 3].contains(i));
            self.mixes = vec![5, 7, 2, 4];
            self.love((0..8).collect());
            self.loved_in = true;
            let pick = |n: usize, why| (n, Pick { id: self.songs[n].id.clone(), why, from: self.songs[(n + 3) % 8].id.clone() });
            self.picks = vec![pick(6, Why::Like), pick(2, Why::Artist), pick(5, Why::Like), pick(7, Why::Again), pick(1, Why::Like), pick(4, Why::Artist)];
            let more = |i| List { about: Playlist { id: format!("Q{i}"), title: format!("Playlist {i}"), count: i }, songs: None, entries: vec![] };
            self.lists.extend((1..20).map(more));
        }
        self.levels = std::array::from_fn(|i| ((i as f32 * 0.9).sin() * 0.3 + 0.55) * (1.0 - i as f32 / 60.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        let mut a = App::new();
        a.sample();
        a.say.clear();
        a
    }
    fn state(a: &mut App, code: &str, id: usize) {
        a.heard(&line(&["state", code, &format!("sample{id:05}"), "", ""]));
    }
    #[test]
    fn starts_with_the_chart_ready_but_silent() {
        let a = app();
        assert_eq!((a.cur, a.queue.len(), a.playing), (Some(0), 7, false));
    }
    /// Plays to the point where a play counts.
    fn hear(a: &mut App, id: usize) {
        a.picked = a.picked.checked_sub(Duration::from_secs(5)).unwrap();
        state(a, "1", id);
        a.heard(&line(&["time", "150", "200"]));
    }
    #[test]
    fn a_click_plays_the_song_and_songs_like_it_follow() {
        let mut a = app();
        a.click(Id::Row(0, 2), None);
        assert_eq!(a.say, [line(&["start", "sample00002", "0.0"])]);
        // What the player says while it reads the radio is not about this song.
        a.heard(&line(&["state", "5", "other000001", "Other", "X"]));
        assert!(a.playing && a.log.is_empty());
        a.heard(&line(&["list", "start:sample00002", "sample00002,fresh000001,fresh000002"]));
        assert_eq!(a.queue.iter().map(|i| a.songs[*i].id.as_str()).collect::<Vec<_>>()[..2], ["fresh000001", "fresh000002"]);
        hear(&mut a, 2);
        assert_eq!((a.log.len(), a.log[0].0), (1, 2));
        state(&mut a, "0", 2);
        assert!(a.playing);
        assert_eq!(a.songs[a.cur.unwrap()].id, "fresh000001");
        a.click(Id::Prev, None);
        assert_eq!(a.cur, Some(2));
        assert_eq!(a.songs[a.queue[0]].id, "fresh000001", "going back keeps the song that was left");
        // Its radio is known now, so it starts at once.
        a.say.clear();
        a.click(Id::Row(0, 2), None);
        assert_eq!(a.say, [line(&["load", "sample00002"])]);
    }
    #[test]
    fn songs_queued_by_the_user_come_before_all_others() {
        let mut a = app();
        let ids = |a: &App| a.mine.clone();
        a.menu = Some(Menu { library: false, list: None, sure: false, song: 5, x: 0.0, y: 0.0, row: None, queued: false, at: Instant::now() });
        a.act(Do::Queue);
        a.enqueue(6, false);
        a.enqueue(3, false);
        assert_eq!(ids(&a), [5, 6, 3], "each behind the one before");
        a.enqueue(7, true);
        assert_eq!(ids(&a), [7, 5, 6, 3], "play next goes to the top");
        assert!(a.queue.iter().all(|q| !a.mine.contains(q)));
        a.enqueue(3, true);
        assert_eq!(ids(&a), [3, 7, 5, 6], "a song is moved, not doubled");
        // Another song keeps them, and so does its radio.
        a.click(Id::Row(0, 1), None);
        a.heard(&line(&["list", "start:sample00001", "sample00001,sample00005,fresh000001"]));
        assert_eq!(ids(&a), [3, 7, 5, 6]);
        assert!(!a.queue.contains(&5));
        hear(&mut a, 1);
        state(&mut a, "0", 1);
        assert_eq!((a.cur, ids(&a)), (Some(3), vec![7, 5, 6]));
        a.click(Id::Queued(5), None);
        assert_eq!((a.cur, ids(&a)), (Some(5), vec![7, 6]));
    }
    #[test]
    fn a_playlist_plays_in_order_and_suggestions_follow() {
        let mut a = app();
        a.taste.radio("sample00007", vec!["fresh000001".into(), "fresh000002".into()], today());
        a.go(Page::List(0));
        a.click(Id::Row(3, 0), None);
        assert_eq!(a.queue[..2], [2, 7]);
        for i in [0, 2, 7] {
            assert_eq!(a.cur, Some(i));
            hear(&mut a, i);
            state(&mut a, "0", i);
        }
        assert!(a.songs[a.cur.unwrap()].id.starts_with("fresh"));
    }
    #[test]
    fn a_quick_skip_changes_what_follows() {
        let mut a = app();
        a.click(Id::Row(0, 0), None);
        let radio: Vec<String> = ["sample00000".to_string()].into_iter().chain((0..9).map(|i| format!("fresh{i:06}"))).collect();
        a.heard(&line(&["list", "start:sample00000", &radio.join(",")]));
        for i in 0..9 {
            let s = a.find(&format!("fresh{i:06}"));
            (a.songs[s].title, a.songs[s].artist) = (format!("Song number {i}"), if i % 2 == 0 { "Loud".into() } else { format!("Other {i}") });
        }
        a.queue.clear();
        a.fill(0);
        let loud = |a: &App| a.queue.iter().map(|q| a.songs[*q].artist == "Loud").collect::<Vec<_>>();
        assert!(loud(&a)[..5].contains(&true));
        for _ in 0..3 {
            let i = a.queue.iter().copied().find(|q| a.songs[*q].artist == "Loud").unwrap();
            a.click(Id::Queued(i), None);
            hear(&mut a, i);
            a.heard(&line(&["time", "4", "200"]));
            a.click(Id::Next, None);
            let i = a.cur.unwrap();
            hear(&mut a, i);
        }
        let rest = loud(&a);
        assert!(!rest[..rest.len() / 2].contains(&true), "{rest:?}");
        assert_eq!(a.origin, Some(0));
    }
    #[test]
    fn the_menu_opens_on_songs_only_and_closes() {
        let mut a = app();
        a.hits = vec![(r(0.0, 0.0, 50.0, 50.0), Id::Row(0, 4)), (r(40.0, 0.0, 10.0, 50.0), Id::Heart(4)), (r(0.0, 60.0, 50.0, 50.0), Id::Play)];
        a.right_click(45.0, 10.0);
        assert_eq!(a.menu.as_ref().map(|m| (m.song, m.row)), Some((4, Some(0))));
        a.key(0x1b, false);
        assert!(a.menu.is_none());
        a.right_click(20.0, 80.0);
        assert!(a.menu.is_none());
        a.right_click(10.0, 10.0);
        a.act(Do::Link);
        assert_eq!(a.fx.copy.as_deref(), Some("https://music.youtube.com/watch?v=sample00004"));
        assert!(a.menu.is_none());
    }
    #[test]
    fn searching_finds_known_songs_first_and_asks_youtube_once() {
        let mut a = app();
        a.go(Page::Liked);
        a.asks.clear();
        a.key(0x46, true);
        assert!(a.typing && !a.key(0x20, false));
        "mira x".chars().for_each(|c| a.text(c));
        assert!(a.local.is_empty());
        a.text('\u{8}');
        assert_eq!(a.local, [0, 5]);
        a.text('\r');
        a.text('\r');
        assert!(matches!(&a.asks[..], [Ask::Search(q)] if q == "mira"));
        a.news(News::Results("mira".into(), vec![track("sample00000", "x"), track("found000001", "New")]));
        assert_eq!(a.rows().len(), 3, "a song is listed once");
        assert_eq!(a.heads().iter().map(|h| h.0).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(a.place(), Page::Liked);
        // A song can go from here to a playlist, and the search is still there afterwards.
        a.click(Id::Add(5), None);
        a.click(Id::Return, None);
        assert_eq!((a.page, a.rows().len()), (Page::Search, 3));
        a.typing = false;
        a.key(0x1b, false);
        assert_eq!(a.page, Page::Liked);
    }
    #[test]
    fn the_history_keeps_every_play_with_its_time() {
        let mut a = app();
        for i in [2, 4, 2] {
            a.click(Id::Row(0, i), None);
            a.heard(&line(&["nolist", &format!("start:sample{i:05}")]));
            hear(&mut a, i);
            state(&mut a, "2", i);
            state(&mut a, "1", i);
        }
        assert_eq!(a.log.iter().map(|l| l.0).collect::<Vec<_>>(), [2, 4, 2], "a pause isn't a new play");
        let mut b = App::new();
        b.restore(a.saved(), Taste::default());
        assert_eq!(b.log.len(), 3);
        b.go(Page::Past);
        assert_eq!(b.heads(), [(0, "Today".to_string())]);
        b.log[2].1 -= 86_400 * 400;
        assert_eq!(b.heads().len(), 2);
        b.menu = Some(Menu { library: false, list: None, sure: false, song: b.log[1].0, x: 0.0, y: 0.0, row: Some(1), queued: false, at: Instant::now() });
        b.act(Do::Forget);
        assert_eq!((b.log.len(), b.recent.len()), (2, 1));
    }
    #[test]
    fn days_and_hours_are_named_like_a_calendar() {
        assert_eq!(day_name(20_000, 20_100), "4 October 2024");
        assert_eq!(day_name(19_782, 20_100), "29 February 2024");
        assert_eq!(day_name(20_454, 20_458), "Thursday");
        assert_eq!((hour(0), hour(13 * 3600 + 300)), ("12:00 AM".into(), "1:05 PM".into()));
    }
    #[test]
    fn refused_songs_are_skipped_but_not_for_ever() {
        let mut a = app();
        let list: Vec<usize> = (0..8).collect();
        a.play_from(&list, 0);
        a.heard(&line(&["error", "150"]));
        assert_eq!(a.cur, Some(1));
        assert!(a.note.starts_with("Skipped Harbour"));
        state(&mut a, "1", 1);
        assert!(a.note.is_empty());
        for _ in 0..5 {
            a.heard(&line(&["error", "150"]));
        }
        assert!(!a.playing);
    }
    #[test]
    fn a_radio_replaces_the_queue_and_goes_on_from_here() {
        let mut a = app();
        a.click(Id::Row(0, 0), None);
        a.heard(&line(&["nolist", "start:sample00000"]));
        hear(&mut a, 0);
        a.say.clear();
        a.click(Id::Radio, None);
        assert!(a.say[0].starts_with(&line(&["start", "sample00000", "150"])), "{:?}", a.say);
        a.heard(&line(&["list", "start:sample00000", "sample00000,radio000001,radio000002"]));
        assert_eq!((a.queue.len(), a.cur, a.log.len()), (2, Some(0), 1));
    }
    #[test]
    fn plain_mouse_movement_draws_nothing() {
        let mut a = app();
        a.hits = vec![(r(0.0, 0.0, 50.0, 50.0), Id::Play)];
        assert!(!a.mouse_move(200.0, 200.0));
        assert!(a.mouse_move(20.0, 20.0));
        assert!(!a.mouse_move(25.0, 20.0));
        assert!(a.mouse_move(90.0, 20.0));
    }
    #[test]
    fn like_and_dislike_exclude_each_other() {
        let mut a = app();
        a.click(Id::Like, None);
        assert_eq!(a.liked(), [0]);
        a.click(Id::Dislike, None);
        assert!(a.liked().is_empty() && a.songs[0].nope);
    }
    #[test]
    fn a_dragged_shelf_does_not_start_a_song() {
        let mut a = app();
        a.shelves[2].max = 900.0;
        a.areas = vec![(r(0.0, 0.0, 500.0, 500.0), Axis::Page), (r(0.0, 100.0, 500.0, 200.0), Axis::Shelf(TOP))];
        a.hits = vec![(r(0.0, 100.0, 500.0, 200.0), Id::Tile(TOP, 3))];
        a.mouse_down(300.0, 200.0);
        for x in [290.0, 260.0, 200.0] {
            a.mouse_move(x, 202.0);
        }
        a.mouse_up(200.0, 202.0);
        assert!(a.say.is_empty() && a.shelves[2].pos > 50.0, "{}", a.shelves[2].pos);
        a.mouse_down(300.0, 200.0);
        a.mouse_up(301.0, 200.0);
        assert_eq!(a.cur, Some(3));
    }
    #[test]
    fn shelves_turn_like_pages_and_play_in_order() {
        let mut a = app();
        (a.leaf, a.shelves[TOP as usize].max) = (900.0, 1500.0);
        let at = |a: &App| a.shelves[TOP as usize].goal();
        a.click(Id::Turn(TOP, true), None);
        assert_eq!(at(&a), 900.0);
        a.click(Id::Turn(TOP, true), None);
        assert_eq!(at(&a), 1500.0);
        a.click(Id::Turn(TOP, false), None);
        assert_eq!(at(&a), 900.0);
        a.click(Id::Turn(TOP, false), None);
        assert_eq!(at(&a), 0.0);
        let first = a.chart[0];
        let next = a.chart[1];
        a.click(Id::PlayShelf(TOP), None);
        assert_eq!((a.cur, a.queue[0]), (Some(first), next));
    }
    #[test]
    fn the_library_has_its_own_menu() {
        let mut a = app();
        a.library = Library::In;
        a.hits = vec![(r(0.0, 0.0, 50.0, 50.0), Id::Nav(Page::Liked)), (r(0.0, 60.0, 50.0, 50.0), Id::Nav(Page::Home))];
        a.right_click(10.0, 70.0);
        assert!(a.menu.is_none());
        a.right_click(10.0, 10.0);
        assert_eq!(a.menu_lines(a.menu.as_ref().unwrap()).len(), 2);
        a.act(Do::Disconnect);
        assert!(a.asks.iter().any(|k| matches!(k, Ask::Disconnect)) && a.say.iter().any(|l| l == "forget"));
    }
    #[test]
    fn the_selection_box_ends_exactly_on_its_tab() {
        let mut a = app();
        let home = a.nav_at(Page::Home);
        a.go(Page::Now);
        assert!((a.chosen_now(0.0)[0] - home[0]).abs() < 0.01);
        let mid = a.chosen_now(80.0);
        assert!(mid[1] - mid[0] > 60.0, "the front edge leads: {mid:?}");
        assert_eq!(a.chosen_now(500.0), a.nav_at(Page::Now));
    }
    fn track(id: &str, title: &str) -> Track {
        Track { id: id.into(), title: title.into(), artist: "A".into() }
    }
    #[test]
    fn the_library_arrives_and_leaves() {
        let mut a = app();
        a.asks.clear();
        a.click(Id::Like, None);
        a.news(News::Lists(vec![Playlist { id: "P1".into(), title: "Road".into(), count: 2 }]));
        a.news(News::Songs(LIKED_LIST.into(), vec![track("loved000001", "One"), track("sample00000", "x")], vec![]));
        assert_eq!(a.liked().len(), 3 - 1 + a.likes.iter().filter(|i| a.loved.contains(i)).count());
        a.go(Page::List(0));
        assert!(matches!(&a.asks[..], [Ask::Songs(id)] if id == "P1"));
        a.news(News::Songs("P1".into(), vec![track("list0000001", "L1"), track("list0000002", "L2")], vec!["e1".into(), "e2".into()]));
        a.say.clear();
        a.click(Id::PlayAll, None);
        assert_eq!(a.say, [line(&["load", "list0000001"])]);
        assert_eq!(a.songs[a.queue[0]].id, "list0000002");
        a.news(News::Out(String::new()));
        assert_eq!((a.page, a.lists.len(), a.loved.len()), (Page::Home, 0, 0));
        assert!(a.songs[0].like, "a heart given here stays");
    }
    #[test]
    fn songs_go_into_playlists_and_come_out() {
        let mut a = app();
        a.go(Page::List(0));
        a.asks.clear();
        a.click(Id::Add(4), None);
        assert_eq!((a.page, a.place()), (Page::Add(4), Page::List(0)));
        a.click(Id::Into(1), None);
        assert_eq!(a.page, Page::List(0));
        assert!(matches!(&a.asks[0], Ask::Add(l, s) if l == "P1" && s == "sample00004"));
        a.news(News::Added("P1".into(), "sample00004".into(), Some("new".into())));
        assert_eq!(a.lists[1].songs.as_ref().unwrap().last(), Some(&4));
        assert_eq!(a.lists[1].entries.last().unwrap(), "new");
        a.asks.clear();
        a.click(Id::Take(2), None);
        assert!(a.asks.is_empty(), "the first press only asks");
        a.click(Id::Take(1), None);
        assert!(a.asks.is_empty(), "another row asks again");
        a.click(Id::Take(1), None);
        assert!(matches!(&a.asks[..], [Ask::Remove(l, e)] if l == "P0" && e == "E1"));
        a.news(News::Removed("P0".into(), "E1".into()));
        assert_eq!(a.lists[0].songs.as_ref().unwrap()[..], [3, 5, 0, 2, 7]);
        assert_eq!(a.lists[0].entries.len(), 5);
    }
    #[test]
    fn playlists_live_here_without_an_account() {
        let mut a = app();
        a.lists.clear();
        a.library = Library::Out;
        let write = |a: &mut App, t: &str| t.chars().for_each(|c| a.text(c));
        a.click(Id::NewList(None), None);
        write(&mut a, "Rain\r");
        assert_eq!((a.page, a.lists[0].about.title.as_str(), a.typing), (Page::List(0), "Rain", false));
        assert!(a.typed.is_empty() && a.rows().is_empty() && a.dirty);
        // A song goes in once, from any page, and a new playlist can be made for it.
        a.go(Page::Home);
        for _ in 0..2 {
            a.click(Id::Add(4), None);
            a.click(Id::Into(0), None);
        }
        assert_eq!((a.page, a.lists[0].songs.clone(), a.lists[0].about.count), (Page::Home, Some(vec![4]), 1));
        a.click(Id::Add(3), None);
        a.click(Id::NewList(Some(3)), None);
        write(&mut a, "Drive\r");
        assert_eq!((a.page, a.lists[1].songs.clone()), (Page::Home, Some(vec![3])));
        assert_ne!(a.lists[0].about.id, a.lists[1].about.id);
        // They come back after a restart, and Google's coming and going leaves them alone.
        let mut b = app();
        b.lists.clear();
        b.restore(a.saved(), Taste::default());
        assert_eq!(b.lists[1].about, a.lists[1].about);
        b.go(Page::List(1));
        b.news(News::Lists(vec![Playlist { id: "P1".into(), title: "Road".into(), count: 2 }]));
        assert_eq!((b.lists.len(), b.page), (3, Page::List(1)));
        b.news(News::Out(String::new()));
        assert_eq!((b.lists.len(), b.page), (2, Page::List(1)));
        assert!(a.asks.is_empty() && !b.asks.iter().any(|k| matches!(k, Ask::Songs(id) if id.starts_with(HERE))), "Google is never asked about them");
        // Renaming, taking a song out, and deleting, which is asked about once more.
        b.click(Id::More, Some((0.0, 0.0)));
        b.act(Do::Rename);
        write(&mut b, "\u{7f}Night\r");
        assert_eq!(b.lists[1].about.title, "Night");
        b.click(Id::Take(0), None);
        assert_eq!(b.lists[1].songs, Some(vec![]));
        b.click(Id::More, Some((0.0, 0.0)));
        b.act(Do::Delete);
        assert!(b.lists.len() == 2 && b.menu.as_ref().is_some_and(|m| m.sure));
        b.act(Do::DeleteNow);
        assert_eq!((b.lists.len(), b.page), (1, Page::Home));
    }
    #[test]
    fn a_youtube_playlist_can_be_copied_here() {
        let mut a = app();
        a.lists[0].songs = None;
        a.go(Page::List(0));
        a.asks.clear();
        a.click(Id::More, Some((0.0, 0.0)));
        a.act(Do::Copy);
        a.news(News::Songs("P0".into(), vec![track("list0000001", "L1"), track("list0000002", "L2")], vec!["e1".into(), "e2".into()]));
        assert!(a.lists[0].here() && a.lists[0].about.count == 2 && a.page == Page::List(1));
    }
    #[test]
    fn searching_works_without_an_account() {
        let mut a = app();
        a.library = Library::Out;
        a.key(0x46, true);
        "mira\r".chars().for_each(|c| a.text(c));
        assert_eq!(a.fx.browse.as_deref(), Some("mira"));
        a.heard(&line(&["picked", "found000001"]));
        let i = a.results[0];
        assert_eq!((a.cur, a.page, a.songs[i].id.as_str()), (Some(i), Page::Search, "found000001"));
        // While a song plays, a found one only joins the results.
        a.playing = true;
        a.heard(&line(&["picked", "found000002"]));
        assert_eq!((a.cur, a.results.len()), (Some(i), 2));
        assert_eq!(link("https://youtu.be/found000003?si=x"), Some(Link::Song("found000003".into())));
        assert_eq!(link("https://music.youtube.com/watch?v=found000003&list=RDAMVM"), Some(Link::Song("found000003".into())));
        assert_eq!(link("https://www.youtube.com/playlist?list=PLabcdefghijkl&si=1"), Some(Link::Playlist("PLabcdefghijkl".into())));
        assert_eq!(link("youtube songs"), None);
    }
    #[test]
    fn a_pasted_playlist_is_read_and_named() {
        let mut a = app();
        a.key(0x46, true);
        (a.playing, a.ready) = (true, true);
        a.typed = "https://www.youtube.com/playlist?list=PLabcdefghijkl".into();
        a.say.clear();
        a.text('\r');
        assert!(a.say.is_empty() && a.fx.browse.is_none(), "the song isn't interrupted");
        a.playing = false;
        a.text('\r');
        assert_eq!(a.say, [line(&["read", "PLabcdefghijkl"])]);
        a.heard(&line(&["list", "read:PLabcdefghijkl", "list0000001,list0000002"]));
        assert_eq!((a.rows().len(), a.typing, a.reading, a.loaded), (2, true, false, true));
        assert!(a.lists[0].here() && a.say.last().unwrap().starts_with("cue"));
    }
    #[test]
    fn a_refresh_keeps_the_open_playlist() {
        let mut a = app();
        a.go(Page::List(1));
        a.asks.clear();
        let list = |id: &str| Playlist { id: id.into(), title: id.into(), count: 1 };
        a.news(News::Lists(vec![list("new"), list("P0"), list("P1")]));
        assert_eq!(a.page, Page::List(2));
        assert_eq!(a.rows().len(), 6, "the old songs stay until new ones come");
        assert!(matches!(&a.asks[..], [Ask::Songs(id)] if id == "P1"));
    }
    #[test]
    fn the_scroll_bar_can_be_dragged() {
        let mut a = app();
        a.page_scroll.max = 1000.0;
        let t = r(500.0, 100.0, 16.0, 400.0);
        a.hits = vec![(t, Id::Bar(Axis::Page))];
        let (top, h, way) = App::handle(&a.page_scroll, t);
        a.mouse_down(508.0, top + 5.0);
        assert_eq!(a.page_scroll.pos, 0.0, "taking hold moves nothing");
        a.mouse_move(400.0, top + 5.0 + way / 2.0);
        assert!((a.page_scroll.pos - 500.0).abs() < 1.0);
        a.mouse_move(508.0, 900.0);
        a.mouse_up(508.0, 900.0);
        assert_eq!(a.page_scroll.pos, 1000.0);
        assert!(!a.page_scroll.held);
        a.page_scroll = Scroll::default();
        a.page_scroll.max = 1000.0;
        a.mouse_down(508.0, 300.0);
        assert!((a.page_scroll.pos - 1000.0 * (300.0 - h / 2.0 - 106.0) / way).abs() < 1.0);
    }
    #[test]
    fn suggestions_come_from_radios_and_learn_from_plays() {
        let mut a = app();
        a.library = Library::Out;
        a.click(Id::Row(0, 2), None);
        a.heard(&line(&["list", "start:sample00002", "sample00002,fresh000001,fresh000002"]));
        hear(&mut a, 2);
        assert!(a.picks.is_empty());
        a.go(Page::Liked);
        a.click(Id::Next, None);
        assert_eq!(a.picks.len(), 2);
        a.go(Page::You);
        let first = a.rows()[0];
        a.click(Id::Row(0, first), None);
        assert_eq!(a.cur, Some(first));
        a.click(Id::Dislike, None);
        assert_eq!(a.picks.len(), 1, "a dislike takes effect at once");
    }
    #[test]
    fn radios_are_read_only_while_nothing_plays() {
        let mut a = app();
        a.library = Library::Out;
        a.click(Id::Like, None);
        (a.time, a.playing, a.loaded) = (0.0, false, true);
        a.say.clear();
        a.explore();
        assert_eq!(a.say, [line(&["peek", "sample00000"])]);
        a.heard(&line(&["list", "near:sample00000", "sample00000,fresh000001"]));
        assert_eq!(a.say.last().unwrap(), &line(&["cue", "sample00000"]));
        assert_eq!(a.picks.len(), 1);
        // Pressing play in the middle wins over the search.
        a.taste = Taste::default();
        a.explore();
        a.click(Id::Play, None);
        assert!(a.playing && !a.peeking);
        assert_eq!(a.say.last().unwrap(), &line(&["load", "sample00000"]));
    }
    #[test]
    fn unliking_a_youtube_like_is_remembered() {
        let mut a = app();
        let songs = || News::Songs(LIKED_LIST.into(), vec![track("sample00000", "x")], vec![]);
        a.news(songs());
        assert_eq!(a.liked(), [0]);
        a.click(Id::Like, None);
        assert!(a.liked().is_empty());
        let mut b = app();
        b.restore(a.saved(), Taste::default());
        b.news(songs());
        assert!(b.liked().is_empty());
    }
    #[test]
    fn plays_are_kept_newest_first_and_imports_go_behind() {
        let mut a = app();
        for i in [2, 4, 2] {
            a.play(i);
            state(&mut a, "1", i);
        }
        assert_eq!(a.recent, [2, 4]);
        a.imported(Ok(Export { songs: vec![track("sample00004", "x"), track("old00000001", "Old")], plays: vec![] }));
        assert_eq!(a.recent.len(), 3);
        let s = a.saved();
        assert_eq!((s.plays[0].title.as_str(), s.plays[2].title.as_str()), ("", "Old"));
        let mut b = App::new();
        b.restore(s, Taste::default());
        assert_eq!((b.recent.len(), b.songs[b.recent[2]].title.as_str()), (3, "Old"));
    }
}
