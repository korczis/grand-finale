#!/usr/bin/env bash
# Publish docs/wiki and the README tree's folder pages to the GitHub wiki: show each page's diff,
# apply only that diff, gate drift.
#
# Usage:
#   scripts/wiki-sync.sh                    dry run: clone the wiki, print the diff of every page
#                                           that would change and the digest of that plan
#   scripts/wiki-sync.sh --apply <digest>   write, commit and push exactly the plan the dry run
#                                           printed; refused when anything moved since
#   scripts/wiki-sync.sh --check            exit 1 when a page under docs/wiki differs from the
#                                           wiki (a drift gate); prints the pages, no diff
# Options:
#   --workdir <dir>   keep the wiki clone in <dir> (which must not exist) instead of a temp dir
# Environment:
#   GF_WIKI_URL       the wiki remote (default https://github.com/korczis/grand-finale.wiki.git);
#                     tests point it at a local bare clone
#   GF_WIKI_RENDER    an executable that writes the folder pages into the directory it is given
#                     (default: node scripts/readme-index.mjs --wiki <dir>); tests stub it
#
# Managed pages: every page of docs/wiki except README.md (Home, _Sidebar and the technical
# pages), and every folder page `readme-index.mjs --wiki` renders from the README tree, which the
# sidebar's derived "Repository tree" links. A rendered page may not share a name with a docs/wiki
# page. A page an earlier sync published that no source produces any more (a removed or renamed
# folder, a deleted docs/wiki page) is "retired": removed, but only while the wiki still holds
# what that sync published. Every other wiki page that neither source holds is left untouched. A page is "edited" when the wiki's copy differs from what the
# last sync published (read from the wiki commit carrying the Wiki-Sync-Source trailer), or when
# no sync ever published it; overwriting it needs the --apply of a dry run that showed its diff.
# Exit codes: 0 ok (dry run, applied, no drift), 1 drift or refusal, 2 usage or environment.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/docs/wiki"
WIKI_URL="${GF_WIKI_URL:-https://github.com/korczis/grand-finale.wiki.git}"
TRAILER='Wiki-Sync-Source'

usage() {
  sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2
  exit 2
}
refuse() {
  echo "wiki-sync: $*" >&2
  exit 1
}
fail() {
  echo "wiki-sync: $*" >&2
  exit 2
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum | cut -d' ' -f1
  else
    shasum -a 256 | cut -d' ' -f1
  fi
}

mode='dry'
wanted=''
workdir=''
while [ "$#" -gt 0 ]; do
  case "$1" in
    --check) mode='check' ;;
    --apply)
      [ "$#" -ge 2 ] || fail '--apply needs the plan digest a dry run printed'
      mode='apply'
      wanted="$2"
      shift
      ;;
    --workdir)
      [ "$#" -ge 2 ] || fail '--workdir needs a directory'
      workdir="$2"
      shift
      ;;
    -h | --help) usage ;;
    *) usage ;;
  esac
  shift
done

[ -d "$SRC" ] || fail "no $SRC"

if [ "$mode" = 'apply' ] && [ -n "$(git -C "$ROOT" status --porcelain)" ]; then
  refuse 'the checkout has uncommitted changes: commit them first, so the sync records the' \
    'commit it publishes (the folder pages are rendered from the whole README tree)'
fi

if [ -n "$workdir" ]; then
  [ ! -e "$workdir" ] || fail "$workdir exists"
  mkdir -p "$workdir"
  tmp="$(cd "$workdir" && pwd)"
else
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
fi
wiki="$tmp/wiki"
tree="$tmp/tree"
mkdir -p "$tree"
if [ -n "${GF_WIKI_RENDER:-}" ]; then
  "$GF_WIKI_RENDER" "$tree" >/dev/null || fail "GF_WIKI_RENDER failed"
else
  node "$ROOT/scripts/readme-index.mjs" --wiki "$tree" >/dev/null || fail 'readme-index.mjs --wiki failed'
fi

# pages[i] is the wiki file name, srcs[i] the file it is published from.
pages=()
srcs=()
while IFS= read -r -d '' f; do
  pages+=("$(basename "$f")")
  srcs+=("$f")
