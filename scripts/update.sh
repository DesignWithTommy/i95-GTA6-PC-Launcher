#!/usr/bin/env bash
# The hourly update loop in one command (run by hand or by Claude; no bot, no schedule):
#   pull -> stars and times -> runtimes to upstream heads (ranks, catalog, site) -> README fps
#   -> stage the loop's own files by name -> secret check -> commit -> pull -> push by hash.
# Prints one summary line at the end; "NEWS DUE" when this push is the second update since
# the last News post (the post itself is written by hand, then sync-docs, then pushed).
#   bash scripts/update.sh          # do it
#   bash scripts/update.sh --dry    # everything but commit and push
set -u
cd "$(dirname "$0")/.."
export PYTHONIOENCODING=utf-8
dry=0; [ "${1:-}" = "--dry" ] && dry=1
log=$(mktemp -d)

git pull -q --rebase --autostash origin main || { echo "update: git pull failed; nothing done" >&2; exit 1; }
python -I scripts/runtime-info.py > "$log/info.txt" 2>&1
bash scripts/bump-upstreams.sh > "$log/bump.txt" 2> "$log/bump-err.txt" || { cat "$log/bump-err.txt" >&2; exit 1; }
python -I scripts/readme-fps.py > "$log/fps.txt" 2>&1

bumped=$(grep -E '^[A-Za-z0-9_.-]+ [0-9a-f]{7}$' "$log/bump.txt" | awk '{print $1}' | sort | paste -sd, - | sed 's/,/, /g')
gone=$(grep -h "unreachable" "$log/info.txt" "$log/bump.txt" "$log/bump-err.txt" | sed 's/:.*//' | sort -u | paste -sd, - | sed 's/,/, /g')
missing=$(grep -h "^README missing:" "$log/bump-err.txt" | sed 's/^README missing: //' | paste -sd, - | sed 's/,/, /g')
# New README lines that carry a frame rate, reduced to "runtime: figures".
fps=$(python -I - "$log/fps.txt" <<'P'
import re, sys
out = {}
for l in open(sys.argv[1], encoding="utf-8"):
    n, _, text = l.partition(": ")
    if not text or n.startswith("readme-fps"):
        continue
    for m in re.finditer(r"(\d{1,3}(?:\.\d+)?(?:\s*(?:-|–|to)\s*\d{1,3}(?:\.\d+)?)?)\s*fps", text, re.I):
        out.setdefault(n, []).append(re.sub(r"\s+", "", m.group(1)).replace("to", "-") + " fps")
print("; ".join(f"{n}: {', '.join(dict.fromkeys(v))}" for n, v in out.items()))
P
)

# The loop's own files only, by name: never git add -A.
files=$(git status --porcelain -- catalog.txt STANDINGS.md readme-fps.json 'vendor/*/UPSTREAM' 'vendor/*/I95.toml' \
  docs/CREDITS.md docs/index.html docs/news.html docs/feed.xml docs/sitemap.xml | grep -v '^??' | cut -c4-)
summary() { echo "$1${bumped:+; moved: $bumped}${fps:+; new README fps: $fps}${gone:+; repos gone: $gone}${missing:+; missing from STANDINGS.md: $missing}"; }
if [ -z "$files" ]; then summary "no changes"; rm -rf "$log"; exit 0; fi
git add -- $files 2>/dev/null  # CRLF notices only
# Secrets: tokens, keys, Tailscale hosts and auth keys in what is about to be committed.
if git diff --cached -U0 | grep -nE '^\+.*(ghp_[A-Za-z0-9]{20}|github_pat_|gho_[A-Za-z0-9]{20}|tskey-|\.ts\.net|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY|xox[bp]-)'; then
  git reset -q -- $files; echo "update: possible secret in the staged diff; nothing committed" >&2; exit 1
fi
if [ $dry = 1 ]; then git reset -q -- $files; summary "dry run, $(echo "$files" | wc -l) files would be committed"; rm -rf "$log"; exit 0; fi
git commit -q -m "Update: ${bumped:-stars and times}${bumped:+ to upstream heads; stars and times}" || { echo "update: commit failed" >&2; exit 1; }
git pull -q --rebase --autostash origin main || { git rebase --abort 2>/dev/null; echo "update: pull before push failed (rebase undone); commit kept locally" >&2; exit 1; }
H=$(git rev-parse HEAD)
[ ${#H} -eq 40 ] || { echo "update: bad HEAD hash '$H'; not pushed" >&2; exit 1; }
git push -q origin "$H:main" || { echo "update: push failed" >&2; exit 1; }
# News is due every second update push: count Update commits since the last commit that added a post.
last=$(git log -1 --format=%H -G '<article class="post"' -- docs/news.html)
since=$(git log --format=%s ${last:+"${last}..HEAD"} | grep -c '^Update:')   # no post yet: every Update counts
news=""; [ $((since % 2)) -eq 0 ] && [ "$since" -gt 0 ] && news="; NEWS DUE"
summary "${H:0:8}$news"
rm -rf "$log"
