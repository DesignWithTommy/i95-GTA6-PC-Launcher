# Builds the "every change" part of a digest post from digest.py's index.tsv: one folded section per
# repo with its own commits (a subject already listed under the repo that made it first is not repeated
# in forks that merely carry it), each linked, newest first, at most 12 per repo plus a link to the rest.
# The hand-written gains part (gains.html in the same dir) goes first. Prints the <article> to stdout.
#   python -I scripts/digest-post.py <digest-dir> <post-id> "<h2 title>" > post.html
import html, re, sys, pathlib, collections
sys.stdout.reconfigure(encoding="utf-8")
d, pid, title = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
rows = [l.split("\t") for l in (d / "index.tsv").read_text(encoding="utf-8").splitlines()[1:] if l.strip()]
rows.sort(key=lambda r: (not r[1].startswith("shipped"), r[3]))          # shipped first, then oldest
first = {}
for r in rows:
    first.setdefault(r[5], r[0])
own = collections.defaultdict(list)
carried = collections.Counter()
for r in rows:
    if re.match(r"Merge (pull request|branch|remote)", r[5]):
        continue
    (own[r[0]].append(r) if first[r[5]] == r[0] else carried.update([r[0]]))
kind = {r[0]: r[1] for r in rows}
order = sorted(own, key=lambda n: (not kind[n].startswith("shipped"), -len(own[n])))
e = html.escape
out = [f'<article class="post" id="{pid}">',
       f'<p class="meta"><time datetime="2026-11-30">End of November 2026</time><span>·</span><span>Digest</span>'
       f'<span class="chip">{sum(len(v) for v in own.values())} changes in {len(own)} repos</span></p>',
       f"<h2>{e(title)}</h2>",
       '<p class="byline"><img src="https://raw.githubusercontent.com/DesignWithTommy/i95-GTA6-PC-Launcher/main/assets/i95.png" alt="">i95</p>', ""]
g = d / "gains.html"
if g.exists():
    out.append(g.read_text(encoding="utf-8").strip())
out += ["", "<h3>Every change, by repo</h3>",
        "<p>Each repo's own commits since the last digest, newest first. A commit a fork only carries from its parent is listed once, under the parent.</p>"]
for n in order:
    cs = sorted(own[n], key=lambda r: r[3], reverse=True)
    tag = "shipped in i95" if kind[n].startswith("shipped") else "watched"
    more = f", plus {carried[n]} carried from upstream" if carried[n] else ""
    out.append(f'<details><summary><a href="https://github.com/{n}" rel="noopener">{e(n)}</a> · {tag} · {len(cs)} commits{more}</summary><ul>')
    out += [f'<li><a href="https://github.com/{n}/commit/{r[2]}" rel="noopener"><code>{r[2][:7]}</code></a> {e(r[5][:180])}</li>' for r in cs[:12]]
    if len(cs) > 12:
        out.append(f'<li><a href="https://github.com/{n}/commits" rel="noopener">{len(cs) - 12} more on GitHub</a></li>')
    out.append("</ul></details>")
out.append("</article>")
print("\n".join(out))
