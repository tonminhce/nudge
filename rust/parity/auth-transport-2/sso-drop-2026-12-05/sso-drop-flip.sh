#!/bin/sh
# Prove the /auth/sso/exchange-token drop: the frame pins must stay green on the tree as edited, and
# must go RED when the REST registration is restored from HEAD. Builds into the lane's own target dir
# with -j 1 so a concurrent gate leg is not starved. No database is seeded: every leg here is answered
# before any pool is touched, so NUDGE_TEST_DATABASE_URL is deliberately absent and stamped.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
OUT=$D/sso-drop-flip.log
SSO=$WT/rust/crates/server/src/auth/sso.rs
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
mkdir -p "$D"
cd "$WT/rust" || exit 2

FRAME=cannot_route
PLANE=the_sso_exchange_token_flow_is_routed_on_the_metadata_plane_only

echo "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD)" | tee "$OUT"
echo "ENV CARGO_TARGET_DIR=$CARGO_TARGET_DIR jobs=1" | tee -a "$OUT"
echo "ENV NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-UNSET} TEST_REDIS_URL=${TEST_REDIS_URL:-UNSET}" | tee -a "$OUT"
echo "ENV fleet harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') cargo=$(pgrep -x cargo | wc -l | tr -d ' ')" | tee -a "$OUT"

cp "$SSO" /tmp/sso.rs.dropped
git -C "$WT" show HEAD:rust/crates/server/src/auth/sso.rs > /tmp/sso.rs.head

echo "--- baseline frame pins" | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- $FRAME >> "$OUT" 2>&1
A=$?
echo "== BASELINE_FRAME rc=$A failed=$(grep -c '\.\.\. FAILED' "$OUT") result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"

echo "--- baseline metadata-plane pin" | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- $PLANE >> "$OUT" 2>&1
B=$?
echo "== BASELINE_PLANE rc=$B failed=$(grep -c '\.\.\. FAILED' "$OUT") result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"

echo "--- baseline auth::routes::tests module" | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- auth::routes::tests >> "$OUT" 2>&1
C=$?
echo "== BASELINE_MODULE rc=$C failed=$(grep -c '\.\.\. FAILED' "$OUT") result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"

if [ "$A" -ne 0 ] || [ "$B" -ne 0 ] || [ "$C" -ne 0 ]; then
  echo "ABORT a baseline leg is not green, the flip verdict would be unreadable" | tee -a "$OUT"
  cp /tmp/sso.rs.dropped "$SSO"
  exit 1
fi

echo "--- flip: restore the REST registration and handler from HEAD" | tee -a "$OUT"
cp /tmp/sso.rs.head "$SSO"
grep -c 'exchange-token' "$SSO" | sed 's/^/   REST_SSO_REGISTRATION_LINES=/' | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- $FRAME >> "$OUT" 2>&1
FA=$?
echo "== FLIP_FRAME rc=$FA failed=$(grep -c '\.\.\. FAILED' "$OUT") result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"
grep '\.\.\. FAILED' "$OUT" | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- $PLANE >> "$OUT" 2>&1
FB=$?
echo "== FLIP_PLANE rc=$FB failed=$(grep -c '\.\.\. FAILED' "$OUT") result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"
grep '\.\.\. FAILED' "$OUT" | tail -2 | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
if [ "$FA" -eq 101 ] && [ "$FB" -eq 101 ]; then
  echo "FLIP_VERDICT BOTH_PINS_BIT" | tee -a "$OUT"
else
  echo "FLIP_VERDICT DID_NOT_BIT frame=$FA plane=$FB (rc=101 with no test result line is a compile error)" | tee -a "$OUT"
fi

cp /tmp/sso.rs.dropped "$SSO"
if cmp -s "$SSO" /tmp/sso.rs.dropped; then
  echo "RESTORE sso=byte_identical" | tee -a "$OUT"
else
  echo "RESTORE sso=CHECK" | tee -a "$OUT"
fi
cargo test -j 1 -p nudge-server --lib -- $FRAME >> "$OUT" 2>&1
RA=$?
cargo test -j 1 -p nudge-server --lib -- $PLANE >> "$OUT" 2>&1
RB=$?
echo "== RESTORED frame_rc=$RA plane_rc=$RB result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"
echo "DIRTY=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')" | tee -a "$OUT"
echo "RUN_DONE=$(date -u +%FT%TZ)" | tee -a "$OUT"
