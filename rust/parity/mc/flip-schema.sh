#!/usr/bin/env bash
# Proves the signed __schema answer is non-vacuous.
#
# The change under test: introspection_errors_signed stops refusing SCHEMA_FIELD for a
# signed Query, and introspection_outcome answers it. If either half is a no-op the pins
# would pass anyway. Two flips:
#   flip A: drop "| SCHEMA_FIELD" from the un-refuse match -> signed __schema falls back to
#           the refuse=true path, so the_introspection_outcome_keeps_the_credential_boundaries
#           (api.rs, expects an Answer) and the signed_type_answer __schema pin (selection.rs,
#           expects Vec::new()) both go RED.
#   flip B: make introspection_schema_answer return Null -> a_signed_schema_answer_carries_the_reference_shape
#           goes RED because queryType is no longer {"name":"Query"}.
# Every leg must print a real `test result:` line; a leg without one is an environment event and
# this script says so (NO_TEST_RESULT_LINE=1) instead of reporting a green.
set -uo pipefail
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
SEL="$WT/rust/crates/server/src/metadata/api/selection.rs"
API="$WT/rust/crates/server/src/metadata/api.rs"
LOG="$WT/rust/parity/mc/logs-schema-flip.log"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}"
cd "$WT/rust" || exit 2

: > "$LOG"
cp "$SEL" /tmp/mc-schema-sel.snap
cp "$API" /tmp/mc-schema-api.snap
echo "FLIP_START=$(date -u +%FT%TZ) TARGET=$CARGO_TARGET_DIR" | tee -a "$LOG"

run() {
    cargo test -p nudge-server --lib -- "$@" -- --exact 2>&1
}

for pin in \
    "metadata::api::tests::the_introspection_outcome_keeps_the_credential_boundaries" \
    "metadata::api::selection::tests::a_signed_schema_answer_carries_the_reference_shape" \
    "metadata::api::selection::tests::a_signed_type_root_validates_without_the_disabled_refusal"
do
    out=$(run "$pin")
    res=$(echo "$out" | grep -E '^test result:' | head -1)
    rc=$?
    echo "BASE $pin rc_from_grep=$rc RESULT=${res:-<none>}" | tee -a "$LOG"
    [ -z "$res" ] && echo "BASE $pin NO_TEST_RESULT_LINE=1 ENV_EVENT=1" | tee -a "$LOG"
done

echo "--- flip A: signed __schema un-refuse removed ---" | tee -a "$LOG"
python3 - "$SEL" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
n = s.replace(
    'kind == OperationKind::Query && matches!(field.name.as_str(), TYPE_FIELD | SCHEMA_FIELD)',
    'kind == OperationKind::Query && field.name == TYPE_FIELD',
)
assert n != s, "flip A pattern did not match"
open(p, "w").write(n)
print("APPLIED=flipA chars=%d" % (len(s) - len(n)))
PY
out=$(run "metadata::api::tests::the_introspection_outcome_keeps_the_credential_boundaries")
res=$(echo "$out" | grep -E '^test result:' | head -1)
echo "FLIPA_OUTCOME_RC=$? RESULT=${res:-<none>}" | tee -a "$LOG"
[ -z "$res" ] && echo "FLIPA_NO_TEST_RESULT_LINE=1 ENV_EVENT=1" | tee -a "$LOG"
echo "$out" | grep -A2 'panicked at' | head -4 | sed 's/^/FLIPA_PANIC=/' | tee -a "$LOG"
out=$(run "metadata::api::selection::tests::a_signed_type_root_validates_without_the_disabled_refusal")
res=$(echo "$out" | grep -E '^test result:' | head -1)
echo "FLIPA_SIGNED_RC=$? RESULT=${res:-<none>}" | tee -a "$LOG"
cp /tmp/mc-schema-sel.snap "$SEL"
diff -q /tmp/mc-schema-sel.snap "$SEL" >/dev/null && echo "RESTORE_A_MATCH=1" | tee -a "$LOG" || echo "RESTORE_A_MATCH=0" | tee -a "$LOG"

echo "--- flip B: schema answer nulled ---" | tee -a "$LOG"
python3 - "$SEL" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
marker = "pub fn introspection_schema_answer(selections: &[FieldSelection]) -> Value {\n    let mut output = Map::new();"
assert marker in s, "flip B marker did not match"
open(p, "w").write(s.replace(marker, "pub fn introspection_schema_answer(_selections: &[FieldSelection]) -> Value {\n    return Value::Null;\n    #[allow(unreachable_code)]\n    let mut output = Map::new();", 1))
print("APPLIED=flipB")
PY
out=$(run "metadata::api::selection::tests::a_signed_schema_answer_carries_the_reference_shape")
res=$(echo "$out" | grep -E '^test result:' | head -1)
echo "FLIPB_RC=$? RESULT=${res:-<none>}" | tee -a "$LOG"
[ -z "$res" ] && echo "FLIPB_NO_TEST_RESULT_LINE=1 ENV_EVENT=1" | tee -a "$LOG"
echo "$out" | grep -A2 'panicked at' | head -4 | sed 's/^/FLIPB_PANIC=/' | tee -a "$LOG"
cp /tmp/mc-schema-sel.snap "$SEL"
cp /tmp/mc-schema-api.snap "$API"
diff -q /tmp/mc-schema-sel.snap "$SEL" >/dev/null && [ "$(git -C "$WT/rust" hash-object "$SEL")" = "$(git -C "$WT/rust" hash-object /tmp/mc-schema-sel.snap)" ] && echo "RESTORE_B_MATCH=1" | tee -a "$LOG" || echo "RESTORE_B_MATCH=0" | tee -a "$LOG"

echo "FLIP_DONE=$(date -u +%FT%TZ)" | tee -a "$LOG"
