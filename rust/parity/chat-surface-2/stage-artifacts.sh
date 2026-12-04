#!/bin/sh
# Stage the tracked reference-half artifacts for chat-surface-2.
# Raw dumps stay in /tmp; only projections + cited JSON + cited PNGs are copied.
# The core2 label is the Escape-patched index re-run: only its tallies are cited, so
# it keeps summary/states/targets/wire and drops the projections and screenshots that
# duplicate the core run.
set -e
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/chat-surface-2/rust/parity/chat-surface-2
SRC=/tmp
TOOLS="$WT"
for theme in light dark; do
  for label in core core2 hash bar named kf; do
    d="$SRC/cs2-ref-$theme-$label"
    [ -d "$d" ] || continue
    out="$WT/artifacts/$theme-$label"
    mkdir -p "$out"
    if [ "$label" = core2 ]; then
      for f in "$d"/summary-*.json "$d"/*-states-*.json "$d"/*-targets-*.json "$d"/*-wire-*.json; do
        [ -e "$f" ] || continue
        cp "$f" "$out/"
      done
      echo "== $theme-$label: $(ls "$out" | wc -l) files $(du -ck "$out" | tail -1 | cut -f1)K"
      continue
    fi
    for f in "$d"/*-"$theme"-dom.json; do
      [ -e "$f" ] || continue
      base=$(basename "$f" | sed "s/-dom\.json$/-main.json/")
      python3 "$TOOLS/project-dom.py" "$f" "$out/$base" 8 >/dev/null 2>&1 || true
      big=$(wc -c < "$out/$base" 2>/dev/null || echo 0)
      if [ "$big" -gt 900000 ]; then
        python3 "$TOOLS/project-dom.py" "$f" "$out/$base" 4 >/dev/null 2>&1 || true
        echo "reduced_depth4 $theme-$label $base $(wc -c < "$out/$base")"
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
    echo "== $theme-$label: $(ls "$out" | wc -l) files $(du -ck "$out" | tail -1 | cut -f1)K"
  done
done
echo "TOTAL $(du -ck "$WT/artifacts" | tail -1 | cut -f1)K"
