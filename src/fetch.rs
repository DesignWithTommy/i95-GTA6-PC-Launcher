//! Runtimes fetched on demand: a vendor/<name> that holds only its
//! I95.toml, UPSTREAM and credits (no sources, no built exe) builds
//! from a cached copy of its upstream at the pinned commit, downloaded once
//! (after a yes) into %LOCALAPPDATA%\i95\src\<name>-<commit>.
//! GitHub's own zip of the commit is used, so no git is needed.

use std::fs;
use std::path::{Path, PathBuf};

/// Where a runtime's sources live: vendor/<name> when it holds them (or a
/// packaged exe), else the source cache for its pinned commit.
/// Written by --package beside a shipped runtime's exe.
pub const PACKAGED: &str = "PACKAGED";

pub fn source(name: &str, vendor_dir: &Path, exes: &[&str]) -> PathBuf {
    // A tree or a packaged runtime. (An exe built in vendor/<name> before is
    // the key source for the rebuilt one: shaderkey.rs.)
    let _ = exes;
    if vendored(vendor_dir) || vendor_dir.join(PACKAGED).is_file() {
        return vendor_dir.to_path_buf();
    }
    match pin(vendor_dir) {
        Some(commit) => cache_dir(name, &commit),
        None => vendor_dir.to_path_buf(),
    }
}

/// The folder holds a runtime's sources.
pub fn has_sources(dir: &Path) -> bool {
    vendored(dir)
}

/// vendor/<name> holds a tree of its own.
fn vendored(dir: &Path) -> bool {
    ["Cargo.toml", "apps", "crates", "third_party", "src", "runtime"].iter().any(|p| has_source_file(&dir.join(p)))
}

/// `p` is a file, or a folder with a file outside any `target` folder: a
/// leftover build output alone (vendor/anyxboxx/third_party/victory/target,
/// 1.2 GB) is not a source tree, and counting it built in a folder with no
/// Cargo.toml ("manifest path ... does not exist").
fn has_source_file(p: &Path) -> bool {
    if p.is_file() {
        return true;
    }
    let Ok(rd) = fs::read_dir(p) else { return false };
    rd.flatten().any(|e| {
        let q = e.path();
        if q.is_dir() { q.file_name().is_some_and(|n| n != "target") && has_source_file(&q) } else { true }
    })
}

/// The full commit in vendor/<name>/UPSTREAM, or I95_PIN_<NAME> (a full
/// commit) to run an older or newer one of that runtime.
fn pin(dir: &Path) -> Option<String> {
    let name = dir.file_name()?.to_string_lossy().to_uppercase().replace('-', "_");
    if let Ok(c) = std::env::var(format!("I95_PIN_{name}")) {
        let c = c.trim().to_lowercase();
        if c.len() == 40 && c.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(c);
        }
    }
    let text = fs::read_to_string(dir.join("UPSTREAM")).ok()?;
    let c = text.lines().next()?.trim().to_owned();
    (c.len() == 40 && c.chars().all(|c| c.is_ascii_hexdigit())).then_some(c)
}

/// The commit a runtime's tree is of: its .nbfetched (a download), else its UPSTREAM.
fn tree_commit(name: &str, root: &Path) -> Option<String> {
    fs::read_to_string(root.join(".nbfetched")).ok().map(|c| c.trim().to_owned()).filter(|c| !c.is_empty())
        .or_else(|| pin(&crate::runtimes::vendor().join(name)))
}

/// After a build: the commit built, in built-commit.txt in the runtime's cache.
pub fn record_built(name: &str, root: &Path) {
    if let Some(c) = tree_commit(name, root) {
        let dir = crate::runtimes::cache_of(name);
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join("built-commit.txt"), c);
    }
}

