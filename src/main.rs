//! i95: run a dumped Xbox Series (Scarlett / GDK) executable on
//! Windows through TuxBox's Rust console-library providers.
//!
//! The game's x64 code runs natively; the console DLLs it imports (d3d12_xs,
//! xg_xs, xmem, xapu, chad, AcpHal, GameInput, XCRDAPI, XboxBvhBuilder, ...)
//! are replaced by TuxBox providers built from a local TuxBox checkout
//! (`runtime/*`, staticlib crates linked against their `.def` export tables,
//! the same recipe as TuxBox `build.py`). Providers are staged beside the exe;
//! any game file they replace is moved to `<game>/_i95_orig/` first and
//! `--restore` puts it back.
// No console window on a double-click; main() attaches the parent console for CLI use.
#![windows_subsystem = "windows"]

mod fetch;
mod shaderkey;
mod verify;
mod preflight;
mod display;
mod crash;
mod report;
mod awake;
mod ctl;
mod dxc;
mod runtimes;
mod ztrx;
mod hang_watch;
mod dxil_upgrade;
mod game_settings;
mod picker;
mod tools;
mod storage;
mod xshader_lib;
mod progress;
mod replay;
mod timeline;
mod shaders;
mod splash;
mod controls;

use std::{
    collections::HashMap,
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const USAGE: &str = "usage: i95 --game <dir> [--exe <name>] [--log <file>]
                      [--build-only | --stage-only | --build-shaders | --prewarm | --pipelines | --restore] [-- <game args>]
  --game       dumped package folder (holds MicrosoftGame.Config and the exe)
  --runtime    which emulator runs the game: vendor/<name> per its I95.toml (default scarlettport,
               or env I95_RUNTIME); --list prints them
  --list <rt>  that runtime's options, defaults and the values a run would use
  --set K=V    an option for this run (env var, or --flag=VALUE for its run arguments); repeatable
  --preset P   the runtime's preset_P settings (before --set)
  --setup <rt> the runtime's setup steps; download and user-file steps ask first
  --package    dist/i95 (the launcher,
               each vendor runtime's built exe and toml, README, CREDITS.md,
               LICENSE), zipped as dist/i95-<version>.zip
  --exe        executable name (default: the MicrosoftGame.Config Executable, else the only x64 exe)
  --log        game log file (default %LOCALAPPDATA%/i95/logs/<exe>_<unix time>.log)
  --build-only build the providers, touch nothing in the game folder
  --stage-only build and stage the providers beside the exe, do not start it
  --build-shaders translate every shader in shaders.rpf into the cache, do not start the game
  --prewarm    translate the programs earlier runs asked for into the current translator's
               cache and exit: no provider build, no staging, no game (--game optional), so
               the next run starts warm. I95_SHADER_THREADS sets the parallelism
  --pipelines  build the pipelines earlier runs created (their journal) into the pipeline
               library in this process, below normal priority, without starting the game
               (I95_PIPELINE_THREADS, default half the cores; waits while under
               TUXBOX_PIPELINE_BUILD_FREE_GB=6 of commit is free); also `i95 pipelines`.
               Not while the game runs: both write the library
  --restore    remove staged providers and put the original game files back
  --timeout S  stop the game after S seconds, then print the summary as usual
  --watch-hang SPEC  sample game globals every 100 ms (RVA[:size][=name],...; name* = heartbeat), log changes and 5/15/25 s stalls (five-star)
  --summary LOG  print the end-of-run summary of an existing log (and its cdb part); runs nothing
  ctl <command>  control the running game over a local pipe (i95 ctl help)
Game feed (I95_FEED=1): watch the game in a browser on 127.0.0.1:8788 and over
  Tailscale (tools/tsproxy.exe, else tools/cloudflared.exe), behind a site password set
  on this PC; needs ffmpeg. I95_FEED_PORT, _HOST (Tailscale name, i95),
  _LINK (tailscale|cloudflared|none), _FPS (30), _WIDTH (1280), _KBPS (4000).
  --feed-only  keep the feed page and its link up without a game; games started with
               I95_FEED=1 meanwhile show on it (the page waits for them).
Runtimes that build from source need Visual Studio Build Tools (x64 C++) and cargo.";

const BACKUP: &str = "_i95_orig";
const STAGED: &str = "_i95_staged.txt";

#[derive(PartialEq)]
enum Mode {
    Run,
    BuildOnly,
    StageOnly,
    BuildShaders,
    Prewarm,
    Pipelines,
    Restore,
}

fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.first().is_some_and(|a| a == "ctl") {
        return ctl::run(&args[1..]);
    }
    let (mut game, mut exe, mut log, mut mode, mut game_args) = (None, None, None, Mode::Run, Vec::new());
    let mut timeout = None;
    let mut runtime_arg: Option<String> = None;
    let mut want_report = false;
    // Started from the picker: no console, so the run's log is the only record.
    let mut gui = false;
    let (mut sets, mut preset, mut list_of): (Vec<String>, Option<String>, Option<Option<String>>) = (Vec::new(), None, None);
    // A GUI-subsystem exe (windows_subsystem above): a double-click opens no
    // console window, so the picker is the first window. Started with
    // arguments from a console, it writes to that console (AttachConsole);
    // redirected output is inherited as before.
    // I95_KEEP_CONSOLE=1 opens a console of its own for a bare start.
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(pid: u32) -> i32;
            fn AllocConsole() -> i32;
            fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
        }
        let keep = std::env::var("I95_KEEP_CONSOLE").is_ok_and(|v| v.trim() == "1");
        // SAFETY: plain kernel32 calls.
        if unsafe { GetStdHandle(-11i32 as u32) }.is_null() {
            let attached = if args.is_empty() { keep && (unsafe { AllocConsole() }) != 0 } else { (unsafe { AttachConsole(u32::MAX) }) != 0 };
            if attached { console_std_handles() } else { null_std_handles() }
        }
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or_else(|| format!("{n} needs a value\n{USAGE}"));
        match a.to_str() {
            Some("--game") => game = Some(PathBuf::from(val("--game")?)),

            Some("--exe") => exe = Some(val("--exe")?.to_string_lossy().into_owned()),
            Some("--log") => {
                log = Some(PathBuf::from(val("--log")?));
                *PANIC_LOG.lock().unwrap_or_else(|e| e.into_inner()) = log.clone();
            }
            Some("--runtime") => runtime_arg = Some(val("--runtime")?.to_string_lossy().into_owned()),
            // --list: the runtimes; --list <runtime>: its options and values
            // (printed after the other arguments, so --set and --preset show).
            Some("--list") => {
                let next = it.clone().next().and_then(|n| n.to_str()).filter(|n| !n.starts_with("--")).map(str::to_owned);
                if next.is_some() {
                    it.next();
                }
                list_of = Some(next);
            }
            Some("--set") => sets.push(val("--set")?.to_string_lossy().into_owned()),
            Some("--preset") => preset = Some(val("--preset")?.to_string_lossy().into_owned()),
            Some("--setup") => return runtimes::setup(&val("--setup")?.to_string_lossy()),
            Some("--report") => want_report = true,
            Some("--check") => {
                // Pre-launch check: graphics card (SM 6.6, mesh shaders, waves), RAM, free disk.
                let worst = preflight::print(&runtimes::pack_dir(), true);
                std::process::exit(if worst == preflight::Level::Bad { 1 } else { 0 });
            }
            Some("--verify") => {
                // Read-only check of a game dump (ScarlettPort's verify): every archive, a whole pack\, no empty files or dead links.
                let dir = PathBuf::from(val("--verify")?);
                let worst = verify::print(&dir, true);
                std::process::exit(if worst == verify::Level::Bad { 1 } else { 0 });
            }
            Some("--build-only") => mode = Mode::BuildOnly,
            Some("--stage-only") => mode = Mode::StageOnly,
            Some("--build-shaders") => mode = Mode::BuildShaders,
            Some("--prewarm" | "prewarm") => mode = Mode::Prewarm,
            Some("--pipelines" | "pipelines") => mode = Mode::Pipelines,
            Some("--restore") => mode = Mode::Restore,
            // Started detached at a launcher's exit (dxil_upgrade::spawn_drainer).
            Some("--drain-upgrades") => return Ok(dxil_upgrade::drain(Path::new(&val("--drain-upgrades")?))?),
            // Started by the d3d12 journal build for one heavy pipeline (TUXBOX_PSO_CHILD).
            Some("--pso-child") => pso_child(&val("--pso-child")?.to_string_lossy()),
            // five-star --watch-hang: title globals sampled every 100 ms (hang_watch.rs).
            Some("--watch-hang") => unsafe { std::env::set_var("I95_WATCH_HANG", val("--watch-hang")?) },
            Some("--timeout") => timeout = Some(val("--timeout")?.to_string_lossy().parse::<f64>().map_err(|e| format!("--timeout: {e}"))?),
            Some("--summary") => return print_summary(Path::new(&val("--summary")?)),
            // The feed page and its link without a game: games started later with
            // I95_FEED=1 publish their frames to it.
            Some("--feed-only") => {
                i95_feed::start(i95_feed::Settings::from_env());
                println!("[launch] --feed-only: the feed stays up until this window is closed (Ctrl+C); start games with I95_FEED=1");
                loop {
                    std::thread::park();
                }
            }
            Some("--controls-preview") => {
                let name = val("--controls-preview")?.to_string_lossy().into_owned();
                controls::preview(&name, runtimes::controls_of(&name));
                return Ok(());
            }
            Some("--catalog") => {
                let n = fetch::write_catalog(&runtimes::vendor(), &Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog.txt"))?;
                println!("catalog.txt: {n} runtimes");
                return Ok(());
            }
            Some("--sync-catalog") => {
                fetch::sync_catalog(&runtimes::vendor());
                return Ok(());
            }
            Some("--package") => {
                let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist");
                return package_release(&dist, "i95");
            }
            Some("--") => {
                game_args.extend(it.by_ref().cloned());
            }
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(format!("launch: unknown argument {}\n{USAGE}", a.to_string_lossy()).into()),
        }
    }
    match list_of {
        Some(Some(name)) => return runtimes::list_runtime(&name, preset.as_deref(), &sets),
        Some(None) => {
            runtimes::list();
            return Ok(());
        }
        None => {}
    }
    // No --game: the one-line picker (folder, exe or MicrosoftGame.Config).
    if game.is_none() && !want_report && mode != Mode::BuildOnly && mode != Mode::Prewarm && std::env::var("I95_PICKER").map_or(true, |v| v.trim() != "0") {
        fetch::self_update();
        fetch::sync_catalog(&runtimes::vendor());
        let Some(p) = picker::pick() else { return Ok(()) };
        gui = true;
        game = Some(p.folder);
        exe = exe.or(p.exe);
        // The picker's runtime, preset and options, under what the command line named.
        runtime_arg = runtime_arg.or(p.runtime);
        preset = preset.or(p.preset);
        sets.splice(0..0, p.sets);
    }
    if mode == Mode::Restore {
        return restore(&game.ok_or(USAGE)?);
    }
    // --runtime / I95_RUNTIME (default scarlettport): vendor/<name> runs
    // the game per its I95.toml (runtimes.rs); tuxbox goes on to the
    // TuxBox providers below.
    let runtime = runtimes::name(runtime_arg.as_deref());
    if want_report {
        // Bug report: machine, runtime, its last run, as a prefilled GitHub issue.
        report::open(&runtime, game.as_deref());
        return Ok(());
    }
    // A picker launch has no console: everything the launcher and the
    // runtime print goes to i95\logs\<runtime>_<time>.log (copied to the
    // runtime's last-run.log when it ends).
    if gui && log.is_none() && runtime != runtimes::TUXBOX && runtimes::logging() {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let path = data_dir().join("logs").join(format!("{runtime}_{secs}.log"));
        if redirect_output(&path) {
            log = Some(path);
        }
    }
    if runtime == runtimes::TUXBOX {
        return Err("i95-own was removed; pick another runtime".into());
    }
    let task = match mode { Mode::BuildOnly => runtimes::Task::Build, Mode::Prewarm => runtimes::Task::Prewarm, _ => runtimes::Task::Run };
    runtimes::run(&runtime, task, game.as_deref(), exe.as_deref(), log, timeout, &game_args, runtimes::Choice { preset: preset.as_deref(), sets: &sets })
}


