#!/usr/bin/env bash
# Self-test of scripts/wiki-sync.sh and of `readme-index.mjs --wiki`, hermetic: a seeded local bare
# repository stands in for the GitHub wiki, so nothing is cloned or pushed over the network.
# Usage: bash scripts/wiki-sync.test.sh   (CI runs it in .github/workflows/pages.yml)
set -uo pipefail
SRC="$(cd "$(dirname "$0")/.." && pwd)"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
cd "$T" || exit 2
ok=0; bad=0
expect() { if [ "$1" = "$2" ]; then ok=$((ok+1)); echo "PASS $3"; else bad=$((bad+1)); echo "FAIL $3 (got $1, want $2)"; fi; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid

# A wiki as GitHub serves it: Home, one technical page edited by hand, one unmanaged folder page.
git init -q -b master seed
printf 'old home\n' > seed/Home.md; printf 'old roadmap\n' > seed/Roadmap.md; printf 'folder page\n' > seed/scripts.md
git -C seed add -A; git -C seed commit -qm seed
git clone -q --bare seed wiki.git; git init -q --bare empty.git

git init -q -b main repo; mkdir -p repo/scripts repo/docs/wiki
cp "$SRC/scripts/wiki-sync.sh" repo/scripts/; cp "$SRC"/docs/wiki/*.md repo/docs/wiki/
git -C repo add -A; git -C repo commit -qm init
W=repo/scripts/wiki-sync.sh; export GF_WIKI_URL="$T/wiki.git"

GF_WIKI_URL="$T/empty.git" bash $W >/dev/null 2>&1; expect $? 1 "empty wiki refused"
GF_WIKI_URL="$T/missing.git" bash $W >/dev/null 2>&1; expect $? 1 "missing wiki refused"
bash $W --bogus >/dev/null 2>&1; expect $? 2 "usage error"
bash $W --check >/dev/null 2>&1; expect $? 1 "check reports drift"
D=$(bash $W 2>/dev/null | sed -n 's/^plan digest: //p'); expect "$([ -n "$D" ] && echo yes)" yes "dry run prints a digest"
n=$(bash $W 2>/dev/null | grep -c '^=== '); pages=0; for f in repo/docs/wiki/*.md; do [ "${f##*/}" = README.md ] || pages=$((pages+1)); done
expect "$n" "$pages" "dry run diffs every differing page"
bash $W --apply deadbeef >/dev/null 2>&1; expect $? 1 "wrong digest refused"
echo x >> repo/docs/wiki/Roadmap.md; bash $W --apply "$D" >/dev/null 2>&1; expect $? 1 "dirty docs/wiki refused"; git -C repo checkout -q docs/wiki/Roadmap.md
bash $W --apply "$D" >/dev/null 2>&1; expect $? 0 "apply publishes the shown plan"
grep -q "^Wiki-Sync-Source: $(git -C repo rev-parse HEAD)$" <<< "$(git -C wiki.git log -1 --format=%B)"; expect $? 0 "commit carries the source trailer"
bash $W --check >/dev/null 2>&1; expect $? 0 "check passes after apply"
grep -q '^folder page$' <<< "$(git -C wiki.git show HEAD:scripts.md)"; expect $? 0 "unmanaged page left untouched"

rm -rf w; git clone -q wiki.git w; echo edit >> w/Roadmap.md; git -C w commit -qam edit; git -C w push -q origin HEAD
echo change >> repo/docs/wiki/Build-and-Verify.md; echo change >> repo/docs/wiki/Roadmap.md; git -C repo commit -qam edit
out=$(bash $W 2>/dev/null)
grep -q '^=== Build-and-Verify.md: update' <<< "$out"; expect $? 0 "unchanged wiki page classified update"
grep -q '^=== Roadmap.md: edited (changed in the wiki since the last sync' <<< "$out"; expect $? 0 "wiki edit classified edited"
D2=$(echo "$out" | sed -n 's/^plan digest: //p')
echo more >> w/Home.md; git -C w commit -qam edit2; git -C w push -q origin HEAD
bash $W --apply "$D2" >/dev/null 2>&1; expect $? 1 "wiki moved after the diff: apply refused"

# readme-index --wiki writes folder pages only: Home and _Sidebar are wiki-sync's, and every
# "Repository tree" link of the sidebar resolves to a page it writes.
(cd "$SRC" && node scripts/readme-index.mjs --wiki "$T/tree" >/dev/null); expect $? 0 "readme-index --wiki runs"
expect "$([ ! -e tree/Home.md ] && [ ! -e tree/_Sidebar.md ] && echo yes)" yes "readme-index --wiki leaves Home and _Sidebar to wiki-sync"
missing=0
for l in $(sed -n '/Repository tree/,$p' "$SRC/docs/wiki/_Sidebar.md" | grep -oE '\]\([A-Za-z0-9-]+\)' | tr -d '])('); do
  [ -f "tree/$l.md" ] || { echo "  sidebar link without a page: $l"; missing=$((missing+1)); }
done
expect "$missing" 0 "every sidebar tree link has a generated page"

echo "$ok passed, $bad failed"; [ "$bad" -eq 0 ]
