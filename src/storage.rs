//! What i95 keeps on disk, for the picker's Storage window: each folder in
//! the output folder (a runtime's build and caches, logs, crash reports...)
//! and VIctory's shared shader/pipeline cache, with their sizes. Deleting one
//! is always the person's choice; saves are never offered.

use std::path::{Path, PathBuf};

pub struct Entry {
    pub label: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// Left over from an older i95 (renamed or removed folders): shown in red under OLD FILES.
    pub old: bool,
}

/// Folders older i95 builds made that nothing uses now.
const OLD_DIRS: &[&str] = &["i95-own", "i95-own-rev", "neonbridge-own", "neonbridge-own-rev", "tuxbox", "tuxbox-rev", "rev-build", "nvoptimized", "rx580kz", "belobug"];

/// %LOCALAPPDATA%ixpack, i95's data folder before it was renamed i95.
fn old_pack() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("6ixpack");
    (p.is_dir() && p != crate::runtimes::pack_dir()).then_some(p)
}

fn is_old(name: &str) -> bool {
    OLD_DIRS.iter().any(|d| d.eq_ignore_ascii_case(name))
}

/// Folders i95 itself makes in the output folder.
const OWN_DIRS: &[&str] = &["src", "cache", "logs", "crashes"];

/// The output folder is one i95 has used (it keeps its picks there). A folder the
/// person picked that i95 never wrote to (D:\Games, Documents...) only offers
/// i95's own folders, never the other folders that sit beside them.
fn pack_is_ours(pack: &Path) -> bool {
    ["last_pick.txt", "last_game.txt"].iter().any(|f| pack.join(f).is_file())
}

/// A folder in the output folder that i95 or one of its runtimes made.
fn known(name: &str) -> bool {
    is_old(name) || OWN_DIRS.iter().any(|d| d.eq_ignore_ascii_case(name)) || crate::runtimes::names().iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Never listed: game saves and i95's own setup.
const KEEP: &[&str] = &["save"];

/// Bytes under p. Each entry's size comes from the directory listing itself
/// (no stat per file): output folders hold hundreds of thousands of files.
pub fn size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// The folders, unmeasured (bytes 0): the window measures them one by one.
pub fn entries() -> Vec<Entry> {
    let pack = crate::runtimes::pack_dir();
    let names = crate::runtimes::names();
    let ours = pack_is_ours(&pack);
    let mut v: Vec<Entry> = std::fs::read_dir(&pack)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !KEEP.iter().any(|k| e.file_name().to_string_lossy().eq_ignore_ascii_case(k)))
        .filter(|e| ours || known(&e.file_name().to_string_lossy()))
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let old = is_old(&name);
            let label = if names.iter().any(|n| *n == name) { format!("{} (build and caches)", crate::runtimes::title(&name)) } else { name };
            Entry { bytes: 0, path: e.path(), label, old }
        })
        .filter(|e: &Entry| e.path.file_name().is_none_or(|n| n != "src"))
        .collect();
    // src: one source tree per runtime and commit; older commits are leftovers.
    for d in std::fs::read_dir(pack.join("src")).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>()).unwrap_or_default() {
        let dir = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // <runtime>-<commit>: the runtime is the longest known name the folder starts with.
        let (name, commit) = names
            .iter()
            .filter(|n| dir.len() > n.len() + 1 && dir.starts_with(n.as_str()) && dir.as_bytes()[n.len()] == b'-')
            .max_by_key(|n| n.len())
            .map(|n| (&dir[..n.len()], &dir[n.len() + 1..]))
            .unwrap_or_else(|| dir.rsplit_once('-').unwrap_or((&dir, "")));
        let now = std::fs::read_to_string(crate::runtimes::vendor().join(name).join("UPSTREAM")).ok().is_some_and(|u| !commit.is_empty() && u.trim().starts_with(commit));
        let label = format!("{name} source {commit}{}", if now { "" } else { " (old commit)" });
        v.push(Entry { label, path: d, bytes: 0, old: !now });
    }
    // Old caches inside cache\ (the removed i95-own build's).
    for d in OLD_DIRS {
        let p = pack.join("cache").join(d);
        if p.is_dir() {
            v.push(Entry { label: format!("cache\\{d}"), path: p, bytes: 0, old: true });
        }
    }
    // The old 6ixpack data folder, one row per folder in it (saves never).
    if let Some(op) = old_pack() {
        for e in std::fs::read_dir(&op).map(|rd| rd.flatten().collect::<Vec<_>>()).unwrap_or_default() {
            let name = e.file_name().to_string_lossy().into_owned();
            if KEEP.iter().any(|k| name.eq_ignore_ascii_case(k)) {
                continue;
            }
            v.push(Entry { label: format!("6ixpack\\{name}"), path: e.path(), bytes: 0, old: true });
        }
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let vc = PathBuf::from(l).join("victory").join("cache");
        if vc.is_dir() {
            v.push(Entry { label: "VIctory shader/pipeline cache (shared)".into(), bytes: 0, path: vc, old: false });
        }
    }
    v.sort_by(|a, b| (a.old, a.label.to_lowercase()).cmp(&(b.old, b.label.to_lowercase())));
    v
}

