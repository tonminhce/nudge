#!/bin/sh
# Re-measure the ledger against THIS worktree's binary.
#
# rust/tools/measure-batch-ledger.sh builds and freshness-guards its own worktree binary, then hands
# off to rust/tools/differ-fidelity-run.sh, which defaults NUDGE_BIN to the MAIN repo's build
# (differ-fidelity-run.sh:13). Without this export a lane run measures main's server while its own
# markers read BIN_FRESH=1, which is how a lane's unchanged-tree measurement was mistaken for a
# regression-free one on 2026-12-04.
set -u
WT=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
export NUDGE_BIN=${NUDGE_BIN:-$WT/rust/target/debug/nudge-server}
export RUN_LABEL=${RUN_LABEL:-$(git -C "$WT" rev-parse --short HEAD)-worktreebin}
export LOG=${LOG:-/tmp/mc-ledger-$RUN_LABEL.log}
printf 'NUDGE_BIN=%s RUN_LABEL=%s LOG=%s\n' "$NUDGE_BIN" "$RUN_LABEL" "$LOG"
[ -x "$NUDGE_BIN" ] || { printf 'no binary at %s\n' "$NUDGE_BIN" >&2; exit 1; }
exec sh "$WT/rust/tools/measure-batch-ledger.sh"
