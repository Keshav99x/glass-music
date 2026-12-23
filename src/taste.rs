//! What the user likes to hear, learned from every play, skip, like and dislike, and the list of
//! songs that follows from it. Everything is worked out on this computer.
//!
//! New songs come from YouTube's radios: a song that turns up in the radios of several favourites is
//! probably a good one. Artists the user keeps listening to count as well. Older plays fade, so the
//! list follows the user's taste as it changes.

use crate::account::folder;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: f32 = 86_400.0;
/// After this many days a play counts half.
const HALF: f32 = 60.0;
/// Radios remembered, and for how many days one stays fresh.
const RADIOS: usize = 400;
const FRESH: i64 = 21;
/// How many songs are suggested at once.
const PICKS: usize = 60;

pub fn clock() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Heard {
    /// Worth of all plays, as it stood at `at`.
    worth: f32,
    at: i64,
    plays: u32,
    skips: u32,
    last: i64,
}
impl Heard {
    fn worth(&self, now: i64) -> f32 {
        self.worth * fade(now - self.at)
    }
    /// Plays may arrive in any order; an imported one can be years older than the last.
    fn add(&mut self, w: f32, at: i64) {
        if at >= self.at {
            (self.worth, self.at) = (self.worth(at) + w, at);
        } else {
            self.worth += w * fade(self.at - at);
        }
        self.last = self.last.max(at);
        if w > 0.0 { self.plays += 1 } else { self.skips += 1 }
    }
}
fn fade(secs: i64) -> f32 {
    0.5f32.powf(secs.max(0) as f32 / DAY / HALF)
}

/// One line of the user's exported history.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub id: String,
    pub at: i64,
    /// Something else was started within half a minute.
    pub skipped: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    /// In the radio of this song.
    Like,
    Artist,
    Again,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Pick {
    pub id: String,
    pub why: Why,
    /// The song behind `Why::Like`.
    pub from: String,
}

/// What the app knows about songs at this moment.
pub struct Known<'a> {
    /// Title and artist; empty while unknown.
    pub names: &'a dyn Fn(&str) -> (String, String),
    pub liked: &'a HashSet<String>,
    pub now: i64,
}

#[derive(Default, PartialEq, Debug)]
pub struct Taste {
    heard: HashMap<String, Heard>,
    /// The radio of a song, and the day it was read.
    near: HashMap<String, (i64, Vec<String>)>,
    /// How many days a song was suggested without being played, and the last of them.
    shown: HashMap<String, (u32, i64)>,
    disliked: HashSet<String>,
    /// Can't be played here, or isn't music.
    refused: HashSet<String>,
    /// The newest play that was imported, so that a second import adds only what is new.
    until: i64,
    /// The last few songs that were heard properly.
    lately: Vec<String>,
}

