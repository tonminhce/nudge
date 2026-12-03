#!/usr/bin/env bash
# Non-vacuity flips for the #267 stage-1 signed __type answers on /metadata.
#
# Each flip removes ONE production arm that a new test is meant to cover, runs that test,
# restores the arm, and runs it again. Both rc markers go to the log next to the failing
# assertion. The pinned tests are pure unit tests, so no database is created here.
#
# Usage: bash rust/parity/meta-converge/flip-267.sh   (log: /tmp/mc-flip-267.log)
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
api=$wt/rust/crates/server/src/metadata/api
api_root=$wt/rust/crates/server/src/metadata
log=/tmp/mc-flip-267.log
tmp=/tmp/mc-flip-backup-267
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge
export TEST_REDIS_URL="redis://127.0.0.1:6379/9"
export TEST_METADATA_REDIS_URL="redis://127.0.0.1:6380/15"

cd "$wt/rust" || exit 1
: > "$log"
mkdir -p "$tmp"

check() {
  local marker=$1
  shift
  cargo test -j 2 -p nudge-server --lib -- "$@" >> "$log" 2>&1
  echo "$marker=$?" >> "$log"
}

# ------------------------------------------------- F1: the signed __type answer branch
name=f1-signed-type-answer-branch
cp "$api_root/api.rs" "$tmp/api.rs"
python3 - "$api_root/api.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''    if signed && kind == OperationKind::Query && selection::type_introspection_root(field) {
        return IntrospectionOutcome::Answer(json!({
            "data": {
                field.response_key(): selection::introspection_type_answer(
                    field.argument("name"),
                    &field.selection,
                )
            }
        }));
    }

'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, "", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::tests::a_signed_introspection_outcome
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/api.rs" "$api_root/api.rs"
RESTORED_DIFF=$(diff -u "$tmp/api.rs" "$api_root/api.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::tests::a_signed_introspection_outcome

# --------------------------------------------------- F2: the enumValues answer arm
name=f2-enum-values-answer-arm
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '            "enumValues" if kind == "ENUM" => enum_values_answer(type_name, selection),\n'
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, '            "enumValues" => Value::Null,\n', 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::a_signed_type_answer
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::a_signed_type_answer

# ------------------------------------------------------------- final all-green confirmation
check "ALL_NEW_TESTS_RC" metadata::api::tests::a_signed_introspection_outcome \
  metadata::api::tests::the_introspection_outcome \
  metadata::api::selection::tests::a_signed_type_answer \
  metadata::api::selection::tests::a_signed_type_root

git -C "$wt" status --porcelain >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