/// `--pso-child <frame>`: a --pipelines build's child for one heavy pipeline
/// (TUXBOX_PSO_CHILD). Loads the builder's d3d12_xs.dll (TUXBOX_PSO_CHILD_DLL,
/// inherited with the build's environment), builds the journal frame at byte
/// `frame` and exits, its driver compile arenas with it; the DLL writes the
/// pipeline's cached blob to TUXBOX_PSO_CHILD_OUT for the parent.
fn pso_child(frame: &str) -> ! {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let fail = |why: String| -> ! {
        eprintln!("[launch] pso child: {why}");
        std::process::exit(2)
    };
    let Ok(frame) = frame.trim().parse::<u64>() else { fail(format!("bad frame {frame:?}")) };
    let Some(dll) = std::env::var_os("TUXBOX_PSO_CHILD_DLL") else { fail("no TUXBOX_PSO_CHILD_DLL".into()) };
    let wide: Vec<u16> = Path::new(&dll).as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-terminated path; the module stays loaded until exit.
    let module = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        fail(format!("{} not loaded: {}", Path::new(&dll).display(), std::io::Error::last_os_error()));
    }
    // SAFETY: a NUL-terminated export name of the loaded module.
    let Some(build) = (unsafe { GetProcAddress(module, c"TuxBoxBuildPipelineChild".as_ptr().cast()) }) else {
        fail("no TuxBoxBuildPipelineChild export".into())
    };
    // SAFETY: the export is `extern "system" fn(u64) -> i32`.
    let build: unsafe extern "system" fn(u64) -> i32 = unsafe { std::mem::transmute(build) };
    std::process::exit(unsafe { build(frame) })
}








