# Ledger re-measure of the 32 declarations (measured, not derived)

Three runs use the mandated wrapper: `sh rust/tools/measure-batch-ledger.sh` from this worktree.
Markers below are the script's own `^`-anchored lines; the wrapper's exit code means nothing
(`Read the markers, not the exit code of the wrapper`).

| run label | port binary actually measured | rows | groups | `type-missing` | markers |
| --- | --- | --- | --- | --- | --- |
| `2026-12-04-d3116358-seeded` | the **main repo's** `rust/target/debug/nudge-server` (16:46, main tip `5ecafc61`) - the wrapper default, see the trap below | **89** | **78** | **32** | `BUILD_RC=0 GUARD=depinfo sources=315 newer_than_bin=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0` |
| `2026-12-04-d3116358-lanebin` | this lane's `rust/target/debug/nudge-server` (16:50, tip `d3116358`) | **57** | **46** | **0** | same markers, all `0` |
| `2026-12-04-5d6c2acc-lanebin` | same lane binary after merging the published batch AH tip `98718629` | **57** | **46** | **0** | `BUILD_RC=0 GUARD=depinfo sources=315 newer_than_bin=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0` |

The post-merge run is the one that describes the pushed branch: merging `origin/main` (`98718629`,
rc 0 / 0 CONFLICT, tree `0b929d53`) moved nothing - same 57 rows, same 46 groups, same zero
`type-missing`. On that tree `cargo fmt --all --check` is 0, `cargo clippy -j 2 -p nudge-server
--all-targets -- -D warnings` is 0 with 0 `^error` lines, `query::entry::graphql::` is 84 passed / 0
failed and `query::entry::schema::` is 18 passed / 0 failed.

Row-level diff of the two artifacts (`api-surface-diff-2026-12-04-d3116358-{seeded,lanebin}.json`),
keyed on `(surface, kind, reference, port, detail)`: **closed 32, new 0**. Every closed row is
`core/types type-missing`; the surviving census is identical in both runs
(`route-extra` 35, `error-contentType` 8, `error-hasLocations` 6, `op-extra` 6, `framing` 1,
`introspection` 1). Nothing in the declaration table created a new divergence and nothing else moved.

## The family is 32 rows over per-type anchors, not 33

`ConnectionCursor` is one of the 32 (`grep -c` on the artifact's `kind == "type-missing"` = 32). In
the pre-change run all 32 shared one anchor (`query/entry/schema.rs:254`, which is why the published
block collapses them into one group); once the types are declared the differ's `line_for` finds a
distinct source line per name - `graphql.rs:13294`, `schema.rs:1024`, `graphql.rs:13303`,
`schema.rs:1061`, … - so the same 32 rows spread over 32 anchors. That is the whole reason the group
count reads 78 on the pre-change binary and 46 on the post-change one instead of the published 49.

## Wrapper trap worth fixing (affects every lane, not just this one)

`rust/tools/measure-batch-ledger.sh` builds and freshness-guards **its own worktree** binary
(`$WORKTREE/rust/target/debug/nudge-server`), then hands the measure leg to
`rust/tools/differ-fidelity-run.sh`, which defaults to:

```sh
BIN=${NUDGE_BIN:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server}
DIST=${NUDGE_FRONTEND_DIST:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist}
```

Those are absolute paths into the **main repo**, so a lane worktree silently measures the main
checkout's build: `BIN_FRESH=1` still prints (the guard checked the lane binary) while the rows come
from a different one. The first run in this directory is exactly that case, and it reads 89 rows /
32 `type-missing` - i.e. it would have "proved" the fold did nothing. Passing `NUDGE_BIN` explicitly
is what produced the 57-row number. `DIST` was deliberately left at the default so the REST leg sees
the same app-shell the published baseline was measured with (this lane owns no front-end file).
