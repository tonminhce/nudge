#!/bin/sh
# Lane gate for the chat surface: fmt, clippy, the chat pins and the layout pins, one leg at a time.
# Each leg stamps its own rc marker into the log so the verdict is read from the log, not the wrapper.
set -e
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-target-chat}
cd "$ROOT/rust"

set +e
cargo fmt -p nudge-front-app -- --check > /tmp/chat-gate-fmt.log 2>&1
echo "FMT_RC=$?"
set -e

set +e
cargo clippy -j 2 -p nudge-front-app --all-targets > /tmp/chat-gate-clippy.log 2>&1
echo "CLIPPY_RC=$?"
set -e

set +e
cargo test -j 2 -p nudge-front-app --bins -- chat > /tmp/chat-gate-chat.log 2>&1
echo "CHAT_RC=$?"
grep -aE "^running [0-9]+ tests|^test result" /tmp/chat-gate-chat.log
set -e

set +e
cargo test -j 2 -p nudge-front-app --bins -- layout::tests > /tmp/chat-gate-layout.log 2>&1
echo "LAYOUT_RC=$?"
grep -aE "^running [0-9]+ tests|^test result" /tmp/chat-gate-layout.log
set -e
