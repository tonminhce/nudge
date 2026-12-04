#!/bin/sh
# The pair: for every surface captured on BOTH halves, run the repo's existing two-sided DOM
# comparator (rust/parity/chat/compare-chat-dom.py, the instrument the #235 chat leg used) plus the
# existing pixel differ, so each surface gets one residual delta count instead of a prose comparison.
#
# Raw dumps live in /tmp (regenerate with ref-run.sh / port-run.sh); only the compact per-surface
# summaries are staged under artifacts/pairs/. Every leg echoes an rc marker; the verdict is read from
# PAIR_<surface>_<theme>_RC= / PIXPAIR_<surface>_<theme>_RC= / PAIRS_DONE, never from the wrapper exit code.
#
# A surface is pairable only if BOTH dumps carry div[data-page-surface=main]; the port's settings pages
# do not (row #201-e), so the comparator's SystemExit is recorded as NOT_PAIRABLE rather than a zero.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
DIR="$WORKTREE/rust/parity/chat-surface-2"
CMP="$WORKTREE/rust/parity/chat/compare-chat-dom.py"
PIX="$WORKTREE/rust/tools/compare-objects-plane-pixels.py"
OUT=${OUT:-/tmp/cs2-pairs}
THEMES=${THEMES:-"light dark"}
# the capture slugifies the thread uuid (dashes to underscores) for its file names
UUID=00000000_0000_4000_8000_000000000000
mkdir -p "$OUT"
for tool in python3 node; do
  command -v "$tool" >/dev/null || { printf 'missing %s\n' "$tool" >&2; exit 3; }
done
[ -f "$CMP" ] || { printf 'no comparator at %s\n' "$CMP" >&2; exit 1; }

# surface label : dump slug : pass label
pair() {
  surface=$1
  slug=$2
  shift 2
  for theme in $THEMES; do
    refdir="/tmp/cs2-ref-$theme-$1"
    portdir="/tmp/cs2-port-$theme-$2"
    ref="$refdir/_${slug}-${theme}-dom.json"
    port="$portdir/_${slug}-${theme}-dom.json"
    if [ ! -f "$ref" ] || [ ! -f "$port" ]; then
      echo "PAIR_${surface}_${theme}_SKIPPED=1 missing=$( [ -f "$ref" ] || echo ref )$( [ -f "$port" ] || echo port )"
      continue
    fi
    set +e
    python3 "$CMP" "$ref" "$port" "$OUT/$surface-$theme.json" > "$OUT/$surface-$theme.txt" 2>&1
    rc=$?
    set -e
    echo "PAIR_${surface}_${theme}_RC=$rc"
    [ "$rc" = 0 ] || { sed -n '1,2p' "$OUT/$surface-$theme.txt"; continue; }
    # the same two screenshots, compared by the differ the pixel legs already use
    refpng="$refdir/_${slug}-${theme}.png"
    portpng="$portdir/_${slug}-${theme}.png"
    if [ -f "$refpng" ] && [ -f "$portpng" ]; then
      set +e
      python3 "$PIX" "$refpng" "$portpng" --diff "$OUT/$surface-$theme-diff.png" > "$OUT/$surface-$theme-pixel.json" 2>&1
      echo "PIXPAIR_${surface}_${theme}_RC=$?"
      set -e
    else
      echo "PIXPAIR_${surface}_${theme}_SKIPPED=1"
    fi
  done
}

pair chat chat core core
# The rules pass dumps /chat without touching any control, so this is the composer's idle state
# paired against the reference's idle state on the same instrument.
pair chat-idle chat rules rules
pair chat-thread "chat_$UUID" core core
pair inbox inbox core core
pair agents agents core core
pair chat-typing chat typing typing
pair chat-thread-typing "chat_$UUID" typing typing
pair chat-menu chat menu menu
echo "PAIRS_DONE"
