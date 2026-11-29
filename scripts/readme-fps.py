"""Reads every vendored runtime's README on GitHub for fps figures and prints
the ones that are new since the last check (readme-fps.json keeps the last
seen lines). Run hourly by the update loop; it never edits the rankings.

    python -I scripts/readme-fps.py          # print new fps lines, save the snapshot
    python -I scripts/readme-fps.py --dry    # print only
"""
import base64, json, pathlib, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

root = pathlib.Path(__file__).resolve().parent.parent
sys.stdout.reconfigure(encoding="utf-8")  # README lines carry arrows and dashes
state = root / "readme-fps.json"
NUM = r"\d{1,3}(?:[.,]\d+)?(?:\s*(?:-|–|→|to)\s*\d{1,3}(?:[.,]\d+)?)?"
# "20 fps", "21.7–22.8 base FPS", "20.0 rendered a second", "FPS **19.8**", "fps `16–17`".
FPS = re.compile(rf"\b{NUM}\W{{0,3}}(?:(?:rendered|base|native|average|median|mean|presented|real)\W{{1,3}}){{0,2}}(?:fps|frames? (?:a|per) second|a second)\b"
                 rf"|\b(?:fps|frame rate)\W{{0,6}}{NUM}\b(?!\s*(?:ms|%|gb|mb|x\b))", re.I)
HEAD = re.compile(r"fps|frame rate", re.I)  # a table header naming a frame-rate column


def upstream(d):
    t = (d / "I95.toml").read_text(encoding="utf-8") if (d / "I95.toml").exists() else ""
    m = re.search(r'^upstream = "https://github\.com/([^/"]+/[^/"#]+)', t, re.M)
    return m.group(1).removesuffix(".git") if m else None


def fps_lines(repo):
    o = subprocess.run(["gh", "api", f"repos/{repo}/readme", "-q", ".content"], capture_output=True, text=True)
    if o.returncode:
        print(f"readme-fps: {repo} README not read, kept its last lines", file=sys.stderr)
        return None
    text = base64.b64decode(o.stdout).decode("utf-8", "replace")
    out = []
    head = False  # inside a table whose header names a frame-rate column
    for line in text.splitlines():
        if not line.lstrip().startswith("|"):
            head = False
        elif re.fullmatch(r"[\s|:-]+", line):
            continue
        elif not head and HEAD.search(line) and not re.search(r"\d", line):
            head = True
            continue
        if FPS.search(line) or (head and re.search(r"\d", line)):
            line = re.sub(r"\s+", " ", re.sub(r"<[^>]+>|[*_`]", "", line)).strip(" |-")
            # Long lines keep the part around the first frame rate, not just their opening.
            m = FPS.search(line) or re.search(r"\d", line)
            if m and len(line) > 240:
                start = max(0, m.start() - 120)
                line = ("…" if start else "") + line[start:start + 240]
            if line and line not in out:
                out.append(line[:241])
    return out


runtimes = [(d.name, upstream(d)) for d in sorted((root / "vendor").iterdir()) if d.is_dir()]
runtimes = [(n, r) for n, r in runtimes if r and not r.startswith("DesignWithTommy/")]
with ThreadPoolExecutor(8) as ex:
    found = dict(zip([n for n, _ in runtimes], ex.map(lambda nr: fps_lines(nr[1]), runtimes)))
old = json.loads(state.read_text(encoding="utf-8")) if state.exists() else {}
first = not old
new = {}
for n, lines in found.items():
    if lines is None:
        new[n] = old.get(n, [])
        continue
    new[n] = lines
    if not first:
        for l in lines:
            if l not in old.get(n, []):
                print(f"{n}: {l}")
if "--dry" not in sys.argv:
    state.write_text(json.dumps(new, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
if first:
    print(f"readme-fps: first snapshot, {sum(map(len, new.values()))} fps lines from {len(new)} READMEs")
