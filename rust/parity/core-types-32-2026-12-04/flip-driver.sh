#!/bin/sh
# #312 core filter-type block: FLIP suite. Each flip is a one-line break of the production writer in
# query/entry/{graphql,schema}.rs; the pin set must answer 101 with 0 compile errors, then byte-exact restore.
set -u
export CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection
LOG=/tmp/ci312-flips.log
: > "$LOG"
command -v cargo >/dev/null 2>&1 || { echo "ENV_MISSING=1" >>"$LOG"; exit 3; }
cd "$WT/rust" || exit 3

PINS="query::entry::graphql::tests::the_core_plane_declares_every_reference_filter_type_with_the_reference_kind query::entry::graphql::tests::every_declared_core_filter_type_keeps_the_reference_member_order_and_nullability query::entry::graphql::tests::the_enum_filter_family_publishes_the_reference_operator_set_over_its_own_enum query::entry::graphql::tests::the_composite_core_filter_inputs_declare_the_literal_reference_member_types query::entry::graphql::tests::the_numeric_core_filters_keep_the_non_empty_list_operand_and_the_field_reference_operators query::entry::graphql::tests::the_cursor_types_are_declared_as_scalars_without_members query::entry::graphql::tests::the_sdl_surface_declares_the_same_reference_filter_types_as_the_specs"

avail() { df -k /Users/tonminh-mac | awk 'NR==2{print $4}'; }

echo "START=$(date -u +%FT%TZ)" >>"$LOG"
echo "START_AVAIL_KIB=$(avail)" >>"$LOG"
/usr/bin/python3 /tmp/ci312-flip.py save >>"$LOG" 2>&1

run_leg() {
  name=$1
  out="/tmp/ci312-flip-${name}.log"
  echo "${name}_PRE_AVAIL_KIB=$(avail)" >>"$LOG"
  cargo test -p nudge-server --lib -j 4 -- $PINS > "$out" 2>&1
  rc=$?
  echo "${name}_RC=$rc" >>"$LOG"
  echo "${name}_RESULT=$(grep '^test result:' "$out" | tail -1)" >>"$LOG"
  echo "${name}_COMPILE_ERRORS=$(grep -c '^error\[' "$out")" >>"$LOG"
  echo "${name}_FAILED=$(grep -c '^test .* \.\.\. FAILED' "$out")" >>"$LOG"
  echo "${name}_FAILEDNAMES=$(grep '^test .* \.\.\. FAILED' "$out" | sed 's/^test //; s/ \.\.\. FAILED//' | sed 's/query::entry::graphql::tests:://' | tr '\n' ',' | cut -c1-260)" >>"$LOG"
  echo "${name}_ENOSPC=$(grep -ci 'no space left on device' "$out")" >>"$LOG"
  echo "${name}_PANIC=$(grep -m1 -A3 'panicked at' "$out" | tr '\n' '|' | cut -c1-260)" >>"$LOG"
  echo "${name}_POST_AVAIL_KIB=$(avail)" >>"$LOG"
}

flip() {
  leg=$1
  key=$2
  lit=$3
  new=$4
  echo "FLIP $leg file=$key" >>"$LOG"
  /usr/bin/python3 /tmp/ci312-flip.py apply "$key" 0 "$lit" "$new" >>"$LOG" 2>&1
  run_leg "$leg"
  /usr/bin/python3 /tmp/ci312-flip.py restore >>"$LOG" 2>&1
}

run_leg BASE
flip F1 gql 'for shape in super::schema::CORE_FILTER_SHAPES {' 'for shape in super::schema::CORE_FILTER_SHAPES.iter().take(0) {'
flip F2 gql 'if rendered.ends_with("Enum") || rendered == "FilterIs" {' 'if rendered.ends_with("Enum!") || rendered == "FilterIs" {'
flip F3 sch '            ("in", "[BigFloat!]"),' '            ("in", "[BigFloat]"),'
flip F4 sch '            ("containsAny", "[ActorSourceEnum]"),' '            ("containsSome", "[ActorSourceEnum]"),'
flip F5 gql '            "kind": shape.kind,' '            "kind": "INPUT_OBJECT",'
flip F6 sch '        sdl.push_str(&core_filter_sdl_block());' '        sdl.push_str("");'
flip F7 gql '        return schema_type("INPUT_OBJECT", rendered);' '        return scalar_type(rendered);'
run_leg GREEN

df -k /Users/tonminh-mac | awk 'NR==2{print "DISK avail="$4" KiB"}' >>"$LOG"
echo "RC_LEGS=$(grep -c '_RC=' "$LOG")" >>"$LOG"
echo "RESTORES=$(grep -c 'RESTORE_EXACT' "$LOG")" >>"$LOG"
echo "END=$(date -u +%FT%TZ)" >>"$LOG"
echo "FLIPS_DONE=1" >>"$LOG"
