#!/usr/bin/env bash
# Non-vacuity flips for the #154 name-aware stub answers on feature/meta-converge-2.
#
# Each flip removes ONE production arm (the rule table entry, the rule consult, or the
# handlers delegation), runs the dispatch-level pin that is supposed to notice, and restores
# the file from the backup taken before the edit. The failing assertion text is copied into
# the log next to each rc so a red that names the wrong thing is visible rather than assumed.
#
# Usage: bash rust/parity/meta-converge/flip-154-argument-rules.sh   (log: /tmp/mc-flip-154.log)
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
service=$wt/rust/crates/server/src/metadata/api/service.rs
handlers=$wt/rust/crates/server/src/metadata/api/handlers.rs
log=/tmp/mc-flip-154.log
tmp=/tmp/mc-flip-154-backup
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge

command -v cargo createdb psql dropdb >/dev/null 2>&1 || {
  echo "TOOLCHAIN_MISSING=1" >> "$log"
  exit 3
}

cd "$wt/rust" || exit 1
: > "$log"

db="mc154flip_$$"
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
cp "$service" "$tmp/service.rs"
cp "$handlers" "$tmp/handlers.rs"

# flip <label> <file> <python-rewrite-body> <test filter>
flip() {
  local label=$1 target=$2 body=$3 filter=$4
  local out=/tmp/mc-flip-154-$label.log
  cp "$tmp/service.rs" "$service"
  cp "$tmp/handlers.rs" "$handlers"
  python3 - "$target" <<PY > "$out" 2>&1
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
    cp "$tmp/service.rs" "$service"
    cp "$tmp/handlers.rs" "$handlers"
    return
  fi
  cargo test -j 2 -p nudge-server --lib -- "$filter" >> "$out" 2>&1
  echo "FLIP_RED_RC[$label]=$?" >> "$log"
  grep -E "FAILED|panicked at|assertion" "$out" | head -6 >> "$log"
  cp "$tmp/service.rs" "$service"
  cp "$tmp/handlers.rs" "$handlers"
  RESTORED_DIFF=$(diff -u "$tmp/service.rs" "$service" "$tmp/handlers.rs" "$handlers" | wc -l | tr -d ' ')
  echo "RESTORED_DIFF_LINES[$label]=$RESTORED_DIFF" >> "$log"
  cargo test -j 2 -p nudge-server --lib -- "$filter" >> "$log" 2>&1
  echo "FLIP_GREEN_RC[$label]=$?" >> "$log"
}

FILTER=metadata::api::service::db_tests::the_application_roots_answer_by_argument_name_not_by_return_type

# ------------------- F1: the findOneApplication rule arm stops matching its root name
F1='new = re.sub(r"\"findOneApplication\" => \{", "\"__flipped_out\" => {", text, count=1)'
flip f1-find-one-application-arm "$service" "$F1" "$FILTER"

# --------------- F2: the findClaimableApplicationRegistration rule arm stops matching
F2='new = re.sub(r"\"findClaimableApplicationRegistration\" => \{", "\"__flipped_out\" => {", text, count=1)'
flip f2-find-claimable-arm "$service" "$F2" "$FILTER"

# ------------------------------ F3: the stub path stops consulting the rule table
F3='new = re.sub(r"^    if let Some\(outcome\) = stub_argument_rule\(root\.name, arguments\) \{\n        return outcome;\n    \}\n", "", text, count=1, flags=re.M)'
flip f3-rule-consult "$service" "$F3" "$FILTER"

# ------------------- F4: the handlers stub arm bypasses stub_root_outcome entirely
F4='new = re.sub(r"super::service::stub_root_outcome\(root, ctx\.is_query, &ctx\.selection\.arguments\)", "Ok(super::service::stub_root_value(root.return_type))", text, count=1)'
flip f4-handlers-delegation "$handlers" "$F4" "$FILTER"

cp "$tmp/service.rs" "$service"
cp "$tmp/handlers.rs" "$handlers"
RESTORED_DIFF=$(diff -u "$tmp/service.rs" "$service" "$tmp/handlers.rs" "$handlers" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES=$RESTORED_DIFF" >> "$log"

cargo test -j 2 -p nudge-server --lib -- \
  metadata::api::service::db_tests::the_application_roots_answer_by_argument_name_not_by_return_type \
  metadata::api::service::db_tests::the_stub_roots_without_an_implementation_keep_answering_their_declared_defaults \
  metadata::api::handlers::tests::the_invite_hash_roots_answer >> "$log" 2>&1
echo "FINAL_GREEN_RC=$?" >> "$log"
dropdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
