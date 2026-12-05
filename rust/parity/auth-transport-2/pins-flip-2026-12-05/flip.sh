#!/bin/sh
# Flip-proof the three cookie-free route pins in one cargo session: each flip re-registers exactly one
# dropped path with a surviving handler, so exactly the matching pin must go red and its siblings stay
# green. Restores from a copy every time (never git checkout -- : the worktree holds this lane's
# uncommitted work).
#
# No flip touches rust/crates/server/src/metadata/api/** — that tree belongs to the meta-converge lane,
# so the carrier-absence legs of these pins are proven structurally (include_str! binds them to the
# tracked file at compile time) rather than by mutating the carrier.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
ROUTES=$WT/rust/crates/server/src/auth/routes.rs
ACCOUNTS=$WT/rust/crates/server/src/auth/account_tokens.rs
DIR=$WT/rust/parity/auth-transport-2/pins-flip-2026-12-05
LOG=$DIR/flip-2026-12-05.log
FILTER=flow_is_routed_on_the_metadata_plane_only
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
mkdir -p "$DIR"
: > "$LOG"
cp "$ROUTES" /tmp/routes.rs.pin-orig
cp "$ACCOUNTS" /tmp/account_tokens.rs.pin-orig

run() { # run <label>
  out="/tmp/pin-flip-$1.log"
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" > "$out" 2>&1 )
  rc=$?
  {
    printf '\n== %s rc=%s ==\n' "$1" "$rc"
    grep -E '^test |test result:|^error' "$out"
  } >> "$LOG"
  printf '%s rc=%s failed_lines=%s result_lines=%s\n' "$1" "$rc" \
    "$(grep -c '\.\.\. FAILED' "$out")" "$(grep -c 'test result:' "$out")" | tee -a "$LOG"
  grep '\.\.\. FAILED' "$out" | tee -a "$LOG"
}

insert_after() { # insert_after <file> <anchor-line> <new-line>
  python3 - "$1" "$2" "$3" <<'PY'
import sys
p, anchor, added = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(p).read()
assert anchor in s, "flip anchor missing in " + p
open(p, "w").write(s.replace(anchor, anchor + added, 1))
PY
}

echo "== BASELINE (all three routes dropped) ==" >> "$LOG"
run BASELINE

echo "== FLIP A: re-register /auth/login-token with the surviving sign_out handler ==" >> "$LOG"
insert_after "$ROUTES" '        .route("/auth/sign-up", post(sign_up))' \
  '        .route("/auth/login-token", post(sign_out))'
grep -n '"/auth/login-token"' "$ROUTES" >> "$LOG"
run FLIP_A
cp /tmp/routes.rs.pin-orig "$ROUTES"
printf 'RESTORE_A cmp=%s\n' "$(cmp -s "$ROUTES" /tmp/routes.rs.pin-orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"

echo "== FLIP B: re-register /auth/roles with the surviving client-metadata handler ==" >> "$LOG"
insert_after "$ROUTES" '        .route("/auth/sign-out", post(sign_out))' \
  '        .route("/auth/roles", get(apps_client_metadata))'
grep -n '"/auth/roles"' "$ROUTES" >> "$LOG"
run FLIP_B
cp /tmp/routes.rs.pin-orig "$ROUTES"
printf 'RESTORE_B cmp=%s\n' "$(cmp -s "$ROUTES" /tmp/routes.rs.pin-orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"

echo "== FLIP C: re-register /auth/workspace-invitations/resend on its own surviving handler ==" >> "$LOG"
insert_after "$ACCOUNTS" '            post(send_invitations).get(find_workspace_invitations),
        )
' \
  '        .route(
            "/auth/workspace-invitations/resend",
            post(resend_workspace_invitation),
        )
'
grep -n 'workspace-invitations/resend' "$ACCOUNTS" | head -3 >> "$LOG"
run FLIP_C
cp /tmp/account_tokens.rs.pin-orig "$ACCOUNTS"
printf 'RESTORE_C cmp=%s\n' "$(cmp -s "$ACCOUNTS" /tmp/account_tokens.rs.pin-orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"

echo "== RESTORED (all three) ==" >> "$LOG"
run RESTORED
printf 'login_token_literals_in_routes_rs=%s roles_literals_in_routes_rs=%s resend_literals_in_account_tokens_router=%s\n' \
  "$(grep -c '"/auth/login-token"' "$ROUTES")" \
  "$(grep -c '"/auth/roles"' "$ROUTES")" \
  "$(awk '/pub fn router/,/^\}/' "$ACCOUNTS" | grep -c 'workspace-invitations/resend')" | tee -a "$LOG"
echo "FLIP_DONE" | tee -a "$LOG"