done < <(find "$SRC" -maxdepth 1 -type f -name '*.md' ! -name 'README.md' -print0 | sort -z)
[ "${#pages[@]}" -gt 0 ] || fail "no pages in $SRC"
while IFS= read -r -d '' f; do
  name="$(basename "$f")"
  [ ! -f "$SRC/$name" ] || fail "folder page $name collides with docs/wiki/$name"
  pages+=("$name")
  srcs+=("$f")
done < <(find "$tree" -maxdepth 1 -type f -name '*.md' -print0 | sort -z)

if ! git clone --quiet "$WIKI_URL" "$wiki" 2>"$tmp/clone.err"; then
  cat "$tmp/clone.err" >&2
  refuse "cannot clone $WIKI_URL. GitHub creates a wiki's repository only when its first" \
    'page is saved in the web UI: create the first page there, then run again.'
fi
if ! git -C "$wiki" rev-parse --verify --quiet HEAD >/dev/null; then
  refuse 'the wiki has no commit: create its first page in the GitHub web UI, then run again'
fi
if [ -z "$(git -C "$wiki" ls-files -- '*.md')" ]; then
  refuse 'the wiki has no first page: create it in the GitHub web UI, then run again'
fi
wiki_head="$(git -C "$wiki" rev-parse HEAD)"
branch="$(git -C "$wiki" symbolic-ref --short HEAD)"
sync_commit="$(git -C "$wiki" log -n 1 --format='%H' --grep="^$TRAILER: " || true)"
if [ -n "$sync_commit" ]; then
  synced_from="$(git -C "$wiki" log -n 1 --format="%(trailers:key=$TRAILER,valueonly)" \
    "$sync_commit" | head -n 1 | cut -c1-12)"
  echo "last sync: wiki commit ${sync_commit:0:12} published docs/wiki at $synced_from"
else
  echo 'last sync: none (no wiki commit carries a Wiki-Sync-Source trailer)'
fi

# Classify every managed page: same, new, update (the wiki still holds what the last sync
# published) or edited (the wiki's copy differs from it, or no sync ever published the page).
changed=()
changed_src=()
classes=()
reasons=()
plan="wiki $wiki_head"
for i in "${!pages[@]}"; do
  p="${pages[$i]}"
  src="${srcs[$i]}"
  dst="$wiki/$p"
  if [ ! -f "$dst" ]; then
    class='new'
    reason='not in the wiki'
  elif cmp -s "$src" "$dst"; then
    continue
  elif [ -z "$sync_commit" ]; then
    class='edited'
    reason='no sync record: this page was never published by wiki-sync'
  elif ! git -C "$wiki" cat-file -e "$sync_commit:$p" 2>/dev/null; then
    class='edited'
    reason='created in the wiki after the last sync'
  elif [ "$(git -C "$wiki" show "$sync_commit:$p" | sha256)" = "$(sha256 <"$dst")" ]; then
    class='update'
    reason='the wiki still holds what the last sync published'
  else
    class='edited'
    reason="changed in the wiki since the last sync (${sync_commit:0:12})"
  fi
  changed+=("$p")
  changed_src+=("$src")
  classes+=("$class")
  reasons+=("$reason")
  theirs='-'
  [ -f "$dst" ] && theirs="$(sha256 <"$dst")"
  plan="$plan"$'\n'"$class $p $theirs $(sha256 <"$src")"
done

# Wiki pages no source produces: retired when a sync published them and the wiki still holds
# exactly that, otherwise left untouched (a hand-made page, or a published one edited since).
synced="$(git -C "$wiki" log --format= --name-only --grep="^$TRAILER: " | sort -u)"
unmanaged=()
while IFS= read -r f; do
  [ -n "$f" ] || continue
  keep=1
  for p in "${pages[@]}"; do
    [ "$f" = "$p" ] && keep=0
  done
  [ "$keep" -eq 1 ] || continue
  last="$(git -C "$wiki" log -n 1 --format='%H' --grep="^$TRAILER: " -- "$f")"
  if grep -qxF -- "$f" <<<"$synced" && [ -n "$last" ] &&
    git -C "$wiki" cat-file -e "$last:$f" 2>/dev/null &&
    [ "$(git -C "$wiki" show "$last:$f" | sha256)" = "$(sha256 <"$wiki/$f")" ]; then
    changed+=("$f")
    changed_src+=('')
    classes+=('retired')
    reasons+=("no source produces it any more; the wiki still holds what sync ${last:0:12} published")
    plan="$plan"$'\n'"retired $f $(sha256 <"$wiki/$f") -"
  else
    unmanaged+=("$f")
  fi
