#!/bin/sh
# Prove the cannot-route pin bites by taking /auth out of the API_PREFIXES list.
#
# a_dropped_auth_path_answers_the_reference_cannot_route_frame asserts two things: none of the seven
# dropped paths is registered on the REST plane, and the app fallback still answers the reference's
# `Cannot {METHOD} {path}` 404 for them. The second half is vacuous if the mount file can be rewritten
# to serve the SPA shell, so the owned-prefix entry is neutralized and restored from a byte copy.
# rust/crates/server/src/routes/mod.rs belongs to another lane: edited inside this run only.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
export WT CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
MOUNT=$WT/rust/crates/server/src/routes/mod.rs
ORIG=/tmp/routes-mod.rs.drop4-orig
LOG=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/mount-flip-2026-12-05.log
FILTER=a_dropped_auth_path_answers_the_reference_cannot_route_frame

# The build hold is rescinded (coordinator, 2026-12-05): a lane may build alongside the fleet and the
# gate, so fleet size is recorded and the run continues. The target dir is lane-private either way.
echo "NOTE_FLEET cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ')"
want=$(git -C "$WT" rev-parse "HEAD:rust/crates/server/src/routes/mod.rs")
got=$(git -C "$WT" hash-object "$MOUNT")
[ "$want" = "$got" ] || { echo "DIRTY_MOUNT want=$want got=$got - restore before flipping"; exit 1; }
cp "$MOUNT" "$ORIG"; echo "SAVED=ok orig=$(wc -c < "$ORIG" | tr -d ' ') bytes"

: > "$LOG"
run() {
  label=$1
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" ) >/tmp/d4m-$label.log 2>&1
  rc=$?
  echo "== $label rc=$rc result=$(grep '^test result:' /tmp/d4m-$label.log | tail -1) failed=$(grep -c '\.\.\. FAILED' /tmp/d4m-$label.log)" >> "$LOG"
  grep -E '^error(\[|:)' /tmp/d4m-$label.log | head -3 >> "$LOG"
  echo "$label rc=$rc failed=$(grep -c '\.\.\. FAILED' /tmp/d4m-$label.log)"
}

restore() {
  cp "$ORIG" "$MOUNT"
  echo "RESTORE_$1 cmp=$(cmp -s "$ORIG" "$MOUNT" && echo byte_identical || echo DIFFERS)" >> "$LOG"
}

run BASELINE

python3 - "$MOUNT" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = '    "/auth",\n'
assert s.count(old) == 1, "anchor count=%d" % s.count(old)
open(p, "w").write(s.replace(old, ""))
print("applied")
PY
if [ "$?" -ne 0 ]; then
  echo "FLIP_APPLY_FAILED" | tee -a "$LOG"
  restore ABORT
  exit 1
fi
echo "FLIP mount_prefix removed" | tee -a "$LOG"
run FLIP_MOUNT_PREFIX
restore MOUNT_PREFIX
run RESTORED_AFTER_MOUNT_PREFIX

echo "MOUNT_FLIP_DONE mount_dirty=$(git -C "$WT" status --short -uno -- rust/crates/server/src/routes | wc -l | tr -d ' ')" >> "$LOG"
tail -20 "$LOG"
