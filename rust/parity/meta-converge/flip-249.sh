#!/usr/bin/env bash
# Non-vacuity flips for the #249 pins added on feature/meta-converge-2.
#
# F1 removes the definition/use locations attachment on the variable type-mismatch
# error; F2 removes the list-declared-variable rejection arm in type_compatible
# (the arm that turns a list variable at a scalar position from a coercion
# BAD_USER_INPUT into a GRAPHQL_VALIDATION_FAILED mismatch).
#
# Usage: bash rust/parity/meta-converge/flip-249.sh   (log: /tmp/mc-flip-249.log)
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
api=$wt/rust/crates/server/src/metadata/api
log=/tmp/mc-flip-249.log
tmp=/tmp/mc-flip-249-backup
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge

cd "$wt/rust" || exit 1
: > "$log"

mkdir -p "$tmp"

check() {
  local marker=$1
  shift
  cargo test -j 2 -p nudge-server --lib -- "$@" >> "$log" 2>&1
  echo "$marker=$?" >> "$log"
}

# ------------------------------------------------ F1: locations attachment removal
name=f1-locations-attachment
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''                        .with_locations(&[
                            (definition_line, definition_column),
                            (use_line, use_column),
                        ]),
'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, "", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::variable_type_mismatches
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::variable_type_mismatches

# ------------------------------------------ F2: list-declared-variable rejection arm
name=f2-list-declared-rejection
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''    if is_list_type(declared) {
        return false;
    }
'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, "", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::a_list_variable_at_a_scalar_position
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::a_list_variable_at_a_scalar_position

# ------------------------------------------------------------- final all-green confirmation
check "ALL_NEW_TESTS_RC" metadata::api::selection::tests::a_list_variable metadata::api::selection::tests::variable_type_mismatches metadata::api::selection::tests::defaulted_arguments

git -C "$wt" status --porcelain >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
