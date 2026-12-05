#!/bin/sh
# Prove the still-mounted frame pin: capture what each of the 18 rest-route-extra paths answers today,
# then show the pin bites when one of them is unmounted.
#
# Run only while no canonical gate harness is alive (the caller in gate-hold-flips checks this). Builds
# into the lane's own CARGO_TARGET_DIR, never rust/target. Nothing here seeds a database: the legs are
# anonymous refusals answered before any pool is touched, so NUDGE_TEST_DATABASE_URL is deliberately
# absent and the stamp records that so a reader can tell a green from a false green.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05
OUT=$D/mounted-frame-2026-12-05.log
TWO=$WT/rust/crates/server/src/auth/two_factor.rs
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
cd "$WT/rust" || exit 2

MOUNTED=every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one
echo "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD)" | tee "$OUT"
echo "ENV CARGO_TARGET_DIR=$CARGO_TARGET_DIR jobs=1" | tee -a "$OUT"
echo "ENV NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-UNSET} TEST_REDIS_URL=${TEST_REDIS_URL:-UNSET}" | tee -a "$OUT"
if [ -n "${TEST_REDIS_URL:-}" ]; then RLEG=exported-TEST_REDIS_URL; else RLEG=reserved-fallback-host; fi
echo "ENV redis_leg_used_by_the_pins=$RLEG" | tee -a "$OUT"
echo "ENV fleet ws=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')" | tee -a "$OUT"

# The three frame pins share the substring `cannot_route`, so one filter scores the dropped set, the
# text pin and the mounted set together and the matched count is visible on one line.
echo "--- baseline, all three frame pins, --nocapture for the mounted census" | tee -a "$OUT"
cargo test -j 1 -p nudge-server --lib -- cannot_route --nocapture >> "$OUT" 2>&1
BASE=$?
echo "== BASELINE rc=$BASE matched=$(grep -c '^test auth::routes::tests::.*ok$' "$OUT") failed=$(grep -c '\.\.\. FAILED' "$OUT")" | tee -a "$OUT"
grep '^test result:' "$OUT" | tail -3 | sed 's/^/   /' | tee -a "$OUT"
grep -c '^MOUNTED_LEG' "$OUT" | sed 's/^/LEGS_CAPTURED=/' | tee -a "$OUT"

if [ "$BASE" -ne 0 ]; then
  echo "ABORT baseline is not green, the flip verdict would be unreadable" | tee -a "$OUT"
  exit 1
fi

# Flip: unmount one still-registered path. The pin must go red naming itself, because the path now
# answers the reference frame the differ's fallback produces.
BAK=/tmp/two_factor.mounted-flip.bak
cp "$TWO" "$BAK"
python3 - "$TWO" <<'PY'
import sys
p = sys.argv[1]
t = open(p).read()
needle = '.route("/auth/otp/verify", post(verify_method))'
assert t.count(needle) == 1, "flip anchor is not unique: %d" % t.count(needle)
open(p, "w").write(t.replace(needle, ""))
print("applied: removed the /auth/otp/verify registration")
PY
cargo test -j 1 -p nudge-server --lib -- "$MOUNTED" >> "$OUT" 2>&1
FLIP=$?
echo "== FLIP_UNMOUNT rc=$FLIP result=$(grep '^test result:' "$OUT" | tail -1) failed=$(grep -c '\.\.\. FAILED' "$OUT")" | tee -a "$OUT"
grep '\.\.\. FAILED' "$OUT" | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
if [ "$FLIP" -eq 101 ] && grep -q "$MOUNTED" "$OUT"; then
  echo "FLIP_VERDICT BITES_EXPECTED_PIN" | tee -a "$OUT"
elif [ "$FLIP" -eq 101 ]; then
  echo "FLIP_VERDICT RED_ON_A_DIFFERENT_PIN - read the FAILED lines" | tee -a "$OUT"
else
  echo "FLIP_VERDICT DID_NOT_BIT (rc=$FLIP; rc=101 with no test result line is a compile error)" | tee -a "$OUT"
fi

git -C "$WT" checkout -- rust/crates/server/src/auth/two_factor.rs
if cmp -s "$TWO" "$BAK"; then
  echo "RESTORE two_factor=byte_identical" | tee -a "$OUT"
else
  echo "RESTORE two_factor=CHECK" | tee -a "$OUT"
fi
cargo test -j 1 -p nudge-server --lib -- cannot_route >> "$OUT" 2>&1
REST=$?
echo "== RESTORED rc=$REST result=$(grep '^test result:' "$OUT" | tail -1)" | tee -a "$OUT"
echo "DIRTY=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')" | tee -a "$OUT"
echo "RUN_DONE=$(date -u +%FT%TZ)" | tee -a "$OUT"
