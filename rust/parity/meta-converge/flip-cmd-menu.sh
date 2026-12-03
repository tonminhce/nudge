#!/usr/bin/env bash
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
log=/tmp/mc-cmd-flip.log
sel=$wt/rust/crates/server/src/metadata/api/selection.rs
backup=/tmp/mc-cmd-flip/selection.rs

mkdir -p /tmp/mc-cmd-flip
cd "$wt/rust" || exit 1
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge
: > "$log"

db="mccfl_$$"
base_url="postgres://postgres:postgres@127.0.0.1:5444/postgres"
db_url="postgres://postgres:postgres@127.0.0.1:5444/$db"
createdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1
psql "$db_url" -v ON_ERROR_STOP=1 -c 'create extension if not exists "uuid-ossp"' \
  -c 'create extension if not exists unaccent' -c 'create extension if not exists citext' >> "$log" 2>&1
echo "DB=$db CREATED_RC=$?" >> "$log"
export NUDGE_TEST_DATABASE_URL="$db_url"
export TEST_REDIS_URL="redis://127.0.0.1:6379/9"
export TEST_METADATA_REDIS_URL="redis://127.0.0.1:6380/15"
export NUDGE_REQUIRE_REDIS_TESTS=1
cp "$sel" "$backup"

flip() {
  local label="$1" literal="$2" filter="$3"
  local out="/tmp/mc-cmd-flip/${label}.out"
  : > "$out"
  /usr/bin/python3 - "$sel" "$literal" >> "$out" 2>&1 <<'PY'
import sys
path, literal = sys.argv[1], sys.argv[2]
text = open(path).read()
assert text.count(literal) == 1, "ANCHOR_COUNT=%d" % text.count(literal)
open(path, "w").write(text.replace(literal, "", 1))
PY
  if [ $? -ne 0 ]; then
    echo "FLIP_RED_RC[$label]=ANCHOR_NOT_UNIQUE" >> "$log"
    cp "$backup" "$sel"
    return
  fi
  cargo test -j 2 -p nudge-server --lib -- $filter >> "$out" 2>&1
  echo "FLIP_RED_RC[$label]=$?" >> "$log"
  grep -h "panicked at\|assertion \`left\|^\s*left\|test result:\|running [0-9]* test" "$out" >> "$log"
  cp "$backup" "$sel"
}

flip f-a-root-fields $'\n    ("commandMenuItems", "CommandMenuItem"),' \
  metadata::api::selection::tests::a_subfield_the_reference_command_menu metadata::api::selection::tests::the_command_menu_root_rejects

flip f-b-root-type-texts $'\n    ("commandMenuItems", "[CommandMenuItem!]!"),' \
  metadata::api::selection::tests::a_root_without_a_selection

flip f-c-arg-specs $'\n    ("commandMenuItems", &[]),' \
  metadata::api::selection::tests::the_command_menu_root_rejects

cargo test -j 2 -p nudge-server --lib -- \
  metadata::api::selection::tests::the_live_command_menu_document \
  metadata::api::selection::tests::a_subfield_the_reference_command_menu \
  metadata::api::selection::tests::the_command_menu_root_rejects \
  metadata::api::selection::tests::only_reference_exposed_roots \
  metadata::api::selection::tests::a_root_without_a_selection >> "$log" 2>&1
echo "FLIP_GREEN_RC=$?" >> "$log"
echo "RESTORED_DIFF_LINES=$(diff -u "$backup" "$sel" | wc -l | tr -d ' ')" >> "$log"

cargo build -j 2 --bin nudge-server >> "$log" 2>&1
echo "BUILD_RC=$?" >> "$log"
dropdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1
echo "CMDFLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