pub fn human(b: u64) -> String {
    let g = b as f64 / (1u64 << 30) as f64;
    if g >= 1.0 { format!("{g:.1} GB") } else { format!("{:.0} MB", b as f64 / (1u64 << 20) as f64) }
}

/// Deletes a listed folder; refuses anything outside the output folder and
/// VIctory's cache.
pub fn delete(p: &Path, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
    let pack = crate::runtimes::pack_dir();
    let vc = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("victory").join("cache"));
    let parent = p.parent();
    let in_pack = parent == Some(pack.as_path()) && (pack_is_ours(&pack) || p.file_name().is_some_and(|n| known(&n.to_string_lossy())));
    let ok = in_pack || parent == Some(pack.join("src").as_path()) || vc.as_deref() == Some(p)
        || (parent == Some(pack.join("cache").as_path()) && p.file_name().is_some_and(|n| is_old(&n.to_string_lossy())))
        || old_pack().is_some_and(|op| parent == Some(op.as_path()));
    if !ok || KEEP.iter().any(|k| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(k))) {
        return Err(format!("{} is not one of i95's folders", p.display()));
    }
    if holds_saves(p, 4) {
        return Err(format!("{} holds game saves (a saves folder); move them first", p.display()));
    }
    if p.is_file() {
        return std::fs::remove_file(p).map_err(|e| format!("{}: {e}", p.display()));
    }
    remove_counting(p, progress);
    std::fs::remove_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// Deletes the files under p one by one, passing each file's size to `progress`
/// (the folders themselves go after, with remove_dir_all).
fn remove_counting(p: &Path, progress: &mut dyn FnMut(u64)) {
    let Ok(rd) = std::fs::read_dir(p) else { return };
    for e in rd.flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => remove_counting(&e.path(), progress),
            Ok(_) => {
                let n = e.metadata().map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(e.path()).is_ok() {
                    progress(n);
                }
            }
            Err(_) => {}
        }
    }
}

/// A `saves` folder within `depth` levels (old save homes such as
/// victory\data\<TITLEID>\saves, before i95 moves them to save\).
fn holds_saves(p: &Path, depth: u32) -> bool {
    // path().is_dir() follows junctions and links, so saves behind a linked folder count too.
    depth > 0 && std::fs::read_dir(p).map(|rd| rd.flatten().any(|e| e.path().is_dir() && (e.file_name().eq_ignore_ascii_case("saves") || e.file_name().eq_ignore_ascii_case("save") || holds_saves(&e.path(), depth - 1)))).unwrap_or(false)
}
