#!/bin/sh
# Non-vacuity proof for the chat pins: each leg removes one product behaviour, runs the filtered
# chat tests, and restores the file from git. Every leg must print a red rc with the chat tests
# actually running, then the final leg proves the restore is green.
#
# Run only with a clean worktree for the two files below, since the restore is `git checkout --`.
set -e

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
CHAT=rust/crates/front-app/src/pages/chat.rs
APP=rust/crates/front-app/src/app.rs
CSS=rust/crates/front-app/assets/chat.css
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-target-chat}

cd "$ROOT" || exit 1
if [ -n "$(git status --porcelain "$CHAT" "$APP" "$CSS")" ]; then
  printf 'the flip legs restore from git, commit these paths first\n' >&2
  exit 1
fi

run_chat() {
  label=$1
  set +e
  (cd "$ROOT/rust" && cargo test -j 2 -p nudge-front-app --bins -- chat > "/tmp/chat-flip-$label.log" 2>&1)
  rc=$?
  set -e
  printf '%s_RC=%s\n' "$label" "$rc"
  grep -aE "^running [0-9]+ tests" "/tmp/chat-flip-$label.log"
  printf 'CHATTED_TESTS=%s\n' "$(grep -ac '^test pages::chat' "/tmp/chat-flip-$label.log")"
  grep -aE "^test result" "/tmp/chat-flip-$label.log"
  grep -aE "^---- pages::chat::tests::" "/tmp/chat-flip-$label.log" | head -3
}

flip() {
  file=$1
  old=$2
  new=$3
  python3 - "$file" "$old" "$new" <<'PY'
import sys
path, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
text = open(path).read()
if text.count(old) != 1:
    print("FLIP_TARGET_AMBIGUOUS count=%s" % text.count(old))
    raise SystemExit(1)
open(path, "w").write(text.replace(old, new))
print("FLIP_APPLIED")
PY
}

flip_file() {
  target=$1
  old_file=$2
  new_file=$3
  python3 - "$target" "$old_file" "$new_file" <<'PY'
import sys
path, old_file, new_file = sys.argv[1:4]
text = open(path).read()
old = open(old_file).read().rstrip("\n")
new = open(new_file).read().rstrip("\n")
if text.count(old) != 1:
    print("FLIP_TARGET_AMBIGUOUS count=%s" % text.count(old))
    raise SystemExit(1)
open(path, "w").write(text.replace(old, new))
print("FLIP_APPLIED")
PY
}

flip_all() {
  file=$1
  old=$2
  python3 - "$file" "$old" <<'PY'
import sys
path, old = sys.argv[1], sys.argv[2]
text = open(path).read()
count = text.count(old)
if count < 1:
    print("FLIP_TARGET_MISSING count=%s" % count)
    raise SystemExit(1)
open(path, "w").write(text.replace(old, ""))
print("FLIP_ALL_REMOVED=%s" % count)
PY
}

unflip() {
  git checkout -- "$CHAT" "$APP" "$CSS"
  printf 'RESTORED_NEWCOUNT=%s THREADPORTAL=%s SENDDISABLED=%s ROUTE=%s\n' \
    "$(grep -ac 'chat-spacer-top' "$CHAT")" \
    "$(grep -ac 'chat-actions-portal' "$CHAT")" \
    "$(grep -ac 'disabled=\"\"' "$CHAT")" \
    "$(grep -ac 'view=ChatPage' "$APP")"
}

printf '== leg A: the splat no longer distinguishes a thread id ==\n'
flip "$CHAT" '    let bytes = value.as_bytes();' '    let bytes = value.as_bytes();
    if value.len() >= 0 {
        return true;
    }'
run_chat FLIP_A
unflip

printf '== leg B: the route binding moves off the chat path ==\n'
flip "$APP" '<Route path=path!("/chat/*rest") view=ChatPage />' '<Route path=path!("/chat-x/*rest") view=ChatPage />'
run_chat FLIP_B
unflip

printf '== leg C: one node is removed from the new-thread surface ==\n'
flip "$CHAT" '                        <div class="chat-spacer-top"></div>
' ''
run_chat FLIP_C
unflip

printf '== leg D: one node is removed from the thread surface ==\n'
flip "$CHAT" '                        <div class="chat-actions-portal"></div>
' ''
run_chat FLIP_D
unflip

printf '== leg E: the send button loses its disabled contract ==\n'
flip "$CHAT" '                        tabindex="0"
                        disabled=""
                    >
                        <span class="chat-button-content">
                            <span class="chat-button-icon" aria-hidden="true">
                                <span>
                                    <Icon name="arrow-up" size=16 />' '                        tabindex="0"
                    >
                        <span class="chat-button-content">
                            <span class="chat-button-icon" aria-hidden="true">
                                <span>
                                    <Icon name="arrow-up" size=16 />'
run_chat FLIP_E
unflip

printf '== leg F: the uuid version and variant nibbles stop being checked ==\n'
flip_file "$CHAT" "$(dirname "$0")/flips/F-old.txt" "$(dirname "$0")/flips/F-new.txt"
run_chat FLIP_F
unflip

printf '== leg G: the avatar masks stop being stretched ==\n'
flip_all "$CSS" '  mask-size: 100% 100%;'
run_chat FLIP_G
unflip

printf '== leg H: the header hairline is dropped ==\n'
flip "$CSS" '  border-bottom: 1px solid var(--t-border-color-medium);' ''
run_chat FLIP_H
unflip

printf '== leg I: the progress ring track stops being mixed ==\n'
flip "$CSS" '  stroke: color-mix(in srgb, var(--t-border-color-strong) 50%, var(--t-background-quaternary) 50%);' '  stroke: var(--t-border-color-medium);'
run_chat FLIP_I
unflip

printf '== leg J: the ring track loses its rotation ==\n'
flip "$CSS" '  transform: rotate(-90deg);' ''
run_chat FLIP_J
unflip

printf '== leg K: the send disc falls back to the squircle default ==\n'
flip "$CSS" '  corner-shape: round;' ''
run_chat FLIP_K
unflip

printf '== leg L: restored tree ==\n'
run_chat GREEN