/// "Update available": a runtime built here before whose built commit is not
/// the one vendor/<name>/UPSTREAM names now. (built, latest), short. The
/// comparison is ViceLauncher's (LuckyHead11, Services/UpdateChecker.cs
/// L206-228, isBehind and Short; Apache-2.0, with credit): neither commit a
/// prefix of the other means behind. i95 compares with the vendored UPSTREAM
/// (moved by the catalog update), so no GitHub request is made here.
/// I95_UPDATE_TAG=0 off.
pub fn update_available(name: &str) -> Option<(String, String)> {
    if std::env::var("I95_UPDATE_TAG").is_ok_and(|v| v.trim() == "0") {
        return None;
    }
    let built = fs::read_to_string(crate::runtimes::cache_of(name).join("built-commit.txt")).ok()?.trim().to_lowercase();
    let latest = pin(&crate::runtimes::vendor().join(name))?.to_lowercase();
    if built.is_empty() || built.starts_with(&latest) || latest.starts_with(&built) {
        return None;
    }
    let short = |c: &str| c.chars().take(7).collect::<String>();
    Some((short(&built), short(&latest)))
}

fn cache_dir(name: &str, commit: &str) -> PathBuf {
    super::runtimes::pack_dir().join("src").join(format!("{name}-{}", &commit[..12]))
}

/// clearfieldswimming.com (Mandy and its forks) and git.gtahub.st.
/// Gitea forges holding source ports off GitHub: clearfieldswimming.com (Mandy and its forks), git.gtahub.st.
/// Source only: release files there are never fetched.
const GITEA_HOSTS: &[&str] = &["clearfieldswimming.com", "git.gtahub.st"];

/// (host, "owner/repo") from an https upstream URL on github.com or a GITEA_HOSTS host.
fn host_repo(upstream: &str) -> Option<(&'static str, String)> {
    let rest = upstream.trim().trim_end_matches('/').trim_end_matches(".git").strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    let host = ["github.com"].iter().chain(GITEA_HOSTS).find(|h| h.eq_ignore_ascii_case(host))?;
    let mut parts = path.split('/');
    let (o, r) = (parts.next()?, parts.next()?);
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (ok(o) && ok(r) && parts.next().is_none()).then(|| (*host, format!("{o}/{r}")))
}


/// The zip of `commit`'s tree: GitHub's codeload, or Gitea's /archive/<commit>.zip.
fn archive_url(host: &str, repo: &str, commit: &str) -> String {
    if host == "github.com" {
        format!("https://codeload.github.com/{repo}/zip/{commit}")
    } else {
        format!("https://{host}/{repo}/archive/{commit}.zip")
    }
}

