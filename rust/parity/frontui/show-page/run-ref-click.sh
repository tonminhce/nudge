#!/bin/sh
# Ask the reference itself what a record route looks like: navigate the people index, click the row, and
# record the resulting href. This is the check that decides whether the record-detail leg is a route the
# reference serves or only a panel over the index.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT_DIR="$REPO/rust/parity/frontui/show-page"
REF_ORIGIN=${REF_ORIGIN:-http://127.0.0.1:3001}

curl -s -o /dev/null --max-time 5 "$REF_ORIGIN/healthz" || { echo "REF_UNREACHABLE=$REF_ORIGIN"; exit 3; }

CAPTURE_TARGET=reference \
CAPTURE_ORIGIN="$REF_ORIGIN" \
CAPTURE_ROUTE="/objects/people" \
CAPTURE_ROW='Bob Diaz' \
CAPTURE_MODE=html \
CAPTURE_NETWORK=1 \
CAPTURE_OUT="$OUT_DIR/reference-panel-click.json" \
  node "$REPO/rust/tools/capture-show-page.mjs"
echo "REF_CLICK_RC=$?"
