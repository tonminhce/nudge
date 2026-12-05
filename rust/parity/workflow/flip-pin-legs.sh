#!/bin/sh
# Workflow-tier lane: flip-proofs for the D1/D2 pins.
#
# Each flip changes ONE behaviour the pins claim to depend on, runs the leg set that should notice,
# and restores the file from a byte copy (never git checkout: the lane's real work is uncommitted
# while these run). A flip is only a bite when the log carries a `test result:` line naming the
# FAILED pin - rc 101 with no result line is a compile error, and the script marks that as COMPILE.
#
# usage: sh rust/parity/workflow/flip-pin-legs.sh
set -u
RUST_DIR=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
SRC="$RUST_DIR/crates/server/src"
BACKUP_DIR=/tmp/wf-tier-flip-backup
mkdir -p "$BACKUP_DIR"
# cargo resolves the workspace from the current directory: the lane's Cargo.toml lives in rust/, so a
# flip run started from the worktree root exits 101 with "could not find Cargo.toml" and every leg is
# then mis-read as a compile error rather than a flip that never executed.
cd "$RUST_DIR" || exit 3
[ -f Cargo.toml ] || { echo "FLIP_PRECHECK=nocargo dir=$PWD"; exit 3; }
command -v cargo >/dev/null 2>&1 || { echo "cargo missing from PATH"; exit 3; }
command -v python3 >/dev/null 2>&1 || { echo "python3 missing"; exit 3; }

# shellcheck source=/dev/null
. "$RUST_DIR/tools/pg-shared.sh"
export NUDGE_TEST_DATABASE_URL=$(nudge_pg_url nudge_ui_parity)
export TEST_REDIS_URL=$(nudge_redis_url_live)
export TEST_METADATA_REDIS_URL="$TEST_REDIS_URL"
export NUDGE_REQUIRE_REDIS_TESTS=1
export CARGO_TARGET_DIR=/tmp/nudge-target-workflow-tier

LIVE="$SRC/workflow/actions/live.rs"
EXEC="$SRC/workflow/actions/exec.rs"
RESOLVE="$SRC/workflow/variable/resolve.rs"
TEMPLATE="$SRC/workflow/variable/template.rs"
FILTER="$SRC/workflow/filter.rs"

for src_file in "$LIVE" "$EXEC" "$RESOLVE" "$TEMPLATE" "$FILTER"; do
  cp "$src_file" "$BACKUP_DIR/$(basename "$src_file")"
done
echo "FLIP_PRECHECK=dir=$PWD tip=$(git -C "$RUST_DIR/.." rev-parse --short HEAD) dirty=$(git -C "$RUST_DIR/.." status --porcelain | wc -l | tr -d ' ') cap=${WF_FLIP_CAP:-900}"

apply() {
  python3 - "$@" <<'PY'
import sys
path, needle, replacement = sys.argv[1], sys.argv[2], sys.argv[3]
with open(path, encoding="utf-8") as handle:
    body = handle.read()
count = body.count(needle)
if count != 1:
    raise SystemExit(f"flip anchor seen {count} times in {path}: {needle[:60]!r}")
with open(path, "w", encoding="utf-8") as handle:
    handle.write(body.replace(needle, replacement))
PY
}

