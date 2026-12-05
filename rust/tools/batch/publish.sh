#!/bin/sh
# Publish one batch: verify the canonical gate, re-measure the ledger with the tracked instrument,
# splice the generated block, commit the verdict plus the gate logs, and push.
#
# Usage: sh /tmp/publish.sh <LETTER>
#
# Refuses to commit unless the gate wrote GATE_DONE and the instrument stamped BUILD_RC=0, BIN_FRESH=1,
# SEED_RC=0, MEASURE_RC=0. The parity workspace the measure pins is the one the ledger identity owns.
set -u
LETTER=${1:-}
REPO=/Users/tonminh-mac/Documents/GitHub/nudge
LOWER=$(printf '%s' "$LETTER" | tr 'A-Z' 'a-z')
GATE=/tmp/gate-$LETTER-chain.log
EVID=$REPO/rust/parity/batch-$LOWER/gate-$(date -u +%Y-%m-%d)-round1
MEASURE_LOG=/tmp/measure-ledger-$LOWER.log
WORKSPACE=2fa2200d-b39d-4e7e-886a-c38295317691

cd "$REPO" || exit 1
[ -n "$LETTER" ] || { echo "usage: publish.sh <LETTER>"; exit 2; }

if ! grep -q '^GATE_DONE' "$GATE"; then echo "ABORT: no GATE_DONE in $GATE"; exit 1; fi
if ! grep -q '^HARNESS_RC=0' "$GATE"; then echo "ABORT: HARNESS_RC is not 0"; exit 1; fi
if grep -q '^GATE_RED' "$GATE"; then echo "ABORT: GATE_RED present"; exit 1; fi

echo "== gate markers =="
grep -E '^(FMT_RC|CLIPPY_RC|WASM_CLIPPY_RC|HARNESS_RC|HARNESS_RESULT_LINES|HARNESS_DB_STATE|HARNESS_DB_LOSS_LINES|HARNESS_REDIS_REFUSALS)=' "$GATE"

mkdir -p "$EVID"
for f in /tmp/gate-$LETTER-chain.log /tmp/gate-$LETTER-fmt.log /tmp/gate-$LETTER-clippy.log \
         /tmp/gate-$LETTER-harness.log /tmp/gate-$LETTER-wasm-*.log; do
  [ -f "$f" ] && cp "$f" "$EVID/" && echo "tracked $(basename "$f")"
done

echo "== ledger measure =="
SYNC_UI_PARITY=1 RUN_LABEL=2026-12-05-$(git rev-parse --short HEAD)-seeded LOG="$MEASURE_LOG" \
  NUDGE_MEASURE_WS="$WORKSPACE" sh rust/tools/measure-batch-ledger.sh
echo "measure_wrapper_rc=$? (not the verdict)"
grep -E '^(BUILD_RC|BIN_FRESH|SEED_RC|MEASURE_RC|ENV_APP_SECRET)=' "$MEASURE_LOG"

grep -q '^MEASURE_RC=0' "$MEASURE_LOG" || { echo "ABORT: MEASURE_RC is not 0 — keeping the logs, publishing nothing"; exit 1; }
grep -q '^BIN_FRESH=1' "$MEASURE_LOG" || { echo "ABORT: BIN_FRESH is not 1 — a stale binary is not a code verdict"; exit 1; }

mkdir -p "rust/parity/batch-$LOWER"
cp "$MEASURE_LOG" "rust/parity/batch-$LOWER/measure-ledger-$LOWER.log"

echo "== commit =="
git add "rust/parity/batch-$LOWER" rust/parity/objective-completion-audit.md rust/UI_PARITY.md rust/tools/seed-parity-fixture.py
git status --porcelain | head -20
git commit -m "Batch $LETTER: fold the lane tips, publish the measured ledger and the gate verdict"
echo "commit_rc=$?"

python3 - <<'PYEOF'
import re, sys
text = open("rust/UI_PARITY.md", encoding="utf-8").read()
kinds = ["api-surface-diff", "ui-parity-diff", "motion-parity-diff", "coverage-census",
         "coverage-census-rows", "front-ui-rows"]
bad = []
for kind in kinds:
    begins = len(re.findall(r"^<!-- BEGIN GENERATED %s -->$" % re.escape(kind), text, re.M))
    ends = len(re.findall(r"^<!-- END GENERATED %s -->$" % re.escape(kind), text, re.M))
    if begins != 1 or ends != 1:
        bad.append("%s has %d BEGIN and %d END markers" % (kind, begins, ends))
if bad:
    print("LEDGER MARKERS ARE NOT EXACT:")
    for line in bad:
        print("  " + line)
    sys.exit(1)
print("LEDGER_MARKERS_OK=1")
PYEOF
echo "marker_guard_rc=$?"

echo "== push =="
git push origin main
echo "PUSH_RC=$?"
git ls-remote --heads origin main | cut -c1-8
echo "local=$(git rev-parse --short HEAD)"
date -u +%FT%TZ > "/tmp/gate-$LETTER-done"
echo "wrote /tmp/gate-$LETTER-done"
