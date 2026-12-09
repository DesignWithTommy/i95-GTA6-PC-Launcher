# Finds GTA VI PC runtime repos on GitHub that i95 doesn't track yet.
# Searches GitHub (gh), drops trackers/launchers/tools and repos already linked anywhere in the repo,
# and rewrites WATCHLIST.md (every runtime we know of but don't ship, by lineage).
# Prints "new runtimes: N (a, b, ...)" for repos not in WATCHLIST.md before this run.
#   python -I scripts/discover.py
import json, re, subprocess, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
QUERIES = ["victory gta", "gta6 pc", "gta vi pc port", "xbox series title", "series x runtime pc", "leonida pc",
           "victory fork", "gta6 port", "VIctory", "gta 6 xbox pc", "xbox series title linux", "gta vi d3d12",
           "victory nvidia", "victory amd", "victory linux", "cool_fox", "foxhound victory", "vice-tay", "xbox series compatibility layer"]
WANT = re.compile(r"victory|vlctory|xbox series|series [xs]|gta ?(6|vi)\b|leonida|scarlett|cool.?fox|foxhound|vice-tay|vktory", re.I)
SKIP = re.compile(r"tracker|menu de mod|portwatch|launcher|discord|rich presence|meme|release.?checker|mod menu|modmenu|script ?hook|testbench|"
                  r"pc.?check|crack|feedback|re-?upload|backup|source.?archive|-archive|mirror|snapshot of|agility.?patcher|waiting room|overlay|trmnl|widget|field report|\.github$", re.I)
SKIP_NAMES = {"designwithtommy/i95-gta6-pc-launcher", "designwithtommy/claudetheftauto", "codingrule/sixm"}  # sixm: listed by hand (EXTRA)