/// Makes sure `root` (from source()) exists: downloads and unpacks the
/// pinned commit after asking. Older commits are kept as offline copies.
pub fn ensure(name: &str, vendor_dir: &Path, root: &Path, upstream: Option<&str>) -> Result<(), String> {
    if root == vendor_dir || root.join(".nbfetched").is_file() {
        return Ok(());
    }
    let commit = pin(vendor_dir).ok_or_else(|| format!("{name}: vendor/{name}/UPSTREAM has no commit"))?;
    // Bundled with i95: vendor/<name>/source holds the pinned commit's tree
    // (no download, works offline). Copied, so builds and exes stay in the
    // source cache and the shader keys and caches made there are kept.
    let bundled = vendor_dir.join(BUNDLED);
    if fs::read_to_string(bundled.join(BUNDLED_COMMIT)).is_ok_and(|c| c.trim() == commit) {
        crate::splash::status(0.05, &format!("Unpacking {name} (bundled)"));
        copy_tree(&bundled, root).map_err(|e| format!("{name}: copying the bundled source: {e}"))?;
        let _ = fs::remove_file(root.join(BUNDLED_COMMIT));
        fs::write(root.join(".nbfetched"), &commit).map_err(|e| e.to_string())?;
        println!("[fetch] {name}: bundled source {} ready", root.display());
        return Ok(());
    }
    let (host, repo) = upstream.and_then(host_repo).ok_or_else(|| format!("{name}: its toml's upstream is not a repository on github.com or {}", GITEA_HOSTS.join(", ")))?;
    let url = archive_url(host, &repo, &commit);
    if !ask(&format!("Download {name}'s source from {host}/{repo} (commit {}) into {}?\n\nIt is downloaded once and kept; it is built on this PC.", &commit[..7], root.display())) {
        return Err(format!("{name}: download declined"));
    }
    let parent = root.parent().ok_or("no source folder")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let work = parent.join(format!(".{name}-{}-part", &commit[..12]));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let zip = work.join("src.zip");
    crate::splash::status(0.05, &format!("Downloading {name}"));
    println!("[fetch] {name}: {url}");
    let ok = |c: &mut std::process::Command| c.status().is_ok_and(|s| s.success());
    if !ok(super::runtimes::command("curl").args(["-L", "--fail", "-sS", "-o"]).arg(&zip).arg(&url)) {
        return Err(format!("{name}: download failed ({url}); the repository may be gone"));
    }
    crate::splash::status(0.08, &format!("Unpacking {name}"));
    // Windows' own tar (bsdtar) reads zips.
    // Not PATH's tar: Git's GNU tar can't read zips.
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    if !ok(super::runtimes::command(&tar).arg("-xf").arg(&zip).arg("-C").arg(&work)) {
        return Err(format!("{name}: unpacking {} failed", zip.display()));
    }
    let _ = fs::remove_file(&zip);
    // The zip holds one folder, <repo>-<commit>.
    let top = fs::read_dir(&work).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.is_dir()).ok_or_else(|| format!("{name}: the zip held no folder"))?;
    // The old tree steps aside first and comes back if the new one can't take its place.
    let aside = root.with_file_name(format!("{}.old", root.file_name().unwrap_or_default().to_string_lossy()));
    let _ = fs::remove_dir_all(&aside);
    let had = root.exists() && fs::rename(root, &aside).is_ok();
    if root.exists() {
        let _ = fs::remove_dir_all(root);
    }
    if let Err(e) = fs::rename(&top, root) {
        if had {
            let _ = fs::rename(&aside, root);
        }
        return Err(format!("{name}: putting the new source at {} failed: {e}", root.display()));
    }
    let _ = fs::remove_dir_all(&aside);
    let _ = fs::remove_dir_all(&work);
    fs::write(root.join(".nbfetched"), &commit).map_err(|e| e.to_string())?;
    // Older commits stay: they are the user's offline copies.
    println!("[fetch] {name}: {} ready", root.display());
    Ok(())
}

/// vendor/<name>/source: the bundled tree, with the commit it is in COMMIT.
pub const BUNDLED: &str = "source";
const BUNDLED_COMMIT: &str = "COMMIT";

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        copy_entry(e?, to)?;
    }
    Ok(())
}

fn copy_entry(entry: fs::DirEntry, dir: &Path) -> std::io::Result<()> {
    let dst = dir.join(entry.file_name());
    if entry.file_type()?.is_dir() {
        copy_tree(&entry.path(), &dst)
    } else {
        fs::copy(entry.path(), dst).map(|_| ())
    }
}

fn ask(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW};
    if std::env::var("I95_FETCH").is_ok_and(|v| v.trim() == "1") {
        return true;
    }
    let wide = |t: &str| t.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("i95"));
    // SAFETY: both strings are NUL-terminated and live across the call.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND) == IDYES }
}

#[cfg(test)]
mod tests {
    #[test]
    fn repo_from_upstream() {
        assert_eq!(super::host_repo("https://github.com/proneonn/Vertex").map(|x| x.1).as_deref(), Some("proneonn/Vertex"));
        assert_eq!(super::host_repo("https://github.com/a/b.git/").map(|x| x.1).as_deref(), Some("a/b"));
        assert_eq!(super::host_repo("https://example.com/a/b"), None);
    }

    #[test]
    fn gitea_archive() {
        let (h, r) = super::host_repo("https://clearfieldswimming.com/Callimann8/mandy-fork/").unwrap();
        assert_eq!((h, r.as_str()), ("clearfieldswimming.com", "Callimann8/mandy-fork"));
        assert_eq!(super::archive_url(h, &r, "abc"), "https://clearfieldswimming.com/Callimann8/mandy-fork/archive/abc.zip");
        assert_eq!(super::host_repo("https://evil.example/leonida/mandy"), None);
        assert_eq!(super::host_repo("https://clearfieldswimming.com/leonida/mandy/releases"), None);
        assert_eq!(super::host_repo("https://git.gtahub.st/recklessfish/CNF-Larp").map(|(h, r)| format!("{h}/{r}")).as_deref(), Some("git.gtahub.st/recklessfish/CNF-Larp"));
    }
}

