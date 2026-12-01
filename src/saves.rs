//! Save backups before each start, and a restore. Ported from DismalWraps'
//! VIctory-Launcher, launcher-saves.ps1 L392-655 (Get-SaveFiles, Get-Sha256,
//! Get-SaveList, Test-SameList, Read-Backup, Get-Backups, Remove-OldBackups,
//! Backup-Saves, Restore-Saves; GPL-3.0, with credit). Same logic: the files
//! under <data>\saves and <data>\<folder>\saves are copied to
//! <output>\save-backups\<runtime>\<yyyyMMdd-HHmmss>, with a manifest of each
//! file's size and SHA-256, unless they are as the newest backup has them. The
//! copy is written as <name>.partial, read back and compared, then renamed; a
//! copy that does not match is removed. Backups are ordered by a number one
//! above the highest so far (a clock set back does not reorder them), and the
//! newest N are kept. A restore backs up the current saves first (sparing the
//! one being restored), copies the backup beside each `saves` folder,
//! verifies every file, then swaps folders; a failed swap rolls back.
//! i95 changes: the manifest is a plain text file (manifest.txt, no JSON
//! parser here) and the PowerShell texts became log lines.
//!
//! I95_SAVE_BACKUP=0 turns backups off; I95_SAVE_BACKUPS=<n> keeps n (default 10).

use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "manifest.txt";

pub fn enabled() -> bool {
    std::env::var("I95_SAVE_BACKUP").map_or(true, |v| v.trim() != "0")
}

pub fn keep() -> usize {
    std::env::var("I95_SAVE_BACKUPS").ok().and_then(|v| v.trim().parse().ok()).filter(|&n: &usize| n > 0).unwrap_or(10).min(50)
}

/// Where a runtime's backups lie.
pub fn place(name: &str) -> PathBuf {
    crate::runtimes::pack_dir().join("save-backups").join(name)
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct Backup {
    pub name: String,
    pub dir: PathBuf,
    pub number: u64,
    pub files: Vec<SaveFile>,
    pub made: String,
    pub from: String,
    created: std::time::SystemTime,
}

fn sha256(file: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(file)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            out.push(rel.display().to_string());
        }
    }
}

/// Get-SaveFiles: the files in <data>\saves and <data>\<folder>\saves, from <data> on.
pub fn save_files(data: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if !data.is_dir() {
        return found;
    }
    let mut places = vec![data.to_path_buf()];
    places.extend(fs::read_dir(data).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.file_name().is_some_and(|n| !n.eq_ignore_ascii_case("saves"))));
    for p in places {
        let saves = p.join("saves");
        if saves.is_dir() {
            walk(&saves, data, &mut found);
        }
    }
    found.sort();
    found
}

fn save_list(root: &Path, paths: &[String]) -> std::io::Result<Vec<SaveFile>> {
    paths.iter().map(|p| {
        let f = root.join(p);
        Ok(SaveFile { path: p.clone(), size: fs::metadata(&f)?.len(), sha256: sha256(&f)? })
    }).collect()
}

/// Test-SameList: the same paths (case-blind), sizes and hashes.
fn same_list(a: &[SaveFile], b: &[SaveFile]) -> bool {
    let key = |f: &SaveFile| (f.path.to_lowercase(), f.size, f.sha256.to_lowercase());
    let mut x: Vec<_> = a.iter().map(key).collect();
    let mut y: Vec<_> = b.iter().map(key).collect();
    x.sort();
    y.sort();
    x == y
}

fn read_backup(dir: &Path) -> Option<(u64, Vec<SaveFile>, String, String)> {
    let text = fs::read_to_string(dir.join(MANIFEST)).ok()?;
    let (mut number, mut files, mut made, mut from) = (0, Vec::new(), String::new(), String::new());
    for l in text.lines() {
        if let Some(v) = l.strip_prefix("number ") {
            number = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("made ") {
            made = v.trim().to_owned();
        } else if let Some(v) = l.strip_prefix("from ") {
            from = v.trim().to_owned();
        } else if let Some(v) = l.strip_prefix("file ") {
            let mut it = v.splitn(3, ' ');
            let (sha, size, path) = (it.next()?, it.next()?, it.next()?);
            if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) || path.is_empty() {
                return None;
            }
            files.push(SaveFile { path: path.to_owned(), size: size.parse().ok()?, sha256: sha.to_lowercase() });
        }
    }
    Some((number, files, made, from))
}

