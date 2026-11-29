//! Runtime shader worker: compiles the Xbox shader programs the running title
//! asks for, the Windows counterpart of TuxBox's `project_tuxbox/runtime_shaders.py`.
//!
//! d3d12_xs (env `TUXBOX_SHADER_SESSION=run-…`) publishes requests by renaming
//! them into `%TEMP%\tuxbox_shader_cache\<session>\requests`:
//!   `<sha256>.dxbc`, `<sha256>_rtN.stencil` (files) and
//!   `<producer>_<pixel>_<order>.link` (dir: producer.dxbc, pixel.dxbc, pixel.cso).
//! The worker answers with `<key>.cso` (DXIL) or `<key>.failed` in the session dir.
//! Translations: vendored `tools/shader-compiler` (xshader: Xbox ISA -> HLSL),
//! then the Windows SDK `dxc` (signed by its `dxil.dll`). Results persist in
//! `tuxbox_shader_cache\runtime\<toolchain fingerprint>`, which d3d12_xs also
//! reads directly via the session's `compiler-id`.
//! Under Sandboxie the session lives in the box's copy of %TEMP% (where the
//! boxed title writes); the persistent cache stays in the real %TEMP%, which
//! the box reads through.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::fs;




/// Whether the explicit prewarm compiles cached -O0 DXIL (`.o0`) again at -O1
/// instead of reusing it: opt-in, I95_PREWARM_UPGRADE_O0=1. On by
/// default it made the 6f69363 prewarm recompile ~2000 `.o0` entries of
/// unchanged HLSL (1.5/s), and the -O1 passes that ran past 120 s stored -O0
/// again, so every prewarm repeated them. The -O0 DXIL is reused and the
/// background upgrade queue (dxil_upgrade.rs, 900 s at idle priority) makes it -O1.
/// xshader TB_DENORM_FTZ marker: the program wants `-denorm ftz`.
/// `-denorm` needs shader model 6.2 or later; an older profile keeps the software flushes'
/// absence unflushed, so xshader only marks programs it compiles at 6.2+ (and this checks).
pub(crate) fn denorm_ftz_marked(hlsl: &Path, target: &str) -> bool {
    target.rsplit('_').next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| m >= 2)
        && fs::read(hlsl).is_ok_and(|b| b.windows(16).any(|w| w == b"// tb:denorm-ftz"))
}

















fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256(data)
}

fn sha256(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// Windows SDK dxc.exe beside its dxil.dll (needed to sign DXIL for native D3D12).
pub fn find_dxc() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DXC").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let kits = Path::new(&std::env::var("ProgramFiles(x86)").ok()?).join(r"Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    versions.sort();
    versions.into_iter().rev().map(|v| v.join(r"x64\dxc.exe"))
        .find(|p| p.is_file() && p.with_file_name("dxil.dll").is_file())
}

pub fn has_dxil_container(data: &[u8]) -> bool {
    let u32_at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if data.len() < 32 || &data[..4] != b"DXBC" {
        return false;
    }
    let (Some(size), Some(count)) = (u32_at(24), u32_at(28)) else { return false };
    let toc_end = 32 + count * 4;
    if count == 0 || !(toc_end <= size && size <= data.len()) {
        return false;
    }
    let mut found = false;
    for i in 0..count {
        let Some(offset) = u32_at(32 + i * 4) else { return false };
        if offset < toc_end || offset + 8 > size {
            return false;
        }
        let Some(length) = u32_at(offset + 4) else { return false };
        if offset + 8 + length > size {
            return false;
        }
        found |= &data[offset..offset + 4] == b"DXIL";
    }
    found
}









thread_local! {
    /// The HLSL size of the program this thread's compile sent to dxc.
    static LAST_HLSL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}






thread_local! {
    static PREWARM_KEY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}















thread_local! {
    /// The knobs of the ladder step under way (none: the normal path).
    static LADDER_STEP: std::cell::Cell<Option<&'static [(&'static str, &'static str)]>> = const { std::cell::Cell::new(None) };
}






























