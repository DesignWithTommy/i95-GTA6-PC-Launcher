//! Build tools a runtime needs (Rust, Visual Studio Build Tools' x64 C++, .NET
//! SDK, Python), installed with winget after the person's yes in the picker.
//! The picker's Install... button gets a `i95:winget:<id>` page for each;
//! without winget, the tool's own download page opens instead.

use std::path::{Path, PathBuf};

pub const RUST: &str = "i95:winget:Rustlang.Rustup";
pub const MSVC: &str = "i95:winget:Microsoft.VisualStudio.2022.BuildTools";
pub const PYTHON: &str = "i95:winget:Python.Python.3.12";
pub const DOTNET8: &str = "i95:winget:Microsoft.DotNet.SDK.8";
pub const DOTNET9: &str = "i95:winget:Microsoft.DotNet.SDK.9";
pub const DOTNET10: &str = "i95:winget:Microsoft.DotNet.SDK.10";

/// The winget id behind a picker page, if it is one.
pub fn winget_id(page: &str) -> Option<&str> {
    page.strip_prefix("i95:winget:")
}

/// The tool's name for a person and its download page (the fallback).
pub fn describe(id: &str) -> (&'static str, &'static str) {
    match id {
        "Rustlang.Rustup" => ("Rust (rustup)", "https://rustup.rs/"),
        "Microsoft.VisualStudio.2022.BuildTools" => ("Visual Studio Build Tools with the x64 C++ tools (several GB)", "https://visualstudio.microsoft.com/visual-cpp-build-tools/"),
        "Python.Python.3.12" => ("Python 3.12", "https://www.python.org/downloads/windows/"),
        "Microsoft.DotNet.SDK.8" => (".NET SDK 8", "https://dotnet.microsoft.com/download/dotnet/8.0"),
        "Microsoft.DotNet.SDK.9" => (".NET SDK 9", "https://dotnet.microsoft.com/download/dotnet/9.0"),
        _ => (".NET SDK 10", "https://dotnet.microsoft.com/download/dotnet/10.0"),
    }
}

pub fn has_winget() -> bool {
    crate::runtimes::command("winget").arg("--version").output().is_ok_and(|o| o.status.success())
}

static MSVC_FOUND: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

/// Visual Studio (or its Build Tools) with the x64 C++ tools, as vswhere sees
/// it. Asked once (the picker checks every row); `install` asks again.
pub fn has_msvc() -> bool {
    let mut g = MSVC_FOUND.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(ask_vswhere)
}

fn ask_vswhere() -> bool {
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = Path::new(&pf86).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    crate::runtimes::command(&vswhere)
        .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .output()
        .is_ok_and(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

/// Installs one winget package; Build Tools with the C++ workload. Windows
/// asks the person to allow each installer.
pub fn install(id: &str) -> Result<(), String> {
    let mut c = crate::runtimes::command("winget");
    c.args(["install", "--exact", "--id", id, "--source", "winget", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
    if id == "Microsoft.VisualStudio.2022.BuildTools" {
        c.args(["--override", "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"]);
    }
    let o = c.output().map_err(|e| format!("winget: {e}"))?;
    // 0x8A15002B: already installed, nothing newer.
    *MSVC_FOUND.lock().unwrap_or_else(|e| e.into_inner()) = None;
    // 0x8A150061: already installed (newer winget).
    if o.status.success() || matches!(o.status.code().map(|c| c as u32), Some(0x8A15002B | 0x8A150061)) {
        // The installer wrote PATH to the registry; this process still has the old one.
        refresh_path();
        crate::runtimes::forget_python();
        if id == "Rustlang.Rustup" {
            add_to_path(home_cargo_bin());
            let _ = crate::runtimes::command("rustup").args(["default", "stable-x86_64-pc-windows-msvc"]).output();
        }
        // Build Tools (or Visual Studio) already there without the C++ tools: winget
        // leaves an installed product alone, so add the tools with its own installer.
        if id == "Microsoft.VisualStudio.2022.BuildTools" && !ask_vswhere() {
            add_cpp_tools()?;
        }
        return Ok(());
    }
    let out = String::from_utf8_lossy(&o.stdout);
    let last = out.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    Err(format!("winget install {id} failed ({}): {last}", o.status))
}

/// Adds the x64 C++ tools to the newest Visual Studio or Build Tools install.
fn add_cpp_tools() -> Result<(), String> {
    let installer = Path::new(&std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into())).join(r"Microsoft Visual Studio\Installer");
    let o = crate::runtimes::command(installer.join("vswhere.exe")).args(["-latest", "-products", "*", "-property", "installationPath"]).output().map_err(|e| format!("vswhere: {e}"))?;
    let at = String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_owned();
    if at.is_empty() {
        return Err("Visual Studio Build Tools did not install; install it with the C++ tools from its page".into());
    }
    let s = crate::runtimes::command(installer.join("setup.exe"))
        .args(["modify", "--installPath", &at, "--add", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "--add", "Microsoft.VisualStudio.Component.Windows11SDK.22621", "--includeRecommended", "--passive", "--norestart"])
        .status().map_err(|e| format!("Visual Studio Installer: {e}"))?;
    *MSVC_FOUND.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if ask_vswhere() { Ok(()) } else { Err(format!("adding the C++ tools to {at} failed ({s})")) }
}

/// Appends PATH entries from the registry (machine, then user) that this
/// process does not have yet, so a tool installed now is found without a restart.
fn refresh_path() {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let machine = reg_path(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment");
    let user = reg_path(HKEY_CURRENT_USER, "Environment");
    for d in std::env::split_paths(&machine.unwrap_or_default()).chain(std::env::split_paths(&user.unwrap_or_default())) {
        if !d.as_os_str().is_empty() {
            add_to_path(d);
        }
    }
}

/// A key's Path value, %VARS% expanded.
fn reg_path(root: windows_sys::Win32::System::Registry::HKEY, key: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (k, v) = (wide(key), wide("Path"));
    let mut size = 0u32;
    // SAFETY: NUL-terminated names; a null buffer asks for the size.
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    if unsafe { RegGetValueW(root, k.as_ptr(), v.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) } != 0 {
        return None;
    }
    let mut buf = vec![0u16; size as usize / 2 + 1];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: a buffer of `size` bytes.
    if unsafe { RegGetValueW(root, k.as_ptr(), v.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) } != 0 {
        return None;
    }
    let n = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn home_cargo_bin() -> PathBuf {
    std::env::var_os("CARGO_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join(".cargo")))
        .unwrap_or_default()
        .join("bin")
}

/// A fresh install's folder for this process (its PATH was read at start).
fn add_to_path(dir: PathBuf) {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    if !dirs.contains(&dir) {
        dirs.push(dir);
        if let Ok(j) = std::env::join_paths(dirs) {
            // SAFETY: a single env write; readers take a fresh copy per spawn.
            unsafe { std::env::set_var("PATH", j) };
        }
    }
}

#[cfg(test)]
mod fuzz_tests {
    use super::*;
    #[test]
    fn never_panics() {
        crate::fuzz::check("winget_id", |s| { let _ = winget_id(s); let _ = describe(s); });
    }
}