fn backup_name(n: &str) -> bool {
    let b = n.as_bytes();
    b.len() >= 15 && b[..8].iter().all(u8::is_ascii_digit) && b[8] == b'-' && b[9..15].iter().all(u8::is_ascii_digit)
        && (b.len() == 15 || (b[15] == b'-' && b.len() > 16 && b[16..].iter().all(u8::is_ascii_digit)))
}

/// Get-Backups: newest first (by number, then name, then folder time).
pub fn backups(place: &Path) -> Vec<Backup> {
    let mut found: Vec<Backup> = fs::read_dir(place).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        if !e.path().is_dir() || !backup_name(&name) {
            return None;
        }
        let (number, files, made, from) = read_backup(&e.path())?;
        let created = e.metadata().and_then(|m| m.created()).unwrap_or(std::time::UNIX_EPOCH);
        Some(Backup { name, dir: e.path(), number, files, made, from, created })
    }).collect();
    found.sort_by(|a, b| b.number.cmp(&a.number).then(b.name.cmp(&a.name)).then(b.created.cmp(&a.created)));
    found
}

/// Remove-OldBackups: all but the newest `most`; `protect` stay and count among the kept.
fn remove_old(place: &Path, most: usize, protect: &[&str]) -> std::io::Result<Vec<String>> {
    let all = backups(place);
    let mut room = most.max(1) as isize - all.iter().filter(|b| protect.contains(&b.name.as_str())).count() as isize;
    let mut removed = Vec::new();
    for b in all {
        if protect.contains(&b.name.as_str()) {
            continue;
        }
        if room > 0 {
            room -= 1;
            continue;
        }
        fs::remove_dir_all(&b.dir)?;
        removed.push(b.name);
    }
    Ok(removed)
}

/// Local time stamp yyyyMMdd-HHmmss and yyyy-MM-dd HH:mm:ss (via the C runtime's localtime).
fn stamps() -> (String, String) {
    #[repr(C)]
    struct SystemTime { y: u16, mo: u16, _dow: u16, d: u16, h: u16, mi: u16, s: u16, _ms: u16 }
    unsafe extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
    }
    let mut t = SystemTime { y: 0, mo: 0, _dow: 0, d: 0, h: 0, mi: 0, s: 0, _ms: 0 };
    unsafe { GetLocalTime(&mut t) };
    (format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s), format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s))
}

#[derive(Debug, Default)]
pub struct Made {
    /// "none", "same", "made" or "failed".
    pub state: &'static str,
    pub name: String,
    pub files: usize,
    pub removed: Vec<String>,
    pub why: String,
}

