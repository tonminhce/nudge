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
- DO NOT edit `rust/crates/server/src/metadata/api/selection.rs` — the meta-converge lane owns it.
- DO NOT edit `rust/UI_PARITY.md` — the coordinator owns it and splices the generated blocks.

### The session ids of the lanes in this wave

A lane that dies must be REPLACED, not revived: create a new session on the SAME worktree and branch,
tell it to read the inherited work and NOT to `git reset --hard`, and give it the brief it was
briefed with. The first session for the PR block (`e12a15e0-5055-5165-ae8b-3a3ad8a4c841`) is gone: it
sat on a permission prompt with two queued messages and never ran again, so it was replaced.

| block | session id |
| --- | --- |
| motion (MO) | `0a3a2f1d-7132-531e-a6ad-c5b8564d1d4e` |
| row-level permission (PR) | `8dc3da27-b8e4-5eec-aacd-68301bc314a2` (replaces the dead `e12a15e0-…`) |
| workflow (WF) | `a9c1c2c4-6412-5209-a62e-c09d1251ac9e` |
| DTO fields (DT) | `792a0d5b-84c0-5e62-a591-02213e350c2f` |
| REST surface (route-extra) | `14344600-750e-50cc-a557-36e39f5e1709` |
| census (CC / UI / FO) | `aa0c35f8-046b-53f3-a7c6-d018b8169fc1` |
| front-ui (KS hotkeys, UI rows) | `d92b12a3-15df-5e78-a894-3fad131c6c6e` |
| meta-converge (CC-30 / CC-31) | `9162a9af-e1bd-5528-abb8-df5b61a2a8ff` |
| coordinator (CO) | this conversation |

The coordinator's supervisor is `/tmp/supervisor-v5.sh` (log `/tmp/supervisor-v5.log`). It folds every
lane tip that is not yet an ancestor of main, re-splices the five ledger blocks from the MERGED tree,
runs ONE canonical gate, publishes it, and loops. A batch that comes back RED leaves
`/tmp/needs-gate` behind, so the next cycle gates the tree even when no lane tip arrived — a batch
that was never gated must not sit unpublished forever.

### Is a lane's work foldable? Check the REMOTE, not the worktree

A lane's commits are only foldable when they are on the REMOTE branch the supervisor watches. The
fold step merges `origin/feature/<lane>`; a tip that exists only in the lane's worktree is invisible,
and the supervisor logs

    <lane> merge failed: merge: origin/feature/<lane> - not something we can merge - skipped

every cycle — with no error, no red, and no batch. On 2026-12-06 two lanes (the motion and the
permissions takeover) had been working for hours with NO remote branch, so 15 MO rows and 39 PR rows
— the two largest blocks — could not reach the published ledger at all.

So, when the ledger does not move while a lane says it is working, measure the foldability first:

    git ls-remote --heads origin feature/<lane> | cut -c1-8        # empty means NOT foldable

and the lane's own tip against the remote:

    git rev-parse --short feature/<lane>                          # what it has locally
    git ls-remote --heads origin feature/<lane> | cut -c1-8        # what the batch can see

The lane's rule: commit and push a fast-forward after each measured step, not at the end of the
block. `git push origin feature/<lane>` — never a force-push; if the push is rejected as
non-fast-forward, `git fetch` + `git merge origin/main` into the lane branch, then push again.

Two related stalls worth recognising by their symptom: a lane that pushes only at the end of its
block (its rows are invisible until then), and a lane whose branch conflicts in a `.rs` file (the
supervisor aborts that lane's merge and the batch continues without it — the lane's work is then
simply not in the batch, and the lane's report must say so).
