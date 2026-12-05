#!/bin/sh
# Appends a section inside the single GENERATED ui-parity-diff marker pair and stamps the before/after
# geometry, because a splice that lands after END silently leaves the ledger, and one that duplicates a
# marker pair breaks the coordinator's batch fold.
#
# usage: sh rust/parity/frontui/splice-section.sh <markdown-file>
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
DOC="$REPO/rust/parity/frontui/ui-parity-diff.md"
SEC="${1:?usage: splice-section.sh <markdown-file>}"
[ -f "$SEC" ] || { echo "SECTION_MISSING=$SEC"; exit 2; }
[ "$(grep -c '^<!-- BEGIN GENERATED ui-parity-diff' "$DOC")" = "1" ] || { echo "PRE_BEGIN_MARKERS!=1"; exit 3; }
[ "$(grep -c '^<!-- END GENERATED ui-parity-diff' "$DOC")" = "1" ] || { echo "PRE_END_MARKERS!=1"; exit 3; }
before=$(wc -l < "$DOC")
if grep -qxF -- "$(sed -n '/[^[:space:]]/{p;q;}' "$SEC")" "$DOC"; then
  echo "ALREADY_SPLICED — the section heading is present; refusing to append a second copy"
  exit 4
fi
endline=$(grep -n '^<!-- END GENERATED ui-parity-diff' "$DOC" | cut -d: -f1)
cp "$DOC" "$DOC.presplice"
{
  sed -n "1,$((endline - 1))p" "$DOC"
  cat "$SEC"
  sed -n "${endline},\$p" "$DOC"
} > "$DOC.new"
mv "$DOC.new" "$DOC"
rm -f "$DOC.presplice"
after=$(wc -l < "$DOC")
begB=$(grep -c '^<!-- BEGIN GENERATED ui-parity-diff' "$DOC")
endB=$(grep -c '^<!-- END GENERATED ui-parity-diff' "$DOC")
lastline=$(tail -1 "$DOC")
anchor=$(sed -n '/[^[:space:]]/{p;q;}' "$SEC")
echo "section_heading=$anchor"
echo "section_line=$(grep -nF -- "$anchor" "$DOC" | head -1 | cut -d: -f1)"
echo "lines before=$before after=$after added=$((after - before))"
echo "markers begin=$begB end=$endB (must both be 1)"
echo "end_is_last_line=$([ "$lastline" = '<!-- END GENERATED ui-parity-diff -->' ] && echo yes || echo "no: $lastline")"
echo "diffstat_vs_head=$(git -C "$REPO" diff --numstat -- rust/parity/frontui/ui-parity-diff.md | tr '\t' ' ')"
