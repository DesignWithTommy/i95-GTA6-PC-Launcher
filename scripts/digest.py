# Collects every commit the tracked repos made since the last digest, for the twice-a-day news digest.
# Tracked = the shipped runtimes (vendor/*/I95.toml upstream) and every repo in WATCHLIST.md.
# Writes <out>/index.tsv (repo, kind, sha, date, author, subject) and <out>/<owner__repo>/<sha>.diff
# (each commit's patch, cut at 60 KB) for the writer to read; prints a one-line count.
#   python -I scripts/digest.py <out-dir> [--since 2026-11-30T00:00:00Z]
import json, re, subprocess, sys, pathlib, datetime
root = pathlib.Path(__file__).resolve().parent.parent
out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)

def gh(*a, raw=False):
    o = subprocess.run(["gh", "api", *a], capture_output=True, text=True, encoding="utf-8", errors="replace")
    return o.stdout if o.returncode == 0 else None

if "--since" in sys.argv:
    since = sys.argv[sys.argv.index("--since") + 1]
else:
    # The last digest post's commit time; else the last 12 hours.
    t = subprocess.run(["git", "log", "-1", "--format=%cI", "--grep=^News: Digest", "--", "docs/news.html"], cwd=root, capture_output=True, text=True).stdout.strip()
    since = (datetime.datetime.fromisoformat(t) if t else datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(hours=12)).astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

repos = {}
for toml in sorted((root / "vendor").glob("*/I95.toml")):
    m = re.search(r'^upstream\s*=\s*"https://github\.com/([^"/]+/[^"/]+?)(?:\.git)?"', toml.read_text(encoding="utf-8", errors="ignore"), re.M)
    if m:
        repos[m[1]] = "shipped:" + toml.parent.name
for m in re.finditer(r"\| \[([^\]]+)\]\(https://github\.com/", (root / "WATCHLIST.md").read_text(encoding="utf-8")):
    repos.setdefault(m[1], "watched")

rows, n_diff = [], 0
for repo, kind in repos.items():
    js = gh(f"repos/{repo}/commits?since={since}&per_page=100")
    try:
        commits = json.loads(js) if js else []
    except ValueError:
        commits = []
    if not isinstance(commits, list):
        continue
    for c in commits:
        sha = c["sha"]; msg = c["commit"]["message"].split("\n")[0].replace("\t", " ")
        rows.append("\t".join([repo, kind, sha, c["commit"]["committer"]["date"], (c["commit"]["author"] or {}).get("name", ""), msg]))
        d = out / repo.replace("/", "__"); d.mkdir(exist_ok=True)
        p = d / f"{sha[:12]}.diff"
        if not p.exists():
            body = gh(f"repos/{repo}/commits/{sha}", "-H", "Accept: application/vnd.github.diff")
            if body:
                p.write_text(body[:60000], encoding="utf-8"); n_diff += 1
(out / "index.tsv").write_text("repo\tkind\tsha\tdate\tauthor\tsubject\n" + "\n".join(rows) + "\n", encoding="utf-8")
print(f"digest: {len(rows)} commits in {len({r.split(chr(9))[0] for r in rows})} of {len(repos)} repos since {since}; {n_diff} diffs -> {out}")
