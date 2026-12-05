#!/bin/sh
# Reference-side record-detail contract. This starts no cargo and no trunk build: it signs into the
# running reference over the browser and reads one record route, so the port half can be captured
# later against a rebuilt bundle without re-deriving the reference's shape from port markup.
#
# The record id comes from a read-only census of the reference's parity workspace
# (workspace_bs1q9gshl7viwnh7q29z7gi5q, the one carrying 8 people and the name the captures scan).
# The port's own fixture uses a different id, so each side navigates its own route.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT_DIR="$REPO/rust/parity/frontui/show-page"
REF_ID=${REF_ID:-1ca0b072-70da-426b-93ce-7aee9c2f210e}
REF_ORIGIN=${REF_ORIGIN:-http://127.0.0.1:3001}

if ! curl -s -o /dev/null --max-time 5 "$REF_ORIGIN/healthz"; then
  echo "REF_UNREACHABLE=$REF_ORIGIN - the reference container is part of the gate environment, start it, do not substitute another host"
  exit 3
fi

CAPTURE_TARGET=reference \
CAPTURE_ORIGIN="$REF_ORIGIN" \
CAPTURE_ROUTE="/objects/people/$REF_ID" \
CAPTURE_ROW='Bob Diaz' \
CAPTURE_SKIP_CLICK=1 \
CAPTURE_MODE=html \
CAPTURE_ROOT_EXPR="document.querySelector('[data-record-show-page-body]') || document.querySelector('main') || document.body" \
CAPTURE_OUT="$OUT_DIR/reference-record.html.json" \
  node "$REPO/rust/tools/capture-show-page.mjs"
echo "REF_RECORD_RC=$?"
