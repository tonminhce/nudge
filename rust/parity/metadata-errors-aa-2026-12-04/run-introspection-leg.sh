#!/bin/sh
# Build this worktree's server, then run the two-sided introspection leg against it.
#
# The flip suites restore their snapshot with `cp`, which moves the source mtimes past the binary
# the earlier build produced, so `introspection-leg.sh` would (correctly) refuse to run. This
# rebuilds first and stamps both mtimes in the log so the reading cannot be mistaken for a stale
# binary.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-errors-aa-2026-12-04
LOG=${LOG:-/tmp/mc-introspection-legs.log}
: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "INTROSPECTION_START=$(date -u +%FT%TZ)"
df -k /Users/tonminh-mac | tail -1 | awk '{print "PRECHECK_FREE_KIB="$4}'
command -v cargo python3 git lsof >/dev/null 2>&1 || { say "TOOL_MISSING=1"; exit 3; }

cd "$WT/rust" || exit 3
cargo build -j 2 -p nudge-server --bin nudge-server >> "$LOG" 2>&1
say "BUILD_RC=$?"
stat -f 'BIN_MTIME=%Sm BIN_BYTES=%z' -t '%FT%TZ' "$WT/rust/target/debug/nudge-server" >> "$LOG" 2>&1

sh "$PDIR/introspection-leg.sh" >> "$LOG" 2>&1
say "INTROSPECTION_LEG_RC=$?"
grep -E '^(INTROSPECT_|connect=)' "$PDIR/port-metadata-introspection.txt" >> "$LOG" 2>&1
say "--- reference cell ---"
grep -E '^(INTROSPECT_|connect=)' "$PDIR/reference-metadata-introspection.txt" >> "$LOG" 2>&1
say "INTROSPECTION_DONE=$(date -u +%FT%TZ)"
grep -E '^(BUILD_RC|INTROSPECTION_LEG_RC)=' "$LOG"
