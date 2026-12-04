#!/bin/sh
# RED/GREEN pair for the #252 export-envelope pins (file/mod.rs).
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch-2
SRC=$WT/rust/crates/server/src/file/mod.rs
GREEN=/tmp/rd2/filemod-green.rs
LOG=/tmp/rd2/flip-252.log
: > "$LOG"
cp "$SRC" "$GREEN" || exit 2

run_leg() {
  name=$1
  filter=$2
  ( cd "$WT/rust" && CARGO_TARGET_DIR=/tmp/nudge-target-rest-dispatch-2 \
      cargo test -j 2 -p nudge-server --lib "$filter" ) > "/tmp/rd2/flip-252-$name.log" 2>&1
  rc=$?
  {
    echo "LEG=$name RC=$rc"
    echo "RESULTS=$(grep -c '^test result:' "/tmp/rd2/flip-252-$name.log")"
    grep -E '^test .* \.\.\. (ok|FAILED)$' "/tmp/rd2/flip-252-$name.log" | sed 's/^/MARK /'
    grep -E '^error(\[|:)' "/tmp/rd2/flip-252-$name.log" | head -4 | sed 's/^/ERR /'
  } >> "$LOG"
  cp "$GREEN" "$SRC"
}

mutate() {
  python3 - "$SRC" "$1" <<'PY'
import sys
path, kind = sys.argv[1], sys.argv[2]
text = open(path).read()
before = text
if kind == "swap_key_order":
    text = text.replace(
        '            "{{\\"message\\":\\"{}\\",\\"error\\":\\"{error}\\",\\"statusCode\\":{}}}",',
        '            "{{\\"error\\":\\"{error}\\",\\"message\\":\\"{}\\",\\"statusCode\\":{}}}",',
    )
elif kind == "error_name_changed":
    text = text.replace('        StatusCode::FORBIDDEN => "Forbidden",',
                        '        StatusCode::FORBIDDEN => "ForbiddenException",')
if text == before:
    print("MUTANT_NOT_APPLIED=%s" % kind)
    sys.exit(9)
open(path, "w").write(text)
print("MUTANT_APPLIED=%s" % kind)
PY
}

for spec in "swap_key_order red-order" "error_name_changed red-name"; do
  set -- $spec
  echo "=== FLIP $1" >> "$LOG"
  mutate "$1" >> "$LOG" 2>&1
  run_leg "$2" "file::tests::"
  diff -q "$GREEN" "$SRC" >> "$LOG" 2>&1 && echo "RESTORED_IDENTICAL=$1" >> "$LOG"
done

echo "=== FINAL GREEN" >> "$LOG"
run_leg green "file::tests::"
diff -q "$GREEN" "$SRC" >> "$LOG" 2>&1 && echo "RESTORED_IDENTICAL=final" >> "$LOG"
git -C "$WT" diff --stat -- rust/crates/server/src/file/mod.rs >> "$LOG" 2>&1
echo "FLIP_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$LOG"