/// The runtime list on GitHub: every runtime's I95.toml and pin in
/// one file, so a release picks up new runtimes and settings without a rebuild.
pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/DesignWithTommy/i95-GTA6-PC-Launcher/main/catalog.txt";
const CATALOG_MARK: &str = "=== ";

/// `--catalog`: catalog.txt at the repo root from vendor/*/I95.toml + UPSTREAM.
pub fn write_catalog(vendor: &Path, out: &Path) -> Result<usize, String> {
    let mut text = String::from("# i95 runtime catalog: `=== <name> <upstream commit>` then that runtime's I95.toml. Made by i95 --catalog.\n");
    let mut names: Vec<_> = fs::read_dir(vendor).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
    names.sort();
    let mut n = 0;
    for dir in names {
        let (Ok(toml), Some(commit)) = (fs::read_to_string(dir.join("I95.toml")), pin(&dir)) else { continue };
        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        text.push_str(&format!("{CATALOG_MARK}{name} {commit}\n{}\n", toml.replace("\r\n", "\n").trim_end()));
        n += 1;
    }
    fs::write(out, text).map_err(|e| e.to_string())?;
    Ok(n)
}

/// The catalog's entries: (name, commit, toml).
fn read_catalog(text: &str) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix(CATALOG_MARK) {
            let mut w = head.split_whitespace();
            if let (Some(n), Some(c)) = (w.next(), w.next()) {
                out.push((n.to_owned(), c.to_owned(), String::new()));
                continue;
            }
        }
        if let Some(last) = out.last_mut() {
            last.2.push_str(line);
            last.2.push('\n');
        }
    }
    out
}

