//! Test-only fuzzing: random and nasty text thrown at i95's parsers, which must
//! never panic (a panic in the picker or the run pump takes the launcher down).

/// Pieces that trip up text handling: multi-byte characters, quotes,
/// backslashes, TOML and JSON syntax, %VARS%, CRLF, numbers at the edges.
const PIECES: &[&str] = &[
    "", " ", "\t", "\n", "\r\n", "\r", "\"", "'", "\\", "\\\\", "=", "[", "]", "[env]", "#", "%", "%LOCALAPPDATA%", "%%", "%X",
    "é", "😀", "ß", "\u{200b}", "\u{feff}", "\0", "{", "}", ":", ",", ".", "-", "–", "→", "x", "a", "name", "fps", "FPS", "ms",
    "0", "1", "9", "00", "255", "256", "4294967295", "4294967296", "18446744073709551616", "-1", "1.5", "1e9", "NaN",
    "v", "v0.5.5", "0.5", "..", "\"tag_name\"", "\"tag_name\": \"", "\"browser_download_url\": \"", "| ", " |", "---",
    "of", "/", "x64", "1920x1080", "3840 x 2160", "frames", "[launch]", "[run]", "build = [", "exe = \"", "\"\"\"", "_ZN", "?",
    "C:\\Users\\X", "\\\\?\\", "../", "true", "false", "[[", "]]", "frame", "draws", "100%", "  ",
];

/// A small deterministic generator (xorshift), so a failure repeats.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// `n` inputs: joined pieces, raw random characters, and long runs.
pub fn inputs(n: usize, seed: u64) -> Vec<String> {
    let mut r = Rng::new(seed);
    let mut v: Vec<String> = PIECES.iter().map(|s| s.to_string()).collect();
    for i in 0..n {
        let len = r.below(if i % 50 == 0 { 400 } else { 24 });
        let mut s = String::new();
        for _ in 0..len {
            if r.below(4) == 0 {
                s.push(char::from_u32(r.below(0x3000) as u32).unwrap_or('?'));
            } else {
                s.push_str(PIECES[r.below(PIECES.len())]);
            }
        }
        v.push(s);
    }
    v
}

/// Runs `f` on every input; panics with the first input that made it panic.
pub fn check(name: &str, f: impl Fn(&str) + std::panic::RefUnwindSafe) {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut failed = None;
    for s in inputs(20_000, 0x9e37_79b9_7f4a_7c15 ^ name.len() as u64) {
        if std::panic::catch_unwind(|| f(&s)).is_err() {
            failed = Some(s);
            break;
        }
    }
    std::panic::set_hook(hook);
    if let Some(s) = failed {
        panic!("{name} panicked on {s:?}");
    }
}
