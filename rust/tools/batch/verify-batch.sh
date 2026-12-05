#!/bin/sh
# Print a batch's verdict in one shot: the gate markers, the instrument stamps, the published ledger
# rows, the generated-block marker pairs, and the lane tips. Judge a batch by its MARKERS, never by a
# wrapper's exit code.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge
cd "$REPO" || exit 1
LETTER=${1:-}
LOWER=$(printf '%s' "$LETTER" | tr 'A-Z' 'a-z')
echo "== origin/main"
git ls-remote --heads origin main | cut -c1-8
if [ -n "$LETTER" ]; then
  echo "== gate $LETTER"
  grep -E '^(FMT_RC|CLIPPY_RC|WASM_CLIPPY_RC|HARNESS_RC|HARNESS_RESULT_LINES|HARNESS_DB_STATE|HARNESS_DB_LOSS_LINES|HARNESS_REDIS_REFUSALS|GATE_DONE|GATE_RED)=' "/tmp/gate-$LETTER-chain.log" 2>/dev/null
  echo "== instrument"
  grep -E '^(BUILD_RC|BIN_FRESH|SEED_RC|MEASURE_RC)=' "/tmp/measure-ledger-$LOWER.log" 2>/dev/null
fi
echo "== published ledger"
grep -m1 -o 'Rows: \*\*[0-9]*\*\* ([0-9]* API divergences, [0-9]* data-derived), collapsed into \*\*[0-9]*\*\* groups' rust/UI_PARITY.md
awk '/BEGIN GENERATED api-surface-diff/,/END GENERATED api-surface-diff/' rust/UI_PARITY.md | grep -oE '\| (root-op-extra|rest-route-extra|op-extra) ' | sort | uniq -c
echo "== generated block marker pairs (must be 1/1 each)"
for kind in api-surface-diff ui-parity-diff motion-parity-diff coverage-census coverage-census-rows front-ui-rows; do
  b=$(grep -c "^<!-- BEGIN GENERATED $kind -->$" rust/UI_PARITY.md)
  e=$(grep -c "^<!-- END GENERATED $kind -->$" rust/UI_PARITY.md)
  printf '  %-22s BEGIN=%s END=%s %s\n' "$kind" "$b" "$e" "$([ "$b" = 1 ] && [ "$e" = 1 ] && echo OK || echo BROKEN)"
done
echo "== lane tips"
for b in feature/auth-transport-2 feature/core-introspection-2 feature/meta-converge-2 feature/front-ui feature/coverage-census feature/workflow-tier; do
  printf '  %-34s %s\n' "$b" "$(git ls-remote --heads origin "$b" | cut -c1-8)"
done
