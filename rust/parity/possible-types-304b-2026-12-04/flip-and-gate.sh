#!/bin/sh
# #304b flip legs v3. One flip is applied only when it matches exactly once. Each test run writes
# its own log; the marker file receives single-line records only, and a red leg is accepted only
# when its own log has zero "^error[" compile lines plus a real assertion panic.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection
SRC=$WT/rust/crates/server/src/query/entry/graphql.rs
LOG=/tmp/ci304b-flip3.log
DIFF=/tmp/ci304b-flip3-diff.txt
: > "$LOG"
: > "$DIFF"
command -v cargo python3 cmp >/dev/null 2>&1 || { echo "ENV_MISSING=1" >> "$LOG"; exit 3; }
cp "$SRC" /tmp/ci304b-orig3.rs
cd "$WT/rust" || exit 3
export CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection
FILTER=the_possible_types_leg
m() { printf '%s=%s\n' "$1" "$2" >> "$LOG"; }

run() {
  out=$1
  cargo test -j 2 -p nudge-server --lib $FILTER -- --test-threads=1 > "$out" 2>&1
  rc=$?
  m "$2_RC" "$rc"
  m "$2_COMPILE_ERRORS" "$(grep -c '^error\[' "$out")"
  m "$2_RESULT" "$(grep -m1 '^test result:' "$out" | tr -s ' ')"
  m "$2_PANIC_LINES" "$(grep -c 'panicked at' "$out")"
  return $rc
}

flip() {
  tag=$1
  python3 - "$SRC" "$2" "$3" "$tag" >> "$LOG" 2>&1 <<'PY'
import sys
path, old, new, tag = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
source = open(path, encoding="utf-8").read()
hits = source.count(old)
print("%s_HITS=%d" % (tag, hits))
if hits != 1:
    raise SystemExit(4)
open(path, "w", encoding="utf-8").write(source.replace(old, new))
PY
  m "${tag}_APPLIED" "$?"
  run "/tmp/ci304b-v3-${tag}-red.log" "$tag"
  {
    printf '\n### %s\n' "$tag"
    grep -A4 -m2 'panicked at' "/tmp/ci304b-v3-${tag}-red.log"
  } >> "$DIFF"
  cp /tmp/ci304b-orig3.rs "$SRC"
  cmp -s /tmp/ci304b-orig3.rs "$SRC" && m "${tag}_RESTORE_EXACT" "1" || m "${tag}_RESTORE_EXACT" "0"
  run "/tmp/ci304b-v3-${tag}-green.log" "${tag}_GREEN"
}

run /tmp/ci304b-v3-pre.log PRE
flip FLIP1 '                .and_then(|name| union_member_types(name))' '                .and_then(|_name| None::<Vec<&'"'"'static str>>)'
flip FLIP2 '                .unwrap_or(Value::Null),
            "enumValues" => spec' '                .unwrap_or_else(|| Value::Array(vec![])),
            "enumValues" => spec'
flip FLIP3 '                                Some(&json!({ "kind": "OBJECT", "name": member })),' '                                Some(&json!({ "name": member })),'
flip FLIP4 '                .filter(|kind| kind.as_str() == Some("UNION"))' '                .filter(|_kind| true)'

git -C "$WT" status --porcelain >> "$LOG" 2>&1
git -C "$WT" diff --numstat -- rust/crates/server/src/query/entry/graphql.rs >> "$LOG" 2>&1
m FLIP3_SUITE_DONE 1
