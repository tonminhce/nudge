#!/usr/bin/env bash
set -uo pipefail

WT="$(cd "$(dirname "$0")/../../.." && pwd)"
SRC="rust/crates/server/src/metadata/api"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}"
export NUDGE_TEST_DATABASE_URL="postgres://postgres:postgres@127.0.0.1:5444/nudge_mc_lane_test"
export TEST_REDIS_URL="redis://127.0.0.1:6379/9"
export TEST_METADATA_REDIS_URL="redis://127.0.0.1:6380/15"
export NUDGE_REQUIRE_REDIS_TESTS=1
cd "$WT" || exit 1
if [ -n "$(git status --porcelain "$SRC")" ]; then
  echo "ABORT_DIRTY_START=1"
  exit 1
fi

FILTERS="project_skips_member_fragments the_view_and_view_field_nodes_answer the_view_field_keys_the_reference widget_configuration_typename configuration_typename page_layout_create_operations_return page_layout_nodes_returns_typed"

leg() {
  echo "EDIT_DIRTY=$(git status --porcelain "$SRC" | wc -l | tr -d ' ')"
  cargo test -j 2 --manifest-path "$WT/rust/Cargo.toml" -p nudge-server --lib -- ${FILTERS} > /tmp/mc-flip-leg.log 2>&1
  echo "TEST_RC=$?"
  grep -E "^running [0-9]+ tests|^test result:|^test .* FAILED" /tmp/mc-flip-leg.log
  grep -B2 -A8 "panicked at" /tmp/mc-flip-leg.log | head -40
}

restore() {
  git checkout -- "$SRC/service.rs" "$SRC/selection.rs"
  echo "DIRTY_AFTER_RESTORE=$(git status --porcelain "$SRC" | wc -l | tr -d ' ')"
}

echo "=== F1 union_typename_derivation ==="
python3 - <<'PY'
p = "rust/crates/server/src/metadata/api/service.rs"
s = open(p).read()
old = """    let member_typename = base
        .get("__typename")
        .and_then(Value::as_str)
        .or_else(|| configuration_typename(base));"""
new = """    let member_typename = base.get("__typename").and_then(Value::as_str);"""
assert old in s
open(p, "w").write(s.replace(old, new, 1))
print("F1_APPLIED=1")
PY
leg
restore

echo "=== F2 typename_answer_arm ==="
python3 - <<'PY'
p = "rust/crates/server/src/metadata/api/service.rs"
s = open(p).read()
old = """            None if field.name == "__typename" => {
                member_typename.map_or(Value::Null, |name| json!(name))
            }
"""
assert old in s
open(p, "w").write(s.replace(old, "", 1))
print("F2_APPLIED=1")
PY
leg
restore

echo "=== F3 viewfield_reference_keys ==="
python3 - <<'PY'
p = "rust/crates/server/src/metadata/api/service.rs"
s = open(p).read()
old = """        "workspaceId": view_field.workspace_id.to_string(),
        "isSystemSideEffect": view_field.is_system_side_effect,
        "isOverridden": view_field.overrides.is_some(),
"""
assert old in s
open(p, "w").write(s.replace(old, "", 1))
print("F3_APPLIED=1")
PY
leg
restore

echo "=== F4 viewfield_scalar_rows ==="
python3 - <<'PY'
p = "rust/crates/server/src/metadata/api/selection.rs"
s = open(p).read()
old = """    ("ViewField", "aggregateOperation", "AggregateOperations"),
"""
assert old in s
s = s.replace(old, "", 1)
p2 = "rust/crates/server/src/metadata/api/selection.rs"
s2 = open(p2).read()
old2 = """    ("ViewField", "isOverridden", "Boolean"),
"""
assert old2 in s2
open(p2, "w").write(s2.replace(old2, "", 1))
print("F4_APPLIED=1")
PY
leg
restore

echo "=== FLIPS_RESTORED: final green leg ==="
leg
echo "DONE=1"