/// The i95 data dir (`%LOCALAPPDATA%\i95`).
pub(crate) fn data_dir() -> PathBuf {
    runtimes::pack_dir()
}

static REV_BUILD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where providers and xshader are built: `i95/tuxbox`, or for --rev
/// `i95/tuxbox-rev`, one target dir shared by every snapshot so their
/// registry dependencies and unchanged crates build once.
fn provider_out() -> PathBuf {
    data_dir().join(if REV_BUILD.load(std::sync::atomic::Ordering::Relaxed) { "i95-own-rev" } else { "i95-own" })
}












const RELEASE_README: &str = r"i95 (portable)

Run i95.exe, pick the dumped game folder (it holds MicrosoftGame.Config)
and a runtime, and press Play. No game files are included; you need your
own dump. Options: i95 --help. Licence: LICENSE; runtime credits: CREDITS.md.
";

/// Build the providers and xshader into `<dir>/build`, lay out a portable
/// release in `<dir>/i95-<version>-win-x64` and zip it beside it.
/// `all`: `--package`, staged as `<dir>/<all>` with every vendor runtime too
/// and zipped as `<dir>/<all>-<version>.zip`.
fn package_release(dir: &Path, all: &str) -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let stage = dir.join(all);
    let zip = dir.join(format!("{all}-{}.zip", env!("CARGO_PKG_VERSION")));
    if stage.exists() {
        fs::remove_dir_all(&stage)?;
    }
    fs::create_dir_all(&stage)?;
    fs::copy(std::env::current_exe()?, stage.join("i95.exe"))?;
    fs::copy(root.join("LICENSE"), stage.join("LICENSE")).map_err(|e| format!("LICENSE: {e}"))?;
    fs::write(stage.join("README.txt"), RELEASE_README.replace('\n', "\r\n"))?;
    {
        for (f, src) in [("README.md", "README.md"), ("CREDITS.md", "docs/CREDITS.md")] {
            fs::copy(root.join(src), stage.join(f)).map_err(|e| format!("{f}: {e}"))?;
        }
        let (done, skipped) = runtimes::package(&stage)?;
        for r in done {
            println!("[package] runtime {r}");
        }
        // Runtimes left out (a missing prerequisite, a failed build) are
        // listed at the end of the package's README.
        if !skipped.is_empty() {
            let mut note = String::from("\n## Not bundled in this package\n\n");
            for (n, why) in &skipped {
                println!("[package] runtime {n}: not bundled: {why}");
                // No build machine paths in a shipped file.
                let why = match std::env::var("USERPROFILE") {
                    Ok(home) if !home.is_empty() => why.replace(&home, "%USERPROFILE%"),
                    _ => why.clone(),
                };
                note.push_str(&format!("- `{n}`: not bundled: {why}\n"));
            }
            let readme = stage.join("README.md");
            let text = fs::read_to_string(&readme).unwrap_or_default();
            fs::write(&readme, text + &note).map_err(|e| format!("README.md: {e}"))?;
        }
    }
    let _ = fs::remove_file(&zip);
    check(
        crate::runtimes::command("powershell").args(["-NoProfile", "-Command", "Compress-Archive -Path $env:NB_STAGE -DestinationPath $env:NB_ZIP -CompressionLevel Optimal"])
            .env("NB_STAGE", &stage).env("NB_ZIP", &zip),
        "Compress-Archive",
    )?;
    println!("[package] {} -> {}", stage.display(), zip.display());
    Ok(())
}