/// Startup: fetch the catalog (5 s at most) and update vendor/<name>'s
/// I95.toml and UPSTREAM from it; new runtimes get a folder. Offline,
/// or a checkout (vendor/ beside a .git), or I95_CATALOG=0: nothing changes.
pub fn sync_catalog(vendor: &Path) {
    if std::env::var("I95_CATALOG").is_ok_and(|v| v.trim() == "0") || vendor.parent().is_some_and(|p| p.join(".git").exists()) {
        return;
    }
    let tmp = std::env::temp_dir().join("i95-catalog.txt");
    let ok = super::runtimes::command("curl").args(["-L", "--fail", "-sS", "--max-time", "5", "-o"]).arg(&tmp).arg(CATALOG_URL)
        .status().is_ok_and(|s| s.success());
    let Some(text) = ok.then(|| fs::read_to_string(&tmp).ok()).flatten() else {
        println!("[catalog] offline: using the runtimes shipped with this build");
        return;
    };
    let _ = fs::remove_file(&tmp);
    let mut changed = 0;
    for (name, commit, toml) in read_catalog(&text) {
        let safe = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !safe || commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) || super::runtimes::check_spec(&toml).is_err() {
            println!("[catalog] {name}: skipped (bad entry)");
            continue;
        }
        let dir = vendor.join(&name);
        if fs::read_to_string(dir.join("I95.toml")).is_ok_and(|t| t.replace("\r\n", "\n") == toml) && pin(&dir).as_deref() == Some(commit.as_str()) {
            continue;
        }
        // A changed build, prebuild, setup, diag_build or launcher line runs
        // commands on this PC: asked first, never taken silently.
        if let Ok(old) = fs::read_to_string(dir.join("I95.toml"))
            && super::runtimes::commands_of(&old) != super::runtimes::commands_of(&toml)
            && !ask(&format!("The online runtime list changes the commands {name} builds, sets up or starts with.

Take the new commands? (No keeps the ones this PC has.)"))
        {
            println!("[catalog] {name}: changed commands declined; kept as it was");
            continue;
        }
        if fs::create_dir_all(&dir).is_ok() && fs::write(dir.join("I95.toml"), &toml).is_ok() && fs::write(dir.join("UPSTREAM"), format!("{commit}\n")).is_ok() {
            changed += 1;
        }
    }
    println!("[catalog] {changed} runtime(s) updated from GitHub");
}

/// The exe-keyed shader cache line some forks have (klbf): every rebuild
/// threw its whole shader cache away. Replaced so the key is
/// I95_SHADER_KEY (a hash of the translator's sources, set by the
/// launcher) when it is set, the exe as before when not.
const EXE_KEY: &str = "let exe = std::env::current_exe().and_then(std::fs::read);";
const SOURCE_KEY: &str = "let exe = match std::env::var(\"I95_SHADER_KEY\") { Ok(k) => Ok(k.into_bytes()), Err(_) => std::env::current_exe().and_then(std::fs::read) }; // i95: keyed on the translator's sources, not the exe";

/// Where a tree keeps its shader cache key and translator.
const KEY_FILES: [(&str, &str); 3] = [
    ("crates/victory-gpu/src/shader_cache.rs", "crates/victory-shader"),
    ("third_party/victory/crates/victory-gpu/src/shader_cache.rs", "third_party/victory/crates/victory-shader"),
    ("runtime/victory/crates/victory-gpu/src/shader_cache.rs", "runtime/victory/crates/victory-shader"),
];

/// Makes `root`'s shader cache survive rebuilds when it keys on the whole exe:
/// patches the key line (once) and returns the translator folder to hash.
/// I95_SHADER_KEY_PATCH=0 leaves trees as their authors ship them.
pub fn shader_key_patch(name: &str, root: &Path) -> Option<PathBuf> {
    // Off by default (runtimes run as their authors ship them); I95_SHADER_KEY_PATCH=1 turns it on.
    if !std::env::var("I95_SHADER_KEY_PATCH").is_ok_and(|v| v.trim() == "1") {
        return None;
    }
    for (file, shader) in KEY_FILES {
        let path = root.join(file);
        let Ok(text) = fs::read_to_string(&path) else { continue };
        if text.contains(EXE_KEY) {
            if fs::write(&path, text.replacen(EXE_KEY, SOURCE_KEY, 1)).is_ok() {
                println!("[fetch] {name}: shader cache keyed on its translator, not its exe (I95_SHADER_KEY_PATCH=0 undoes it on a fresh copy)");
            }
            return Some(root.join(shader));
        }
        if text.contains(SOURCE_KEY) {
            return Some(root.join(shader));
        }
    }
    None
}

/// One hash of every file under `dir` (paths and bytes, sorted): changes only
/// when the translator's sources change.
pub fn tree_hash(dir: &Path) -> String {
    use sha2::{Digest, Sha256};
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if p.file_name().is_some_and(|n| n != "target") {
                        walk(&p, out);
                    }
                } else {
                    out.push(p);
                }
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    let mut h = Sha256::new();
    for f in files {
        h.update(f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().replace('\\', "/").as_bytes());
        h.update(fs::read(&f).unwrap_or_default());
    }
    format!("{:x}", h.finalize())
}

const SNAPSHOT_CHECKSUM: &str = "snapshot.sha256";
const SNAPSHOT_READY: &str = ".snapshot-ready";

fn snapshot_checksum(snapshot: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    fn hash_vendor(dir: &Path, hash: &mut Sha256) -> std::io::Result<()> {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_cached_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let meta = entry.metadata()?;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(std::io::Error::other(format!("linked snapshot entry: {}", path.display())));
            }
            let name = entry.file_name();
            let name = name.as_encoded_bytes();
            hash.update((name.len() as u64).to_le_bytes());
            hash.update(name);
            if meta.is_dir() {
                hash.update(b"d");
                hash_vendor(&path, hash)?;
            } else {
                hash.update(b"f");
                hash.update(Sha256::digest(fs::read(path)?));
            }
        }
        hash.update(b"e");
        Ok(())
    }
    let catalog = fs::read(snapshot.join("catalog.txt"))?;
    let mut vendor = Sha256::new();
    hash_vendor(&snapshot.join("vendor"), &mut vendor)?;
    Ok(format!("{:x}\n{:x}\n", Sha256::digest(catalog), vendor.finalize()))
}

