"""Keeps docs/CREDITS.md and the website (index.html) in step with vendor/ and STANDINGS.md.

Run by scripts/bump-upstreams.sh. Credits: adds any vendored runtime whose upstream
is not yet credited. Website: rewrites the standings from STANDINGS.md.
"""
import html, pathlib, re

root = pathlib.Path(__file__).resolve().parent.parent


def licence(d):
    p = d / "LICENSE"
    t = p.read_text(encoding="utf-8", errors="replace")[:3000] if p.exists() else ""
    if "GNU GENERAL PUBLIC LICENSE" in t.upper():
        v = "GPL-3.0" if "Version 3" in t else "GPL-2.0" if "Version 2" in t else "GPL"
        return v + ("-or-later" if "or (at your option) any later version" in t else "")
    for k, v in (("MIT License", "MIT"), ("Apache License", "Apache-2.0")):
        if k in t:
            return v
    return "its own licence (see vendor LICENSE)"


cr = root / "docs/CREDITS.md"
c = cr.read_text(encoding="utf-8")
add = []
for d in sorted((root / "vendor").iterdir()):
    t = d / "I95.toml"
    if not t.exists():
        continue
    m = re.search(r'^upstream = "https://github\.com/([^/"]+)/([^/"]+)', t.read_text(encoding="utf-8"), re.M)
    if not m or m.group(1) == "DesignWithTommy":
        continue
    owner, repo = m.groups()
    if f"github.com/{owner}/{repo}".lower() in c.lower():
        continue
    add.append(f"| `vendor/{d.name}` | [{repo}](https://github.com/{owner}/{repo}) | {owner} | {licence(d)} |")
if add:
    # New runtimes join the Vendored runtimes table, after its last row.
    ls = c.split("\n")
    last = max(i for i, l in enumerate(ls) if l.startswith("| `vendor/"))
    c = "\n".join(ls[:last + 1] + add + ls[last + 1:])
cr.write_text(c, encoding="utf-8", newline="\n")

ix = root / "docs/index.html"
h = ix.read_text(encoding="utf-8")


def md(t):
    t = html.escape(t.strip(), quote=False)
    t = re.sub(r"\[([^\]]+)\]\((https?://[^)\s]+)\)", r'<a href="\2" rel="noopener">\1</a>', t)
    t = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", t)
    t = re.sub(r"`([^`]+)`", r"<code>\1</code>", t)
    return t


def cells(l):
    return [c.strip() for c in l.strip().strip("|").split("|")]


lines = (root / "STANDINGS.md").read_text(encoding="utf-8").split("\n")
full = {}
for l in lines:
    m = re.match(r"^\| \[[^\]]+\]\((https://(?:github\.com|git\.gtahub\.st)/[^)]+?)/?\) \|", l)
    if m and not re.match(r"^\| \d+ \|", l):
        c = cells(l)
        if len(c) >= 4:
            full[m.group(1).lower()] = (c[1], c[2], c[3])
# Line and strategy tags per runtime (analysis.tsv, from ClaudeTheftAuto's docs/RUNTIMES.md).
ana = {}
ap = root / "analysis.tsv"
if ap.exists():
    for l in ap.read_text(encoding="utf-8").split("\n"):
        if l and not l.startswith("#"):
            p = (l.split("\t") + ["", ""])[:3]
            ana[p[0].strip().lower()] = (p[1].strip(), p[2].split())
