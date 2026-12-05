#!/bin/sh
# Prove the seven drop-4 carrier pins bite.
#
# Each pin asserts two things: the REST route stays gone, and the metadata arm that replaced it is still
# there. A pin whose carrier half is vacuous passes forever even after the arm is deleted, so each arm is
# neutralized in turn and exactly the matching pin must go red. handlers.rs belongs to the meta-converge
# lane: it is edited inside this run, restored from a byte copy, and never committed.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
export WT CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
HAND=$WT/rust/crates/server/src/metadata/api/handlers.rs
ORIG=/tmp/handlers.rs.drop4-orig
LOG=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/carrier-flip-2026-12-05.log
FILTER=flow_is_routed_on_the_metadata_plane_only

# The build hold is rescinded (coordinator, 2026-12-05): a lane may build alongside the fleet and the
# gate, so fleet size is recorded and the run continues. The target dir is lane-private either way.
echo "NOTE_FLEET cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ')"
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
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" ) >/tmp/d4f-$label.log 2>&1
  rc=$?
  echo "== $label rc=$rc result=$(grep '^test result:' /tmp/d4f-$label.log | tail -1) failed=$(grep -c '\.\.\. FAILED' /tmp/d4f-$label.log)" >> "$LOG"
  grep '\.\.\. FAILED' /tmp/d4f-$label.log | sed 's/^/   FAILED_PIN /' >> "$LOG"
  echo "$label rc=$rc failed=$(grep -c '\.\.\. FAILED' /tmp/d4f-$label.log)"
}

restore() {
  cp "$ORIG" "$HAND"
  echo "RESTORE_$1 cmp=$(cmp -s "$ORIG" "$HAND" && echo byte_identical || echo DIFFERS)" >> "$LOG"
}

# flip_arm <label> <anchor> <replacement>  — anchors must be unique so a silent no-op cannot fake a green.
flip_arm() {
  python3 - "$HAND" "$2" "$3" <<'PY'
import sys
p, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(p).read()
assert s.count(old) == 1, "anchor count=%d for %r" % (s.count(old), old[:70])
open(p, "w").write(s.replace(old, new))
print("applied")
PY
}

run BASELINE

for spec in \
  'createApiKey|"createApiKey" if !ctx.is_query => create_api_key_root(ctx).await,|"createApiKeyRetired" if !ctx.is_query => create_api_key_root(ctx).await,' \
  'generateApiKeyToken|"generateApiKeyToken" if !ctx.is_query => generate_api_key_token_root(ctx).await,|"generateApiKeyTokenRetired" if !ctx.is_query => generate_api_key_token_root(ctx).await,' \
  'revokeApiKey|"revokeApiKey" if !ctx.is_query => revoke_api_key_root(ctx).await,|"revokeApiKeyRetired" if !ctx.is_query => revoke_api_key_root(ctx).await,' \
  'deleteWorkspaceInvitation|"deleteWorkspaceInvitation" if !ctx.is_query => delete_workspace_invitation_root(ctx).await,|"deleteWorkspaceInvitationRetired" if !ctx.is_query => delete_workspace_invitation_root(ctx).await,' \
  'backupCodeStatus|"twoFactorAuthenticationBackupCodeStatus" if ctx.is_query =>|"twoFactorAuthenticationBackupCodeStatusRetired" if ctx.is_query =>' \
  'deleteTfaMethod|"deleteTwoFactorAuthenticationMethod" if !ctx.is_query =>|"deleteTwoFactorAuthenticationMethodRetired" if !ctx.is_query =>' \
  'provisionUser|"initiateOTPProvisioningForAuthenticatedUser" if !ctx.is_query =>|"initiateOTPProvisioningForAuthenticatedUserRetired" if !ctx.is_query =>' ; do
  label="${spec%%|*}"; rest="${spec#*|}"; anchor="${rest%%|*}"; repl="${rest#*|}"
  out=$(flip_arm "$label" "$anchor" "$repl") || { echo "FLIP_APPLY_FAILED $label" | tee -a "$LOG"; restore "ABORT_$label"; exit 1; }
  echo "FLIP $label $out" | tee -a "$LOG"
  run "FLIP_$label"
  restore "$label"
  run "RESTORED_AFTER_$label"
done

echo "FLIP_DONE handlers_dirty=$(git -C "$WT" status --short -uno -- rust/crates/server/src/metadata | wc -l | tr -d ' ')" >> "$LOG"
tail -30 "$LOG"