pub(crate) fn write_snapshot_checksum(snapshot: &Path) -> std::io::Result<()> {
    fs::write(snapshot.join(SNAPSHOT_CHECKSUM), snapshot_checksum(snapshot)?)
}

fn verify_snapshot(snapshot: &Path) -> std::io::Result<()> {
    if fs::read_to_string(snapshot.join(SNAPSHOT_CHECKSUM))? != snapshot_checksum(snapshot)? {
        return Err(std::io::Error::other("release snapshot checksum mismatch"));
    }
    Ok(())
}

pub(crate) fn prepare_installed_snapshot() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no launcher directory")?;
    let snapshot = dir.join(release_dir_name(env!("CARGO_PKG_VERSION")));
    let backup = exe.with_extension("exe.old");
    if !snapshot.exists() && !backup.exists() {
        return Ok(());
    }
    let lock = installation_lock(dir).map_err(|e| format!("Preparing release snapshot: {e}"))?;
    if !snapshot_is_ready(&snapshot) {
        // Older updaters can make the new exe visible before copying its data.
        // Verify the installed snapshot once, before manual sync can modify it.
        if let Err(e) = verify_snapshot(&snapshot) {
            let message = format!("Incomplete release snapshot at {}: {e}", snapshot.display());
            if backup.is_file() {
                restore_previous_exe(&exe, &backup)
                    .map_err(|restore| format!("{message}. Could not restore the previous executable: {restore}"))?;
                drop(lock);
                restart_launcher(&exe, true)
                    .map_err(|restart| format!("{message}. Previous executable restored. Open i95 again: {restart}"))?;
                std::process::exit(0);
            }
            // Not fatal: i95 still starts, from the legacy vendor folder or the catalog.
            eprintln!("[update] {message}. Extract the full release ZIP to repair it.");
            return Ok(());
        }
        let _ = fs::write(snapshot.join(SNAPSHOT_READY), b"");
    }
    let _ = fs::remove_file(backup);
    let _ = fs::remove_file(exe.with_extension("exe.new"));
    if let Err(e) = remove_previous_vendor_data(dir) {
        eprintln!("[update] could not remove previous vendor data: {e}");
    }
    Ok(())
}

fn remove_previous_vendor_data(dir: &Path) -> std::io::Result<()> {
    let Some(current) = version(env!("CARGO_PKG_VERSION")) else { return Ok(()) };
    let dir = fs::canonicalize(dir)?;
    let custom_vendor = std::env::var_os("I95_VENDOR").map(fs::canonicalize).transpose()?;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let old_snapshot = name.to_str().and_then(|n| n.strip_prefix(RELEASE_DIR_PREFIX)).and_then(version)
            .is_some_and(|v| v < current && name == release_dir_name(&format_version(v)).as_str());
        if (name != "vendor" && !old_snapshot) || !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if let Some(custom) = &custom_vendor && custom.starts_with(fs::canonicalize(&path)?) {
            continue;
        }
        // The legacy vendor folder may hold the person's own edits: it is kept
        // aside as vendor-local (once), never deleted.
        if name == "vendor" {
            let kept = dir.join("vendor-local");
            if !kept.exists() && let Err(e) = fs::rename(&path, &kept) {
                eprintln!("[update] could not move {} aside: {e}", path.display());
            }
            continue;
        }
        if let Err(e) = remove_install_dir(&dir, &path) {
            eprintln!("[update] could not remove {}: {e}", path.display());
        }
    }
    Ok(())
}

fn remove_install_dir(dir: &Path, path: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || fs::canonicalize(path)?.parent() != Some(fs::canonicalize(dir)?.as_path())
    {
        return Err(std::io::Error::other(format!("not an installation directory: {}", path.display())));
    }
    fs::remove_dir_all(path)
}

