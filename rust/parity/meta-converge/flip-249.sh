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

# ------------------------------------------ F3: unknown-argument node position attachment
name=f3-unknown-argument-position
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''                arg_lits
                    .iter()
                    .find(|node| node.name == *name)
                    .map(|node| (node.line, node.column)),
'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, "                None,\n", 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions

# ------------------------------------------ F4: nested unknown-field position attachment
name=f4-nested-unknown-field-position
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''                    did_you_mean(&field.name, fields)
                ))
                .with_locations(&[(field.line, field.column)]),
'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, '''                    did_you_mean(&field.name, fields)
                )),
''', 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions

# ------------------------------------------ F5: nested must-not selection-set scan attachment
# The root must-not arm in validate() is unreachable for currentUser (it is not in
# ROOT_TYPE_TEXTS), so the (1,21) pin lives in validate_selection's nested must-not
# site. First attempt (2026-12-03 12:57Z) flipped the root site and went vacuous
# (FLIP_RED_RC[f5-must-not-selection-scan]=0); this leg flips the nested site.
name=f5-nested-must-not-selection-scan
cp "$api/selection.rs" "$tmp/selection.rs"
python3 - "$api/selection.rs" <<'PY' >> "$log" 2>&1
import sys
path = sys.argv[1]
text = open(path).read()
arm = '''                let locations: Vec<(usize, usize)> =
                    field_start_offset(raw, field.line, field.column)
                        .and_then(|start| selection_set_offset(raw, start))
                        .map(|offset| source_position(raw, offset))
                        .into_iter()
                        .collect();
                errors.push(
'''
assert text.count(arm) == 1, "PATTERN_NOT_UNIQUE"
open(path, "w").write(text.replace(arm, '''                let locations: Vec<(usize, usize)> = Vec::new();
                errors.push(
''', 1))
PY
if [ $? -eq 0 ]; then
  check "FLIP_RED_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions
else
  echo "PATCH_FAIL[$name]=1" >> "$log"
fi
cp "$tmp/selection.rs" "$api/selection.rs"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$api/selection.rs" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
check "FLIP_GREEN_RC[$name]" metadata::api::selection::tests::validation_errors_carry_the_reference_positions

# ------------------------------------------------------------- final all-green confirmation
check "ALL_NEW_TESTS_RC" metadata::api::selection::tests::a_list_variable metadata::api::selection::tests::variable_type_mismatches metadata::api::selection::tests::defaulted_arguments metadata::api::selection::tests::validation_errors_carry_the_reference_positions

git -C "$wt" status --porcelain >> "$log" 2>&1
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
