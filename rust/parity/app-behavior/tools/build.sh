#!/bin/sh
# app-behavior lane: build nudge-server + trunk bundle from main tip into a private target dir.
# Never touches the repo rust/target. cargo is capped at -j 2 per lane rule.
set -eu
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/app-behavior"
export CARGO_TARGET_DIR=/tmp/nudge-target-app-behavior
RC=/tmp/app-behavior-build.rc
: > "$RC"
echo "=== tree tip: $(git -C "$WT" rev-parse --short HEAD) ==="

echo "--- [1/2] nudge-server (debug) ---"
( cd "$WT/rust" && cargo build -j 2 -p nudge-server ) 2>>/tmp/app-behavior-build.log
echo "server_rc=$?" >> "$RC"
ls -la "$CARGO_TARGET_DIR/debug/nudge-server" 2>&1

echo "--- [2/2] trunk bundle (release) ---"
( cd "$WT/rust/crates/front-app" && trunk build --release ) 2>>/tmp/app-behavior-build.log
echo "trunk_rc=$?" >> "$RC"
mkdir -p "$WT/rust/crates/front-app/dist/fonts"
cp "$WT/rust/crates/front-app/assets/fonts/inter-400.woff2" "$WT/rust/crates/front-app/assets/fonts/inter-500.woff2" "$WT/rust/crates/front-app/assets/fonts/inter-600.woff2" "$WT/rust/crates/front-app/dist/fonts/" 2>&1
cp "$WT/rust/crates/front-app/assets/nudge-mark.svg" "$WT/rust/crates/front-app/dist/nudge-mark.svg" 2>&1
ls -la "$WT/rust/crates/front-app/dist" | head -20
echo "=== done ==="