/// Backup-Saves.
pub fn backup(data: &Path, place: &Path, most: usize, of: &str, spare: &str) -> Made {
    let mut r = Made { state: "none", ..Default::default() };
    let paths = save_files(data);
    if paths.is_empty() {
        return r;
    }
    let mut part: Option<PathBuf> = None;
    let res = (|| -> Result<(), String> {
        let list = save_list(data, &paths).map_err(|e| e.to_string())?;
        let all = backups(place);
        if all.first().is_some_and(|b| same_list(&b.files, &list)) {
            r.state = "same";
            r.name = all[0].name.clone();
            return Ok(());
        }
        fs::create_dir_all(place).map_err(|e| e.to_string())?;
        for e in fs::read_dir(place).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.strip_suffix(".partial").is_some_and(backup_name) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        let number = all.iter().map(|b| b.number + 1).max().unwrap_or(1);
        let (stamp, made) = stamps();
        let mut name = stamp.clone();
        let mut n = 1;
        while place.join(&name).exists() {
            n += 1;
            name = format!("{stamp}-{n}");
        }
        let p = place.join(format!("{name}.partial"));
        part = Some(p.clone());
        for f in &list {
            let to = p.join(&f.path);
            fs::create_dir_all(to.parent().unwrap_or(&p)).map_err(|e| e.to_string())?;
            fs::copy(data.join(&f.path), &to).map_err(|e| format!("{}: {e}", f.path))?;
        }
        let mut m = format!("fork {of}\nfrom {}\nmade {made}\nnumber {number}\n", data.display());
        for f in &list {
            m.push_str(&format!("file {} {} {}\n", f.sha256, f.size, f.path));
        }
        fs::write(p.join(MANIFEST), m).map_err(|e| e.to_string())?;
        // The copy as it now lies there, against the list.
        let (_, back, _, _) = read_backup(&p).ok_or("the backup's manifest does not read back")?;
        if !same_list(&back, &list) {
            return Err("the backup's manifest differs from the saves".into());
        }
        for f in &back {
            let c = p.join(&f.path);
            if fs::metadata(&c).map(|m| m.len()).ok() != Some(f.size) || sha256(&c).ok().as_deref() != Some(f.sha256.as_str()) {
                return Err(format!("the copy of {} differs", f.path));
            }
        }
        fs::rename(&p, place.join(&name)).map_err(|e| e.to_string())?;
        part = None;
        r.state = "made";
        r.name = name;
        r.files = list.len();
        Ok(())
    })();
    if let Err(e) = res {
        r.state = "failed";
        r.why = e;
        if let Some(p) = part {
            let _ = fs::remove_dir_all(p);
        }
        return r;
    }
    match remove_old(place, most, &[r.name.as_str(), spare]) {
        Ok(v) => r.removed = v,
        Err(e) => r.why = format!("older backups not removed: {e}"),
    }
    r
}

/// Before a start: back up and log it. A failure never stops the start.
pub fn before_start(name: &str, data: &Path) {
    if !enabled() {
        return;
    }
    let place = place(name);
    let r = backup(data, &place, keep(), name, "");
    match r.state {
        "made" => println!("[saves] {name}: {} save files backed up to {} (I95_SAVE_BACKUP=0 off)", r.files, place.join(&r.name).display()),
        "same" => println!("[saves] {name}: saves unchanged since backup {}", r.name),
        "failed" => println!("[saves] {name}: backup failed: {} (the start goes on)", r.why),
        _ => {}
    }
    if !r.removed.is_empty() {
        println!("[saves] {name}: older backups removed: {}", r.removed.join(", "));
    }
}

