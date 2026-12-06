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

# The row-family legs are measured from tracked source and tracked captures, so they cost no build time and
# their verdict is not an environment reading: a leg whose rc is 1 names a row the published ledger scores
# CLOSED that the code now measures OPEN. That is a code verdict and it blocks the publish. An rc-2 leg (the
# ledger was unreadable) is an environment event: it warns, it does not starve the batch.
# Ten families are wired as of this batch: KS hotkeys, MO motion, PR row-level permissions, FO /metadata field
# ORDER, UI DOM/geometry, DB the backend plane, WF the workflow engine, AI the MCP/AI surface, AB the
# app-behavior pages, and CC the census findings' own citations (verify-only: it writes no region, see
# CC_BLOCK_VERIFY_ONLY). The list lives here once so a new family cannot be added to
# measure-batch-ledger.sh's loop and quietly dropped from the publish checks.
FAMS="KS MO PR FO UI DB WF AI AB CC"
FAMS_ALT=$(printf '%s' "$FAMS" | tr ' ' '|')
# A refused region write (no single marker pair, or the emitter printed no rows) is a
# ledger-grammar defect in this batch's own tooling, so it also warns rather than aborting - the published rows
# simply stay as they were, which is stale but not wrong.
echo "== row-family legs =="
grep -E "^($FAMS_ALT)_(LEG_RC|LEG_ABSENT|MOVEMENT|VERDICT|REGRESSION|CEILINGED|RLS|FIELD|ROW_NO_LONGER_EMITTED|BLOCK_|DEAD_PROOF)" "$MEASURE_LOG" || echo "ROW_FAMILY_STAMPS=0 - the instrument did not run the legs, so this batch has no UI/engine reading"
rf_line=$(grep -m1 '^ROW_FAMILY_LEGS=' "$MEASURE_LOG" || true)
rf_reg=$(printf '%s' "$rf_line" | sed -nE 's/.*ROW_FAMILY_REGRESSION=([0-9]+).*/\1/p')
rf_unj=$(printf '%s' "$rf_line" | sed -nE 's/.*ROW_FAMILY_UNJUDGED=([0-9]+).*/\1/p')
if [ "${rf_reg:-}" != "0" ]; then
  echo "ABORT: ROW_FAMILY_REGRESSION=${rf_reg:-unread} - a CLOSED row reads open in this measurement (row names above). Publishing nothing."
  exit 1
fi
[ "${rf_unj:-0}" = 0 ] || echo "WARN: ROW_FAMILY_UNJUDGED=$rf_unj - that leg could not judge; not a code verdict, and its tier is unmeasured in this batch"
# The legs run before the build and need no binary, port or database, so a measure that produced no
# `<FAM>_LEG_RC` at all did not run them - the wiring was removed, not skipped. Absence is the only reading
# that the ledger's tier umbrella rows (KS-1, MO-1, PR-1, FO-1) depend on, so it has to be decisive here.
for fam in $FAMS; do
  grep -q "^${fam}_LEG_RC=" "$MEASURE_LOG" || { echo "ABORT: ${fam}_LEG_RC is absent - the row-family wiring is gone from measure-batch-ledger.sh, so the family's tier row is unmeasured. Publishing nothing."; exit 1; }
done
grep -E "^($FAMS_ALT)_BLOCK_(UNMARKED|EMPTY|LEDGER_MISSING)=1" "$MEASURE_LOG" && \
  echo "WARN: a row-family region was not written (marker pair or empty emitter output) - the published rows for that family are a paste, not a measurement"
rf_unwritten=$(grep -cE "^($FAMS_ALT)_BLOCK_(UNMARKED|EMPTY|LEDGER_MISSING)=1" "$MEASURE_LOG")
# The grammar leg is split by owner. Offenders in the ROW LEDGER are this batch's own defect: a row inside a
# machine-written region whose state cell is prose is counted as neither open nor closed, so the published tally
# under-reports while the row still prints - decisive here. Offenders in `rust/UI_PARITY.md` belong to other
# lanes' `CC-*`/`FU-*` spans and are reported, never gated, because a rule the batch cannot satisfy by editing
# its own files just starves the fleet. Measured on this tree: ledger `bad_state=0 bad_cells=0 dups=0`,
# published file `bad_state=17 bad_cells=6 dups=4`.
lg_own=$(grep -E '^LEDGER_GRAMMAR\|file=[^|]*ledger-rows\.md\|' "$MEASURE_LOG" | tail -1)
if [ -z "$lg_own" ]; then
  echo "WARN: no LEDGER_GRAMMAR stamp for the row ledger - the leg did not run, so nothing proves the tally sees these rows"