TAGS = {
    "LOOP": ("Faster copy loop", "Cheaper per-frame syncing of the CPU shadow to the GPU: chunk hashes, dirty spans, fewer compares."),
    "INPLACE": ("Zero-copy", "The GPU reads the game's memory directly instead of a copy. The biggest gains, paid for in page faults and PCIe reads."),
    "CARDCMP": ("Compare on the GPU", "Changed data is found on the graphics card instead of the CPU. The best single change on record: 11 to about 22 fps."),
    "THREADS": ("More threads", "Translation and submission split across threads. Hides CPU latency without cutting the work."),
    "GPUCUT": ("Less GPU work", "Series S mode, lower render scale, DLSS or FSR, frame generation, ray tracing off. Helps once the copy loop is fixed."),
    "VRAMFIT": ("Fits small cards", "Mip caps, tiled levels and eviction to fit 8 GB of VRAM or less."),
    "RAMFIT": ("Fits 16 GB RAM", "Trimmed and capped memory shadows; most runtimes still use 20 to 30 GB and page on 16 GB."),
    "PICFIX": ("Picture fixes", "Lighting, UI, NaN and ray-miss fixes: correctness, not speed."),
    "SLOTS": ("Descriptor slots", "Bigger dynamic descriptor heaps, so NVIDIA cards stop silently dropping draws."),
    "OWN": ("Own engine", "Not a VIctory fork at heart: its own layer or engine."),
    "NOMESH": ("No mesh shaders", "Runs on cards without mesh shaders, such as the RX 580."),
}
rows = []
stats = {}
# The family lines, from each tracked runtime's line in analysis.tsv.
LINES = [
    ("cool_fox", "cool_fox / CGBJ", "Threaded translation, joined submissions, replay and compose on top of VIctory."),
    ("trustno1", "trustno1's VIctory-NVIDIA", "cool_fox with DLSS and comparing on the card; mostly NVIDIA tunes."),
    ("Vice-Tay", "Vice-Tay", "Forks of the tracker's leader, many of them for AMD."),
    ("fxceless", "fxceless victory-fork", "Zero-copy, tiled textures and texture write-back on top of VIctory."),
    ("own", "Own engines", "Written mostly from scratch; some borrow pieces from the lines above."),
]
families = {}


def family(line):
    l = line.lower()
    for k, _, _ in LINES:
        if l.startswith(k.lower()) or (k == "own" and l.startswith("ours")):
            return k
    return "other"

for l in lines:
    if not re.match(r"^\| \d+ \| [\d.]+ \| \[", l):
        continue
    c = cells(l)
    if len(c) < 6:
        continue
    r, sc, rt, gpu, rep, ours = c[:6]
    m = re.match(r"\[([^\]]+)\]\((https://(?:github\.com|git\.gtahub\.st)/[^)]+?)/?\)", rt)
    if not m:
        continue
    name, url = m.groups()
    fork, long, ours_long = full.get(url.lower(), ("", rep, ours))
    gk = "nvidia" if "nvidia" in gpu.lower() else "amd" if "amd" in gpu.lower() else "any"
    tested = "" if ours.strip() in ("—", "-", "") else " tested"
    key = url.lower().removeprefix("https://github.com/")
    line, tags = ana.get(key, ("", []))
    families.setdefault(family(line), []).append(name)
    for t in tags:
        st = stats.setdefault(t, [0, None, None])
        st[0] += 1
        if st[1] is None:
            st[1], st[2] = name, sc
    chips = "".join(f'<span class="tag" title="{html.escape(TAGS[t][1])}">{html.escape(TAGS[t][0])}</span>' for t in tags if t in TAGS)
    lineage = f'<p class="fork">Line: {html.escape(line)}</p>' if line else ""
    detail = (f'<p class="tags">{chips}</p>' if chips else "") + lineage + f'<p>{md(long)}</p>' + (f'<p class="ours"><b>On our RTX 4060:</b> {md(ours_long)}</p>' if tested else "") + (f'<p class="fork">Based on {md(fork)}</p>' if fork else "")
    rows.append(
        f'<details class="rt{tested}" data-gpu="{gk}" data-tags="{" ".join(tags)}" data-name="{html.escape(name.lower())}">'
        f'<summary><span class="rank">{r}</span><span class="name">{html.escape(name)}</span>'
        f'<span class="gpu">{md(gpu)}</span><span class="score">{sc}</span>'
        f'<span class="rep">{md(rep)}</span></summary>'
        f'<div class="more">{detail}<a class="src" href="{url}" rel="noopener">Source on GitHub &rarr;</a></div></details>')
block = "\n".join(rows)
h = re.sub(r"(<!--standings:start-->).*?(<!--standings:end-->)", lambda m: m.group(1) + "\n" + block + "\n" + m.group(2), h, count=1, flags=re.S)
cards = []
for t, (label, desc) in TAGS.items():
    n, best, bs = stats.get(t, [0, None, None])
    if not n:
        continue
    cards.append(f'<button class="strat" data-t="{t}"><b>{html.escape(label)}</b><span class="n">{n} runtime{"s" if n != 1 else ""}</span>'
                 f'<p>{html.escape(desc)}</p><span class="best">Best ranked: {html.escape(best)} ({bs})</span></button>')
