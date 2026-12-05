#!/bin/sh
# Prove the two dropped-path pins bite, over the wire as well as in the source text.
#
# FILTER matches both `a_dropped_auth_path_answers_the_reference_cannot_route_frame` (the source-text
# half) and `every_dropped_auth_path_answers_the_cannot_route_frame_over_the_wire` (the request-level
# half), so a leg that goes green with 2 passed is the pair, and a red must name both.
#
# Three independent ways the frame can silently stop being the reference's, each neutralized in turn:
#   MOUNT  - "/auth" leaves the owned-api-prefix list, so a dropped path serves the SPA shell (200 HTML).
#   FRAME  - the fallback's message literal changes, so the body is no longer `Cannot {METHOD} {path}`.
#   PATHS  - one dropped path is registered again on the REST plane, so it stops 404-ing.
# routes/mod.rs belongs to another lane: copied to bytes, edited inside this run, restored, never
# committed. auth/routes.rs is this lane's own file and is restored the same way.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
MOUNT=$WT/rust/crates/server/src/routes/mod.rs
ROUTES=$WT/rust/crates/server/src/auth/routes.rs
LOG=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/wire-flip-2026-12-05.log
FILTER=dropped_auth_path_answers_the

# A canonical gate's harness owns the machine's headroom: while one is alive, no new cargo build starts.
# Fleet size and the harness census are recorded so a refusal is readable after the fact.
echo "NOTE_FLEET cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ')"
if [ "$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')" -ne 0 ] ||
   [ "$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')" -ne 0 ]; then
  echo "GATE_HARNESS_ALIVE - a canonical gate leg is running, not starting"
  exit 1
fi
if [ -f "$CARGO_TARGET_DIR/.lock" ] && [ "$(lsof "$CARGO_TARGET_DIR/.lock" 2>/dev/null | tail -n +2 | wc -l | tr -d ' ')" -ne 0 ]; then
  echo "TARGET_BUSY - another build holds $CARGO_TARGET_DIR/.lock, not starting"
  exit 1
fi

# routes/mod.rs is another lane's file, so it must match HEAD before anything is edited.
# auth/routes.rs is this lane's own and carries the uncommitted pin under test: it is snapshotted as
# it stands, which is what every restore returns it to. The v1 guard demanded HEAD equality here and so
# refused to run against its own subject.
want=$(git -C "$WT" rev-parse "HEAD:rust/crates/server/src/routes/mod.rs")
got=$(git -C "$WT" hash-object "$MOUNT")
[ "$want" = "$got" ] || { echo "DIRTY_MOUNT want=$want got=$got - restore before flipping"; exit 1; }
cp "$MOUNT" /tmp/routes-mod.rs.wire-orig
cp "$ROUTES" /tmp/auth-routes.rs.wire-orig
echo "SAVED=ok mount=$(wc -c < /tmp/routes-mod.rs.wire-orig | tr -d ' ') routes=$(wc -c < /tmp/auth-routes.rs.wire-orig | tr -d ' ')"

: > "$LOG"
run() {
  label=$1
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" ) >/tmp/d4w-$label.log 2>&1
  rc=$?
  {
    echo "== $label rc=$rc result=$(grep '^test result:' /tmp/d4w-$label.log | tail -1) failed=$(grep -c '\.\.\. FAILED' /tmp/d4w-$label.log)"
    grep '\.\.\. FAILED' /tmp/d4w-$label.log | sed 's/^/   FAILED_PIN /'
    grep -E '^error(\[|:)' /tmp/d4w-$label.log | head -3
  } >> "$LOG"
  echo "$label rc=$rc failed=$(grep -c '\.\.\. FAILED' /tmp/d4w-$label.log)"
}

restore() {
  cp /tmp/routes-mod.rs.wire-orig "$MOUNT"
  cp /tmp/auth-routes.rs.wire-orig "$ROUTES"
  echo "RESTORE_$1 mount=$(cmp -s /tmp/routes-mod.rs.wire-orig "$MOUNT" && echo byte_identical || echo DIFFERS) routes=$(cmp -s /tmp/auth-routes.rs.wire-orig "$ROUTES" && echo byte_identical || echo DIFFERS)" >> "$LOG"
}

abort() {
  restore "ABORT_$1"
  echo "WIRE_FLIP_ABORTED at $1" >> "$LOG"
  exit 1
}

# flip <file> <anchor> <replacement> - a non-unique anchor must fail loudly, never no-op into a green.
flip() {
  python3 - "$1" "$2" "$3" <<'PY'
import sys
p, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(p).read()
assert s.count(old) == 1, "anchor count=%d for %r" % (s.count(old), old[:70])
open(p, "w").write(s.replace(old, new))
print("applied")
PY
}

run BASELINE

if ! flip "$MOUNT" '    "/auth",
' ''; then abort MOUNT; fi
echo "FLIP MOUNT removed the /auth owned-prefix entry" >> "$LOG"
run FLIP_MOUNT
restore MOUNT
run RESTORED_AFTER_MOUNT

if ! flip "$MOUNT" '"message": format!("Cannot {} {}", method, path),' \
                '"message": format!("cannot {} {}", method, path),'; then abort FRAME; fi
echo "FLIP FRAME lower-cased the fallback message verb" >> "$LOG"
run FLIP_FRAME
restore FRAME
run RESTORED_AFTER_FRAME

if ! flip "$ROUTES" '        .route("/auth/sign-out", post(sign_out))' \
                   '        .route("/auth/sign-out", post(sign_out))
        .route("/auth/me", post(sign_out))'; then abort PATHS; fi
echo "FLIP PATHS re-registered /auth/me on the REST plane" >> "$LOG"
run FLIP_PATHS
restore PATHS
run RESTORED_AFTER_PATHS

echo "WIRE_FLIP_DONE dirty=$(git -C "$WT" status --short -uno -- rust/crates/server/src | wc -l | tr -d ' ')" >> "$LOG"
tail -30 "$LOG"
