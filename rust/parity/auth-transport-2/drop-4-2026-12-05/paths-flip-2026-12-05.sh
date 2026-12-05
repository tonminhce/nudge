#!/bin/sh
# Prove the eleven-path half of a_dropped_auth_path_answers_the_reference_cannot_route_frame bites.
#
# The mount flip covers the fallback literals and the carrier flip covers handlers.rs arms; neither of
# them would notice if someone deleted entries from the `dropped` array. Each path is re-registered in
# turn inside sso.rs's router (that file has no pin slicing its own router, and account_tokens.rs does:
# its :2019 route-count assert would go red for the wrong reason), and exactly the frame pin must fail.
# sso.rs is restored from a byte copy and never committed. The injected route reuses
# `exchange_token`, which that router already calls at :135, so the flip introduces no new handler
# type: a flip that manufactures its own compile error is indistinguishable from a pin that bites
# until you check for a `test result:` line, and the run() helper below refuses to score such a leg.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
export WT CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
SSO=$WT/rust/crates/server/src/auth/sso.rs
ORIG=/tmp/sso.rs.paths-flip-orig
LOG=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/paths-flip-2026-12-05.log
FILTER=a_dropped_auth_path_answers_the_reference_cannot_route_frame
ANCHOR='    Router::new()'

# The RAM window and the build hold are rescinded (coordinator, 2026-12-05): a lane may build
# alongside the fleet and the gate, so these two conditions are recorded and the run continues.
if [ -f /tmp/nudge-build-hold ]; then
  echo "NOTE_BUILD_HOLD present, continuing (rule rescinded)" | tee -a "$LOG"
fi
echo "NOTE_FLEET cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ')" | tee -a "$LOG"
want=$(git -C "$WT" rev-parse 'HEAD:rust/crates/server/src/auth/sso.rs')
got=$(git -C "$WT" hash-object "$SSO")
if [ "$want" != "$got" ]; then echo "DIRTY_SSO want=$want got=$got - restore before flipping"; exit 1; fi
[ "$(grep -cF -- "$ANCHOR" "$SSO")" = "1" ] || { echo "ANCHOR_NOT_UNIQUE count=$(grep -cF -- "$ANCHOR" "$SSO")"; exit 1; }
cp "$SSO" "$ORIG"; echo "SAVED=ok orig=$(wc -c < "$ORIG" | tr -d ' ') bytes"

: > "$LOG"
run() {
  label=$1
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" ) >/tmp/pf-$label.log 2>&1
  rc=$?
  tr=$(grep -c '^test result:' /tmp/pf-$label.log)
  if [ "$tr" = "0" ]; then
    echo "== $label COMPILE_ERROR rc=$rc (no test result line: this is not a pin verdict)" >> "$LOG"
    grep -m 4 '^error' /tmp/pf-$label.log | sed 's/^/   /' >> "$LOG"
    echo "$label COMPILE_ERROR rc=$rc"
    return
  fi
  echo "== $label rc=$rc result=$(grep '^test result:' /tmp/pf-$label.log | tail -1) failed=$(grep -c '\.\.\. FAILED' /tmp/pf-$label.log)" >> "$LOG"
  grep '\.\.\. FAILED' /tmp/pf-$label.log | sed 's/^/   FAILED_PIN /' >> "$LOG"
  echo "$label rc=$rc failed=$(grep -c '\.\.\. FAILED' /tmp/pf-$label.log)"
}

restore() {
  cp "$ORIG" "$SSO"
  echo "RESTORE_$1 cmp=$(cmp -s "$ORIG" "$SSO" && echo byte_identical || echo DIFFERS)" >> "$LOG"
}

run BASELINE

for p in /auth/api-keys /auth/api-keys/token /auth/api-keys/revoke \
         /auth/workspace-invitations/delete /auth/otp/backup-codes/status \
         /auth/otp/method/delete /auth/otp/provision-user /auth/check-user \
         /auth/login-token /auth/me /auth/roles; do
  label=$(printf '%s' "$p" | tr -d '/=' )
  inject=$(printf '        .route("%s", post(exchange_token))\n' "$p")
  PATH_TO_INJECT="$p" INJECT="$inject" python3 - "$SSO" "$ANCHOR" <<'PY'
import os, sys
p, anchor = sys.argv[1], sys.argv[2]
s = open(p).read()
assert s.count(anchor) == 1, "anchor count=%d" % s.count(anchor)
lines = s.splitlines(keepends=True)
out, done = [], False
for line in lines:
    out.append(line)
    if not done and line.rstrip("\n") == anchor:
        out.append(os.environ["INJECT"])
        done = True
assert done, "anchor line not found"
open(p, "w").write("".join(out))
print("injected", os.environ["PATH_TO_INJECT"])
PY
  if [ $? -ne 0 ]; then echo "FLIP_APPLY_FAILED $label" | tee -a "$LOG"; restore "ABORT_$label"; exit 1; fi
  echo "FLIP $p" | tee -a "$LOG"
  run "FLIP_$label"
  restore "$label"
done

run RESTORED_AFTER_ALL

echo "FLIP_DONE sso_dirty=$(git -C "$WT" status --short -uno -- rust/crates/server/src/auth/sso.rs | wc -l | tr -d ' ')" >> "$LOG"
tail -40 "$LOG"
