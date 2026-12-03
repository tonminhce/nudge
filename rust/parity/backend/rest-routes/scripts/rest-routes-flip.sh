set -u
export PATH="/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:/bin:/usr/bin:/usr/local/bin:/sbin:/usr/sbin"
export CARGO_TARGET_DIR=/tmp/nudge-target-rest-routes
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-routes
MOD="$WT/rust/crates/server/src/routes/rest_app/mod.rs"
LOG=/tmp/rest-routes-flip.log
: > "$LOG"
restore() { /bin/cp /tmp/rest-routes-mod-backup.rs "$MOD"; echo "RESTORED=1" >> "$LOG"; }
trap restore EXIT
/bin/cp "$MOD" /tmp/rest-routes-mod-backup.rs
/usr/bin/sed -i '' 's#/rest/open-api/core#/rest/open-api/core-flip#; s#/rest/open-api/metadata#/rest/open-api/metadata-flip#' "$MOD"
echo "FLIP_PATHS_PRESENT=$(/usr/bin/grep -c 'open-api/core-flip' "$MOD")" >> "$LOG"
cd "$WT/rust" || exit 1
cargo test -j 2 -p nudge-server --lib -- rest_app >> "$LOG" 2>&1
echo "FLIP_RED_RC=$?" >> "$LOG"
restore
trap - EXIT
cargo test -j 2 -p nudge-server --lib -- rest_app >> "$LOG" 2>&1
echo "FLIP_GREEN_RC=$?" >> "$LOG"
/usr/bin/grep -E "FLIP_PATHS_PRESENT|RESTORED=1|FLIP_RED_RC|FLIP_GREEN_RC|running [0-9]+ test|test result:|panicked" "$LOG" | /usr/bin/head -24
/usr/bin/git -C "$WT" status --porcelain -- rust/crates/server/src/routes/rest_app/mod.rs | /usr/bin/awk '{print "DIRTY_AFTER_RESTORE="$0}'
