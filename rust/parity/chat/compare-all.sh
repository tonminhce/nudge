#!/usr/bin/env bash
# Compare every saved port capture against the committed reference capture.
# Usage: NUDGE_WORKTREE=<root> bash rust/parity/chat/compare-all.sh <port-light-dir> <port-dark-dir> <out-dir>
set -uo pipefail

ROOT=${NUDGE_WORKTREE:-$(cd "$(dirname "$0")/../../.." && pwd)}
LIGHT=${1:-/tmp/chat-port-light}
DARK=${2:-/tmp/chat-port-dark}
OUT=${3:-/tmp/chat-cmp}
REF="$ROOT/rust/parity/chat/reference"
mkdir -p "$OUT"

dom() {
  local name=$1 ref=$2 port=$3
  cp "$port" "$OUT/$name-dom.json"
  local line
  line=$(python3 "$ROOT/rust/parity/chat/compare-chat-dom.py" "$ref" "$OUT/$name-dom.json" "$OUT/cmp-$name.json" | head -1)
  echo "DOM $name $line"
}

pixel() {
  local name=$1 ref=$2 port=$3
  python3 "$ROOT/rust/tools/compare-objects-plane-pixels.py" "$ref" "$port" \
    --diff "$OUT/$name-pixel.png" 2>/dev/null |
    python3 -c "import json,sys; d=json.load(sys.stdin); print('PIXEL $name ratio=%s diff=%s sameSize=%s' % (d['differentRatio'], d['differentPixels'], d['sameSize']))"
}

uuid=00000000-0000-4000-8000-000000000000
slug=${uuid//-/_}

dom chat-light "$REF/_chat-light-dom.json" "$LIGHT/_chat-light-dom.json"
dom chat-thread-light "$REF/_chat_${slug}-light-dom.json" "$LIGHT/_chat_${slug}-light-dom.json"
dom chat-badsplat-light "$REF/_chat_thread_not_a_uuid-light-dom.json" "$LIGHT/_chat_thread_not_a_uuid-light-dom.json"
dom inbox-light "$REF/_inbox-light-dom.json" "$LIGHT/_inbox-light-dom.json"
dom chat-dark "$REF/_chat-dark-dom.json" "$DARK/_chat-dark-dom.json"
dom chat-thread-dark "$REF/_chat_${slug}-dark-dom.json" "$DARK/_chat_${slug}-dark-dom.json"

pixel chat-light "$REF/_chat-light.png" "$LIGHT/_chat-light.png"
pixel chat-thread-light "$REF/_chat_${slug}-light.png" "$LIGHT/_chat_${slug}-light.png"
pixel chat-dark "$REF/_chat-dark.png" "$DARK/_chat-dark.png"
pixel chat-thread-dark "$REF/_chat_${slug}-dark.png" "$DARK/_chat_${slug}-dark.png"