h = re.sub(r"(<!--strategies:start-->).*?(<!--strategies:end-->)", lambda m: m.group(1) + "\n" + "\n".join(cards) + "\n" + m.group(2), h, count=1, flags=re.S)
fam = []
for k, title, desc in LINES:
    names = families.get(k, [])
    if names:
        fam.append(f'<div class="f"><b>{html.escape(title)} <span class="fork">{len(names)} runtime{"s" if len(names) != 1 else ""}</span></b>'
                   f'<p>{html.escape(desc)}</p><ul><li>{html.escape(", ".join(names))}</li></ul></div>')
other = families.get("other", [])
note = f'<p class="fork">Other lines: {html.escape(", ".join(other))}.</p>' if other else ""
h = re.sub(r"(<!--lines:start-->).*?(<!--lines:end-->)", lambda m: m.group(1) + '<div class="tree">' + "".join(fam) + "</div>" + note + m.group(2), h, count=1, flags=re.S)
h = re.sub(r'(<span id="count">)\d*(</span>)', lambda m: f"{m.group(1)}{len(rows)}{m.group(2)}", h)
ix.write_text(h, encoding="utf-8", newline="\n")
# News: every post gets an id from its title, and the list of posts at the top follows them.
nw = root / "docs/news.html"
if nw.exists():
    b = nw.read_text(encoding="utf-8")

    def slug(t):
        return re.sub(r"[^a-z0-9]+", "-", html.unescape(t).lower()).strip("-")[:60]

    b = re.sub(r'<article class="post">(.*?<h2>([^<]+)</h2>)', lambda m: f'<article class="post" id="{slug(m.group(2))}">{m.group(1)}', b, flags=re.S)

    # A post's date is the day git first saw its id (today for a post not
    # committed yet), never typed by hand: hand-typed labels ran ahead of the calendar.
    import datetime, subprocess
    MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]

    def posted(pid):
        o = subprocess.run(["git", "log", "--reverse", "--format=%cs", "-S", f'<article class="post" id="{pid}">', "--", "docs/news.html"],
                           cwd=root, capture_output=True, text=True).stdout.split()
        return datetime.date.fromisoformat(o[0]) if o else datetime.date.today()

    def label(d):
        last = (d.replace(day=28) + datetime.timedelta(days=4)).replace(day=1) - datetime.timedelta(days=1)
        part = "Start of" if d.day <= 10 else "Mid" if d.day <= 20 else "End of" if d.day > last.day - 3 else "Late"
        return f"{part} {MONTHS[d.month - 1]} {d.year}"

    def redate(m):
        d = posted(re.search(r'id="([^"]+)"', m.group(1)).group(1))
        return f'{m.group(1)}<time datetime="{d.isoformat()}">{label(d)}</time>{m.group(2)}<h2>{m.group(3)}</h2>'

    b = re.sub(r'(<article class="post" id="[^"]+">\s*<p class="meta">)<time[^>]*>[^<]*</time>(.*?)<h2>([^<]+)</h2>', redate, b, flags=re.S)
    toc = "".join(f'<li><a href="#{i}"><time datetime="{d}">{w}</time><span>{t}</span></a></li>'
                  for i, d, w, t in re.findall(r'<article class="post" id="([^"]+)">.*?<time datetime="([^"]*)">([^<]*)</time>.*?<h2>([^<]+)</h2>', b, flags=re.S))
    b = re.sub(r"<!--toc:start-->.*?<!--toc:end-->", lambda m: f'<!--toc:start--><ul class="toc">{toc}</ul><!--toc:end-->', b, count=1, flags=re.S)
    nw.write_text(b, encoding="utf-8", newline="\n")
print(f"sync-docs: {len(add)} credits added, {len(rows)} runtimes on the site")

# Search-engine tags, feed and sitemap (scripts/seo.py).
import runpy
runpy.run_path(str(root / "scripts/seo.py"))