done < <(git -C "$wiki" ls-files -- '*.md')
digest="$(printf '%s\n' "$plan" | sha256)"

edited=0
for c in "${classes[@]+"${classes[@]}"}"; do
  [ "$c" = 'edited' ] && edited=$((edited + 1))
done

if [ "$mode" = 'check' ]; then
  if [ "${#changed[@]}" -eq 0 ]; then
    echo "wiki-sync --check: the wiki matches docs/wiki and the folder pages (${#pages[@]} page(s))"
    exit 0
  fi
  echo "wiki-sync --check: ${#changed[@]} of ${#pages[@]} page(s) differ" \
    '(run without flags for the diff):' >&2
  for i in "${!changed[@]}"; do
    echo "  ${classes[$i]} ${changed[$i]}: ${reasons[$i]}" >&2
  done
  exit 1
fi

if [ "$mode" = 'dry' ]; then
  for ((i = 0; i < ${#changed[@]}; i++)); do
    p="${changed[$i]}"
    echo
    echo "=== $p: ${classes[$i]} (${reasons[$i]})"
    before="$wiki/$p"
    [ -f "$before" ] || before='/dev/null'
    after="${changed_src[$i]:-/dev/null}"
    diff -u --label "wiki/$p" --label "source/$p" "$before" "$after" || true
  done
  echo
  if [ "${#unmanaged[@]}" -gt 0 ]; then
    echo "left untouched (in the wiki, in neither docs/wiki nor the README tree): ${unmanaged[*]}"
  fi
  if [ "${#changed[@]}" -eq 0 ]; then
    echo "the wiki matches docs/wiki and the folder pages (${#pages[@]} page(s)); nothing to apply"
    exit 0
  fi
  echo "plan: ${#changed[@]} of ${#pages[@]} page(s) would change," \
    "$edited of them edited outside wiki-sync"
  if [ "$edited" -gt 0 ]; then
    echo 'applying overwrites those edits: bring them into docs/wiki first if they should stay'
  fi
  echo "plan digest: $digest"
  echo "to publish exactly this diff: scripts/wiki-sync.sh --apply $digest"
  exit 0
fi

# --apply: only the plan whose diff was shown, against the same wiki head.
if [ "$wanted" != "$digest" ]; then
  refuse 'the plan changed since its diff was shown (the wiki or docs/wiki moved):' \
    'run scripts/wiki-sync.sh again and review the new diff'
fi
if [ "${#changed[@]}" -eq 0 ]; then
  echo 'wiki-sync: nothing to apply'
  exit 0
fi
source_sha="$(git -C "$ROOT" rev-parse HEAD)"
for i in "${!changed[@]}"; do
  if [ "${classes[$i]}" = 'retired' ]; then
    git -C "$wiki" rm --quiet -- "${changed[$i]}"
  else
    cp "${changed_src[$i]}" "$wiki/${changed[$i]}"
    git -C "$wiki" add -- "${changed[$i]}"
  fi
done
{
  echo "docs(wiki): sync ${#changed[@]} page(s) from docs/wiki and the README tree at ${source_sha:0:12}"
  echo
  for i in "${!changed[@]}"; do
    echo "- ${changed[$i]}: ${classes[$i]}"
  done
  echo
  echo "Wiki-Sync-Plan: $digest"
  echo "$TRAILER: $source_sha"
} >"$tmp/message"
git -C "$wiki" commit --quiet -F "$tmp/message"
if ! git -C "$wiki" push --quiet origin "HEAD:$branch"; then
  refuse 'push refused (the wiki moved?): run scripts/wiki-sync.sh again and review the new diff'
fi
published="$(git -C "$wiki" rev-parse --short=12 HEAD)"
echo "wiki-sync: published ${#changed[@]} page(s) as wiki commit $published"
