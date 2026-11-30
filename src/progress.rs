//! Progress from real counts: completed/total, the rate as a moving average
//! and the time left from it. A long stage (the shader prewarm) feeds the
//! loading screen when one is shown, or one console line rewritten in place
//! (`\r`) when it is not; callers keep their own plain log lines.

use std::time::Duration;




/// 26503 -> "26,503".
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The progress count in a runtime's output line: (done, Some(total)), or
/// (done, None) where it prints no total. Read from the leaders' sources:
/// - a `done/total` token: cargo's `Building [=>  ] 45/120: a, b` (with
///   CARGO_TERM_PROGRESS_WHEN=always), xcl's `  1000/26503 (72 s)`
///   (gpu/recomp/dxc.rs), TuxBox's `<label> · 12/400 ready · ...`
///   (project_tuxbox/prep_progress.py), Five Star's `1200/5000 (24.0%)
///   elapsed ...` (Shader/ConsoleProgress.cs) and setup's `[2/7] <title>`
///   (Setup/SetupRunner.cs);
/// - victory's `warm-up      120 shaders so far, 3 s` (apps/victory/src/translate.rs).
pub fn count(line: &str) -> Option<(u64, Option<u64>)> {
    let num = |s: &str| -> Option<u64> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b',') || s.starts_with(',') {
            return None;
        }
        s.replace(',', "").parse().ok()
    };
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("warm-up") && let Some((n, _)) = rest.trim_start().split_once(" shaders so far") {
        return num(n.trim()).map(|n| (n, None));
    }
    // Vice-Tay's `12 of 40 containers (30%)` (translate.rs:469) and
    // VI-BR-PORT's `12 / 40 (30%)` (translate.rs:439).
    let words: Vec<&str> = t.split_whitespace().collect();
    for w in words.windows(4) {
        if (w[1] == "of" || w[1] == "/") && w[3].starts_with('(') || w[1] == "/" {
            if let (Some(d), Some(m)) = (num(w[0]), num(w[2].trim_end_matches(','))) && m > 0 && d <= m {
                return Some((d, Some(m)));
            }
        }
    }
    let t = &t.replace(" / ", "/");
    for tok in t.split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | ':' | '(' | ')')) {
        if let Some((a, b)) = tok.split_once('/') && let (Some(d), Some(m)) = (num(a), num(b)) && m > 0 && d <= m {
            return Some((d, Some(m)));
        }
    }
    None
}

/// Five Star's setup inside a run: `[2/7] <title>` (Setup/SetupRunner.cs) as
/// (done, total, title), or its meter `1200/5000 (24.0%) ...`
/// (Shader/ConsoleProgress.cs) with no title. Only these two shapes, so a
/// game's own log lines are never read as progress.
pub fn setup_line(line: &str) -> Option<(u64, u64, Option<&str>)> {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix('[') && let Some((n, title)) = rest.split_once("] ") && let Some((Some(d), Some(m))) = n.split_once('/').map(|(a, b)| (a.parse().ok(), b.parse().ok())) {
        return Some((u64::saturating_sub(d, 1), m, Some(title.trim())));
    }
    let (first, rest) = t.split_once(' ')?;
    if !rest.trim_start().starts_with('(') || !rest.contains("%)") {
        return None;
    }
    match count(first)? {
        (d, Some(m)) => Some((d, m, None)),
        _ => None,
    }
}

