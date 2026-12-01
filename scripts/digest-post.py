# Builds a digest post from digest.py's index.tsv and digest-triage.py's tags.
# The post (stdout) = the hand-written gains (gains.html in the same dir) plus one line per repo: its
# commit count and a TLDR built from its commits' tags (fps, memory, stability, shaders). Every commit,
# linked and tagged, goes on a separate page docs/digest/<post-id>.html so news.html stays light.
# A subject already listed under the repo that made it first is not repeated in forks that carry it.
#   python -I scripts/digest-post.py <digest-dir> <post-id> "<h2 title>" > post.html
import html, re, sys, pathlib, collections, datetime
sys.stdout.reconfigure(encoding="utf-8")
root = pathlib.Path(__file__).resolve().parent.parent
d, pid, title = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
rows = [l.split("\t") for l in (d / "index.tsv").read_text(encoding="utf-8").splitlines()[1:] if l.strip()]
tags = {}
for f in ("read.tsv", "rest.tsv"):
    p = d / f
    if p.exists():
        for l in p.read_text(encoding="utf-8").splitlines()[1:]:
            c = l.split("\t")
            if len(c) > 4:
                tags[c[2]] = [t for t in c[4].split(",") if t != "other"]
rows.sort(key=lambda r: (not r[1].startswith("shipped"), r[3]))          # shipped first, then oldest
first = {}
for r in rows:
    first.setdefault(r[5], r[0])
own, carried = collections.defaultdict(list), collections.Counter()
for r in rows:
    if re.match(r"Merge (pull request|branch|remote)", r[5]):
        continue
    (own[r[0]].append(r) if first[r[5]] == r[0] else carried.update([r[0]]))
kind = {r[0]: r[1] for r in rows}
order = sorted(own, key=lambda n: (not kind[n].startswith("shipped"), -len(own[n])))
e = html.escape
latest = max((r[3] for r in rows), default=datetime.datetime.now(datetime.timezone.utc).isoformat())[:10]
day = datetime.date.fromisoformat(latest)
when = f'<time datetime="{latest}">{day.day} {day:%B %Y}</time>'
total = sum(len(v) for v in own.values())
WORD = {"fps": "speed", "memory": "memory", "stability": "crash and hang fixes", "shaders": "shader and pipeline work"}

def tldr(cs):
    n = collections.Counter(t for r in cs for t in tags.get(r[2], []))
    parts = [f"{WORD[t]} ({k})" for t, k in n.most_common() if k]
    rest = len(cs) - sum(1 for r in cs if tags.get(r[2]))
    if rest:
        parts.append(f"{rest} other (docs, tools, build)" if parts else "docs, tools and build changes")
    return "; ".join(parts)

page = f"digest/{pid}.html"
post = [f'<article class="post" id="{pid}">',
        f'<p class="meta">{when}<span>·</span><span>Digest</span><span class="chip">{total} changes in {len(own)} repos</span></p>',
        f"<h2>{e(title)}</h2>",
        '<p class="byline"><img src="https://raw.githubusercontent.com/DesignWithTommy/i95-GTA6-PC-Launcher/main/assets/i95.png" alt="">i95</p>', ""]
g = d / "gains.html"
if g.exists():
    post.append(g.read_text(encoding="utf-8").strip())
post += ["", "<h3>Every repo, in one line</h3>",
         f'<p>What each repo worked on, sorted by its commits\' subjects and changed files. Every commit, linked, is on <a href="{page}">the full list</a>.</p>',
         "<details><summary>Show all {} repos</summary><ul>".format(len(own))]
full = []
for n in order:
    cs = sorted(own[n], key=lambda r: r[3], reverse=True)
    a = n.replace("/", "-").lower()
    tag = "shipped in i95" if kind[n].startswith("shipped") else "watched"
    post.append(f'<li><a href="{page}#{a}">{e(n)}</a> · {len(cs)}: {e(tldr(cs))}</li>')
    more = f", plus {carried[n]} carried from upstream" if carried[n] else ""
    full.append(f'<h3 id="{a}"><a href="https://github.com/{n}" rel="noopener">{e(n)}</a></h3>')
    full.append(f"<p>{tag} · {len(cs)} commits{more} · {e(tldr(cs))}</p><ul>")
    full += [f'<li><a href="https://github.com/{n}/commit/{r[2]}" rel="noopener"><code>{r[2][:7]}</code></a> '
             f'{e(r[5][:180])}{" <span class=chip>" + ", ".join(tags[r[2]]) + "</span>" if tags.get(r[2]) else ""}</li>' for r in cs]
    full.append("</ul>")
post += ["</ul></details>", "</article>"]
print("\n".join(post))

news = (root / "docs/news.html").read_text(encoding="utf-8")
head = news[:news.index("<!--seo:start-->")].replace("<title>", "<title>Every change: ", 1).replace('href="https://designwithtommy.github.io/i95-GTA6-PC-Launcher/news.html"', f'href="https://designwithtommy.github.io/i95-GTA6-PC-Launcher/{page}"', 1)
nav = re.search(r"<nav>.*?</nav>", news, re.S)[0].replace('href="./', 'href="../').replace('href="news.html"', 'href="../news.html"')
out = root / "docs" / page
out.parent.mkdir(exist_ok=True)
out.write_text(head + '<meta name="robots" content="noindex">\n</head>\n<body>\n' + nav + '\n<main class="blog"><article class="post">\n'
               f'<p class="meta">{when}<span>·</span><span>Digest</span></p>\n<h2>Every change: {e(title)}</h2>\n'
               f'<p><a href="../news.html#{pid}">Back to the post</a>. Each repo\'s own commits, newest first; a commit a fork only carries from its parent is listed under the parent.</p>\n'
               + "\n".join(full) + "\n</article></main>\n</body>\n</html>\n", encoding="utf-8")