def gh(q):
    o = subprocess.run(["gh", "search", "repos", q, "--limit", "100", "--sort", "updated",
                        "--json", "fullName,stargazersCount,updatedAt,description,isFork"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    return json.loads(o.stdout or "[]")

known = set()
for p in subprocess.run(["git", "ls-files"], cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace").stdout.split("\n"):
    if not p or p in ("WATCHLIST.md", "docs/news.html", "docs/feed.xml") or p.startswith("docs/digest/") or p.startswith("vendor/") and "/source/" in p:
        continue
    try:
        t = (root / p).read_text(encoding="utf-8", errors="ignore")
    except OSError:
        continue
    known |= {m.lower().removesuffix(".git") for m in re.findall(r"github\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)", t)}

found = {}
for q in QUERIES:
    for r in gh(q):
        n, d = r["fullName"].lower(), (r["description"] or "")
        if n in known or n in SKIP_NAMES or SKIP.search(n + " " + d) or not WANT.search(n + " " + d):
            continue
        found[n] = r
# Watched by name, whatever the search returns: runtimes a reader pointed out (Linux/macOS hosts, Leonida's continuation).
TRACK = ["brcly/Tux_Box", "avivetech/Leonida", "ProjectLeonida/Mandy-MacOS", "0xjohnnydev/macbox-gdk"]
for n in TRACK:
    o = subprocess.run(["gh", "api", f"repos/{n}", "--jq", "{fullName: .full_name, stargazersCount: .stargazers_count, updatedAt: .pushed_at, description: .description}"],
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    if o.returncode == 0 and n.lower() not in known:
        r = json.loads(o.stdout); found[r["fullName"].lower()] = r

def lineage(n, d):
    d = d.lower()
    for k, g in [("vktory", "Vulkan"), ("vulkan", "Vulkan"), ("vice-tay", "Vice-Tay"), ("foxhound", "foxhound"),
                 ("cool_fox", "cool_fox"), ("cool-fox", "cool_fox"), ("cgbj", "cool_fox"), ("victory-nvidia", "VIctory-NVIDIA"),
                 ("trustno1", "VIctory-NVIDIA"), ("victory-fork", "fxceless victory-fork"), ("fxceless", "fxceless victory-fork"),
                 ("ztrx", "ztrx"), ("klbf", "KLBF"), ("anyxboxx", "AnyXboxX"), ("leonida", "Leonida"), ("victory", "VIctory")]:
        if k in n or k in d:
            return g
    return "Own / unknown"

wl = root / "WATCHLIST.md"
before = set(re.findall(r"github\.com/([a-z0-9_.-]+/[a-z0-9_.-]+)\)", wl.read_text(encoding="utf-8"))) if wl.exists() else set()
# Repos that ship prebuilt .exe/.dll files in their tree are never watched (WATCH-EXCLUDED.txt: "owner/repo  reason").
ex_file = root / "WATCH-EXCLUDED.txt"
excluded = {l.split()[0] for l in ex_file.read_text(encoding="utf-8").splitlines() if l.strip() and not l.startswith("#")} if ex_file.exists() else set()
def binaries(n):
    o = subprocess.run(["gh", "api", f"repos/{n}/git/trees/HEAD?recursive=1", "--jq",
                        '[.tree[].path | select(test("[.](exe|dll)$";"i"))] | .[:3] | join(",")'],
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    return o.stdout.strip() if o.returncode == 0 else ""
newex = []
for n in sorted(set(found) - before - excluded):
    b = binaries(n)
    if b:
        newex.append(f"{n}  ships {b}")
if newex:
    with ex_file.open("a", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(newex) + "\n")
    excluded |= {l.split()[0] for l in newex}
# A watched repo stays watched when it drops out of this run's search results
# (each query returns only its 100 most recently updated): its last row is kept.
if wl.exists():
    for line in wl.read_text(encoding="utf-8").splitlines():
        m = re.match(r"\| \[([^\]]+)\]\(https://github\.com/[^)]+\) \| (\d+) \| ([0-9-]+) \| (.*) \|$", line)
        if m and m[1] not in found and m[1] not in known and not SKIP.search(m[1] + " " + m[4]):
            found[m[1]] = {"fullName": m[1], "stargazersCount": int(m[2]), "updatedAt": m[3], "description": m[4]}
found = {n: r for n, r in found.items() if n not in excluded}
rows = {}
for n, r in found.items():
    d = (r["description"] or "").replace("|", "/").strip()
    rows.setdefault(lineage(n, d), []).append((r["stargazersCount"], n, d, r["updatedAt"][:10]))
out = ["# Watch list", "", "Every GTA VI PC runtime on GitHub that i95 knows of but doesn't ship, by lineage. "
       "Written by `scripts/discover.py` (run by the update loop); the shipped ones are in STANDINGS.md.", ""]
for g in sorted(rows, key=lambda g: -len(rows[g])):
    out += [f"## {g} ({len(rows[g])})", "", "| Repo | Stars | Updated | Author's description |", "|---|---|---|---|"]
    out += [f"| [{n}](https://github.com/{n}) | {s} | {u} | {d[:160]} |" for s, n, d, u in sorted(rows[g], reverse=True)]
    out.append("")
# Kept by hand: projects that aren't a runtime yet. Source links only: never a prebuilt download.
EXTRA = [
    ("Multiplayer (no in-game client yet)", "| Repo | Branch | Author's description |", [
        "| [CodingRule/SixM](https://github.com/CodingRule/SixM) | `main` | Multiplayer framework (dedicated server, Lua resources) for GTA VI; pre-alpha, nothing runs inside the game yet. |"]),
    ("Off GitHub", "| Repo | Branch | Author's description |", [
        "| [BasGame1/gta2pc](https://gitlab.com/BasGame1/gta2pc) (GitLab) | `main` | Fork of Leonida (by NotRexed) to bring GTA VI and other Xbox games to Windows. |"]),
]
for g, head, lines in EXTRA:
    out += [f"## {g} ({len(lines)})", "", head, "|---|---|---|", *lines, ""]
wl.write_text("\n".join(out), encoding="utf-8", newline="\n")
new = sorted(set(found) - before)
print(f"watched: {len(found)}; new runtimes: {len(new)}" + (f" ({', '.join(new[:15])}{', ...' if len(new) > 15 else ''})" if new else ""))