flip() {
  label=$1
  file=$2
  needle=$3
  replacement=$4
  legs=$5

  # WF_FLIP_ONLY lets one flip be re-measured after a peer edits the same file under this script and
  # steals its anchor mid-run; a full table costs one rebuild per flip.
  if [ -n "${WF_FLIP_ONLY:-}" ] && ! printf '%s' ",$WF_FLIP_ONLY," | grep -q ",$label,"; then
    echo "FLIP=$label SKIPPED=WF_FLIP_ONLY"
    return
  fi

  original=$(cksum "$file" | awk '{print $1"/"$2}')
  cp "$BACKUP_DIR/$(basename "$file")" "$BACKUP_DIR/$(basename "$file").pre"
  apply "$file" "$needle" "$replacement" || {
    echo "FLIP=$label ANCHOR=MISSING"
    cp "$BACKUP_DIR/$(basename "$file").pre" "$file"
    return
  }

  for leg in $legs; do
    case $leg in
      matrix) filter="workflow::filter::tests::the_" ;;
      variable) filter="workflow::variable::tests" ;;
      mcp) filter="live_step_db_tests::a_live_mcp_tool_step_refuses" ;;
      chat) filter="live_step_db_tests::a_live_send_chat_step" ;;
    esac
    perl -e 'alarm shift @ARGV; exec @ARGV' "${WF_FLIP_CAP:-900}" \
      cargo test -j 1 -p nudge-server --lib "$filter" -- --nocapture > "/tmp/wf-tier-flip-$label-$leg.log" 2>&1
    rc=$?
    result=$(grep -E "^test result:" "/tmp/wf-tier-flip-$label-$leg.log" | tail -1 | sed 's/^test result: //')
    failed=$(grep -cE '^test [^ ]+ \.\.\. FAILED$' "/tmp/wf-tier-flip-$label-$leg.log")
    names=$(grep -E '^test [^ ]+ \.\.\. FAILED$' "/tmp/wf-tier-flip-$label-$leg.log" | sed 's/^test //; s/ \.\.\. FAILED$//' | tr '\n' ',' | sed 's/,$//')
    if [ -z "$result" ]; then
      if grep -q "could not find \`Cargo.toml\`" "/tmp/wf-tier-flip-$label-$leg.log"; then
        kind=NOCARGO
      elif grep -q "Blocking waiting for file lock" "/tmp/wf-tier-flip-$label-$leg.log"; then
        kind=LOCKED
      else
        kind=COMPILE
      fi
    elif [ "$rc" = "101" ] && [ "$failed" != "0" ]; then
      kind=BITE
    else
      kind=NO-BITE
    fi
    echo "FLIP=$label LEG=$leg RC=$rc FAILED=$failed KIND=$kind NAMES=$names"
    [ "$kind" = "COMPILE" ] && grep -E "^error" "/tmp/wf-tier-flip-$label-$leg.log" | head -3 | sed 's/^/  /'
  done

  # Restore by reversing the one substitution rather than copying the whole file back: a peer lane is
  # editing other parts of these files in this same worktree, and a byte-copy restore would erase
  # whatever it wrote while this flip ran.
  apply "$file" "$replacement" "$needle" || echo "FLIP=$label RESTORE_ANCHOR=DRIFTED"
  restored=$(cksum "$file" | awk '{print $1"/"$2}')
  if [ "$original" = "$restored" ]; then
    echo "RESTORED=$(basename "$file") OK SUM=$restored"
  else
    echo "RESTORED=$(basename "$file") MISMATCH before=$original after=$restored (a peer edited this file during the flip - not overwriting it)"
    diff -u "$BACKUP_DIR/$(basename "$file").pre" "$file" | head -10 | sed 's/^/  /'
  fi
}

flip f1-gate-off "$LIVE" \
  'let flag = kind.feature_flag_key()?;' \
  'let flag = WorkflowActionType::Code.feature_flag_key()?;' \
  "mcp chat"

flip f2-hardcoded-name "$EXEC" \
  'ACTION_TYPE_NOT_ENABLED_MESSAGE.replace("{type}", kind.as_str())' \
  "String::from(\"WorkflowActionType 'MCP_TOOL' is not enabled\")" \
  "mcp chat"

flip f3-token-scan "$RESOLVE" \
  '        search_from = start + 1;' \
  '        search_from = start + 2;' \
  "matrix variable"

flip f4-pattern-scan "$TEMPLATE" \
  '        search_from = start + 1;' \
  '        search_from = start + 2;' \
  "variable"

flip f5-operand-switch "$FILTER" \
  'matches!(resolved.as_json(), Some(Value::Null))' \
  'matches!(resolved.as_json(), Some(Value::String(_)))' \
  "matrix"

flip f7-null-undefined-collapse "$FILTER" \
  'let resolved_value = resolved.unwrap_or_null();' \
  'let resolved_value = resolved.as_json().cloned().unwrap_or_else(|| value.clone());' \
  "matrix"

flip f6-is-reference "$RESOLVE" \
  'Some(text) => !find_variable_tokens(text).is_empty(),' \
  'Some(text) => text.contains("{{") && text.contains("}}"),' \
  "matrix variable"


flip f8-emptiness-table "$FILTER" \
  '"IS_NOT" => Some("IS_NOT_EMPTY"),' \
  '"IS_NOT" => Some("IS_EMPTY"),' \
  "matrix"

flip f9-passthrough "$FILTER" \
  '        _ => None,
    }
}

fn resolve_filter_value_and_operand(' \
  '        _ => Some("IS_EMPTY"),
    }
}

fn resolve_filter_value_and_operand(' \
  "matrix"
echo "SANITY_FILES_WITH_TOKEN_SCAN=$(grep -l 'search_from = start + 1;' "$RESOLVE" "$TEMPLATE" | wc -l | tr -d ' ')/2"
echo "SANITY_FLIP_RESIDUE=$(grep -c 'search_from = start + 2;' "$RESOLVE" "$TEMPLATE" | tr '\n' ' ')"
git -C "$RUST_DIR/.." diff --stat | tail -3
