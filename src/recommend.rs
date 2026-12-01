//! "Best for this PC": a 0-100 fit of each runtime for this machine, and the
//! best one. Ported from LuckyHead11's ViceLauncher, Services/Score.cs L96-140
//! (Fit, FitLabel; Apache-2.0, with credit): the same weights, 0.45 graphics
//! card vendor (100 when the runtime's target card is this PC's vendor, 25
//! when it is another, 60 when it names none), 0.30 how well it runs, 0.15 and
//! 0.10 for the rest. i95 has no author fps or stability field, so "how well it
//! runs" is the runtime's rank (its toml's rank, PortWatch VI's score order),
//! and the last 25% is video memory and RAM against what the runtime names,
//! as DismalWraps' VIctory-Launcher launcher-forks.ps1 L514-560
//! (Get-Recommended; GPL-3.0, with credit) checks minVramGb/maxVramGb/minRamGb:
//! a runtime tuned for an 8 GB card scores full on an 8 GB card, one tuned for
//! 16 GB scores by the share this card has. Ties go to the better rank, as
//! Get-Recommended keeps the one listed first.
//!
//! I95_RECOMMEND=0 turns the badge off.

use crate::preflight::GpuInfo;

pub fn enabled() -> bool {
    std::env::var("I95_RECOMMEND").map_or(true, |v| v.trim() != "0")
}

/// The vendor a toml's gpu = text names ("NVIDIA RTX 4070", "AMD RX 7900 XTX", "Arc"), or "".
fn vendor_of(gpu: &str) -> &'static str {
    let g = gpu.to_ascii_lowercase();
    if g.contains("nvidia") || g.contains("rtx") || g.contains("gtx") || g.contains("geforce") {
        "nvidia"
    } else if g.contains("amd") || g.contains("radeon") || g.contains("rx ") || g.contains("rdna") {
        "amd"
    } else if g.contains("intel") || g.contains("arc ") {
        "intel"
    } else {
        ""
    }
}

/// The first "<n> GB" (or "<n>gb") in a text, as the video memory a runtime names.
fn gb_in(text: &str) -> Option<f64> {
    let t = text.to_ascii_lowercase();
    let b = t.as_bytes();
    let mut i = 0;
    while let Some(at) = t[i..].find("gb") {
        let end = i + at;
        let mut s = end;
        while s > 0 && b[s - 1] == b' ' {
            s -= 1;
        }
        let num_end = s;
        while s > 0 && (b[s - 1].is_ascii_digit() || b[s - 1] == b'.') {
            s -= 1;
        }
        if s < num_end && let Ok(n) = t[s..num_end].parse::<f64>() && (2.0..=48.0).contains(&n) {
            return Some(n);
        }
        i = end + 2;
    }
    None
}

/// Score.Fit, adapted: 0-100.
pub fn fit(gpu_field: &str, about: &str, name: &str, rank: Option<u32>, worst_rank: u32, pc: &GpuInfo, ram_gb: f64) -> u32 {
    let card = gpu_field.trim();
    let want = vendor_of(card);
    let gpu = if card.is_empty() || card.eq_ignore_ascii_case("any") || want.is_empty() { 60.0 } else if want == pc.vendor { 100.0 } else { 25.0 };
    let runs = match rank {
        Some(r) => (1.0 - (r.saturating_sub(1)) as f64 / worst_rank.max(1) as f64).clamp(0.0, 1.0) * 100.0,
        None => 30.0,
    };
    // The video memory it names (its card text, its name like rtx3070-8gb, else its about).
    let vram = match gb_in(card).or_else(|| gb_in(&name.replace('-', " "))).or_else(|| gb_in(about)) {
        Some(w) if pc.vram_gb > 0.0 => (pc.vram_gb.round() / w).clamp(0.0, 1.0) * 100.0,
        _ => 60.0,
    };
    let ram = (ram_gb.round() / 16.0).clamp(0.0, 1.0) * 100.0;
    (0.45 * gpu + 0.30 * runs + 0.15 * vram + 0.10 * ram).round() as u32
}

/// Score.FitLabel.
pub fn label(fit: u32) -> &'static str {
    match fit {
        75.. => "Strong match",
        55.. => "Should run",
        35.. => "Borderline",
        1.. => "Poor match",
        _ => "Not rated",
    }
}

/// Each runtime's fit for this PC; None when off or the card cannot be read.
pub fn fits(names: &[String]) -> Option<Vec<(String, u32)>> {
    if !enabled() {
        return None;
    }
    let pc = crate::preflight::gpu_info()?;
    let ram = crate::preflight::ram_gb();
    let worst = names.iter().filter_map(|n| crate::runtimes::rank(n)).max().unwrap_or(1);
    Some(names.iter().map(|n| {
        let f = fit(&crate::runtimes::field(n, "gpu").unwrap_or_default(), &crate::runtimes::about(n), n, crate::runtimes::rank(n), worst, &pc, ram);
        (n.clone(), f)
    }).collect())
}

/// The best runtime: highest fit, then best rank; archived ones never.
pub fn best(fits: &[(String, u32)]) -> Option<String> {
    fits.iter().filter(|(n, _)| !crate::runtimes::archived(n))
        .max_by_key(|(n, f)| (*f, std::cmp::Reverse(crate::runtimes::rank(n).unwrap_or(u32::MAX))))
        .map(|(n, _)| n.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_gb() {
        assert_eq!(gb_in("RTX 3070 8 GB"), Some(8.0));
        assert_eq!(gb_in("rtx3070 8gb"), Some(8.0));
        assert_eq!(gb_in("no memory"), None);
    }
}
