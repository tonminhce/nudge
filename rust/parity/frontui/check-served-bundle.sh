#!/bin/sh
# Proves the bundle a browser would actually load matches the CSS sources, BEFORE any parity leg is scored.
# A measured divergence in a served-bundle-only property (z-index, caret-color) is an instrument event when
# the dist is older than the asset it was built from — the coverage census recorded exactly this for the
# toast stacking tier and the input caret. Stamps, never asserts: the caller decides.
#
# usage: sh rust/parity/frontui/check-served-bundle.sh [port-origin]
set -eu
# Repo-rooted, because a caller that runs this from rust/ used to print SRC_MISSING for a file that exists.
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$REPO"
ORIGIN="${1:-}"
# grep -c prints the count and exits 1 when it is 0, so the count is captured, never chained with ||.
count() { n=$(grep -c "$2" "$1" 2>/dev/null || true); [ -n "$n" ] || n=0; printf '%s' "$n"; }
{
  echo "served_bundle_check $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  for dir in rust/crates/front-app; do
    src="$dir/assets/style.css"
    [ -f "$src" ] || { echo "SRC_MISSING=$src"; continue; }
    newest_dist=$(ls -t "$dir"/dist/style-*.css 2>/dev/null | head -1 || true)
    if [ -z "$newest_dist" ]; then
      echo "DIST_MISSING=$dir/dist/style-*.css — no served stylesheet; a capture here is not a code verdict"
      continue
    fi
    src_m=$(stat -f %m "$src"); dst_m=$(stat -f %m "$newest_dist")
    skew=$(( (dst_m < src_m) ? (src_m - dst_m) / 60 : 0 ))
    echo "DIST=$newest_dist skew_min=$skew src=$(date -r $src_m '+%F %T') dist=$(date -r $dst_m '+%F %T')"
    if [ "$skew" -gt 0 ]; then
      echo "SERVED_BUNDLE_STALE=1 — the dist predates $src by ${skew} min; rebuild via sh rust/tools/build-frontend.sh before measuring"
    else
      echo "SERVED_BUNDLE_STALE=0"
    fi
    # property probes: the rule the sources claim vs what the served bundle actually carries
    while IFS='|' read -r label grep_pat; do
      want=$(count "$src" "$grep_pat")
      have=$(count "$newest_dist" "$grep_pat")
      echo "PROBE[$label] sources=$want served=$have $( [ "$want" = "$have" ] && echo MATCH || echo DIVERGED )"
    done <<'RULES'
caret-color|caret-color
toast-z-10002|t-toast-viewport {[^}]*z-index: 10002
toast-z-lastlayer|t-toast-viewport {[^}]*z-index: var(--t-last-layer-z-index)
RULES
  done
  if [ -n "$ORIGIN" ]; then
    css=$(curl -s --max-time 8 "$ORIGIN/" 2>/dev/null | grep -o 'style-[0-9a-f]*\.css' | head -1 || true)
    echo "HTML_LINKED_BUNDLE=${css:-none}"
    if [ -n "$css" ]; then
      css_text=$(curl -s --max-time 8 "$ORIGIN/$css" 2>/dev/null)
      have=$(printf '%s' "$css_text" | grep -c "caret-color" || true); [ -n "$have" ] || have=0
      echo "LIVE_SERVED_caret_color=$have"
    fi
  fi
}
