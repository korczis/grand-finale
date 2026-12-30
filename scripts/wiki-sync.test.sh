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

# A wiki as GitHub serves it: Home, a technical page, an old folder page, a page no source holds.
git init -q -b master seed
printf 'old home\n' > seed/Home.md; printf 'old roadmap\n' > seed/Roadmap.md
printf 'old folder page\n' > seed/scripts.md; printf 'hand page\n' > seed/Old-Page.md
git -C seed add -A; git -C seed commit -qm seed
git clone -q --bare seed wiki.git; git init -q --bare empty.git

git init -q -b main repo; mkdir -p repo/scripts repo/docs/wiki
cp "$SRC/scripts/wiki-sync.sh" repo/scripts/; cp "$SRC"/docs/wiki/*.md repo/docs/wiki/
git -C repo add -A; git -C repo commit -qm init
W=repo/scripts/wiki-sync.sh; export GF_WIKI_URL="$T/wiki.git"
# The folder-page renderer, stubbed: two pages, as readme-index.mjs --wiki writes them.
cat > render.sh <<'STUB'
#!/usr/bin/env bash
printf 'scripts folder\n' > "$1/scripts.md"; printf 'crates folder\n' > "$1/${STUB_FOLDER:-crates}.md"
STUB
cat > collide.sh <<'STUB'
#!/usr/bin/env bash
printf 'a folder page named Home\n' > "$1/Home.md"
STUB
chmod +x render.sh collide.sh; export GF_WIKI_RENDER="$T/render.sh"

GF_WIKI_URL="$T/empty.git" bash $W >/dev/null 2>&1; expect $? 1 "empty wiki refused"
GF_WIKI_URL="$T/missing.git" bash $W >/dev/null 2>&1; expect $? 1 "missing wiki refused"
bash $W --bogus >/dev/null 2>&1; expect $? 2 "usage error"
bash $W --check >/dev/null 2>&1; expect $? 1 "check reports drift"
D=$(bash $W 2>/dev/null | sed -n 's/^plan digest: //p'); expect "$([ -n "$D" ] && echo yes)" yes "dry run prints a digest"
n=$(bash $W 2>/dev/null | grep -c '^=== '); pages=2; for f in repo/docs/wiki/*.md; do [ "${f##*/}" = README.md ] || pages=$((pages+1)); done
expect "$n" "$pages" "dry run diffs every differing page, folder pages included"
GF_WIKI_RENDER="$T/collide.sh" bash $W >/dev/null 2>&1; expect $? 2 "folder page colliding with a docs/wiki page refused"
bash $W --apply deadbeef >/dev/null 2>&1; expect $? 1 "wrong digest refused"
echo x >> repo/docs/wiki/Roadmap.md; bash $W --apply "$D" >/dev/null 2>&1; expect $? 1 "dirty docs/wiki refused"; git -C repo checkout -q docs/wiki/Roadmap.md
touch repo/stray; bash $W --apply "$D" >/dev/null 2>&1; expect $? 1 "untracked file in the checkout refused"; rm repo/stray
bash $W --apply "$D" >/dev/null 2>&1; expect $? 0 "apply publishes the shown plan"
grep -q "^Wiki-Sync-Source: $(git -C repo rev-parse HEAD)$" <<< "$(git -C wiki.git log -1 --format=%B)"; expect $? 0 "commit carries the source trailer"
bash $W --check >/dev/null 2>&1; expect $? 0 "check passes after apply"
grep -q '^hand page$' <<< "$(git -C wiki.git show HEAD:Old-Page.md)"; expect $? 0 "unmanaged page left untouched"
grep -q '^crates folder$' <<< "$(git -C wiki.git show HEAD:crates.md)"; expect $? 0 "new folder page published"
grep -q '^scripts folder$' <<< "$(git -C wiki.git show HEAD:scripts.md)"; expect $? 0 "stale folder page replaced by its render"

rm -rf w; git clone -q wiki.git w; echo edit >> w/Roadmap.md; git -C w commit -qam edit; git -C w push -q origin HEAD
echo change >> repo/docs/wiki/Build-and-Verify.md; echo change >> repo/docs/wiki/Roadmap.md; git -C repo commit -qam edit
out=$(bash $W 2>/dev/null)
grep -q '^=== Build-and-Verify.md: update' <<< "$out"; expect $? 0 "unchanged wiki page classified update"
grep -q '^=== Roadmap.md: edited (changed in the wiki since the last sync' <<< "$out"; expect $? 0 "wiki edit classified edited"
D2=$(echo "$out" | sed -n 's/^plan digest: //p')
echo more >> w/Home.md; git -C w commit -qam edit2; git -C w push -q origin HEAD
bash $W --apply "$D2" >/dev/null 2>&1; expect $? 1 "wiki moved after the diff: apply refused"

# A folder renamed after a sync: its old page is retired (removed) while the wiki still holds what
# the sync published; a retired page edited in the wiki since is left untouched.
git -C repo commit -qam 'docs: unrelated' --allow-empty
out=$(STUB_FOLDER=engine bash $W 2>/dev/null)
grep -q '^=== crates.md: retired' <<< "$out"; expect $? 0 "renamed folder: old page classified retired"
D3=$(sed -n 's/^plan digest: //p' <<< "$out")
STUB_FOLDER=engine bash $W --check >/dev/null 2>&1; expect $? 1 "check reports a page to retire as drift"
STUB_FOLDER=engine bash $W --apply "$D3" >/dev/null 2>&1; expect $? 0 "apply retires the page"
expect "$(git -C wiki.git ls-tree --name-only HEAD | grep -cx 'crates.md')" 0 "retired page removed from the wiki"
expect "$(git -C wiki.git ls-tree --name-only HEAD | grep -cx 'engine.md')" 1 "renamed folder page published"
STUB_FOLDER=engine bash $W --check >/dev/null 2>&1; expect $? 0 "check passes after the retirement"
rm -rf w; git clone -q wiki.git w; echo 'hand note' >> w/engine.md; git -C w commit -qam edit3; git -C w push -q origin HEAD
out=$(STUB_FOLDER=other bash $W 2>/dev/null)
expect "$(grep -c '^=== engine.md: retired' <<< "$out")" 0 "a published page edited since is not retired"
grep -q '^left untouched.*engine.md' <<< "$out"; expect $? 0 "it is listed as left untouched"

