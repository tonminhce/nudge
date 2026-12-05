#!/bin/sh
# Proof run for the three-route REST drop (sso/exchange-token, otp/tokens, otp/recovery/tokens) and
# the per-route frame pins: every leg is green on the tree as edited, and three separate flips show
# each family of assertions bites. Builds into the lane's own target dir at -j 1. Nothing seeds a
# database: these legs are answered before any pool is touched, so NUDGE_TEST_DATABASE_URL is
# deliberately absent and stamped so a reader can tell a green from a false green.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
OUT=$D/three-route-drop-flip-2026-12-05.log
SSO=$WT/rust/crates/server/src/auth/sso.rs
MOD=$WT/rust/crates/server/src/routes/mod.rs
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
mkdir -p "$D"
: > "$OUT"
cd "$WT/rust" || exit 2

FRAMEPIN=answers_the_reference_frame
ROUTES=auth::routes::tests

say() { printf '%s\n' "$*" | tee -a "$OUT"; }
# Each leg writes to its own temp file so the FAILED tally and the test result line describe that
# leg alone; a cumulative grep over $OUT would credit an earlier flip's reds to a later green.
run() {
  label=$1
  shift
  leg=/tmp/sso-drop-leg-$label.log
  cargo test -j 1 -p nudge-server --lib -- "$@" > "$leg" 2>&1
  rc=$?
  cat "$leg" >> "$OUT"
  say "== $label rc=$rc failed=$(grep -c '\.\.\. FAILED' "$leg") result=$(grep '^test result:' "$leg" | tail -1)"
  return $rc
}
restamp() { printf '%s\n' "$*" | tee -a "$OUT"; }

say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD)"
say "ENV CARGO_TARGET_DIR=$CARGO_TARGET_DIR jobs=1"
say "ENV NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-UNSET} TEST_REDIS_URL=${TEST_REDIS_URL:-UNSET}"
say "ENV fleet harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') cargo=$(pgrep -x cargo | wc -l | tr -d ' ')"

cp "$SSO" /tmp/sso.rs.dropped
# The flip's "before" content has to come from a ref that still registers the route, so it reads the
# pushed main tip rather than HEAD: after the drop lands, HEAD's own copy is the dropped file and the
# flip would restore nothing.
git -C "$WT" show refs/remotes/origin/main:rust/crates/server/src/auth/sso.rs > /tmp/sso.rs.head
cp "$MOD" /tmp/routes-mod.bak

run BASELINE_ROUTES "$ROUTES" || { say "ABORT baseline auth::routes::tests is not green"; cp /tmp/sso.rs.dropped "$SSO"; cp /tmp/routes-mod.bak "$MOD"; exit 1; }
run BASELINE_TWO_FACTOR "auth::two_factor" || { say "ABORT baseline auth::two_factor is not green"; exit 1; }
run BASELINE_SSO "auth::sso" || { say "ABORT baseline auth::sso is not green"; exit 1; }
grep -c "^MOUNTED_LEG" /tmp/sso-drop-leg-BASELINE_ROUTES.log | sed 's/^/LEGS_CAPTURED=/' | tee -a "$OUT"

say "--- FLIP A: put the REST sso registration and handler back from HEAD"
cp /tmp/sso.rs.head "$SSO"
restamp "   sso_registration_lines_now=$(grep -c '\.route(\"/auth/sso/exchange-token\"' "$SSO")"
if run FLIP_A "$ROUTES"; then
  restamp "FLIP_A_VERDICT DID_NOT_BIT"
else
  restamp "FLIP_A_VERDICT rc_was_nonzero"
fi
grep '\.\.\. FAILED' /tmp/sso-drop-leg-FLIP_A.log | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
cp /tmp/sso.rs.dropped "$SSO"
if cmp -s "$SSO" /tmp/sso.rs.dropped; then restamp "RESTORE sso=byte_identical"; else restamp "RESTORE sso=CHECK"; fi

say "--- FLIP B: change one field of the fallback frame (error value)"
python3 - "$MOD" <<'PY'
import sys
p = sys.argv[1]
t = open(p).read()
needle = '        "error": "Not Found",\n'
assert t.count(needle) == 1, "flip anchor is not unique: %d" % t.count(needle)
open(p, "w").write(t.replace(needle, '        "error": "NotFound",\n'))
print("applied: the fallback frame's error value changed")
PY
if run FLIP_B "$FRAMEPIN"; then
  restamp "FLIP_B_VERDICT DID_NOT_BIT"
else
  restamp "FLIP_B_VERDICT rc_was_nonzero"
fi
grep '\.\.\. FAILED' /tmp/sso-drop-leg-FLIP_B.log | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
cp /tmp/routes-mod.bak "$MOD"
if cmp -s "$MOD" /tmp/routes-mod.bak; then restamp "RESTORE routes_mod=byte_identical"; else restamp "RESTORE routes_mod=CHECK"; fi

say "--- FLIP C: add a fourth key to the fallback frame (a leaked GraphQL subCode)"
python3 - "$MOD" <<'PY'
import sys
p = sys.argv[1]
t = open(p).read()
needle = '        "statusCode": 404,\n    }))\n    .expect("the envelope serialises");'
assert t.count(needle) == 1, "key-flip anchor is not unique: %d" % t.count(needle)
open(p, "w").write(t.replace(needle, '        "statusCode": 404,\n        "subCode": "ROUTE_NOT_FOUND",\n    }))\n    .expect("the envelope serialises");'))
print("applied: the fallback frame carries a subCode key the reference does not send")
PY
if run FLIP_C "$FRAMEPIN"; then
  restamp "FLIP_C_VERDICT DID_NOT_BIT"
else
  restamp "FLIP_C_VERDICT rc_was_nonzero"
fi
grep '\.\.\. FAILED' /tmp/sso-drop-leg-FLIP_C.log | sed 's/^/   FAILED_PIN /' | tee -a "$OUT"
grep -m2 'subCode\|key set' /tmp/sso-drop-leg-FLIP_C.log | sed 's/^/   REASON /' | tee -a "$OUT"
cp /tmp/routes-mod.bak "$MOD"
if cmp -s "$MOD" /tmp/routes-mod.bak; then restamp "RESTORE routes_mod_after_C=byte_identical"; else restamp "RESTORE routes_mod_after_C=CHECK"; fi

say "--- restored tree, all three families re-run"
run RESTORED_ROUTES "$ROUTES"
run RESTORED_FRAME "$FRAMEPIN"
say "DIFF_STAT:"
git -C "$WT" diff --stat | sed 's/^/   /' | tee -a "$OUT"
say "DIRTY=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"
say "RUN_DONE=$(date -u +%FT%TZ)"
