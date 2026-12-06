#!/bin/sh
# Proves the two type-diagnostic pins bite: flip a site, compile, run the filtered pins, restore.
# Restore copies a byte snapshot taken at the start instead of `git checkout --`, because this worktree
# is shared and an index restore would discard another session's uncommitted edits.
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
Q=$WT/rust/crates/server/src/query/entry/graphql.rs
M=$WT/rust/crates/server/src/metadata/api/graphql.rs
SQ=/tmp/pr-lane/snap-query.rs
SM=/tmp/pr-lane/snap-meta.rs
cd "$WT" || exit 9
cp "$Q" "$SQ" && cp "$M" "$SM" || exit 8
BASE=$(cat "$SQ" "$SM" | shasum -a 256 | cut -c1-12)
echo "BASE_HASH=$BASE"

run() {
  cd "$WT/rust" || exit 9
  CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity cargo test -j 1 -p nudge-server --lib -- \
    'tests::an_undeclared_variable_type_is_named_before_the_unused_variable' \
    'tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root' \
    'tests::the_core_type_universe_covers_declared_input_types_not_only_scalars' \
    'tests::a_served_workspace_root_reports_no_unknown_variable_type' \
    > "$1" 2>&1
  echo "RC=$?"
  grep -E 'test result:' "$1" | head -1
  grep -oE 'FAILED[[:space:]]+[a-z]+::[a-z_:]+' "$1" | head -3
  cd "$WT" || exit 9
}

echo "FLIP1 metadata unknown-type closure forced to always-known"
perl -0pi -e 's/unknown_variable_type_errors\(request, &super::selection::known_type,/unknown_variable_type_errors(request, &_|true,/' "$M"
echo "FLIP1_APPLIED=$(grep -c '&_|true,' "$M")"
run /tmp/flip1.txt
cp "$SM" "$M"
echo "RESTORED1=$(cmp -s "$SM" "$M" && echo yes || echo NO)"

echo "FLIP2 core type-check gate disabled for served workspace roots"
perl -0pi -e 's/if classification != RootClassification::Core \{\n        return variable_use_errors\(request\);/if false \{\n        return variable_use_errors(request);/' "$Q"
echo "FLIP2_APPLIED=$(grep -c 'if false {' "$Q")"
run /tmp/flip2.txt
cp "$SQ" "$Q"
AFTER=$(cat "$Q" "$M" | shasum -a 256 | cut -c1-12)
echo "AFTER_HASH=$AFTER SAME_AS_BASE=$([ "$AFTER" = "$BASE" ] && echo yes || echo NO)"
