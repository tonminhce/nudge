#!/bin/sh
# Inverted (carrier-absence) flip for the four closed rows.
# The forward flip re-registers a dropped REST path; that only proves the REST half of each pin.
# This script neutralizes each METADATA CARRIER ARM instead, in the worktree only, and requires that
# exactly the matching pin goes rc=101. handlers.rs belongs to the meta-converge lane: it is edited
# inside this run, restored from a byte copy, and never committed.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
export WT CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
HAND=$WT/rust/crates/server/src/metadata/api/handlers.rs
ORIG=/tmp/handlers.rs.carrier-orig
LOG=$WT/rust/parity/auth-transport-2/pins-flip-2026-12-05/carrier-flip-2026-12-05.log
FILTER=flow_is_routed_on_the_metadata_plane_only

# Refuse to run beside another cargo leg: two builds on one target dir corrupt each other's fingerprints.
if [ "$(pgrep -x cargo | wc -l | tr -d ' ')" -ne 0 ] || [ "$(pgrep -x rustc | wc -l | tr -d ' ')" -ne 0 ]; then
  echo "CARGO_BUSY - another build is alive, not starting the flip"; exit 1
fi
# git status can report a false " M" from stale stat data, which would abort this run for no reason, so
# every metadata check here compares content hashes against HEAD instead.
dirty_metadata() {
  for f in api.rs api/handlers.rs api/service.rs; do
    p="$WT/rust/crates/server/src/metadata/$f"
    [ -f "$p" ] || continue
    want=$(git -C "$WT" rev-parse "HEAD:rust/crates/server/src/metadata/$f" 2>/dev/null)
    got=$(git -C "$WT" hash-object "$p")
    [ "$want" = "$got" ] || { echo "DIRTY $f want=$want got=$got"; return 0; }
  done
  return 1
}

if dirty_metadata; then
  echo "DIRTY_METADATA - restore the tree before flipping"; exit 1
fi
cp "$HAND" "$ORIG"; echo "SAVED=ok orig=$(wc -c < "$ORIG" | tr -d ' ') bytes"

: > "$LOG"
run() {
  label=$1
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" ) >/tmp/cf-$label.log 2>&1
  rc=$?
  echo "== $label rc=$rc result=$(grep '^test result:' /tmp/cf-$label.log | tail -1) failed=$(grep -c '\.\.\. FAILED' /tmp/cf-$label.log)" >> "$LOG"
  grep '\.\.\. FAILED' /tmp/cf-$label.log | sed 's/^/   FAILED_PIN /' >> "$LOG"
  echo "$label rc=$rc"
}

restore() {
  cp "$ORIG" "$HAND"
  echo "RESTORE_$1 cmp=$(cmp -s "$ORIG" "$HAND" && echo byte_identical || echo DIFFERS)" >> "$LOG"
}

run BASELINE

# FLIP D: the currentUser arm head
python3 - "$HAND" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = '"currentUser" if ctx.is_query => current_user(ctx).await,'
assert s.count(old) == 1, "currentUser arm anchor count=%d" % s.count(old)
open(p, "w").write(s.replace(old, '"currentUserRetired" if ctx.is_query => current_user(ctx).await,'))
print("FLIP_D applied")
PY
run FLIP_D; restore D

# FLIP E: the credentials arm head (const -> string literal keeps the file compiling)
python3 - "$HAND" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = "GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD => {"
assert s.count(old) == 1, "credentials arm anchor count=%d" % s.count(old)
open(p, "w").write(s.replace(old, '"getLoginTokenFromCredentialsRetired" => {'))
print("FLIP_E applied")
PY
run FLIP_E; restore E

# FLIP F: the resend arm's root name
python3 - "$HAND" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = '"resendWorkspaceInvitation" if !ctx.is_query => resend_workspace_invitation_root(ctx).await,'
assert s.count(old) == 1, "resend arm anchor count=%d" % s.count(old)
open(p, "w").write(s.replace(old, '"resendWorkspaceInvitationRetired" if !ctx.is_query => resend_workspace_invitation_root(ctx).await,'))
print("FLIP_F applied")
PY
run FLIP_F; restore F

# FLIP G: the roles arm body (the only super::roles::dispatch in the file)
python3 - "$HAND" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = '| "updateWorkspaceMemberSettings" => super::roles::dispatch(ctx).await,'
assert s.count(old) == 1, "roles arm anchor count=%d" % s.count(old)
open(p, "w").write(s.replace(old, '| "updateWorkspaceMemberSettings" => super::collections::dispatch(ctx).await,'))
print("FLIP_G applied")
PY
run FLIP_G; restore G

run RESTORED
echo "FLIP_DONE handlers_dirty=$(git -C "$WT" status --short -uno -- rust/crates/server/src/metadata | wc -l | tr -d ' ')" >> "$LOG"
tail -24 "$LOG"
