# Ledger re-measure on `feature/core-introspection` (batch AC prep)

Run: `sh rust/tools/measure-batch-ledger.sh` from this worktree, `RUN_LABEL=2026-12-04-8319222b-seeded`,
`TIP=8319222b`, `BUILD_RC=0`, `GUARD=depinfo sources=315 newer_than_bin=0`, `BIN_FRESH=1`, `SEED_RC=0`,
`MEASURE_RC=0` (log in `measure.log`). To reuse the warm lane build, `rust/target` was pointed at the
lane target dir with a symlink (`rust/target` is excluded by `.git/info/exclude:7`, so nothing in the
index changed); the symlink is removed after the run.

Measured totals from `rust/parity/backend/api-surface-diff-2026-12-04-8319222b-seeded.json`:

| field | value |
| --- | --- |
| rows | 62 |
| groups | 48 |
| measurementGaps | 2 |
| apiDivergences | 60 |

`totals.byKind`: route-extra 35, error-contentType 8, error-hasLocations 6, op-extra 6, framing 3,
deprecation-unmeasurable 2, introspection 1, route-missing 1.

The coordinator's published batch AD number is the same 62 / 48 / 2, so the code on this branch moves
no ledger row. Reason, measured on this artifact rather than inferred:

- `grep -o 'StringFilter|UUIDFilter' <artifact>` returns 0 hits. `UUIDFilter` has been published on the
  port's core plane since before this branch, so the differ collects no core-plane type-name set at all.
- `RichText` appears 16 times, every one of them inside the two `deprecation-unmeasurable` gap rows that
  report it as absent. No port-side row names it.

So the two rows `type-absent:RichText` and `type-absent:RichTextFilterInput` (anchored at
`rust/crates/server/src/query/entry/schema.rs:1176`) stay open after the declarations land, and they
close only when the instrument grows a core type-name leg - that is a change to
`rust/tools/api-surface-diff.py`, owned by the coordinator, not by this lane.

The declarations themselves are proven by pins and live captures, not by this ledger:
`rust/parity/type-absent-310-2026-12-04/` (8 flips, all `101`, green `0` after byte-exact restore) and
`core-type-diff-after.json` measured against the reference (`ref=664 port=648` core type names,
reference-only names 48 -> 32).