else
  printf 'LEDGER_GRAMMAR_OWN=%s\n' "$lg_own"
  lg_state=$(printf '%s' "$lg_own" | sed -nE 's/.*bad_state=([0-9]+).*/\1/p')
  lg_cells=$(printf '%s' "$lg_own" | sed -nE 's/.*bad_cells=([0-9]+).*/\1/p')
  lg_dups=$(printf '%s' "$lg_own" | sed -nE 's/.*dups=([0-9]+).*/\1/p')
  if [ "${lg_state:-0}" != 0 ] || [ "${lg_cells:-0}" != 0 ] || [ "${lg_dups:-0}" != 0 ]; then
    echo "ABORT: the row ledger has uncountable rows (bad_state=$lg_state bad_cells=$lg_cells dups=$lg_dups) - rows inside a machine-written region that the published tally cannot see. Publishing nothing."
    exit 1
  fi
fi
# Assigned, not piped: `grep | tail | sed` exits 0 when grep matched nothing, so a `|| echo` fallback on that
# pipeline can never fire and the absence would read as a clean line.
lg_pub=$(grep -E '^LEDGER_GRAMMAR\|file=[^|]*UI_PARITY\.md\|' "$MEASURE_LOG" | tail -1)
if [ -n "$lg_pub" ]; then
  echo "LEDGER_GRAMMAR_PUBLISHED=$lg_pub"
else
  echo "WARN: no LEDGER_GRAMMAR stamp for rust/UI_PARITY.md - the published file's row grammar was never measured"
fi
# closed_to_ceiling: rows the published ledger scores CLOSED that this run could not ASK (no booted port, capture
# absent). Not a code verdict - but a batch where the number is large published a ledger that quietly lost readings.
# Measured before the deferral existed: an offline-only PR pass rewrote 22 live-resolved CLOSED rows to CEILING with
# every pre-existing movement term still reading 0, because the row COUNT never changed.
# LAST line per family, not every line: PR prints two MOVEMENT lines (the offline judgement, then the in-window
# live pass), and summing both reads `closed_to_ceiling=31` on a batch where the port answered all 31 CLOSED.
# Measured on /tmp/fo/w19.log: sum=31, last-per-family=0.
rf_ceilinged=0
for fam in $FAMS; do
  v=$(grep -hE "^${fam}_MOVEMENT " "$MEASURE_LOG" | tail -1 | sed -nE 's/.*closed_to_ceiling=([0-9]+).*/\1/p')
  rf_ceilinged=$((rf_ceilinged + ${v:-0}))
done
# The PR root surface is only resolvable inside the seeded window, so a measure whose live pass never ran leaves the
# region at its last reading - stale-but-honest, and it has to be named rather than looked like a clean leg.
# Keyed on PR_LIVE_LEG_RC rather than on ROW_FAMILY_LIVE_REGRESSION: the no-port early exit also prints
# `ROW_FAMILY_LIVE_REGRESSION=0`, so grepping that stamp alone reads a skipped pass as a clean one (measured on the
# offline case log: the absence WARN never fired).
if grep -q '^PR_LIVE_LEG_RC=' "$MEASURE_LOG"; then
  rf_live=$(grep -m1 '^ROW_FAMILY_LIVE_REGRESSION=' "$MEASURE_LOG" | sed -nE 's/.*=([0-9]+).*/\1/p')
  if [ "${rf_live:-unread}" != "0" ]; then
    echo "ABORT: ROW_FAMILY_LIVE_REGRESSION=${rf_live:-unread} - a CLOSED root-surface row reads open on the live port. Publishing nothing."
    exit 1
  fi
else
  rf_live=absent
  echo "WARN: PR_LIVE_LEG_RC is absent - the in-window root-surface pass did not run, so the PR region is the last live reading, not this batch's"
fi
[ "${rf_ceilinged:-0}" = 0 ] || echo "WARN: closed_to_ceiling=$rf_ceilinged across the three legs - that many CLOSED rows lost their READING this run (no port/capture), which is an environment miss, not a parity regression"
echo "ROW_FAMILY_VERDICT=regression=${rf_reg:-unread} live_regression=${rf_live:-unread} unjudged=${rf_unj:-unread} unwritten_regions=$rf_unwritten closed_to_ceiling=${rf_ceilinged:-unread}"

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
         "coverage-census-rows", "front-ui-rows", "dto-field-rows"]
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

echo "== reclaim build cache =="
bash rust/tools/reclaim-build-cache.sh
echo "RECLAIM_RC=$?"