# readme-index --wiki writes folder pages only: Home and _Sidebar are wiki-sync's, and every
# link of the sidebar's derived "Repository tree" resolves to a page it writes.
(cd "$SRC" && node scripts/readme-index.mjs --wiki "$T/tree" >/dev/null); expect $? 0 "readme-index --wiki runs"
expect "$([ ! -e tree/Home.md ] && [ ! -e tree/_Sidebar.md ] && echo yes)" yes "readme-index --wiki leaves Home and _Sidebar to wiki-sync"
missing=0
for l in $(sed -n '/wiki-tree:begin/,/wiki-tree:end/p' "$SRC/docs/wiki/_Sidebar.md" | grep -oE '\]\([A-Za-z0-9-]+\)' | tr -d '])('); do
  [ -f "tree/$l.md" ] || { echo "  sidebar link without a page: $l"; missing=$((missing+1)); }
done
expect "$missing" 0 "every sidebar tree link has a generated page"

# A wiki page links another by its name. GitHub opens `Page.md` as raw text and an unknown name as
# an empty editor, so both are dead here. Prints "<page>: <link>" for each; code blocks are skipped.
dead_links() { # <directory of pages>...
  local names; names=" $(find "$@" -maxdepth 1 -name '*.md' ! -path "$SRC/docs/wiki/README.md" -exec basename {} .md \; | tr '\n' ' ')"
  find "$@" -maxdepth 1 -name '*.md' ! -path "$SRC/docs/wiki/README.md" -exec awk -v names="$names" '
    FNR == 1 { code = 0; page = FILENAME; sub(/.*\//, "", page) }
    /^```/ { code = !code; next }
    !code { s = $0; while (match(s, /\]\([^) ]+\)/)) {
      l = substr(s, RSTART + 2, RLENGTH - 3); s = substr(s, RSTART + RLENGTH); n = l; sub(/#.*/, "", n)
      if (l !~ /^(#|[a-z]+:)/ && !index(names, " " n " ")) print page ": " l } }' {} +
}
mkdir links; printf '[a](Two) [b](Two.md) [c](Nine#x) [d](#here) [e](https://example.invalid/x.md)\n```\n[f](Eight)\n```\n' > links/One.md; printf 'two\n' > links/Two.md
expect "$(dead_links links | tr '\n' ';')" "One.md: Two.md;One.md: Nine#x;" "a link to raw text or to no page is dead"
dead="$(dead_links "$SRC/docs/wiki" tree)"; [ -z "$dead" ] || echo "$dead" | sed 's/^/  /'
expect "$dead" "" "every link between wiki pages opens a page"

# The repository tree is derived: a hand edit inside its markers fails readme-index --check, and the
# default run restores it. Run on a copy, so the checkout under test is never written.
# tar reads the names itself: xargs splits a list over 128 KiB into two archives, and the second is lost.
listed() { (cd "$SRC" && git ls-files -z --cached --others --exclude-standard | while IFS= read -r -d '' p; do if [ -e "$p" ] || [ -L "$p" ]; then printf '%s\0' "$p"; fi; done); }
mkdir copy && listed > listed.z && tar -C "$SRC" --null -T "$PWD/listed.z" -cf - | tar -xf - -C copy
expect "$(find copy ! -type d | wc -l | tr -d ' ')" "$(tr -cd '\0' < listed.z | wc -c | tr -d ' ')" "the copy of the checkout holds every file"
git -C copy init -q && git -C copy add -A && git -C copy commit -qm copy
node copy/scripts/readme-index.mjs --check >/dev/null 2>&1; expect $? 0 "sidebar tree current in the source"
sed -i.bak '/wiki-tree:begin/{n;d;}' copy/docs/wiki/_Sidebar.md && rm copy/docs/wiki/_Sidebar.md.bak
node copy/scripts/readme-index.mjs --check >/dev/null 2>&1; expect $? 1 "hand-edited sidebar tree refused by --check"
node copy/scripts/readme-index.mjs >/dev/null 2>&1 && node copy/scripts/readme-index.mjs --check >/dev/null 2>&1; expect $? 0 "default run restores the sidebar tree"

# The formal model's claim is derived from formal/invariants.toml (I0056): a new gap on a row makes the
# README's claim stale, --check refuses it, and the default run states the new gap.
node copy/scripts/readme-index.mjs --check >/dev/null 2>&1; expect $? 0 "formal claim current in the source"
awk '/^id = "INV-001"/{print; print "gap = \"a test gap\""; next} {print}' copy/formal/invariants.toml > copy/inv.tmp && mv copy/inv.tmp copy/formal/invariants.toml
node copy/scripts/readme-index.mjs --check >/dev/null 2>&1; expect $? 1 "a stale formal claim refused by --check"
node copy/scripts/readme-index.mjs >/dev/null 2>&1
expect "$(grep -c 'with a recorded gap (INV-001, ' copy/README.md)" 1 "the regenerated README names the new gap"

echo "$ok passed, $bad failed"; [ "$bad" -eq 0 ]
