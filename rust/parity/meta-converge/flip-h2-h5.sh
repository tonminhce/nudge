#!/usr/bin/env bash
# Non-vacuity flips for the H2/H5 pins added on feature/meta-converge-2.
#
# Each flip removes ONE production arm that a new test is meant to cover, runs that test,
# restores the arm, and runs it again. Both rc markers go to the log next to the failing
# assertion, so a red that does not name the intended assertion is visible rather than assumed.
#
# Usage: bash rust/parity/meta-converge/flip-h2-h5.sh   (log: /tmp/mc-flip-h2.log)
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
api=$wt/rust/crates/server/src/metadata/api
log=/tmp/mc-flip-h2.log
tmp=/tmp/mc-flip-backup
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge

cd "$wt/rust" || exit 1
: > "$log"

db="mc_flip_$$"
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

check() {
  local marker=$1
  shift
  cargo test -j 2 -p nudge-server --lib -- "$@" >> "$log" 2>&1
  echo "$marker=$?" >> "$log"
}

# ---------------------------------------------------------------- F1: nullable-root arm
name=f1-handlers-nullable-arm
cp "$api/handlers.rs" "$tmp/handlers.rs"
python3 - "$api/handlers.rs" <<'PY' >> "$log" 2>&1
import re
import sys
path = sys.argv[1]
text = open(path).read()
new = re.sub(
    r'^ *Err\(error\) if super::selection::root_declares_nullable_data\(operation_name\).*?^ *\}\n',
    '',
    text,
    count=1,
    flags=re.M | re.S,
)
assert new != text, "PATTERN_NOT_FOUND"
open(path, "w").write(new)
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::service::db_tests::page_layout_roots
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/handlers.rs" "$api/handlers.rs"
RESTORED_DIFF=$(diff -u "$tmp/handlers.rs" "$api/handlers.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::service::db_tests::page_layout_roots

# ------------------------------------------------------- F2: REST-only subCode removal
name=f2-errors-subcode-removal
cp "$api/errors.rs" "$tmp/errors.rs"
python3 - "$api/errors.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '        if self.sub_code_for_rest_only {\n            extensions.remove("subCode");\n        }\n\n'
assert arm in text, "PATTERN_NOT_FOUND"
open(path, "w").write(text.replace(arm, "", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/errors.rs" "$api/errors.rs"
RESTORED_DIFF=$(diff -u "$tmp/errors.rs" "$api/errors.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors

# --------------------------------------------------------- F3: the friendly-message literal
name=f3-not-found-friendly
cp "$api/page_layouts.rs" "$tmp/page_layouts.rs"
python3 - "$api/page_layouts.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '        .with_user_friendly_message("An error occurred.")\n'
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, "", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/page_layouts.rs" "$api/page_layouts.rs"
RESTORED_DIFF=$(diff -u "$tmp/page_layouts.rs" "$api/page_layouts.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors

# ------------------------------------------------------- F4: the echoed-id message
name=f4-layout-message
python3 - "$api/page_layouts.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
old = ('        format!(\n'
       '            "Page layout with ID \\"{}\\" not found",\n'
       '            text_of(requested).trim()\n'
       '        ),')
assert text.count(old) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(old, '        "Page layout not found".to_string(),', 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/page_layouts.rs" "$api/page_layouts.rs"
RESTORED_DIFF=$(diff -u "$tmp/page_layouts.rs" "$api/page_layouts.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::page_layouts::tests::read_root_not_found_errors

# -------------------------------------------------------- F5: the position leaf triple
name=f5-position-triple
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import re
import sys
path = sys.argv[1]
text = open(path).read()
new = re.sub(r'^ *\("PageLayoutWidget", "position", "PageLayoutWidgetPosition"\),\n', '', text, count=1, flags=re.M)
assert new != text, "PATTERN_NOT_FOUND"
open(path, "w").write(new)
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::position_requires_a_member_selection
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::position_requires_a_member_selection

# ------------------------------------------------------------- final all-green confirmation
check "ALL_NEW_TESTS_RC" metadata::api::page_layouts metadata::api::selection::tests::only_the_roots \
  metadata::api::selection::tests::position_requires metadata::api::selection::tests::configuration_requires \
  metadata::api::service::db_tests::page_layout_roots

dropdb --maintenance-db="$base_url" "$db" >> "$log" 2>&1
git -C "$wt" status --porcelain >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
