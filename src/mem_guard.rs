//! The memory guard during a run: once a second, free RAM and what is left of
//! the commit limit (GlobalMemoryStatusEx: ullAvailPhys, ullAvailPageFile).
//! Ported from DismalWraps' VIctory-Launcher launcher.ps1 L3191-3260 and
//! L3340-3360 (the Memory type, Get-GuardSteps, Step-Guard; GPL-3.0, with
//! credit) and LuckyHead11's ViceLauncher Services/SystemMonitor.cs L28-100
//! (the GlobalMemoryStatusEx read; Apache-2.0, with credit). Same steps: under
//! the first pair of limits (2 GB RAM, 3 GB commit) a warning, once each per
//! run; under the second (0.6 GB RAM or 1 GB commit) two readings in a row, a
//! stronger warning, once. DismalWraps' default ("warn") is the only action
//! here: the guard never ends the game. Lines go to the run's log and the
//! console, and to the loader window while it is up.
//!
//! I95_MEM_GUARD=0 off; I95_MEM_WARN_RAM / I95_MEM_WARN_COMMIT /
//! I95_MEM_LOW_RAM / I95_MEM_LOW_COMMIT (GB) change the limits.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// (free RAM, commit left) in GB.
pub fn read() -> Option<(f64, f64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    let gb = (1u64 << 30) as f64;
    Some((m.ullAvailPhys as f64 / gb, m.ullAvailPageFile as f64 / gb))
}

fn limit(key: &str, default: f64) -> f64 {
    std::env::var(key).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

#[derive(Default)]
struct Seen {
    ram: bool,
    commit: bool,
    low: u32,
    acted: bool,
}

/// Get-GuardSteps: the warnings one reading brings.
fn steps(seen: &mut Seen, ram: f64, commit: f64, l: [f64; 4]) -> Vec<String> {
    let under = |v: f64, lim: f64| lim > 0.0 && v < lim;
    let mut out = Vec::new();
    if under(ram, l[0]) && !seen.ram {
        seen.ram = true;
        out.push(format!("free RAM is low: {ram:.1} GB (under {:.1} GB). Close other programs; the game may stutter or crash", l[0]));
    }
    if under(commit, l[1]) && !seen.commit {
        seen.commit = true;
        out.push(format!("commit memory is low: {commit:.1} GB left (under {:.1} GB). A bigger page file helps; the game may crash", l[1]));
    }
    if under(ram, l[2]) || under(commit, l[3]) { seen.low += 1 } else { seen.low = 0 }
    if seen.low >= 2 && !seen.acted {
        seen.acted = true;
        out.push(format!("memory nearly out: {ram:.1} GB RAM free, {commit:.1} GB commit left. i95 does not stop the game; save soon"));
    }
    out
}

/// Starts the guard for a run; set the returned flag to stop it.
pub fn start(name: &str, sink: Arc<Mutex<Box<dyn Write + Send>>>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    if std::env::var("I95_MEM_GUARD").is_ok_and(|v| v.trim() == "0") {
        return stop;
    }
    let (flag, tag) = (stop.clone(), name.to_owned());
    let l = [limit("I95_MEM_WARN_RAM", 2.0), limit("I95_MEM_WARN_COMMIT", 3.0), limit("I95_MEM_LOW_RAM", 0.6), limit("I95_MEM_LOW_COMMIT", 1.0)];
    std::thread::spawn(move || {
        let mut seen = Seen::default();
        while !flag.load(Ordering::Relaxed) {
            if let Some((ram, commit)) = read() {
                for s in steps(&mut seen, ram, commit, l) {
                    let line = format!("[{tag}] memory guard: {s} (I95_MEM_GUARD=0 off)");
                    println!("{line}");
                    if let Ok(mut out) = sink.lock() {
                        let _ = writeln!(out, "{line}");
                        let _ = out.flush();
                    }
                    if !crate::splash::closed() {
                        crate::splash::pulse(&line);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    stop
}
