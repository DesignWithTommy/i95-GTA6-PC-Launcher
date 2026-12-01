# Tags the commits digest.py collected, so only the ones worth reading get read.
# Tags: fps, memory, stability, shaders (from the subject and the diff's touched paths); else "other".
# A commit is read in full when its repo is an NVIDIA one (shipped gpu = "NVIDIA", or nvidia/rtx/dlss
# in its WATCHLIST.md name or description) and it has a gain tag. Writes <dir>/read.tsv and <dir>/rest.tsv.
#   python -I scripts/digest-triage.py <digest-dir>
import re, sys, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
d = pathlib.Path(sys.argv[1])
TAGS = {
    "fps": r"fps|perf|faster|speed|latency|frame ?time|stutter|hitch|throughput|parallel|thread|batch|async|dlss|fsr|frame ?gen|upscal",
    "memory": r"memory|vram|\bram\b|heap|leak|oom|budget|evict|pool|working set|commit|residen|alloc",
    "stability": r"crash|hang|freeze|deadlock|tdr|device.?(removed|lost)|race|fault|watchdog|null|panic|black screen",
    "shaders": r"shader|pso|pipeline|dxil|hlsl|spir|cache|translat",
}
SKIP_PATHS = re.compile(r"(^|/)(readme|changelog|license|docs?/|\.github/|assets?/|.*\.(md|txt|png|jpg|svg|json|yml))", re.I)

nvidia = set()
for toml in (root / "vendor").glob("*/I95.toml"):
    t = toml.read_text(encoding="utf-8", errors="ignore")
    m = re.search(r'^upstream\s*=\s*"https://github\.com/([^"/]+/[^"/]+?)(?:\.git)?"', t, re.M)
    if m and re.search(r'^gpu\s*=\s*"NVIDIA"', t, re.M):
        nvidia.add(m[1].lower())
for m in re.finditer(r"\| \[([^\]]+)\]\([^)]*\) \| \d+ \| [0-9-]+ \| (.*) \|", (root / "WATCHLIST.md").read_text(encoding="utf-8")):
    if re.search(r"nvidia|rtx|dlss|cuda|geforce", m[1] + " " + m[2], re.I):
        nvidia.add(m[1].lower())

read, rest = [], []
lines = (d / "index.tsv").read_text(encoding="utf-8").splitlines()[1:]
for l in lines:
    if not l.strip():
        continue
    repo, kind, sha, date, author, subject = (l.split("\t") + [""] * 6)[:6]
    diff = d / repo.replace("/", "__") / f"{sha[:12]}.diff"
    text = diff.read_text(encoding="utf-8", errors="ignore") if diff.exists() else ""
    paths = re.findall(r"^diff --git a/(\S+)", text, re.M)
    code = [p for p in paths if not SKIP_PATHS.search(p)]
    hay = subject + " " + " ".join(code)
    tags = [t for t, rx in TAGS.items() if re.search(rx, hay, re.I)] if code or not paths else []
    row = "\t".join([repo, kind, sha, date, ",".join(tags) or "other", subject, str(len(code))])
    (read if repo.lower() in nvidia and tags else rest).append(row)
hdr = "repo\tkind\tsha\tdate\ttags\tsubject\tcode_files\n"
(d / "read.tsv").write_text(hdr + "\n".join(read) + "\n", encoding="utf-8")
(d / "rest.tsv").write_text(hdr + "\n".join(rest) + "\n", encoding="utf-8")
print(f"triage: {len(lines)} commits; {len(read)} NVIDIA gain commits to read in {len({r.split(chr(9))[0] for r in read})} repos; {len(rest)} listed only")
