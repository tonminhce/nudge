#!/bin/sh
# Stage the tracked artifacts for the chat-surface DOM pair.
# Raw dumps stay in /tmp; only projections + cited JSON + cited PNGs are copied.
# The reference half lands in artifacts/<theme>-<label>, the port half in
# artifacts/port-<theme>-<label>, from the same instrument and the same labels.
# The core2 label is the Escape-patched reference index re-run: only its tallies are cited, so
# it keeps summary/states/targets/wire and drops the projections and screenshots that
# duplicate the core run.
set -e
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/chat-surface-2/rust/parity/chat-surface-2
SRC=/tmp
TOOLS="$WT"
SIDES=${SIDES:-"ref port"}
LABELS=${LABELS:-"core core2 hash bar named kf paths typing menu rules"}

stage() {
  side=$1   # ref | port
  theme=$2
  label=$3
  d="$SRC/cs2-$side-$theme-$label"
  [ -d "$d" ] || return 0
  out="$WT/artifacts/$theme-$label"
  [ "$side" = port ] && out="$WT/artifacts/port-$theme-$label"
  mkdir -p "$out"
  if [ "$label" = core2 ]; then
    for f in "$d"/summary-*.json "$d"/*-states-*.json "$d"/*-targets-*.json "$d"/*-wire-*.json; do
      [ -e "$f" ] || continue
      cp "$f" "$out/"
    done
    echo "== $(basename "$out"): $(ls "$out" | wc -l) files $(du -ck "$out" | tail -1 | cut -f1)K"
    return 0
  fi
  for f in "$d"/*-"$theme"-dom.json; do
    [ -e "$f" ] || continue
    base=$(basename "$f" | sed "s/-dom\.json$/-main.json/")
    python3 "$TOOLS/project-dom.py" "$f" "$out/$base" 8 >/dev/null 2>&1 || true
    big=$(wc -c < "$out/$base" 2>/dev/null || echo 0)
    if [ "$big" -gt 900000 ]; then
      python3 "$TOOLS/project-dom.py" "$f" "$out/$base" 4 >/dev/null 2>&1 || true
      echo "reduced_depth4 $(basename "$out") $base $(wc -c < "$out/$base")"
    fi
  done
  for f in "$d"/*-states-*.json "$d"/*-targets-*.json "$d"/*-wire-*.json \
           "$d"/*-typing-*.json "$d"/*-named-*.json "$d"/summary-*.json \
           "$d"/tabs-*.json "$d"/tab-hover-*.json "$d"/*-keyframes-*.json; do
    [ -e "$f" ] || continue
    cp "$f" "$out/"
  done
  for f in $(ls "$d" 2>/dev/null | grep -- "-$theme\.png\$"); do
    case "$f" in
      *-load*|*-hover*|*-typing*) continue ;;
    esac
    cp "$d/$f" "$out/"
  done
  for f in "$d"/_chat-load*-"$theme".png "$d"/_chat_00000000*-load*-"$theme".png "$d"/_chat-typing-"$theme".png; do
    [ -e "$f" ] || continue
    cp "$f" "$out/"
  done
  for f in $(ls "$d" 2>/dev/null | grep -- "-hover-" | grep -Ev -- "-t[0-9]+-hover-"); do
    cp "$d/$f" "$out/"
  done
  for f in "$d"/tab-initial-"$theme".png "$d"/tab-active-tools-"$theme".png; do
    [ -e "$f" ] || continue
    cp "$f" "$out/"
  done
  # The rules pass writes the button rule buckets and the composer rule census; §12.4 cites them and
  # they are the only tracked evidence for an appearance the reference cannot reach live.
  for f in "$d"/composer-buttons-"$theme".json "$d"/composer-rules-"$theme".json; do
    [ -e "$f" ] || continue
    cp "$f" "$out/"
  done
  # The projections carry no rects, so the geometry digest is what backs the two-sided
  # container table; it is derived from the raw dump and is small enough to track.
  for f in "$d"/_chat-"$theme"-dom.json "$d"/_chat_00000000_*-"$theme"-dom.json \
           "$d"/_settings_ai-"$theme"-dom.json "$d"/_settings_ai_models-"$theme"-dom.json \
           "$d"/_agents-"$theme"-dom.json; do
    [ -e "$f" ] || continue
    base=$(basename "$f" | sed "s/-dom\.json$/-geometry.json/")
    python3 "$TOOLS/geometry.py" "$f" "$out/$base" >/dev/null 2>&1 || true
  done
  echo "== $(basename "$out"): $(ls "$out" | wc -l) files $(du -ck "$out" | tail -1 | cut -f1)K"
}

for side in $SIDES; do
  for theme in light dark; do
    for label in $LABELS; do
      stage "$side" "$theme" "$label"
    done
  done
done
# The pixel reports are small JSON; the diff PNGs they name are ~5 MB each and stay in /tmp.
if [ -d /tmp/cs2-pixdiff ]; then
  mkdir -p "$WT/artifacts/pixdiff"
  cp /tmp/cs2-pixdiff/*.json "$WT/artifacts/pixdiff/" 2>/dev/null || true
  echo "== pixdiff: $(ls "$WT/artifacts/pixdiff" | wc -l) files"
fi
# The pair run (pair-diff.sh) is the per-surface residual census: differ JSON, its text leg, the
# pixel report, and the ~50 KB diff PNG each leg produces. Small enough to track whole, unlike the
# raw dumps, which stay in /tmp.
if [ -d /tmp/cs2-pairs ]; then
  mkdir -p "$WT/artifacts/pairs"
  cp /tmp/cs2-pairs/*.json /tmp/cs2-pairs/*.txt /tmp/cs2-pairs/*.png "$WT/artifacts/pairs/" 2>/dev/null || true
  echo "== pairs: $(ls "$WT/artifacts/pairs" | wc -l) files $(du -ck "$WT/artifacts/pairs" | tail -1 | cut -f1)K"
fi
# The settings legs (pair-settings.py) root the port at its <main> element because the port emits no
# data-page-surface there (#201-e). Their diff PNGs are ~220 KB each, so only the reports are tracked.
if [ -d /tmp/cs2-pairs-settings ]; then
  mkdir -p "$WT/artifacts/pairs-settings"
  cp /tmp/cs2-pairs-settings/*.json /tmp/cs2-pairs-settings/*.txt "$WT/artifacts/pairs-settings/" 2>/dev/null || true
  echo "== pairs-settings: $(ls "$WT/artifacts/pairs-settings" | wc -l) files $(du -ck "$WT/artifacts/pairs-settings" | tail -1 | cut -f1)K"
fi
echo "TOTAL $(du -ck "$WT/artifacts" | tail -1 | cut -f1)K"