/// Points this process's stdout and stderr at `path` (appending), so the
/// launcher's own lines land in the run's log; the runtime's output is
/// appended to the same file by runtimes::supervised.
fn redirect_output(path: &Path) -> bool {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    if let Some(d) = path.parent() {
        let _ = fs::create_dir_all(d);
    }
    let Ok(out) = fs::OpenOptions::new().create(true).append(true).open(path) else { return false };
    let Ok(err) = out.try_clone() else { return false };
    // SAFETY: the handles are ours and stay open for the process's life.
    unsafe {
        SetStdHandle(STD_OUTPUT_HANDLE, out.into_raw_handle());
        SetStdHandle(STD_ERROR_HANDLE, err.into_raw_handle());
    }
    println!("[launch] log: {}", path.display());
    true
}




/// Environment of an x64 Visual Studio developer prompt (vcvars64.bat via vswhere).
pub(crate) fn msvc_env() -> Result<HashMap<String, String>, Box<dyn Error>> {
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = Path::new(&pf86).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let o = crate::runtimes::command(&vswhere)
        .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .output()
        .map_err(|e| format!("vswhere ({}): {e}; install Visual Studio Build Tools with the x64 C++ tools", vswhere.display()))?;
    let root = String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string();
    let vcvars = Path::new(&root).join(r"VC\Auxiliary\Build\vcvars64.bat");
    if root.is_empty() || !vcvars.is_file() {
        return Err("no Visual Studio install with the x64 C++ tools (vcvars64.bat) found".into());
    }
    // A script file sidesteps cmd /c quoting of the space-laden vcvars path.
    let script = std::env::temp_dir().join(format!("i95_vcvars_{}.cmd", std::process::id()));
    fs::write(&script, format!("@call \"{}\" >nul\r\n@set\r\n", vcvars.display()))?;
    let o = crate::runtimes::command("cmd").arg("/c").arg(&script).output();
    let _ = fs::remove_file(&script);
    let o = o?;
    let env: HashMap<_, _> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
        .collect();
    if !env.keys().any(|k| k.eq_ignore_ascii_case("LIB")) {
        return Err(format!("{} did not set up an x64 environment", vcvars.display()).into());
    }
    Ok(env)
}