/// A build's stderr, read to its end: each line goes to `each` (cargo's
/// in-place progress lines excepted), and the loader bar between `from` and
/// `to` follows cargo's `Building [..] N/M` (asked for with
/// CARGO_TERM_PROGRESS_WHEN=always) or another N/M count; with none yet, the
/// crate being compiled and a pulse.
pub fn build_lines(err: impl std::io::Read, label: &str, from: f32, to: f32, mut each: impl FnMut(&str)) {
    use std::io::BufRead;
    let mut r = std::io::BufReader::new(err);
    let (mut compiled, mut counted) = (0u64, false);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        // A line ends at \n, or at the \r cargo rewrites its progress with.
        let mut end = false;
        loop {
            let chunk = match r.fill_buf() {
                Ok(c) => c,
                Err(_) => {
                    end = true;
                    break;
                }
            };
            if chunk.is_empty() {
                end = true;
                break;
            }
            match chunk.iter().position(|&b| b == b'\n' || b == b'\r') {
                Some(i) => {
                    buf.extend_from_slice(&chunk[..i]);
                    r.consume(i + 1);
                    break;
                }
                None => {
                    let n = chunk.len();
                    buf.extend_from_slice(chunk);
                    r.consume(n);
                }
            }
        }
        let l = String::from_utf8_lossy(&buf);
        let t = l.trim();
        if !t.is_empty() {
            if t.starts_with("Building [") {
                if let Some((d, Some(m))) = count(t) {
                    counted = true;
                    crate::splash::step(from, to, label, d, Some(m));
                }
            } else {
                each(&l);
                if let Some(k) = t.strip_prefix("Compiling ") {
                    compiled += 1;
                    if !counted {
                        crate::splash::pulse(&format!("{label}: {} ({compiled} compiled)", k.split(' ').next().unwrap_or(k)));
                    }
                } else if let Some((d, Some(m))) = count(t) {
                    counted = true;
                    crate::splash::step(from, to, label, d, Some(m));
                }
            }
        }
        if end {
            break;
        }
    }
}

/// "1m 05s", "42s".
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}







#[cfg(test)]
mod counts {
    use super::{count, grouped, setup_line};

    #[test]
    fn cargo_build() {
        // Every Rust runtime's build (CARGO_TERM_PROGRESS_WHEN=always).
        assert_eq!(count("    Building [=======>                 ] 45/120: xcl, windows-sys"), Some((45, Some(120))));
        assert_eq!(count(r"   Compiling xcl v0.1.0 (C:\src\xcl\crates\xcl)"), None);
        assert_eq!(count("    Finished `release` profile [optimized + debuginfo] target(s) in 1m 08s"), None);
    }

    #[test]
    fn xcl_warm() {
        assert_eq!(count("  1000/26503 (72 s)"), Some((1000, Some(26503))));
        assert_eq!(count(r"precompiling 26503 shaders into C:\x\dxil (15 compile threads; 4 memory windows)"), None);
    }

    #[test]
    fn victory_warm() {
        // victory, vitoriabr and ScarlettPort's warm (translate.rs).
        assert_eq!(count("warm-up      120 shaders so far, 3 s"), Some((120, None)));
    }

    #[test]
    fn scarlettport_graphics() {
        // Record lines are read by warm_line; no N/M in them.
        assert_eq!(count("    41 s  12000 records: 11996 made, 0 failed, 4 duplicates, 0 unmapped, 0 undecoded"), None);
    }

    #[test]
    fn tuxbox_prepare() {
        // TuxBox and i95-own's --prepare-only (prep_progress.py PrepPhase).
        assert_eq!(count("ProjectScarlett shaders \u{b7} 400/26503 ready \u{b7} 12 compiled \u{b7} 388 reused"), Some((400, Some(26503))));
        assert_eq!(count("Frosty compute pipelines ready: 12 cached."), None);
    }

    #[test]
    fn fivestar_setup() {
        assert_eq!(setup_line("[2/7] Translating shaders"), Some((1, 7, Some("Translating shaders"))));
        assert_eq!(setup_line("1200/5000 (24.0%)  elapsed 1m 05s  left ~4m 30s  finish ~12:30  pso"), Some((1200, 5000, None)));
        assert_eq!(setup_line("  1200/5000  41/s  peak 3.2 GB"), None);
        assert_eq!(count("  1200/5000  41/s  peak 3.2 GB"), Some((1200, Some(5000))));
        // A game's own lines are not setup progress.
        assert_eq!(setup_line(r"TuxBox xmem: G:\common.rpf -> C:\g\common.rpf (3 so far)"), None);
    }

    #[test]
    fn not_counts() {
        assert_eq!(count("2026/11/25 dates are not counts"), None);
        assert_eq!(count("12.3 fps, 81.3 ms/frame"), None);
        assert_eq!(count("5/3 is more done than total"), None);
    }

    #[test]
    fn groups() {
        assert_eq!(grouped(26503), "26,503");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(999), "999");
    }
}

#[cfg(test)]
mod fuzz_tests {
    use super::*;
    #[test]
    fn never_panics() {
        crate::fuzz::check("count", |s| { let _ = count(s); });
        crate::fuzz::check("setup_line", |s| { let _ = setup_line(s); });
    }
}
