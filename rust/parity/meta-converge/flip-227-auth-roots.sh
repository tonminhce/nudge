#!/usr/bin/env bash
# Non-vacuity flips for the #227 public auth root pins on feature/meta-converge-2.
#
# Each flip removes ONE production arm, runs the test that is supposed to notice, and restores
# the file from the backup taken before the edit. The failing assertion text is copied into the
# log next to each rc so a red that names the wrong thing is visible rather than assumed.
#
# Usage: bash rust/parity/meta-converge/flip-227-auth-roots.sh   (log: /tmp/mc-flip-227.log)
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
handlers=$wt/rust/crates/server/src/metadata/api/handlers.rs
log=/tmp/mc-flip-227.log
tmp=/tmp/mc-flip-227-backup
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge

cd "$wt/rust" || exit 1
: > "$log"

db="mc227flip_$$"
base_url="postgres://postgres:postgres@127.0.0.1:5444/postgres"
db_url="postgres://postgres:postgres@127.0.0.1:5444/$db"
if createdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1; then
  psql "$db_url" -v ON_ERROR_STOP=1 -c 'create extension if not exists "uuid-ossp"' \
    -c 'create extension if not exists unaccent' -c 'create extension if not exists citext' >> "$log" 2>&1
  echo "DB=$db DB_READY=1" >> "$log"
else
  echo "DB=$db DB_READY=0" >> "$log"
fi

export NUDGE_TEST_DATABASE_URL="$db_url"
export TEST_REDIS_URL="redis://127.0.0.1:6379/9"
export TEST_METADATA_REDIS_URL="redis://127.0.0.1:6380/15"
export NUDGE_REQUIRE_REDIS_TESTS=1

mkdir -p "$tmp"
cp "$handlers" "$tmp/handlers.rs"

# flip <label> <python-rewrite-body> <test filter>
flip() {
  local label=$1 body=$2 filter=$3
  local out=/tmp/mc-flip-227-$label.log
  cp "$tmp/handlers.rs" "$handlers"
  python3 - "$handlers" <<PY > "$out" 2>&1
import re
import sys
path = sys.argv[1]
text = open(path).read()
$body
open(path, "w").write(new)
assert new != text, "PATTERN_NOT_FOUND"
PY
  if [ $? -ne 0 ]; then
    echo "FLIP_RED_RC[$label]=PATTERN_NOT_FOUND" >> "$log"
    cat "$out" >> "$log"
    cp "$tmp/handlers.rs" "$handlers"
    return
  fi
  cargo test -j 2 -p nudge-server --lib -- "$filter" >> "$out" 2>&1
  echo "FLIP_RED_RC[$label]=$?" >> "$log"
  cat "$out" >> "$log"
  cp "$tmp/handlers.rs" "$handlers"
  RESTORED_DIFF=$(diff -u "$tmp/handlers.rs" "$handlers" | wc -l | tr -d ' ')
  echo "RESTORED_DIFF_LINES[$label]=$RESTORED_DIFF" >> "$log"
  cargo test -j 2 -p nudge-server --lib -- "$filter" >> "$log" 2>&1
  echo "FLIP_GREEN_RC[$label]=$?" >> "$log"
}

# ---------------------------------------------------- F1: the invite-length gate disappears
F1='new = re.sub(r"^ *if invite_hash\.chars\(\)\.count\(\) < MIN_INVITE_HASH_LENGTH \{.*?^ *\}\n\n", "", text, count=1, flags=re.M | re.S)'
flip f1-invite-hash-length-gate "$F1" metadata::api::handlers::tests::the_invite_hash_roots_answer

# --------------------------------- F2: checkWorkspaceInviteHashIsValid falls back to the stub
F2='new = re.sub(r"^ *CHECK_WORKSPACE_INVITE_HASH_IS_VALID_FIELD => \{.*?^ *\}\n", "", text, count=1, flags=re.M | re.S)'
flip f2-check-invite-hash-arm "$F2" metadata::api::handlers::tests::the_invite_hash_roots_answer

# --------------------------------- F3: findWorkspaceFromInviteHash falls back to the stub
F3='new = re.sub(r"^ *FIND_WORKSPACE_FROM_INVITE_HASH_FIELD => \{.*?^ *\}\n", "", text, count=1, flags=re.M | re.S)'
flip f3-find-workspace-arm "$F3" metadata::api::handlers::tests::the_invite_hash_roots_answer

# --------------------------------- F4: signOut falls back to the stub answer (false)
F4='new = re.sub(r"^ *SIGN_OUT_FIELD => sign_out\(state, selection, variables\)\.await,\n", "", text, count=1, flags=re.M)'
flip f4-sign-out-arm "$F4" metadata::api::handlers::tests::sign_out_answers

# --------------------------------- F5: the friendly renderer is removed
F5='new = re.sub(r"^ *let mut mapped = GraphQlError::from_auth_error\(error\);.*?^ *mapped\n^ *\}\n", "    GraphQlError::from_auth_error(error)\n}\n", text, count=1, flags=re.M | re.S)'
flip f5-friendly-renderer "$F5" metadata::api::handlers::tests::an_auth_code_without

# ----------------------- F6: the empty value stops joining @MinLength and @IsNotEmpty messages
F6='new = re.sub(r"^ *let message = if invite_hash\.is_empty\(\) \{.*?^        \};\n", "        let message = length_message;\n", text, count=1, flags=re.M | re.S)'
flip f6-empty-hash-message-join "$F6" metadata::api::handlers::tests::the_invite_hash_roots_answer

cp "$tmp/handlers.rs" "$handlers"
RESTORED_DIFF=$(diff -u "$tmp/handlers.rs" "$handlers" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES=$RESTORED_DIFF" >> "$log"

cargo test -j 2 -p nudge-server --lib -- \
  metadata::api::handlers::tests::the_metadata_plane_renders \
  metadata::api::handlers::tests::the_invite_hash_roots_answer \
  metadata::api::handlers::tests::sign_out_answers \
  metadata::api::handlers::tests::the_auth_friendly_table \
  metadata::api::handlers::tests::an_auth_code_without >> "$log" 2>&1
echo "FINAL_GREEN_RC=$?" >> "$log"
dropdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
