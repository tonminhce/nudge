#!/bin/sh
# CC-31 order flip suite: one product-side order swap read by two pins, plus a request-time-sort flip
# that only the anti-sort leg can see. Restores from a snapshot inside every leg and re-runs both pins.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
SRC="$WT/rust/crates/server/src/metadata/api/selection.rs"
SNAP=/tmp/mc-cc31o-snapshot.rs
cp "$SRC" "$SNAP"
cd "$WT/rust" || exit 3

run() { # leg flip-description test-name
  local name=$1 flip=$2 test=$3
  local log=/tmp/mc-cc31o-$name.log
  echo "--- $name: $flip"
  CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo test -j 1 -p nudge-server --lib \
    "$test" -- --exact --test-threads=1 > "$log" 2>&1
  local rc=$?
  printf 'LEG|%s|rc=%s|%s\n' "$name" "$rc" "$(grep -a 'test result:' "$log" | head -1)"
  grep -a -m1 -A2 'panicked at' "$log" | sed 's/^/    /'
  grep -a -m1 '^error' "$log" | sed 's/^/    COMPILE /'
  cp "$SNAP" "$SRC"
  echo "    restored_same=$(cmp -s "$SNAP" "$SRC" && echo yes || echo NO)"
}

python3 /tmp/mc-cc31o-flip.py PageLayoutWidgetPosition
run order-possible-types "swapped the first two PageLayoutWidgetPosition members" \
  metadata::api::selection::tests::a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe

python3 /tmp/mc-cc31o-flip.py CommandMenuItemPayload
run order-registry-names "swapped the two CommandMenuItemPayload members" \
  metadata::api::selection::tests::a_declared_union_answers_its_member_names_and_an_unknown_type_answers_nothing

python3 /tmp/mc-cc31o-flip.py CommandMenuItemPayload
run order-possible-types-2 "same swap, read by the answer-side pin" \
  metadata::api::selection::tests::a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe

python3 - <<'PY'
import pathlib
p = pathlib.Path("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/crates/server/src/metadata/api/selection.rs")
t = p.read_text(encoding="utf8")
old = "    union_members(type_name).map(|members| members.iter().map(|(name, _)| *name).collect())"
new = ("    let mut names: Vec<&'static str> = union_members(type_name)\n"
       "        .map(|members| members.iter().map(|(name, _)| *name).collect())\n"
       "        .unwrap_or_default();\n"
       "    names.sort_unstable();\n"
       "    Some(names)")
assert t.count(old) == 1, "anchor matched %d times" % t.count(old)
p.write_text(t.replace(old, new), encoding="utf8")
print("FLIP sorted list added inside union_member_types")
PY
run anti-sort "reinstated a request-time sort inside union_member_types" \
  metadata::api::selection::tests::a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe

log=/tmp/mc-cc31o-base.log
CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo test -j 1 -p nudge-server --lib \
  metadata::api::selection::tests::a_declared_union -- --test-threads=1 > "$log" 2>&1
echo "BASE|rc=$?|$(grep -a 'test result:' "$log" | head -1)"