const RELEASE_API: &str = "https://api.github.com/repos/DesignWithTommy/i95-GTA6-PC-Launcher/releases/latest";

/// "v0.4.10" -> (0, 4, 10).
fn version(t: &str) -> Option<(u32, u32, u32)> {
    let mut p = t.trim().trim_start_matches('v').split('.').map(|n| n.parse::<u32>().ok());
    Some((p.next()??, p.next()??, p.next().flatten().unwrap_or(0)))
}

fn format_version((major, minor, patch): (u32, u32, u32)) -> String {
    format!("{major}.{minor}.{patch}")
}

const RELEASE_DIR_PREFIX: &str = "release-";

pub(crate) fn release_dir_name(version: &str) -> String {
    format!("{RELEASE_DIR_PREFIX}{version}")
}

pub(crate) fn snapshot_has_data(snapshot: &Path) -> bool {
    snapshot.join("catalog.txt").is_file() && snapshot.join("vendor").is_dir()
}

fn snapshot_is_ready(snapshot: &Path) -> bool {
    snapshot.join(SNAPSHOT_READY).is_file() && snapshot_has_data(snapshot)
}

fn installation_lock(dir: &Path) -> std::io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;
    fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(dir.join(".i95-update.lock"))
}

fn restore_previous_exe(exe: &Path, backup: &Path) -> std::io::Result<()> {
    let failed = exe.with_extension("exe.new");
    fs::rename(exe, &failed)?;
    if let Err(e) = fs::rename(backup, exe) {
        fs::rename(failed, exe)?;
        return Err(e);
    }
    let _ = fs::remove_file(failed);
    Ok(())
}

fn restart_launcher(exe: &Path, recovering: bool) -> std::io::Result<()> {
    // The new process must outlive this launcher's kill-on-close job.
    use std::os::windows::process::CommandExt;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let mut command = std::process::Command::new(exe);
    command.args(std::env::args_os().skip(1)).creation_flags(CREATE_BREAKAWAY_FROM_JOB);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    if recovering {
        command.env("I95_UPDATE", "0");
    }
    command.spawn().map(|_| ())
}

/// The first `"key": "value"` in GitHub's JSON (no escapes in tags or asset URLs).
fn json_str<'a>(json: &'a str, key: &str, from: usize) -> Option<(&'a str, usize)> {
    let at = from + json.get(from..)?.find(&format!("\"{key}\""))?;
    let rest = &json[at + key.len() + 2..];
    let open = rest.find('"')? + 1;
    let len = rest[open..].find('"')?;
    Some((&rest[open..open + len], at + key.len() + 2 + open + len))
}

/// Startup: the newest GitHub release (5 s at most). When it is newer than
/// this build, ask first, then copy and verify the new snapshot before
/// replacing the executable and restarting.
/// A checkout build (a .git above the exe) or I95_UPDATE=0: nothing.
pub fn self_update() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = exe.parent().map(Path::to_path_buf) else { return };
    if std::env::var("I95_UPDATE").is_ok_and(|v| v.trim() == "0") || dir.ancestors().any(|a| a.join(".git").exists()) {
        return;
    }
    let Ok(output) = super::runtimes::command("curl").args(["-L", "--fail", "-sS", "--max-time", "5", "-H", "Accept: application/vnd.github+json", RELEASE_API]).output() else { return };
    if !output.status.success() { return; }
    let Ok(json) = String::from_utf8(output.stdout) else { return };
    let Some((tag, _)) = json_str(&json, "tag_name", 0) else { return };
    let (Some(new), Some(ours)) = (version(tag), version(env!("CARGO_PKG_VERSION"))) else { return };
    if new <= ours {
        return;
    }
    let mut at = 0;
    let url = loop {
        match json_str(&json, "browser_download_url", at) {
            Some((u, _)) if u.ends_with(".zip") => break u.to_string(),
            Some((_, next)) => at = next,
            None => return,
        }
    };
    if !ask(&format!("i95 {tag} is out (this is v{}).\n\nUpdate now? i95 restarts when it is done.", env!("CARGO_PKG_VERSION"))) {
        return;
    }
    let Ok(lock) = installation_lock(&dir) else { return };
    if let Err(e) = install_release(&url, new, &exe, &dir) {
        println!("[update] {tag}: {e}");
        if !exe.exists() {
            let _ = fs::rename(exe.with_extension("exe.old"), &exe);
        }
        ask(&format!("The update to {tag} failed: {e}\n\nThis version starts instead. (Yes or No both continue.)"));
        return;
    }
    println!("[update] {tag} installed; restarting");
    drop(lock);
    match restart_launcher(&exe, false) {
        Ok(_) => std::process::exit(0),
        Err(e) => {
            println!("[update] {tag}: restart failed: {e}");
            ask(&format!("{tag} was installed, but i95 could not restart: {e}\n\nOpen i95 again to use the new version."));
            std::process::exit(1);
        }
    }
}

