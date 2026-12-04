#!/bin/sh
# Flip-proof the /auth/me registration pin: re-registering the path with a surviving handler must
# turn exactly the new pin red and nothing else. Restores the file byte-identically from a copy
# (never git checkout -- : the worktree holds this lane's uncommitted work).
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
SRC=$WT/rust/crates/server/src/auth/routes.rs
DIR=$WT/rust/parity/auth-transport-2/me-carrier-2026-12-04
LOG=$DIR/flip-2026-12-04.log
FILTER=flow_is_routed_on_the_metadata_plane_only
mkdir -p "$DIR"
: > "$LOG"
cp "$SRC" /tmp/routes.rs.orig

run() { # run <label>
  out="/tmp/me-flip-$1.log"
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

echo "== FLIP A: re-register /auth/me with the surviving roles handler ==" >> "$LOG"
python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
needle = '        .route("/auth/roles", get(roles))\n'
assert needle in s, "flip anchor missing"
open(p, "w").write(s.replace(needle, needle + '        .route("/auth/me", get(roles))\n', 1))
PY
grep -n '"/auth/me"' "$SRC" >> "$LOG"
run FLIP_A

echo "== RESTORE ==" >> "$LOG"
cp /tmp/routes.rs.orig "$SRC"
printf 'RESTORE_A cmp=%s\n' "$(cmp -s "$SRC" /tmp/routes.rs.orig && echo byte_identical || echo DIFFERENT)" | tee -a "$LOG"
run RESTORED
grep -c '"/auth/me"' "$SRC" | xargs echo "me_literals_left_in_routes_rs=" | tee -a "$LOG"
echo "FLIP_DONE"
