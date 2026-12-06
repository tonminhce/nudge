# Lane roster and ownership — 2026-12-06

This file is the coordinator's OWN record of who owns which open family, and it deliberately lives in
its own path: `rust/parity/coordinator/` is touched by no lane, so a parity conflict resolved in a
lane's favour can never drop it. The same text also lives in
`rust/parity/coordinator/briefs-2026-12-06-b.md`, which lanes DO append to.

The measured tally at the time of writing: **341 scored rows, 180 open**. The objective is not
complete until every one of them is closed by a two-sided measurement.

### The lane roster (2026-12-06, after the takeover wave)

Every open family now has exactly one owner, and every owner pushes a branch the supervisor folds.

| family | rows | owner | branch | notes |
| --- | --- | --- | --- | --- |
| MO motion / animation | 15 | motion lane `0a3a2f1d` | `feature/motion-parity` | matcher defect first, then the product gaps |
| PR row-level permission | 36 | takeover `8dc3da27` | `feature/permissions-parity` | took over the stuck session; the resolver answers one empty list |
| KS keyboard shortcuts | 31 | front-ui lane `d92b12a3` | `feature/front-ui` | `hotkeys.rs` handed over; the baseline was five days stale |
| WF workflow engine | 19 | takeover `a9c1c2c4` | `feature/workflow-tier` | WF-17 Handlebars leg still NOT_MEASURED; the "4 trigger kinds" count is unsettled |
| DT DTO fields | 10 | takeover `792a0d5b` | `feature/dto-field-parity` | the open work is the leg's TIE-OUT, not the product |
| CC / UI / FO census | 22+15+14 | census lane `aa0c35f8` | `feature/coverage-census` | FO rows live in the census file, so the census lane owns them |
| rest-route-extra | 13 | takeover `14344600` | `feature/auth-transport-2` | the closure is the route disappearing from the port's table |
| CC-30 / CC-31 ordering | 294 pairs | meta-converge lane `9162a9af` | `feature/meta-converge-2` | reordering the type lists; `selection.rs` is its exclusive file |
| CO coordinator rows | 1 | the coordinator | `main` | the coordinator's own rows |

A takeover lane works on the QUIET lane's existing worktree and branch, so the supervisor folds it
without any supervisor change, and it must push a fast-forward: no force-push, no reset, and the
inherited uncommitted work is read and kept.

Two standing rules for every lane in this wave:
- DO NOT edit `rust/crates/server/src/query/entry/selection.rs` — the meta-converge lane owns it.
- DO NOT edit `rust/UI_PARITY.md` — the coordinator owns it and splices the generated blocks.
