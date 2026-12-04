#!/bin/sh
# Pixel pairs for the chat-surface DOM pair. Reuses the repo's dependency-free PNG differ
# (rust/tools/compare-objects-plane-pixels.py) instead of adding a second implementation.
#
# Both halves are captured at 1440x900 CSS with deviceScaleFactor 2, so every tracked screenshot is
# 2880x1800 and the tool's sameSize guard passes without rescaling. No colour-space conversion is
# applied here: the reference reports display-p3 colours and this compares the rendered bytes.
#
# REF_LABEL maps a port dir to the reference dir holding its pair (the tracked light reference core
# re-run is label=core2, which drops screenshots, so pixels come from the original core pass).
set -e
DIR=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$DIR/../../.." && pwd)
OUT=${OUT:-/tmp/cs2-pixdiff}
THEMES=${THEMES:-"light dark"}
mkdir -p "$OUT"
command -v python3 >/dev/null || { echo 'missing python3' >&2; exit 3; }

pair() {
  theme=$1
  slug=$2
  extra=${3:-}
  label=${4:-core}
  reff="/tmp/cs2-ref-$theme-$label/${slug}${extra}-${theme}.png"
  portf="/tmp/cs2-port-$theme-$label/${slug}${extra}-${theme}.png"
  [ -f "$reff" ] || { echo "MISSING_REF $theme $label $reff"; return 0; }
  [ -f "$portf" ] || { echo "MISSING_PORT $theme $label $portf"; return 0; }
  for tol in 2 8; do
    echo "---- $theme $label ${slug}${extra} tol=$tol"
    set +e
    python3 "$REPO/rust/tools/compare-objects-plane-pixels.py" "$reff" "$portf" \
      --tolerance "$tol" --diff "$OUT/${label}-${slug}${extra}-${theme}-t${tol}-diff.png" \
      > "$OUT/${label}-${slug}${extra}-${theme}-t${tol}.json" 2>&1
    rc=$?
    set -e
    echo "PIX_${theme}_${label}_${slug}${extra}_t${tol}_RC=$rc"
    python3 -c "
import json
try:
    d=json.load(open('$OUT/${label}-${slug}${extra}-${theme}-t${tol}.json'))
    print('  sizes',d.get('referenceSize'),d.get('nudgeSize'),'same',d.get('sameSize'),
          'diff',d.get('differentPixels'),'of',d.get('totalPixels'),'ratio',d.get('differentRatio'))
except Exception as e:
    print('  unparseable:',e)
"
  done
}

for theme in $THEMES; do
  pair "$theme" _chat
  pair "$theme" "_chat_00000000_0000_4000_8000_000000000000"
  pair "$theme" _chat -typing typing
  pair "$theme" "_chat_00000000_0000_4000_8000_000000000000" -typing typing
done
echo "PIXDIFF_DONE"
