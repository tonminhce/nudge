#!/bin/bash
# Prove the #233 pin is non-vacuous: flip the document back to the connection shape, and the plane
# back to Core; each flip must turn the pin red, and restoring must turn it green again.
set -u
cd "$(dirname "$0")/../.." || exit 2
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-target-cmd-menu}
SRC=crates/front-app/src/records.rs
BAK=/tmp/cmd-menu-records-flip.bak
test -f "$SRC" || exit 2
cp "$SRC" "$BAK" || exit 2
restore() { cp "$BAK" "$SRC"; }
trap restore EXIT

run() {
  cargo test -j 2 -p nudge-front-app --bins -- command_menu > "$1" 2>&1
  echo "$2_RC=$?"
  grep -E 'the_command_menu_document_matches_the_reference_root_and_selection \.+ (ok|FAILED)' "$1" | head -2
}

python3 - "$SRC" <<'PY'
import sys, pathlib
p = pathlib.Path(sys.argv[1])
t = p.read_text()
start = t.index("const COMMAND_MENU_ITEMS_OPERATION")
end = t.index("const GROUP_COUNT_CONCURRENCY")
old = (
    'const COMMAND_MENU_ITEMS_OPERATION: &str = "FindManyCommandMenuItems";\n'
    'const COMMAND_MENU_ITEMS_QUERY: &str = r#"query { commandMenuItems(paging: { first: 500 },'
    ' filter: {}) { edges { node { id label } } } }"#;\n'
)
p.write_text(t[:start] + old + t[end:])
PY
run /tmp/cmd-menu-flip-a.log FLIP_A_RED

restore
python3 - "$SRC" <<'PY'
import sys, pathlib
p = pathlib.Path(sys.argv[1])
t = p.read_text()
p.write_text(t.replace(
    "fn command_menu_request_options(token: &str) -> RequestOptions {\n    RequestOptions::new(Endpoint::Metadata)",
    "fn command_menu_request_options(token: &str) -> RequestOptions {\n    RequestOptions::new(Endpoint::Core)",
    1,
))
PY
run /tmp/cmd-menu-flip-b.log FLIP_B_RED

restore
run /tmp/cmd-menu-flip-green.log FLIP_GREEN
git diff --quiet -- "$SRC" && echo WORKTREE_RESTORED=yes || echo WORKTREE_RESTORED=no
