//! `--watch-hang SPEC` (I95_WATCH_HANG): samples title globals every
//! 100 ms from outside the game process and logs them as they change, and a
//! watched value that stands still for 5, 15 and 25 s. Ported from five-star
//! FiveStar.Loader/Diagnostics/GameHangWatch.cs (45f5ca8, GPL-3.0-or-later,
//! with credit): the same poll, change log and stall ladder, read with
//! ReadProcessMemory instead of in-process, and with the addresses given
//! rather than built in (five-star's are for the PC 1.0.2.1 exe). Thread
//! stacks and fence-wait registers stay with the runtime's own hang dump.
//!
//! SPEC is a comma list of `RVA[:size][=name]`: RVA is hex from the game
//! module's base (game+0x...), size 1, 2, 4 or 8 bytes (default 8), e.g.
//! `--watch-hang 0x71b6338:8=heartbeat*,0x71273b0:2=state`. A name ending in
//! `*` is a heartbeat: only its stalls are logged, not each move.
//!
//! The freeze watch (in the run's log reader): a runtime of the victory family
//! writes "slow host submission ... ms=1234" when one submission to the driver
//! took long; 3 or more of at least 1 s within 30 s is a driver that stalls
//! (and with it the desktop), said once an episode and not again until 60 s
//! after the last such line. Ported from DismalWraps' VIctory-Launcher
//! launcher.ps1 L3090 and L3273-3347 (Get-StallSeconds, Get-StallStep,
//! Step-Stall; GPL-3.0, with credit). Its default action ("warn") only: the
//! game is never ended. I95_FREEZE_WATCH=0 off.

use std::sync::Mutex;
use std::time::Instant;

const LONG: f64 = 1.0;
const NEED: usize = 3;
const SPAN: f64 = 30.0;
const REST: f64 = 60.0;
const WORDS: &str = "slow host submission";

struct Stall {
    start: Option<Instant>,
    times: Vec<(f64, f64)>,
    until: f64,
}

static STATE: Mutex<Stall> = Mutex::new(Stall { start: None, times: Vec::new(), until: 0.0 });

pub fn reset() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Stall { start: Some(Instant::now()), times: Vec::new(), until: 0.0 };
}

/// The number after a `key` = or `key":` field (ms=, elapsed_ms=, "ms":, secs=).
fn field(part: &str, units: &[&str]) -> Option<f64> {
    let low = part.to_ascii_lowercase();
    let b = low.as_bytes();
    for u in units {
        let mut from = 0;
        while let Some(at) = low[from..].find(u) {
            let at = from + at;
            from = at + u.len();
            // A whole word or the tail of name_<unit>.
            if at > 0 && b[at - 1].is_ascii_alphabetic() {
                continue;
            }
            let rest = low[at + u.len()..].trim_start_matches('"').trim_start();
            let Some(rest) = rest.strip_prefix(['=', ':']) else { continue };
            let rest = rest.trim_start().trim_start_matches('"');
            let n: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if let Ok(v) = n.parse::<f64>() {
                return Some(v);
            }
        }
    }
    None
}

/// Get-StallSeconds: the seconds such a line states, or None.
pub fn stall_seconds(line: &str) -> Option<f64> {
    let at = line.to_ascii_lowercase().find(WORDS)?;
    let (before, behind) = (&line[..at], &line[at + WORDS.len()..]);
    for part in [behind, before] {
        if let Some(v) = field(part, &["milliseconds", "millis", "ms"]) {
            return Some(v / 1000.0);
        }
        if let Some(v) = field(part, &["seconds", "secs", "sec", "s"]) {
            return Some(v);
        }
    }
    // Behind the words only: "1234 ms", "1.2s".
    let low = behind.to_ascii_lowercase();
    let mut chars = low.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_ascii_digit() && (i == 0 || !low[..i].ends_with(|p: char| p.is_alphanumeric() || p == '.')) {
            let n: String = low[i..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let tail = low[i + n.len()..].trim_start_matches(' ');
            let unit: String = tail.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            if let Ok(v) = n.parse::<f64>() {
                match unit.as_str() {
                    "ms" | "millisecond" | "milliseconds" => return Some(v / 1000.0),
                    "s" | "sec" | "secs" | "second" | "seconds" => return Some(v),
                    _ => {}
                }
            }
            for _ in 1..n.len() {
                chars.next();
            }
        }
    }
    None
}

/// Step-Stall for one log line: the warning to log, once an episode.
pub fn stall_line(line: &str) -> Option<String> {
    if std::env::var("I95_FREEZE_WATCH").is_ok_and(|v| v.trim() == "0") {
        return None;
    }
    let took = stall_seconds(line).filter(|&t| t >= LONG)?;
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let now = s.start.get_or_insert_with(Instant::now).elapsed().as_secs_f64();
    if now < s.until {
        s.until = now + REST;
        return None;
    }
    s.times.retain(|(at, _)| now - at <= SPAN);
    s.times.push((now, took));
    if s.times.len() < NEED {
        return None;
    }
    let (count, longest) = (s.times.len(), s.times.iter().map(|t| t.1).fold(0.0, f64::max));
    s.times.clear();
    s.until = now + REST;
    Some(format!("[launch] freeze watch: {count} slow GPU submissions within {SPAN:.0} s (longest {longest:.1} s): the graphics driver is stalling; the game keeps running (I95_FREEZE_WATCH=0 off)"))
}

#[cfg(test)]
mod tests {
    use super::stall_seconds;
    #[test]
    fn reads_times() {
        assert_eq!(stall_seconds("WARN slow host submission ms=1234"), Some(1.234));
        assert_eq!(stall_seconds(r#"{"msg":"slow host submission","ms":2000}"#), Some(2.0));
        assert_eq!(stall_seconds("slow host submission took 1.5s"), Some(1.5));
        assert_eq!(stall_seconds("nothing"), None);
    }
}