fn install_release(url: &str, version: (u32, u32, u32), exe: &Path, dir: &Path) -> Result<(), String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp = std::env::temp_dir();
    let work = temp.join(format!("i95-update-{}-{stamp}", std::process::id()));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    let result = install_release_from_zip(url, version, exe, dir, &work);
    let _ = remove_install_dir(&temp, &work);
    result
}

fn install_release_from_zip(url: &str, version: (u32, u32, u32), exe: &Path, dir: &Path, work: &Path) -> Result<(), String> {
    let zip = work.join("i95.zip");
    crate::splash::status(0.05, "Downloading the i95 update");
    let ok = |c: &mut std::process::Command| c.status().is_ok_and(|s| s.success());
    if !ok(super::runtimes::command("curl").args(["-L", "--fail", "-sS", "-o"]).arg(&zip).arg(url)) {
        return Err(format!("download failed ({url})"));
    }
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    if !ok(super::runtimes::command(&tar).arg("-xf").arg(&zip).arg("-C").arg(&work)) {
        return Err("unpacking failed".into());
    }
    // The zip holds one folder (i95\) with i95.exe in it.
    let top = fs::read_dir(&work).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.join("i95.exe").is_file())
        .ok_or("the zip held no i95.exe")?;
    let snapshot = release_dir_name(&format_version(version));
    verify_snapshot(&top.join(&snapshot)).map_err(|e| format!("invalid release snapshot: {e}"))?;
    // Replace any partial copy from a previous attempt. The running version uses a different snapshot.
    let destination = dir.join(&snapshot);
    // A process launched just before another update may still be running the old code.
    if destination.is_dir() && super::runtimes::same_file(exe, &top.join("i95.exe"))
        && (snapshot_is_ready(&destination) || verify_snapshot(&destination).is_ok())
    {
        return Ok(());
    }
    remove_install_dir(dir, &destination).map_err(|e| format!("replacing the release snapshot: {e}"))?;
    for entry in fs::read_dir(&top).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name == "i95.exe" {
            continue;
        }
        copy_entry(entry, dir).map_err(|e| format!("copying the new files: {e}"))?;
    }
    verify_snapshot(&destination).map_err(|e| format!("invalid installed snapshot: {e}"))?;
    let staged = exe.with_extension("exe.new");
    fs::copy(top.join("i95.exe"), &staged).map_err(|e| format!("staging the new exe: {e}"))?;
    // Activate the executable only after every file has been copied.
    fs::rename(exe, exe.with_extension("exe.old")).map_err(|e| format!("moving the running exe aside: {e}"))?;
    fs::rename(staged, exe).map_err(|e| format!("activating the new exe: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod fuzz_tests {
    use super::*;
    #[test]
    fn never_panics() {
        crate::fuzz::check("read_catalog", |s| { let _ = read_catalog(s); });
        crate::fuzz::check("version", |s| { let _ = version(s); });
        crate::fuzz::check("json_str", |s| { for k in ["tag_name", "browser_download_url", ""] { for from in [0, 1, s.len() / 2, s.len()] { let _ = json_str(s, k, from); } } });
    }
}

#[cfg(test)]
pub(crate) fn fuzz_catalog(s: &str) -> usize {
    read_catalog(s).len()
}
