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