fn check(cmd: &mut Command, what: &str) -> Result<(), Box<dyn Error>> {
    let s = cmd.status().map_err(|e| format!("{what}: {e}"))?;
    if s.success() { Ok(()) } else { Err(format!("{what} failed ({s})").into()) }
}




/// TuxBox's providers left in the game folder by an earlier TuxBox run: the
/// other runtimes load the game's own DLLs from there, so they got TuxBox's
/// XboxBvhBuilder.dll, d3d12_xs.dll and the rest instead (every VIctory fork
/// then stopped at the intro on device slot 0x330). Put the originals back.
pub(crate) fn unstage_for_others(game: &Path) {
    if game.join(STAGED).is_file() {
        println!("[launch] TuxBox's DLLs were still in the game folder: putting the game's own back");
        if let Err(e) = restore(game) {
            println!("[launch] could not put the game's DLLs back: {e}");
        }
    }
}

fn restore(game: &Path) -> Result<(), Box<dyn Error>> {
    let list = fs::read_to_string(game.join(STAGED)).map_err(|_| format!("nothing staged in {}", game.display()))?;
    let backup = game.join(BACKUP);
    let (mut removed, mut put_back) = (0, 0);
    // Lines whose DLL could not be removed (locked by a closing game or a
    // pipeline child) stay listed, so the next restore tries again.
    let mut left = Vec::new();
    for line in list.lines().filter(|l| !l.is_empty()) {
        let name = line.split('\t').next().unwrap_or(line);
        let path = game.join(name);
        if fs::remove_file(&path).is_ok() {
            removed += 1;
        } else if path.exists() {
            println!("[launch] {name} is in use; it stays listed and is removed next time");
            left.push(line);
            continue;
        }
        // The newest backup: the highest `<name>.N`, else `<name>`.
        // Gaps in the numbers (a .1 removed by hand) don't hide the later ones.
        let newest = (1..=64).map(|i| backup.join(format!("{name}.{i}"))).filter(|p| p.exists()).last().unwrap_or_else(|| backup.join(name));
        if fs::rename(&newest, game.join(name)).is_ok() {
            put_back += 1;
        }
    }
    if left.is_empty() {
        fs::remove_file(game.join(STAGED))?;
        let _ = fs::remove_dir(&backup);
    } else {
        fs::write(game.join(STAGED), left.join("\n") + "\n")?;
    }
    println!("[launch] removed {removed} providers, restored {put_back} original files");
    Ok(())
}



