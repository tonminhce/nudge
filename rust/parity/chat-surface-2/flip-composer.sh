#!/bin/sh
# Flip suite for the chat composer state block (#201-w / #201-j / #201-k).
#
# Each leg rewrites ONE product expression in rust/crates/front-app/src/pages/chat.rs (legs 1-7) or
# one selector in rust/crates/front-app/assets/chat.css (legs 8-10), runs the ONE pin that is
# supposed to notice, and expects rc 101 (the pin went RED because the behaviour was removed). The
# edited file is restored with git checkout -- after every leg, so the tree is clean at the end. Read
# the verdict from the FLIP_<n>_RC= / RESTORE_<n>_RC= / FLIP_DONE markers, never from the wrapper
# exit code: a compile error would otherwise look like a wall of 101s.
#
# Usage: CARGO_TARGET_DIR=/tmp/nudge-target-chat-surface sh rust/parity/chat-surface-2/flip-composer.sh
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
SRC="$WORKTREE/rust/crates/front-app/src/pages/chat.rs"
CSS="$WORKTREE/rust/crates/front-app/assets/chat.css"
LOG=${LOG:-/tmp/cs2-flip.log}
: > "$LOG"

for tool in cargo python3 git; do
  command -v "$tool" >/dev/null || { printf 'missing %s\n' "$tool" >&2; exit 3; }
done
[ "$(git -C "$WORKTREE" rev-parse --abbrev-ref HEAD)" = "feature/chat-surface-2" ] || {
  printf 'not on the lane branch\n' >&2
  exit 3
}
[ -z "$(git -C "$WORKTREE" status --porcelain -- rust/crates/front-app/src/pages/chat.rs)" ] || {
  printf 'chat.rs is dirty, commit it before flipping\n' >&2
  exit 3
}
[ -z "$(git -C "$WORKTREE" status --porcelain -- rust/crates/front-app/assets/chat.css)" ] || {
  printf 'chat.css is dirty, commit it before flipping\n' >&2
  exit 3
}

# libtest's --exact compares against the FULL module path, so a bare function name matches nothing
# and every leg would report rc 0 having run zero tests. The prefix below is what makes the numbers
# mean anything; the summary= field echoed beside each rc is the proof a leg actually ran one test.
PATH_PREFIX="pages::chat::tests::"

summary() {
  grep 'test result:' "$LOG" | tail -1 | tr -d '\n'
}

run_pin() {
  pin=$1
  set +e
  (cd "$WORKTREE/rust" && cargo test -q -p nudge-front-app -- "$PATH_PREFIX$pin" --exact) >> "$LOG" 2>&1
  rc=$?
  set -e
  echo "$rc"
}

# A RED pin is rc 101 for cargo test -q; a compile failure also returns 101, so the baseline pass and
# the "^error" scan below are what make the numbers mean anything.
baseline() {
  run_pin "$1"
}

flip() {
  index=$1
  pin=$2
  from=$3
  to=$4
  python3 - "$SRC" "$from" "$to" <<'PY'
import sys
path, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
text = open(path).read()
if text.count(old) != 1:
    raise SystemExit("anchor matched %d times: %r" % (text.count(old), old[:60]))
open(path, "w").write(text.replace(old, new))
PY
  rc=$(run_pin "$pin")
  echo "FLIP_${index}_RC=$rc pin=$pin summary=$(summary)"
  git -C "$WORKTREE" checkout -- rust/crates/front-app/src/pages/chat.rs
  echo "RESTORE_${index}_RC=$(baseline "$pin") summary=$(summary)"
}

echo "BASELINE_RC=$(baseline the_composer_gate_reproduces_the_reference_send_conditions) summary=$(summary)"
grep -c '^error' "$LOG" | sed 's/^/COMPILE_ERRORS=/'

flip_css() {
  index=$1
  pin=$2
  from=$3
  to=$4
  python3 - "$CSS" "$from" "$to" <<'PY'
import sys
path, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
text = open(path).read()
if text.count(old) != 1:
    raise SystemExit("css anchor matched %d times: %r" % (text.count(old), old[:60]))
open(path, "w").write(text.replace(old, new))
PY
  rc=$(run_pin "$pin")
  echo "FLIP_${index}_RC=$rc pin=$pin summary=$(summary)"
  git -C "$WORKTREE" checkout -- rust/crates/front-app/assets/chat.css
  echo "RESTORE_${index}_RC=$(baseline "$pin") summary=$(summary)"
}

flip 1 the_composer_gate_reproduces_the_reference_send_conditions \
  'send_disabled: !can_send || loading || draft_is_empty(draft),' \
  'send_disabled: true,'
flip 2 enter_sends_and_shift_enter_falls_through_to_the_editor \
  'key == "Enter" && !shift' \
  'key == "Enter"'
flip 3 the_editor_carries_the_reference_focus_and_placeholder_states \
  '        format!("{CHAT_EDITOR_CLASS} {CHAT_EDITOR_FOCUS_CLASS}")' \
  '        CHAT_EDITOR_CLASS.to_string()'
flip 4 the_composer_routes_a_send_by_run_state \
  '    } else if is_running {' \
  '    } else if false {'
flip 5 the_queued_list_collapses_at_three_and_labels_its_toggle \
  'pub const CHAT_QUEUED_COLLAPSED_COUNT: usize = 3;' \
  'pub const CHAT_QUEUED_COLLAPSED_COUNT: usize = 4;'
flip 6 the_queued_list_renders_the_reference_controls \
  'pub const CHAT_QUEUED_REMOVE_LABEL: &str = "Remove queued message";' \
  'pub const CHAT_QUEUED_REMOVE_LABEL: &str = "Remove message";'
flip 7 the_queueing_contract_is_bound_to_state_not_written_as_literals \
  '                        disabled=move || send_disabled().then_some("")' \
  '                        disabled=""'

flip_css 8 the_chat_stylesheet_carries_the_measured_geometry \
  '.chat-icon-button.chat-icon-button--send[data-disabled] {' \
  '.chat-icon-button.chat-icon-button--send-disabled {'
flip_css 9 the_chat_stylesheet_carries_the_measured_geometry \
  '.chat-icon-button[data-disabled] {' \
  '.chat-icon-button-disabled {'
flip_css 10 the_chat_stylesheet_carries_the_measured_geometry \
  'p.is-editor-empty:first-of-type::before {' \
  'p.is-editor-empty:first-child::before {'

echo "FLIP_DONE"
