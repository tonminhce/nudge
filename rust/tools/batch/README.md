# Batch orchestration (coordinator)

One canonical gate per batch, one measurement, one publish. These scripts are the coordinator's
tooling; they were previously only in `/tmp`, which meant a restarted machine lost the whole chain.
They live here so the next session can reproduce a batch without re-inventing the rules.

- `fold.sh <LETTER> <lane:tip>...` — merges the lane tips, splices the generated ledger blocks, runs
  the canonical gate, then publishes. It refuses to run on a dirty tree (an uncommitted change would
  be lost by the merge).
- `publish.sh <LETTER>` — measures the ledger with the tracked instrument, splices the
  `api-surface-diff` block, commits the verdict plus the gate logs, and pushes. It refuses to publish
  unless the gate wrote `GATE_DONE` and the instrument stamped
  `BUILD_RC=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0`.

## Rules the scripts encode

1. One gate per batch: `cargo fmt --all --check`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`,
   the three wasm32 clippy legs, then `rust/tools/test-workspace.sh`. Judge the gate by the markers in
   the chain log, never by a wrapper's exit code.
2. A red harness leg is a code verdict only when the stamps say the environment held
   (`db_state=reachable`, no `DB_TRANSITION=down@`, `HARNESS_DB_STATE=reachable`, `HARNESS_DB_LOSS_LINES=0`).
   A harness that dies with no `HARNESS_RC=` is an environment event: re-run it and publish nothing
   from that attempt.
3. Every generated ledger block carries exactly ONE pair of whole-line markers. A splice that writes
   right after a marker string without a newline glues two markers together and leaves the next block
   without its BEGIN; a splice that matches the marker as a SUBSTRING can match a prose sentence and
   destroy a block. Match whole lines, write a whole block, and verify by counting marker PAIRS.
4. The measurement is the ledger's only verdict: a pushed tip is not a closed row, and a row closes only
   when the instrument re-measures it.
5. The instrument must assert the property it cares about, never a snapshot of the tree (a hardcoded
   root count, a filter that matches no test, a threshold the machine cannot satisfy).
6. The three row-family legs (`KS`, `MO`, `PR`) run before the build from tracked captures only, so they
   cost no binary, port or database: each must print `<FAM>_LEG_RC` (absence means the wiring was removed,
   not skipped), `ROW_FAMILY_REGRESSION=0` is required, an rc of 1 names a published `CLOSED` row the tree
   now measures open and blocks the publish, and an rc of 2 warns as an environment event. `closed_to_ceiling`
   is a lost reading, never a regression - so the region a leg may write is fixed: the offline `PR` pass writes
   a scratch copy, because the tracked `pr-rows.json` holds the LIVE reading and only the in-window `--live`
   pass may replace it.
7. The ledger row-grammar stamp is gated by owner. A row inside a machine-written region whose state cell is
   prose counts as neither open nor closed, so offenders in the row ledger abort the publish
   (`bad_state`, `bad_cells`, `dups` all zero); offenders in `rust/UI_PARITY.md` belong to other lanes' spans
   and are echoed as `LEDGER_GRAMMAR_PUBLISHED` without gating - a batch cannot fix them and must not be
   starved by them. The three census regions are marked `census-<slug>-rows`, deliberately not `GENERATED`:
   `fold.sh` splices that whole file into a `GENERATED` span, and a whole-span reader stops at the first
   `END GENERATED`, which had silently dropped 104 rows from the published tally.
