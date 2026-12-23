//! Notes and measurements for testing. Started with `--notes` or `--tour`, the app keeps them in
//! `glass-music-notes.txt` beside the program. Otherwise nothing is recorded.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;

static NOTES: Mutex<String> = Mutex::new(String::new());
static START: Mutex<Option<Instant>> = Mutex::new(None);
/// What is on screen, so the averages can be compared: a number into `VIEWS`, plus whether a song plays.
pub static VIEW: AtomicUsize = AtomicUsize::new(0);
pub static PLAYING: AtomicBool = AtomicBool::new(false);
pub static LIGHTS: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicUsize = AtomicUsize::new(0);
const VIEWS: [&str; 3] = ["Lists", "Now playing", "Hidden"];

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::args().any(|a| a == "--notes" || a == "--tour"))
}
pub fn note(line: &str) {
    if !on() {
        return;
    }
    let at = START.lock().unwrap().get_or_insert_with(Instant::now).elapsed().as_secs_f32();
    let mut n = NOTES.lock().unwrap();
    if n.len() < 60_000 {
        let _ = writeln!(n, "{at:7.2}s  {line}");
    }
}

#[derive(Default, Clone, Copy)]
struct Use {
    cpu: f64,
    memory: f64,
}

/// This program and everything it started, which includes the parts of the web view.
fn family() -> Vec<(u32, bool)> {
    let me = unsafe { GetCurrentProcessId() };
    let mut all = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![(me, true)] };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            all.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    let mut mine = HashSet::from([me]);
    loop {
        let n = mine.len();
        all.iter().filter(|p| p.0 != 0 && mine.contains(&p.1)).map(|p| p.0).collect::<Vec<_>>().into_iter().for_each(|p| {
            mine.insert(p);
        });
        if mine.len() == n {
            break;
        }
    }
    mine.into_iter().map(|p| (p, p == me)).collect()
}

/// Processor seconds so far and memory in MB for one process.
fn cost(pid: u32) -> Option<Use> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut c, mut e, mut k, mut u) = Default::default();
        let times = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
        // Newer Windows tells the memory that belongs to this process alone, the number Task Manager shows.
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let ex2 = GetProcessMemoryInfo(h, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(), std::mem::size_of_val(&m) as u32).is_ok() && m.PrivateWorkingSetSize > 0;
        let bytes = if ex2 {
            m.PrivateWorkingSetSize as f64
        } else {
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let _ = GetProcessMemoryInfo(h, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), std::mem::size_of_val(&m) as u32);
            m.PrivateUsage as f64
        };
        let _ = CloseHandle(h);
        times.ok()?;
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
        Some(Use { cpu: t(k) + t(u), memory: bytes / 1048576.0 })
    }
}

/// Samples every two seconds and rewrites the report every ten.
pub fn start() {
    if !on() {
        return;
    }
    note("started");
    std::thread::spawn(|| {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        // (samples, app cpu, web cpu, app memory, web memory, frames) per situation
        let mut sums: HashMap<(usize, bool, bool), [f64; 6]> = HashMap::new();
        let mut before: HashMap<u32, f64> = HashMap::new();
        let mut last = Instant::now();
        let mut key = (0, false, false);
        for i in 1u32.. {
            std::thread::sleep(Duration::from_secs(2));
            let took = last.elapsed().as_secs_f64();
            last = Instant::now();
            let (mut app, mut web) = (Use::default(), Use::default());
            let mut now = HashMap::new();
            for (pid, me) in family() {
                let Some(u) = cost(pid) else { continue };
                let part = if me { &mut app } else { &mut web };
                part.cpu += (u.cpu - before.get(&pid).copied().unwrap_or(u.cpu)).max(0.0);
                part.memory += u.memory;
                now.insert(pid, u.cpu);
            }
            before = now;
            let was = std::mem::replace(&mut key, (VIEW.load(Relaxed), PLAYING.load(Relaxed), LIGHTS.load(Relaxed)));
            let frames = FRAMES.swap(0, Relaxed) as f64;
            // Only stretches spent entirely in one situation count.
            if was == key && i > 2 {
                let s = sums.entry(key).or_default();
                for (a, b) in s.iter_mut().zip([1.0, app.cpu / took / cores * 100.0, web.cpu / took / cores * 100.0, app.memory, web.memory, frames / took]) {
                    *a += b;
                }
            }
            if i % 5 == 0 {
                write(&sums);
            }
        }
    });
}

fn write(sums: &HashMap<(usize, bool, bool), [f64; 6]>) {
    let mut t = concat!("Glass Music ", env!("CARGO_PKG_VERSION"), "\nProcessor use is a share of the whole computer.\n\n").to_string();
    let mut keys: Vec<_> = sums.keys().copied().collect();
    keys.sort();
    for k in keys {
        let s = sums[&k];
        let a = |i: usize| s[i] / s[0];
        let _ = writeln!(
            t,
            "{}, {}{}: {:.0} s\n  app        {:6.2}% processor  {:6.0} MB\n  video box  {:6.2}% processor  {:6.0} MB\n  {:.0} frames a second",
            VIEWS[k.0],
            if k.1 { "playing" } else { "not playing" },
            if k.2 { ", visualiser on" } else { "" },
            s[0] * 2.0, a(1), a(3), a(2), a(4), a(5)
        );
    }
    let _ = write!(t, "\nNotes\n{}", NOTES.lock().unwrap());
    if let Ok(p) = std::env::current_exe() {
        let _ = std::fs::write(p.with_file_name("glass-music-notes.txt"), t);
    }
}