/// `--summary LOG`: the end-of-run report of a log written earlier (or cut off).
fn print_summary(log: &Path) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let (game_text, cdb_text) = text.split_once("\n---- cdb ----\n").unwrap_or((&text, ""));
    // A killed launcher never appended the cdb log; read it from beside the game log.
    let side = if cdb_text.is_empty() {
        fs::read(log.with_extension("cdb.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    } else {
        String::new()
    };
    let cdb_text = if cdb_text.is_empty() { side.as_str() } else { cdb_text };
    for l in debug_report(cdb_text) {
        println!("[launch:debug] {l}");
    }
    println!("{}", run_summary(game_text, cdb_exit_code(cdb_text)));
    for l in hot_lines(game_text) {
        println!("[launch] {l}");
    }
    Ok(())
}

/// The last heartbeat's "hot thread ..." lines (where the busiest threads
/// execute), with each provider "module+0xRVA" named from the link map
/// written beside the provider DLL.
fn hot_lines(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let last = lines.iter().rposition(|l| l.contains("hot thread ")).unwrap_or(usize::MAX);
    let first = if last == usize::MAX { usize::MAX } else { lines[..last].iter().rposition(|l| !l.contains("hot thread ")).map_or(0, |i| i + 1) };
    let out = provider_out();
    let mut maps: HashMap<String, Option<Vec<(u64, String)>>> = HashMap::new();
    // Crash records and hang stacks (every one) and the last heartbeat's hot threads.
    let picked: Vec<(&str, &str)> = lines.iter().enumerate()
        .filter_map(|(i, l)| ["crash record: ", "hang: "].iter().find_map(|k| l.split_once(k).map(|(_, r)| (*k, r)))
            .or_else(|| (i >= first && i <= last).then(|| l.split_once("hot thread ").map(|(_, r)| ("hot thread ", r))).flatten()))
        .collect();
    picked.into_iter().map(|(kind, rest)| {
        let named: Vec<String> = rest.split(' ').map(|word| {
            let core = word.trim_end_matches([',', ';']);
            let tail = &word[core.len()..];
            let Some((module, rva)) = core.split_once("+0x") else { return word.to_owned() };
            let Ok(rva) = u64::from_str_radix(rva, 16) else { return word.to_owned() };
            let symbols = maps.entry(module.to_owned()).or_insert_with(|| map_symbols(&out.join(format!("{module}.map"))));
            match symbols.as_ref().and_then(|v| v[..v.partition_point(|e| e.0 <= rva)].last()) {
                Some((start, name)) if rva - start < 0x10000 => format!("{module}!{name}{tail}"),
                _ => word.to_owned(),
            }
        }).collect();
        format!("{kind}{}", named.join(" "))
    }).collect()
}

/// (RVA, name) of every symbol in an MSVC link map, by address.
fn map_symbols(map: &Path) -> Option<Vec<(u64, String)>> {
    let text = String::from_utf8_lossy(&fs::read(map).ok()?).into_owned();
    let base = text.lines().find_map(|l| l.trim().strip_prefix("Preferred load address is "))
        .and_then(|h| u64::from_str_radix(h.trim(), 16).ok())?;
    let mut symbols: Vec<(u64, String)> = text.lines().filter_map(|l| {
        let mut fields = l.split_whitespace();
        let (place, name, address) = (fields.next()?, fields.next()?, fields.next()?);
        if place.len() != 13 || place.as_bytes()[4] != b':' || address.len() != 16 {
            return None;
        }
        Some((u64::from_str_radix(address, 16).ok()?.checked_sub(base)?, demangle(name)))
    }).collect();
    symbols.sort();
    Some(symbols)
}

/// Rust's legacy symbol names ("_ZN4core3ptr4read17h0123456789abcdefE") as paths.
fn demangle(name: &str) -> String {
    let Some(mut rest) = name.strip_prefix("_ZN").and_then(|r| r.strip_suffix('E')) else { return name.to_owned() };
    let mut parts = Vec::new();
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let Ok(len) = rest[..digits].parse::<usize>() else { return name.to_owned() };
        let Some(part) = rest.get(digits..digits + len) else { return name.to_owned() };
        rest = &rest[digits + len..];
        // the trailing hash segment
        if rest.is_empty() && len == 17 && part.starts_with('h') {
            break;
        }
        let mut part = part.to_owned();
        for (from, to) in [("$LT$", "<"), ("$GT$", ">"), ("$u20$", " "), ("$RF$", "&"), ("$BP$", "*"), ("$C$", ","),
            ("$LP$", "("), ("$RP$", ")"), ("$u7b$", "{"), ("$u7d$", "}"), ("$u5b$", "["), ("$u5d$", "]"), ("..", "::")] {
            part = part.replace(from, to);
        }
        parts.push(part.trim_start_matches('_').to_owned());
    }
    parts.join("::").replace(' ', "")
}

/// The debuggee's exit code from cdb's "Exit process 0:pid, code X" event.
fn cdb_exit_code(cdb: &str) -> Option<i32> {
    let line = cdb.lines().rev().find(|l| l.contains("Exit process") && l.contains(", code "))?;
    let hex = line.rsplit(", code ").next()?.split_whitespace().next()?;
    u32::from_str_radix(hex, 16).ok().map(|c| c as i32)
}

/// The lines of a cdb log worth printing: the last fault dump (or, failing that,
/// the last NtTerminateProcess stack), the exit event and the first-chance codes.
fn debug_report(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    // Headers are .echo output, so they start the line (the command echoes start "0:000>").
    let block = |marker: &str| -> Option<&[&str]> {
        let start = lines.iter().rposition(|l| l.starts_with(marker))?;
        let sub = |l: &&str| l.starts_with("==== code at rip") || l.starts_with("==== stack");
        let end = lines[start + 1..].iter().position(|l| l.starts_with("====") && !sub(l)).map_or(lines.len(), |i| start + 1 + i);
        Some(&lines[start..end.min(start + 80)])
    };
    let mut out: Vec<&str> = Vec::new();
    let mut codes: Vec<&str> = lines.iter().copied().filter(|l| l.contains("- code ") && l.contains("chance")).collect();
    codes.dedup();
    out.extend(codes.into_iter().rev().take(6).rev());
    if let Some(b) = block("==== FAULT ====").or_else(|| block("==== NtTerminateProcess ====")) {
        out.extend_from_slice(b);
    }
    out.extend(lines.iter().copied().filter(|l| l.starts_with("Last event:") && l.contains("Exit process")).take(1));
    out
}

