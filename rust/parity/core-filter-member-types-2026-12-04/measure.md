# Ledger re-measure for the member-typing / cursor-scalar block (2026-12-04)

## How it was produced

Only through the tracked wrapper, with the lane binary named explicitly:

```
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection
git rev-parse --short HEAD                 # 26a7124a
cargo build -p nudge-server -j 4           # the binary the wrapper is told to use
NUDGE_BIN=$PWD/rust/target/debug/nudge-server RUN_LABEL=26a7124a-lanebin \
  sh rust/tools/measure-batch-ledger.sh
```

Markers from `/tmp/measure-ledger-104048.log` (`END=2026-12-04T10:41:28Z`):

```
RUN_LABEL=26a7124a-lanebin SEED_PORT=3027 MEAS_PORT=3021
BUILD_RC=0
GUARD=depinfo sources=315 newer_than_bin=0
BIN_FRESH=1
SEED_RC=0
MEASURE_RC=0
SEEDED_MEASURE_DONE=1
```

Artifact: `rust/parity/backend/api-surface-diff-26a7124a-lanebin.json` plus the `-ledger.md` /
`-ui-parity-block.md` renders. The instrument's own note in the log body: `error battery: 14 cases differ`.

## Prediction written before the measurement

The published batch AL tip measures 57 rows / 46 groups / 0 gaps, and no differ leg compares the *type name*
carried by a `<Object>FilterInput` member or the scalar name behind a cursor member - the type-name leg scores
declared types, the input-field legs score member *presence* and argument shapes. So the two commits in this block
(`575d0725`, `26a7124a`) were predicted to move **0** rows: 57 / 46 / 0 again.

## Measured

`t totals` from the artifact: **rows 57, groups 46, measurementGaps 0, dataDerived 0**.
`byKind`: `route-extra` 35, `error-contentType` 8, `op-extra` 6, `error-hasLocations` 6, `framing` 1, `introspection` 1.
`byFamily`: `rest/rest-route-extra` 35, `core/error/error-contentType` 5, `metadata/error/error-hasLocations` 6,
`metadata/error/error-contentType` 3, `core/Mutation/root-op-extra` 3, `core/Query/root-op-extra` 3,
`rest-framing/framing` 1, `port/metadata/introspection` 1.
`type-missing`: **absent from byKind** - the family stayed closed after the 32 declarations landed.

The prediction held: **57 → 57 rows, 46 → 46 groups, 0 → 0 gaps**. That is the honest reading - the block's value is
not a ledger movement, it is that the port now *declares* what the reference declares, which the published instrument
has no leg to score. `oneSidedUserObjects` is empty on both sides and `metaFieldsExcluded` shows 8 meta types dropped
per core plane view, so the count is not hiding a surface the differ refuses to look at.

## What the pins and the capture prove instead of the ledger

`filter-members-two-sided.json` (same run, port `:3091` against reference `:3001`, read-only):

- six shared objects (`person`, `company`, `task`, `note`, `workspaceMember`, `opportunity`),
  `setEqual: true`, `portOnly: []`, `referenceOnly: []`, `absent: []` → **every** filter member now carries the
  reference's own filter type name;
- `PageInfo` identical on both sides: `endCursor: ConnectionCursor`, `startCursor: ConnectionCursor`,
  `hasNextPage`/`hasPreviousPage: Boolean!`;
- `edges` for all six connections: `Cursor!` on both sides;
- `orderedEqual: false` on all six - the surviving divergence is member **sequence** only (recorded as an open row,
  no ledger leg scores it and the brief did not authorize a reorder).

`reference-member-types.json` is the raw 38-object / 655-field join the mapping table was derived from;
`capture-filter-members-two-sided.py` regenerates both artifacts against a running pair.
