#!/bin/sh
# Flip-proof the /auth/login-token registration pin: re-registering the path with a surviving
# handler must turn exactly the new pin red and leave the two sibling pins green. Restores from a
# copy (never git checkout -- : the worktree holds this lane's uncommitted work).
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
SRC=$WT/rust/crates/server/src/auth/routes.rs
DIR=$WT/rust/parity/auth-transport-2/login-token-2026-12-04
LOG=$DIR/flip-2026-12-04.log
FILTER=flow_is_routed_on_the_metadata_plane_only
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
mkdir -p "$DIR"
: > "$LOG"
cp "$SRC" /tmp/routes.rs.lt-orig

run() { # run <label>
  out="/tmp/lt-flip-$1.log"
  ( cd "$WT/rust" && cargo test -p nudge-server --lib -- "$FILTER" > "$out" 2>&1 )
  rc=$?
  {
    printf '\n== %s rc=%s ==\n' "$1" "$rc"
    grep -E '^test |test result:|^error' "$out"
  } >> "$LOG"
  printf '%s rc=%s failed_lines=%s result_lines=%s\n' "$1" "$rc" \
    "$(grep -c '\.\.\. FAILED' "$out")" "$(grep -c 'test result:' "$out")" | tee -a "$LOG"
}

echo "== BASELINE (route dropped) ==" >> "$LOG"
run BASELINE

echo "== FLIP A: re-register /auth/login-token with the surviving sign_out handler ==" >> "$LOG"
python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
needle = '        .route("/auth/sign-up", post(sign_up))\n'
assert needle in s, "flip anchor missing"
open(p, "w").write(
    s.replace(needle, needle + '        .route("/auth/login-token", post(sign_out))\n', 1)
)
PY
grep -n '"/auth/login-token"' "$SRC" >> "$LOG"
run FLIP_A

echo "== FLIP B: drop the metadata dispatch arm under the pin (carrier-absence leg) ==" >> "$LOG"
cp "$WT/rust/crates/server/src/metadata/api/handlers.rs" /tmp/handlers.rs.lt-orig
python3 - "$WT/rust/crates/server/src/metadata/api/handlers.rs" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
needle = "        GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD => {\n            get_login_token_from_credentials(state, selection, variables).await\n        }\n"
assert needle in s, "carrier anchor missing"
open(p, "w").write(s.replace(needle, "", 1))
PY
run FLIP_B
cp /tmp/handlers.rs.lt-orig "$WT/rust/crates/server/src/metadata/api/handlers.rs"
printf 'RESTORE_B cmp=%s\n' "$(cmp -s "$WT/rust/crates/server/src/metadata/api/handlers.rs" /tmp/handlers.rs.lt-orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"

echo "== RESTORE A ==" >> "$LOG"
cp /tmp/routes.rs.lt-orig "$SRC"
printf 'RESTORE_A cmp=%s\n' "$(cmp -s "$SRC" /tmp/routes.rs.lt-orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"
run RESTORED
grep -c '"/auth/login-token"' "$SRC" | xargs echo "login_token_literals_left_in_routes_rs=" | tee -a "$LOG"
echo "FLIP_DONE"