/// One line from this run's game log: exit code, how far it got, first fatal line
/// and the counts of the diagnostics that say what broke.
fn run_summary(text: &str, code: Option<i32>) -> String {
    // Rate-limited lines carry "(N so far)": the largest N is the true count.
    let count = |needle: &str| {
        let hits: Vec<&str> = text.lines().filter(|l| l.contains(needle)).collect();
        hits.iter().filter_map(|l| l.rsplit_once(" so far)")?.0.rsplit('(').next()?.trim().parse::<usize>().ok()).max().unwrap_or(0).max(hits.len())
    };
    let presents = text.lines().filter_map(|l| l.split("completed PresentX #").nth(1))
        .filter_map(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u64>().ok()).max().unwrap_or(0);
    let lits: Vec<&str> = text.lines().filter_map(|l| l.split(" lit=").nth(1)?.split(' ').next()).collect();
    let fatal = text.lines().find(|l| {
        let l = l.to_ascii_lowercase();
        ["panicked", "presentx failed", "device removed", "0x887a0005", "0x887a0006", "fatal", "access violation", "stack overflow"].iter().any(|k| l.contains(k))
    });
    // Heartbeat: "completed PresentX #N (x fps)" or "(x fps; ms/frame: record a, close b, ...)".
    let beat = text.lines().rev().find_map(|l| l.split("completed PresentX #").nth(1)?.split_once(" (").map(|(_, r)| r.trim_end().strip_suffix(')').unwrap_or(r.trim_end()).to_owned()));
    let (beat, top) = match beat.as_deref().map(|b| b.split_once("; top sites ms/frame: ").unwrap_or((b, ""))) {
        Some((b, t)) => (Some(b.to_owned()), t.to_owned()),
        None => (None, String::new()),
    };
    let (fps, split) = match beat.as_deref().map(|b| b.split_once("; ms/frame: ").unwrap_or((b, ""))) {
        Some((f, s)) => (f.trim_end_matches(" fps").to_owned(), s.replace(", ", ",").replace(" (worker)", "").replace(' ', "-")),
        None => ("-".into(), String::new()),
    };
    let fps = if split.is_empty() { fps } else { format!("{fps} ms/frame={split}") };
    let fps = if top.is_empty() { fps } else { format!("{fps} top-record=[{top}]") };
    // "frame time X ms: gpu latency Y ms (...); cpu ms/frame: ..." from the heartbeat.
    let frame = text.lines().rev().find_map(|l| l.split_once("frame time ").filter(|(_, r)| r.contains("gpu latency")).map(|(_, r)| r.trim().to_owned()));
    let fps = match frame { Some(f) => format!("{fps} frame=[{f}]"), None => fps };
    let exit = code.map(|c| format!("0x{:08x}{}", c as u32, ntstatus(c as u32))).unwrap_or_else(|| "none".into());
    format!(
        "[launch] summary: exit={exit} presents={presents} fps={fps} lit={}x last={} close-failed={} rebuilt={} dropped-batches={} unresolved-desc={} presentx-failed={} \
refused-calls={} graphics-only-drops={} barrier-rewrites={} slot131-cache-barriers={} null-root-views={} barriers-fitted={} probe-rejects={} cannot-record={} unbalanced-closes={} first-fatal={}",
        lits.len(), lits.last().unwrap_or(&"-"), count("host list Close failed"), count("rebuilt host list"),
        count("dropped a command-list batch"), count("unresolved inline descriptor"), count("PresentX failed"),
        count("dropped one refused recording call"), count("dropped a graphics-only call"),
        count("recorded as") - count("list slot 131 recorded as cache barrier"),
        count("list slot 131 recorded as cache barrier"), count("root view at uncommitted title address"), count("fitted to host"), count("barrier probe: host Close"),
        count("command list cannot record"), count("closing a list with"),
        fatal.map(|l| format!("{:?}", l.trim())).unwrap_or_else(|| "none".into())
    )
}







fn ntstatus(c: u32) -> &'static str {
    match c {
        0xc0000005 => ", access violation",
        0xc0000409 => ", fail-fast / stack buffer overrun",
        0xc0000135 => ", DLL not found",
        0xc0000139 => ", entry point (import) not found",
        0xc000007b => ", bad DLL image",
        0xc0000142 => ", DLL init failed",
        0xc000001d => ", illegal instruction",
        0x80000003 => ", breakpoint",
        _ => "",
    }
}

/// Where a launcher panic is written: the --log file, else
/// %LOCALAPPDATA%\i95\logs\launcher-panic.log.
static PANIC_LOG: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// A panic anywhere in the launcher (any thread) is appended to the log with
/// its backtrace and shown in an error box, then the process exits, which
/// ends every child through the job below.
fn panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        // A closed stdout (`i95 --list x | head -1`) is the reader leaving, not a fault: exit quietly, no box.
        if info.to_string().contains("failed printing to stdout") {
            std::process::exit(0);
        }
        let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
        let text = format!("[launch] i95 panicked on thread {thread}: {info}\n{}", std::backtrace::Backtrace::force_capture());
        eprintln!("{text}");
        let path = PANIC_LOG.lock().ok().and_then(|p| p.clone()).unwrap_or_else(|| runtimes::pack_dir().join("logs/launcher-panic.log"));
        if let Some(d) = path.parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "{text}");
        }
        splash::close();
        runtimes::fail_box(&format!("i95 stopped on an internal error (thread {thread}):\n{info}\n\nWritten to {}", path.display()));
        std::process::exit(101);
    }));
}