/// Restore-Saves: `backup` put back under `data`, each `saves` folder swapped whole.
pub fn restore(backup: &Backup, data: &Path) -> Result<usize, String> {
    if backup.files.is_empty() {
        return Err(format!("backup {} holds no files", backup.name));
    }
    struct Folder { target: PathBuf, new: PathBuf, before: PathBuf, moved: bool, placed: bool }
    // Which `saves` folders the files belong in: saves\... or <folder>\saves\...
    let mut groups: Vec<(String, Vec<(&SaveFile, String)>)> = Vec::new();
    for f in &backup.files {
        let parts: Vec<&str> = f.path.split(['\\', '/']).collect();
        let at = if parts[0].eq_ignore_ascii_case("saves") { 0 } else if parts.len() > 1 && parts[1].eq_ignore_ascii_case("saves") { 1 } else { usize::MAX };
        let bad = |p: &&str| p.trim().is_empty() || p.trim_matches('.').is_empty() || p.contains([':', '*', '?', '"', '<', '>', '|']);
        if at == usize::MAX || parts.len() < at + 2 || parts.iter().any(bad) {
            return Err(format!("{}: not a save path", f.path));
        }
        let root = parts[..=at].join("\\");
        let rest = parts[at + 1..].join("\\");
        match groups.iter_mut().find(|g| g.0.eq_ignore_ascii_case(&root)) {
            Some(g) => g.1.push((f, rest)),
            None => groups.push((root, vec![(f, rest)])),
        }
    }
    let (stamp, _) = stamps();
    let mut folders: Vec<Folder> = Vec::new();
    let res = (|| -> Result<(), String> {
        for (root, files) in &groups {
            let target = data.join(root);
            let (mut n, mut mark) = (1, stamp.clone());
            let with = |m: &str, s: &str| PathBuf::from(format!("{}.{s}-{m}", target.display()));
            while with(&mark, "restoring").exists() || with(&mark, "before").exists() {
                n += 1;
                mark = format!("{stamp}-{n}");
            }
            folders.push(Folder { new: with(&mark, "restoring"), before: with(&mark, "before"), target: target.clone(), moved: false, placed: false });
            let new = &folders.last().unwrap().new;
            fs::create_dir_all(new).map_err(|e| e.to_string())?;
            for (f, rest) in files {
                let to = new.join(rest);
                fs::create_dir_all(to.parent().unwrap_or(new)).map_err(|e| e.to_string())?;
                fs::copy(backup.dir.join(&f.path), &to).map_err(|e| format!("{}: {e}", f.path))?;
                if fs::metadata(&to).map(|m| m.len()).ok() != Some(f.size) || sha256(&to).ok().as_deref() != Some(f.sha256.as_str()) {
                    return Err(format!("{}: the backup's copy does not match its manifest", f.path));
                }
            }
        }
        for f in folders.iter_mut() {
            if f.target.is_dir() {
                fs::rename(&f.target, &f.before).map_err(|e| format!("{}: {e}", f.target.display()))?;
                f.moved = true;
            }
            fs::rename(&f.new, &f.target).map_err(|e| format!("{}: {e}", f.target.display()))?;
            f.placed = true;
        }
        Ok(())
    })();
    if let Err(why) = res {
        // The way back, the last one changed first; then the copies go.
        let mut stuck = Vec::new();
        for f in folders.iter_mut().rev() {
            if f.placed && fs::rename(&f.target, &f.new).is_ok() {
                f.placed = false;
            }
            if f.moved {
                if fs::rename(&f.before, &f.target).is_ok() { f.moved = false } else { stuck.push(f.before.display().to_string()) }
            }
        }
        for f in &folders {
            if !f.placed && f.new.exists() {
                let _ = fs::remove_dir_all(&f.new);
            }
        }
        return Err(if stuck.is_empty() { why } else { format!("{why}; the saves from before are still in {}", stuck.join(", ")) });
    }
    for f in &folders {
        if f.moved {
            let _ = fs::remove_dir_all(&f.before);
        }
    }
    Ok(backup.files.len())
}

/// Invoke-Restore: the newest-but-current backup chosen by name; the current saves first.
/// Why a restore must wait: a game (game_scarlett*) is running, so a run is live.
pub fn run_live() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(260)]);
            if n.to_ascii_lowercase().starts_with("game_scarlett") {
                found = Some(format!("a run is live ({n}, pid {})", e.th32ProcessID));
                break;
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        found
    }
}

pub fn restore_named(name: &str, data: &Path, which: &str) -> Result<String, String> {
    if let Some(why) = run_live() {
        return Err(format!("{why}; close the game first"));
    }
    let place = place(name);
    let b = backups(&place).into_iter().find(|b| b.name == which).ok_or_else(|| format!("backup {which} is gone"))?;
    let made = backup(data, &place, keep(), name, &b.name);
    if made.state == "failed" {
        return Err(format!("the current saves could not be backed up first ({}); nothing was restored", made.why));
    }
    let n = restore(&b, data)?;
    Ok(format!("Restored {n} save files from {} ({}) into {}.{}", b.name, b.made, data.display(),
        if made.state == "made" { format!("\nThe saves from before are in backup {}.", made.name) } else { String::new() }))
}