/// Artists are written in many ways: "A, B & C", "A feat. B".
fn artists(s: &str) -> Vec<String> {
    let mut s = s.to_lowercase();
    for cut in [" feat. ", " ft. ", " feat ", " & ", " x ", " and ", ", ", " | "] {
        s = s.replace(cut, "\n");
    }
    s.split('\n').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).take(4).collect()
}
/// The same song is on YouTube several times; this tells that two titles mean one song.
fn same(title: &str, artist: &str) -> String {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let main = artists(artist).first().map(|a| plain(a)).unwrap_or_default();
    let part = title.split(" - ").map(plain).find(|p| !p.is_empty() && *p != main).unwrap_or_else(|| plain(title));
    if part.chars().count() < 8 { part + "/" + &main } else { part }
}
/// A steady small number for each song and day, so that the list changes a little every day.
fn chance(id: &str, day: i64) -> f32 {
    let h = id.bytes().chain(day.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    ((h ^ h >> 29) % 1000) as f32 / 1000.0
}

impl Taste {
    /// A song ended or was left after `secs` of its `length`.
    pub fn listened(&mut self, id: &str, secs: f32, length: f32, now: i64) {
        let share = secs / length.max(1.0);
        let w = if share >= 0.5 {
            1.0
        } else if secs < 30.0 && share < 0.25 {
            -0.5
        } else {
            0.4
        };
        self.heard.entry(id.into()).or_default().add(w, now);
        self.shown.remove(id);
        if w > 0.0 {
            self.lately.retain(|l| l != id);
            self.lately.insert(0, id.into());
            self.lately.truncate(4);
        }
    }
    /// Adds an export. Returns how many plays were new.
    pub fn import(&mut self, plays: &[Play]) -> usize {
        let (since, mut n) = (self.until, 0);
        for p in plays.iter().filter(|p| p.at > since) {
            let h = self.heard.entry(p.id.clone()).or_default();
            // The player here also shows up in the user's YouTube history.
            if h.plays > 0 && (h.last - p.at).abs() < 600 {
                continue;
            }
            h.add(if p.skipped { -0.3 } else { 0.8 }, p.at);
            self.until = self.until.max(p.at);
            n += 1;
        }
        n
    }
    pub fn dislike(&mut self, id: &str, on: bool) {
        if on { self.disliked.insert(id.into()) } else { self.disliked.remove(id) };
    }
    pub fn disliked(&self) -> impl Iterator<Item = &String> {
        self.disliked.iter()
    }
    pub fn refuse(&mut self, id: &str) {
        self.refused.insert(id.into());
    }
    pub fn radio(&mut self, seed: &str, ids: Vec<String>, now: i64) {
        self.near.insert(seed.into(), (now / DAY as i64, ids.into_iter().filter(|i| i != seed).take(50).collect()));
        while self.near.len() > RADIOS {
            let old = self.near.iter().min_by_key(|n| n.1 .0).map(|n| n.0.clone()).unwrap();
            self.near.remove(&old);
        }
    }
    /// These were on screen today.
    pub fn saw(&mut self, ids: impl Iterator<Item = String>, now: i64) {
        let day = now / DAY as i64;
        for id in ids {
            let s = self.shown.entry(id).or_insert((0, 0));
            if s.1 != day {
                *s = (s.0 + 1, day);
            }
        }
        self.shown.retain(|_, s| day - s.1 < 45);
    }

    fn fondness(&self, id: &str, k: &Known) -> f32 {
        let h = self.heard.get(id).map_or(0.0, |h| {
            let w = h.worth(k.now);
            (if w > 0.0 { 1.0 - (-w / 2.0).exp() } else { w.max(-1.0) }) + 0.08 * (h.plays as f32).ln_1p()
        });
        h + if k.liked.contains(id) { 0.5 } else { 0.0 } - if self.disliked.contains(id) { 2.0 } else { 0.0 }
    }
    /// Favourites whose radio isn't known yet or is old, best first, each from another artist.
    pub fn seeds(&self, k: &Known, n: usize) -> Vec<String> {
        let day = k.now / DAY as i64;
        let fresh = |id: &str| self.near.get(id).is_some_and(|r| day - r.0 < FRESH);
        let all: HashSet<&String> = self.heard.keys().chain(k.liked).collect();
        let mut all: Vec<(f32, &String)> = all.into_iter().filter(|i| !fresh(i) && !self.refused.contains(*i)).map(|i| (self.fondness(i, k) + 0.35 * chance(i, k.now / 3600), i)).filter(|s| s.0 > 0.3).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        let mut had = HashSet::new();
        all.into_iter().filter(|(_, i)| artists(&(k.names)(i).1).first().is_none_or(|a| had.insert(a.clone()))).take(n).map(|s| s.1.clone()).collect()
    }
    /// Songs whose names would help: the most promising ones, then those that were heard.
    pub fn nameless(&self, k: &Known, n: usize) -> Vec<String> {
        let mut near: Vec<(f32, &String)> = self.pull(k).into_iter().map(|(i, p)| (p.0, i)).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        let mut heard: Vec<_> = self.heard.iter().collect();
        heard.sort_by_key(|h| -h.1.last);
        let mut had = HashSet::new();
        near.into_iter().take(200).map(|s| s.1).chain(heard.into_iter().map(|h| h.0)).filter(|i| !self.refused.contains(*i) && had.insert(*i) && (k.names)(i).0.is_empty()).take(n).cloned().collect()
    }
    /// How strongly the radios of favourites point at each song, and the favourite that does most.
    fn pull(&self, k: &Known) -> HashMap<&String, (f32, f32, &String)> {
        let mut pull: HashMap<&String, (f32, f32, &String)> = HashMap::new();
        for (seed, (_, ids)) in &self.near {
            let mut f = self.fondness(seed, k);
            // What is being heard right now matters more.
            if self.lately.contains(seed) {
                f += 0.5;
            }
            if f.abs() < 0.05 {
                continue;
            }
            for (n, id) in ids.iter().enumerate() {
                let w = f / (n as f32 + 4.0).sqrt();
                let p = pull.entry(id).or_insert((0.0, 0.0, seed));
                p.0 += w;
                if w > p.1 {
                    (p.1, p.2) = (w, seed);
                }
            }
        }
        pull
    }

    /// The suggestions, best first: mostly new songs, and now and then a favourite not heard for a while.
    pub fn picks(&self, k: &Known) -> Vec<Pick> {
        let day = k.now / DAY as i64;
        let artist = self.fans(k);
        let mut had = HashSet::new();
        let all: HashSet<&String> = self.heard.keys().chain(k.liked).chain(&self.disliked).collect();
        for id in &all {
            let (title, by) = (k.names)(id);
            if title.is_empty() {
                continue;
            }
            if self.heard.get(*id).is_some_and(|h| h.plays > 0) || k.liked.contains(*id) || self.disliked.contains(*id) {
                had.insert(same(&title, &by));
            }
        }
        let by = |a: &str| artists(a).iter().map(|a| artist.get(a).map_or(0.0, |s| (s / 5.0).tanh())).fold(0.0f32, |m, v| if v.abs() > m.abs() { v } else { m });
        let bad = |id: &String| self.disliked.contains(id) || self.refused.contains(id);
        let tired = |id: &String| self.shown.get(id).map_or(0.0, |s| 0.15 * s.0.min(6) as f32);

        let mut new = vec![];
        for (id, (p, _, seed)) in self.pull(k) {
            if bad(id) || k.liked.contains(id) || self.heard.contains_key(id) {
                continue;
            }
            let (title, who) = (k.names)(id);
            if !title.is_empty() && had.contains(&same(&title, &who)) {
                continue;
            }
            let (near, a) = (if p > 0.0 { 1.0 - (-p).exp() } else { p }, by(&who));
            let score = 1.2 * near + 0.8 * a + 0.25 * chance(id, day) - tired(id);
            let why = if 0.8 * a > 1.2 * near { Why::Artist } else { Why::Like };
            new.push((score, Pick { id: id.clone(), why, from: seed.clone() }, title, who));
        }
        let mut old = vec![];
        for id in all {
            let h = self.heard.get(id);
            let (plays, last) = h.map_or((0, 0), |h| (h.plays, h.last));
            let away = (k.now - last) as f32 / DAY;
            if bad(id) || plays < 2 && !k.liked.contains(id) || away < 10.0 {
                continue;
            }
            let (title, who) = (k.names)(id);
            let score = self.fondness(id, k) + 0.4 * by(&who) + 0.3 * (away / 60.0).min(1.0) + 0.3 * chance(id, day) - tired(id);
            old.push((score, Pick { id: id.clone(), why: Why::Again, from: String::new() }, title, who));
        }
        for l in [&mut new, &mut old] {
            l.retain(|s| s.0 > 0.0);
            l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
            l.truncate(400);
            l.reverse();
        }
        let (mut out, mut last): (Vec<Pick>, Vec<String>) = (vec![], vec![]);
        while out.len() < PICKS {
            let l = if out.len() % 4 == 3 && !old.is_empty() || new.is_empty() { &mut old } else { &mut new };
            // Not the same artist again and again: at most one song in any five, if there is a choice.
            let main = |s: &(f32, Pick, String, String)| artists(&s.3).into_iter().next().unwrap_or_default();
            let other = |n: usize| l.iter().rposition(|s| !last.iter().rev().take(n).any(|a| !a.is_empty() && *a == main(s)));
            let at = (0..=4).rev().find_map(other);
            let Some(at) = at else { break };
            let s = l.remove(at);
            let who = main(&s);
            if s.2.is_empty() || s.1.why == Why::Again || had.insert(same(&s.2, &s.3)) {
                last.push(who);
                out.push(s.1);
            }
        }
        out
    }

    /// When a song was last heard, or 0.
    pub fn last(&self, id: &str) -> i64 {
        self.heard.get(id).map_or(0, |h| h.last)
    }
    /// Whether the radio of this song has been read lately.
    pub fn knows(&self, id: &str, now: i64) -> bool {
        self.near.get(id).is_some_and(|r| now / DAY as i64 - r.0 < FRESH)
    }
    /// What should play after a song: its own radio first, sorted by what the user likes to hear.
    pub fn follow(&self, seed: &str, k: &Known, skip: &HashSet<String>, n: usize) -> Vec<String> {
        let mut score: HashMap<&String, f32> = HashMap::new();
        if let Some((_, ids)) = self.near.get(seed) {
            for (n, id) in ids.iter().enumerate() {
                *score.entry(id).or_default() += 0.6 + 0.8 / (1.0 + n as f32 * 0.12);
            }
        }
        // Radios this song turns up in are full of songs like it.
        for (from, (_, ids)) in self.near.iter().filter(|r| r.1 .1.iter().any(|i| i == seed)) {
            *score.entry(from).or_default() += 0.5;
            for id in ids {
                let s = score.entry(id).or_default();
                *s = (*s + 0.3).max(*s).min(1.8);
            }
        }
        for (id, (p, _, _)) in self.pull(k) {
            *score.entry(id).or_default() += 0.35 * p.tanh();
        }
        for id in self.heard.keys().chain(k.liked) {
            score.entry(id).or_default();
        }
        let artist = self.fans(k);
        let (title, who) = (k.names)(seed);
        let its: HashSet<String> = artists(&who).into_iter().collect();
        let day = k.now / DAY as i64;
        let mut all: Vec<(f32, &String, String, String)> = score
            .into_iter()
            .filter(|(id, _)| *id != seed && !skip.contains(*id) && !self.disliked.contains(*id) && !self.refused.contains(*id))
            .map(|(id, s)| {
                let (title, who) = (k.names)(id);
                let by = artists(&who);
                let like = by.iter().map(|a| artist.get(a).map_or(0.0, |s| (s / 5.0).tanh())).fold(0.0f32, |m, v| if v.abs() > m.abs() { v } else { m });
                let own = if by.iter().any(|a| its.contains(a)) { 0.45 } else { 0.0 };
                // Heard a moment ago is not what anybody wants next.
                let soon = 0.8 * 0.5f32.powf((k.now - self.last(id)).max(0) as f32 / 14_400.0);
                (s + own + 0.4 * like + 0.45 * self.fondness(id, k).clamp(-1.0, 1.2) - soon + 0.1 * chance(id, day), id, title, who)
            })
            .filter(|s| s.0 > 0.0)
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        let mut had: HashSet<String> = skip.iter().map(|i| (k.names)(i)).chain([(title, who)]).filter(|n| !n.0.is_empty()).map(|n| same(&n.0, &n.1)).collect();
        all.retain(|s| s.2.is_empty() || had.insert(same(&s.2, &s.3)));
        all.truncate(300);
        let (mut out, mut last): (Vec<String>, Vec<String>) = (vec![], vec![]);
        while out.len() < n && !all.is_empty() {
            let main = |s: &(f32, &String, String, String)| artists(&s.3).into_iter().next().unwrap_or_default();
            let at = all.iter().position(|s| !last.iter().rev().take(2).any(|a| !a.is_empty() && *a == main(s))).unwrap_or(0);
            let s = all.remove(at);
            last.push(main(&s));
            out.push(s.1.clone());
        }
        out
    }
    /// How much the user likes each artist.
    fn fans(&self, k: &Known) -> HashMap<String, f32> {
        let mut artist: HashMap<String, f32> = HashMap::new();
        for id in self.heard.keys().chain(k.liked).chain(&self.disliked).collect::<HashSet<_>>() {
            let f = self.fondness(id, k).clamp(-1.5, 1.5);
            artists(&(k.names)(id).1).into_iter().for_each(|a| *artist.entry(a).or_default() += f);
        }
        artist
    }

    // ---- on disk: ids and numbers only ----

    fn write(&self) -> String {
        json!({
            "heard": self.heard.iter().map(|(i, h)| (i.clone(), json!([h.worth, h.at, h.plays, h.skips, h.last]))).collect::<serde_json::Map<_, _>>(),
            "near": self.near.iter().map(|(i, n)| (i.clone(), json!([n.0, n.1.join(",")]))).collect::<serde_json::Map<_, _>>(),
            "shown": self.shown.iter().map(|(i, s)| (i.clone(), json!([s.0, s.1]))).collect::<serde_json::Map<_, _>>(),
            "disliked": self.disliked, "refused": self.refused, "until": self.until, "lately": self.lately,
        })
        .to_string()
    }
    fn read(s: &str) -> Taste {
        let v: Value = serde_json::from_str(s).unwrap_or_default();
        let int = |v: &Value| v.as_i64().unwrap_or(0);
        let ids = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|i| Some(i.as_str()?.to_string())).collect() };
        let map = |k: &str| v[k].as_object().into_iter().flatten();
        Taste {
            heard: map("heard").map(|(i, h)| (i.clone(), Heard { worth: h[0].as_f64().unwrap_or(0.0) as f32, at: int(&h[1]), plays: int(&h[2]) as u32, skips: int(&h[3]) as u32, last: int(&h[4]) })).collect(),
            near: map("near").map(|(i, n)| (i.clone(), (int(&n[0]), n[1].as_str().unwrap_or("").split(',').filter(|s| !s.is_empty()).map(String::from).collect()))).collect(),
            shown: map("shown").map(|(i, s)| (i.clone(), (int(&s[0]) as u32, int(&s[1])))).collect(),
            disliked: ids(&v["disliked"]).into_iter().collect(),
            refused: ids(&v["refused"]).into_iter().collect(),
            until: int(&v["until"]),
            lately: ids(&v["lately"]),
        }
    }
    pub fn load() -> Taste {
        folder().and_then(|f| std::fs::read_to_string(f.join("taste.json")).ok()).map(|s| Taste::read(&s)).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Some(f) = folder() {
            let new = f.join("taste.new");
            if std::fs::write(&new, self.write()).is_ok() {
                let _ = std::fs::rename(new, f.join("taste.json"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_790_000_000;
    fn day(n: i64) -> i64 {
        NOW - n * 86_400
    }
    /// "rock3" is the song "rock3 title" by "rock band 0", and so on.
    fn names(id: &str) -> (String, String) {
        let kind = id.trim_end_matches(|c: char| c.is_ascii_digit());
        let n: usize = id[kind.len()..].parse().unwrap_or(0);
        (format!("{id} title"), format!("{kind} band {}", n % 3))
    }
    fn ids(kind: &str, n: std::ops::Range<usize>) -> Vec<String> {
        n.map(|i| format!("{kind}{i}")).collect()
    }
    fn share(p: &[Pick], kind: &str) -> f32 {
        p.iter().filter(|p| p.id.starts_with(kind)).count() as f32 / p.len().max(1) as f32
    }
    fn listener() -> Taste {
        let mut t = Taste::default();
        for i in 0..5 {
            t.radio(&format!("rock{i}"), ids("rock", 10..40), NOW);
            t.radio(&format!("jazz{i}"), ids("jazz", 10..40), NOW);
        }
        t
    }
    #[test]
    fn suggestions_follow_what_is_heard_and_turn_with_it() {
        let none = HashSet::new();
        let k = Known { names: &names, liked: &none, now: NOW };
        let mut t = listener();
        assert!(t.picks(&k).is_empty(), "nothing is known yet");
        for i in 0..5 {
            t.listened(&format!("rock{i}"), 200.0, 210.0, day(200));
            t.listened(&format!("jazz{i}"), 5.0, 210.0, day(1));
        }
        let p = t.picks(&k);
        assert!(share(&p, "rock") > 0.95, "{p:?}");
        assert!(p.iter().all(|p| p.id.len() == 6), "nothing already heard: {p:?}");
        // The taste changes: jazz, often and lately.
        for d in 0..6 {
            for i in 0..5 {
                t.listened(&format!("jazz{i}"), 200.0, 210.0, day(0) + d * 1000 + i);
            }
        }
        assert!(share(&t.picks(&k)[..12], "jazz") > 0.6);
    }
    #[test]
    fn disliked_and_repeated_songs_stay_out() {
        let none = HashSet::new();
        let twice = |id: &str| if id == "rock11" { ("Rock0 Title".into(), "rock band 0".into()) } else { names(id) };
        let k = Known { names: &twice, liked: &none, now: NOW };
        let mut t = listener();
        (0..3).for_each(|i| t.listened(&format!("rock{i}"), 200.0, 210.0, day(1)));
        t.dislike("rock12", true);
        t.refuse("rock13");
        let p = t.picks(&k);
        assert!(!p.is_empty());
        for id in ["rock11", "rock12", "rock13"] {
            assert!(p.iter().all(|p| p.id != id), "{id}");
        }
    }
    #[test]
    fn unplayed_suggestions_make_room() {
        let none = HashSet::new();
        let k = Known { names: &names, liked: &none, now: NOW };
        let mut t = listener();
        t.listened("rock0", 200.0, 210.0, day(1));
        let first = t.picks(&k)[0].id.clone();
        (0..5).for_each(|d| t.saw([first.clone()].into_iter(), day(5 - d)));
        assert!(t.picks(&k).iter().take(5).all(|p| p.id != first));
    }
    #[test]
    fn what_follows_fits_the_song_and_the_listener() {
        let none = HashSet::new();
        let k = Known { names: &names, liked: &none, now: NOW };
        let mut t = listener();
        (0..5).for_each(|i| t.listened(&format!("jazz{i}"), 200.0, 210.0, day(3)));
        let go = |t: &Taste, seed: &str, skip: &HashSet<String>| t.follow(seed, &k, skip, 20);
        let q = go(&t, "rock1", &none);
        assert!(q.iter().take(12).all(|i| i.starts_with("rock")), "a rock song is followed by rock: {q:?}");
        // The seed's own radio is unknown here, but it turns up in others.
        assert!(go(&t, "rock20", &none).iter().take(10).filter(|i| i.starts_with("rock")).count() >= 8);
        // Liked artists come forward, skipped and disliked ones go back or away.
        t.dislike(&q[0], true);
        (0..4).for_each(|i| t.listened(&q[1], 4.0, 210.0, day(0) - 90_000 * i));
        let skip: HashSet<String> = [q[2].clone()].into();
        let r = go(&t, "rock1", &skip);
        assert!(!r.contains(&q[0]) && !r.contains(&q[2]) && !r[..5].contains(&q[1]), "{r:?}");
        assert!(r.windows(3).take(10).all(|w| names(&w[0]).1 != names(&w[1]).1 || names(&w[1]).1 != names(&w[2]).1));
    }
    #[test]
    fn artists_take_turns_and_old_favourites_return() {
        let liked: HashSet<String> = ids("old", 0..9).into_iter().collect();
        let k = Known { names: &names, liked: &liked, now: NOW };
        let mut t = listener();
        t.listened("rock0", 200.0, 210.0, day(1));
        let p = t.picks(&k);
        assert_eq!(p[3].why, Why::Again);
        assert!(p.windows(2).take(20).all(|w| names(&w[0].id).1 != names(&w[1].id).1));
        assert!(t.seeds(&k, 3).iter().all(|s| s.starts_with("old")), "favourites without a radio come next");
    }
    #[test]
    fn an_export_counts_once_in_any_order() {
        let play = |id: &str, d| Play { id: id.into(), at: day(d), skipped: false };
        let mut t = Taste::default();
        assert_eq!(t.import(&[play("a", 1), play("a", 100), play("b", 50)]), 3);
        let one = t.heard["a"].worth(NOW);
        assert_eq!(t.import(&[play("a", 1), play("a", 100), play("b", 50)]), 0);
        assert_eq!(t.heard["a"].worth(NOW), one);
        let mut u = Taste::default();
        u.import(&[play("b", 50), play("a", 100), play("a", 1)]);
        assert!((u.heard["a"].worth(NOW) - one).abs() < 1e-3);
        assert_eq!(t.import(&[play("a", 0)]), 1);
    }
    #[test]
    fn is_the_same_after_a_restart() {
        let mut t = listener();
        t.listened("rock0", 200.0, 210.0, day(1));
        t.dislike("x", true);
        t.saw(ids("rock", 10..12).into_iter(), NOW);
        assert_eq!(Taste::read(&t.write()), t);
        assert_eq!(Taste::read("broken"), Taste::default());
    }
    #[test]
    fn a_long_history_is_ranked_quickly() {
        let liked: HashSet<String> = ids("rock", 0..1500).into_iter().collect();
        let k = Known { names: &names, liked: &liked, now: NOW };
        let mut t = Taste::default();
        t.import(&(0..60_000).map(|i| Play { id: format!("rock{}", i % 9000), at: NOW - i * 300, skipped: i % 7 == 0 }).collect::<Vec<_>>());
        (0..400).for_each(|i| t.radio(&format!("rock{i}"), ids("new", i * 20..i * 20 + 50), NOW));
        let at = std::time::Instant::now();
        assert_eq!(t.picks(&k).len(), PICKS);
        assert!(at.elapsed().as_millis() < 1500, "{:?}", at.elapsed());
    }
}