/// Puts the launcher in a job that Windows ends when its last handle closes
/// (the launcher exiting, crashing or being killed), so every child it
/// starts (builds, warms, the game) ends with it instead of running on
/// orphaned. Children join the job when they start. I95_JOB=0: off.
fn job_self() {
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if std::env::var("I95_JOB").as_deref() == Ok("0") {
        return;
    }
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        // BREAKAWAY_OK: the restart after a self-update leaves the job, or the
        // old i95's exit (the job's last handle) would kill the new one.
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        if SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32) != 0 {
            AssignProcessToJobObject(job, GetCurrentProcess());
        }
    }
}

/// Points stdin, stdout and stderr at the attached console.
fn console_std_handles() {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetStdHandle(which: u32, h: *mut std::ffi::c_void) -> i32;
    }
    for (which, name) in [(-10i32 as u32, "CONIN$"), (-11i32 as u32, "CONOUT$"), (-12i32 as u32, "CONOUT$")] {
        if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(name) {
            // SAFETY: the handle is ours and stays open for the process.
            unsafe { SetStdHandle(which, f.into_raw_handle()) };
        }
    }
}

/// Points stdin, stdout and stderr at NUL (no console).
fn null_std_handles() {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetStdHandle(which: u32, h: *mut std::ffi::c_void) -> i32;
    }
    for which in [-10i32 as u32, -11i32 as u32, -12i32 as u32] {
        if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open("NUL") {
            // SAFETY: the handle is ours and stays open for the process.
            unsafe { SetStdHandle(which, f.into_raw_handle()) };
        }
    }
}

/// Explorer hands a shortcut-started process the PATH it had at logon, so
/// tools installed since (cargo, py, python, dotnet) are missing. The live
/// machine and user Path from the registry are appended at startup.
fn refresh_path() {
    let read = |key: &str| {
        crate::runtimes::command("reg").args(["query", key, "/v", "Path"]).output().ok().and_then(|o| {
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            out.lines().find_map(|l| {
                let l = l.trim_start();
                let rest = l.strip_prefix("Path").or_else(|| l.strip_prefix("PATH"))?.trim_start();
                let rest = rest.strip_prefix("REG_EXPAND_SZ").or_else(|| rest.strip_prefix("REG_SZ"))?;
                Some(rest.trim().to_owned())
            })
        })
    };
    let expand = |s: &str| {
        let mut out = String::new();
        let mut parts = s.split('%');
        out.push_str(parts.next().unwrap_or(""));
        let mut var = true;
        for p in parts {
            if var {
                match std::env::var(p) {
                    Ok(v) if !p.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(p);
                        out.push('%');
                    }
                }
            } else {
                out.push_str(p);
            }
            var = !var;
        }
        out
    };
    let mut dirs: Vec<std::path::PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let before = dirs.len();
    for key in [r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", r"HKCU\Environment"] {
        for d in read(key).map(|v| expand(&v)).unwrap_or_default().split(';').filter(|d| !d.trim().is_empty()) {
            let d = std::path::PathBuf::from(d.trim());
            if !dirs.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(d.as_os_str())) {
                dirs.push(d);
            }
        }
    }
    if dirs.len() > before {
        if let Ok(joined) = std::env::join_paths(dirs) {
            // SAFETY: at startup, before any thread is started.
            unsafe { std::env::set_var("PATH", joined) };
        }
    }
}

fn main() {
    panic_hook();
    refresh_path();
    job_self();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // I95_FEED=1 starts the feed before setup and building, so the loader shows on it too.
    if i95_feed::enabled() {
        i95_feed::start(i95_feed::Settings::from_env());
    }
    let result = run(&args);
    splash::close();
    // -O0 DXIL still queued is recompiled at -O1 between runs.
    dxil_upgrade::spawn_drainer();
    if let Err(e) = result {
        eprintln!("i95: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod loader_names {
    use super::*;

    #[test]
    fn reads_a_system_dll_s_imports() {
        let k = Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\kernel32.dll");
        let names = pe_imports(&k).expect("kernel32 import table");
        assert!(!names.is_empty());
        assert!(is_x64_dll(&k));
    }

    #[test]
    fn a_broken_dll_is_named() {
        let dir = std::env::temp_dir().join("i95_loader_names");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("broken.dll"), b"MZ not a PE").unwrap();
        assert!(pe_imports(&dir.join("broken.dll")).is_none());
        assert!(!is_x64_dll(&dir.join("broken.dll")));
        let _ = fs::remove_dir_all(&dir);
    }
}
