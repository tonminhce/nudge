# FO tier — metadata field-ORDER parity

`emit-field-order-rows.py` scores the `/metadata` field-list ORDER divergence as ledger rows `FO-1..FO-n` and
is wired into `rust/tools/measure-batch-ledger.sh` as the fourth row family (after KS, MO, PR). It runs
offline from the two tracked halves, so it costs no build, no port and no token.

## The halves

| file | side | what it holds |
| --- | --- | --- |
| `ref-field-order.json` | reference (`twenty-ref`, read-only) | 480 shared type names, `/metadata`, `fields(includeDeprecated:true){name}` + `inputFields{name}` |
| `port-field-order.json` | port (lane build on `nudge_ui_parity`) | the same 480 names on the same plane; 474 resolve, the 6 `__*` spec-meta types answer null |

Each half also carries `capturedAt`, `queryShape`, `schemaNestedAggregate` (what `__schema{types{fields}}`
resolves on that plane) and `rootFieldCounts` (each root's field count with and without `includeDeprecated`).
Both halves were captured in the same second (2026-12-06T03:39:17Z), which is what `FO-15` asserts.

## Why these files exist instead of reusing `backend/cc-field-shapes-{ref,port}.json`

That pair stores per-field TYPE chains, which CC-23/CC-27 need, and it is the right artifact for them. Its
INPUT lists do not reproduce today: the tracked halves both list 9 `RunAgentInput` input fields
(`prompt`, `messages` among them) while a live `__type(name:"RunAgentInput")` on the reference returns 7 and
the port returns the same 7 — the same for `IndexFilter.isCustom`, `EnqueueJobsInput.payloads`,
`ListAppConnectionsInput.visibility`, `Create/UpdateNavigationMenuItemInput.folderId`,
`UpdateViewFieldGroupInputUpdates.deletedAt`. Cause unmeasured (the reference container was not restarted in
that window, so this is not attributed to a deployment). Consequence: an inventory built on that pair invents
seven port gaps. The FO halves are names-only, fresh on BOTH sides in one window, and the only input this
tier reads.

## Numbers this tier measures (halves re-walked 2026-12-06T14:19:44Z / :47Z, `7fb20dd2`)

The bullets below are the emitter's own stamps from those halves, re-read on `d4461d8e`. Everything before the
reorder is retired prose and says so — an earlier draft of this section reported 294 divergent pairs and a
port side that was alphabetical in 293 of them; that was true of the 03:39:17Z capture and stopped being true
when the registry was authored.

- `FO_TALLY rows=17 CLOSED=13 OPEN=4 CEILING=0 pairs_divergent=0 pairs_walked=480 member_set_diffs=2
  non_alphabetical=0 selection_sort_sites=13 field_path_sort_sites=0 root_path_sort_sites=1
  roots_sort_at=…/operation_kind.rs:194 root_authored_table=1@219`.
- `FO_FRESHNESS … object_equal=246/246 object_alpha_remaining=0 input_equal=216/225 input_alpha_remaining=0
  halves_stale=0 touch=366d3b73 touch_method=-L touch_utc=2026-12-06T12:25:29Z`.
- The 4 OPEN rows are all MEMBERSHIP or measurement-shape, not order: `FO-3` (9 input lists not equal),
  `FO-12` (`CreateViewInput` port +3: `isPrivate`, `isSystemSideEffect`, `universalIdentifier`), `FO-13`
  (`UpdateViewInput` port +1: `isPrivate`) and `FO-14` (the aggregate walk, below).
- Mechanism for objects/inputs: NOT a runtime sort. `type_fields_answer` emits `fields.to_vec()` — the order
  the static `TYPE_REGISTRY` array is written in — and the emission path between `type_fields_answer` and
  `introspected_type_ref_answer` holds zero `.sort` calls (`field_path_sort_sites=0`). `selection.rs` carries
  thirteen `.sort*` sites today (`selection_sort_sites=13`; the file grew since the "eleven" count was
  written), and the two flips E/F prove both numbers are read from the tree per run.
- Roots were the exception and are no longer: `roots_of_kind` (`operation_kind.rs:182`) still calls
  `served.sort_unstable()` at `:194`, but the published list is now built from `root_declaration_order`
  (`:219`) filtered by the tables' membership (`:201-205`), and only a served root the table does not name
  falls to the alphabetical tail (`:208-212`). Measured on the halves: `Mutation` 309==309 and `Query`
  163==163 with identical member sets and equal order (first differing index 309/309 and 163/163), so `FO-4`
  and `FO-5` closed. They closed on the two-sided capture, not on the source projection — the projection can
  say a row is stale, never that it converged.
- Measurement path: the port still resolves `fields`/`inputFields` for **0** of its 618 `__schema{types}`
  entries while the reference resolves 378 `fields` / 225 `inputFields` of 730, so a whole-schema walk yields
  names only and per-type `__type(name:)` remains the only live way to read an order. Both halves list 480
  walked names with no duplicated names on either side.

## The halves went stale under the tier, and `FO-17` now says so

Four commits landed after the 03:39:17Z capture — `571fb629` (publish the authored metadata field lists),
`edabfb6a` (reorder the one-line registry entries), `61e7a137` (reorder the compact tuple arrays), `29d5348a`
(second authority for the order pin). `git log -1 --format='%H %ct' -L<start>,<end>:<file>` over the two const
spans returns the newest change INSIDE the authored data: `61e7a137` at 2026-12-06T11:57:19Z, which is **498
min after the halves**. This tier's divergence is authored, so those commits move the answer without touching
either capture — the 14 open order rows were over-reporting a tree that no longer exists.

`FO-17` (`halves-vs-registry`) is the instrument property that names it: `OPEN-EVIDENCE` while the halves
predate the newest change inside `TYPE_REGISTRY`/`INPUT_TYPES`, `CLOSED` once they postdate it, `CEILING` if
`git` cannot answer at all. The same run prints the DERIVED source projection — how many walked lists the
authored order now equals:

```
FO_FRESHNESS authored_lists=486 const_spans=(35, 2764)+(9201, 11910) touch=61e7a137 touch_method=-L
    touch_utc=2026-12-06T11:57:19Z halves_utc=2026-12-06T03:39:17Z/2026-12-06T03:39:17Z halves_stale=1
    object_equal=246/246 object_alpha_remaining=0 input_equal=216/225 input_alpha_remaining=6
```

The projection is read from the tree, not from a server, so it closes nothing: it is the reason a two-sided
re-capture is required before any order row may be restated CLOSED. It also says the reorder is unfinished —
six input lists are still alphabetical in source, and the root lists are untouched by any of the four commits.

## Re-capturing the halves

The reference token TTL is ~30 min, so capture both halves inside one window and never let a dead token
overwrite an intact half:

```sh
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-new.json
# boot the lane binary against nudge_ui_parity (own CARGO_TARGET_DIR, never rust/target), then:
#   one single-root __type(name:) per name, on both sides, same query shape as the halves
# split the walk into the two tracked files with their meta blocks, then re-run the emitter.
```

Sign-in needs the APP_SECRET that encrypted the parity database's current `core."signingKey"` row (the
44-char one in `/tmp/nudge-server.env`, kid `c4bba86f`); the ui-parity env file's 21-char secret boots a
server that answers `no encryption key matches the envelope key id`, and that env's `REDIS_URL` points at a
private redis on 6380 that no longer exists, which surfaces as `Connection refused (os error 61)` inside
`getAuthTokensFromLoginToken`.

## Wiring, and the numbers a batch sees

`measure-batch-ledger.sh` runs this emitter in the same `for spec in` loop as KS/MO/PR
(`"FO:field-order:emit-field-order-rows.py"`), so the leg runs before the build, needs no binary, port or
database, and refreshes the `census-fo-rows` region in `../ledger-rows.md`. `batch/publish.sh` demands
`FO_LEG_RC` alongside the other three and aborts on `ROW_FAMILY_REGRESSION`. Measured on `b479fa00` +
the FO artifacts:

```
FO_TALLY rows=17 CLOSED=2 OPEN=15 CEILING=0 pairs_divergent=294 pairs_walked=474 member_set_diffs=2
    non_alphabetical=1 selection_sort_sites=11 field_path_sort_sites=0 root_path_sort_sites=1
    roots_sort_at=rust/crates/server/src/metadata/api/operation_kind.rs:194
FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=0 aggregate_resolved_port=0 anchors_missing=(none)
FO_FRESHNESS authored_lists=486 const_spans=(35, 2764)+(9201, 11910) touch=61e7a137 touch_method=-L
    touch_utc=2026-12-06T11:57:19Z halves_utc=2026-12-06T03:39:17Z/2026-12-06T03:39:17Z halves_stale=1
    object_equal=246/246 object_alpha_remaining=0 input_equal=216/225 input_alpha_remaining=6
FO_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0
FO_LEG_RC=0  FO_BLOCK_UNCHANGED=1 rows=17
ROW_FAMILY_LEGS=4 ROW_FAMILY_REGRESSION=0 ROW_FAMILY_UNJUDGED=0
```

`inside_rows` in the lane file's ledger-grammar stamp moved 282 → 283 with `FO-17` (the published
`rust/UI_PARITY.md` reads 360 in the same run), and both files report `bad_state=0 bad_cells=0 dups=0`. That
is also the point of the id regex in `rust/tools/check-ledger-grammar.py`: it must carry `FO`, otherwise the
rows sit inside a recognised region that matches no id pattern and are invisible to BOTH counters - the region
looks clean because it is simply not read. `FR` (the cell-renderer family in `../../field-renderers/`) was the
last family in that position; as of the checker on `origin/main` (`check-ledger-grammar.py:37`, verified by
running that file's checker against `../../field-renderers/ledger-rows.md`: `regions=1 inside_rows=5
bad_state=0 bad_cells=0`) its rows are recognised, and what is still missing there is the batch side - no
`FR` spec in this family loop and `ROW_DIR` grammar-checks only this directory.

## How the family got its teeth (flip suite)

A tier whose every row is OPEN can never go red, so the two instrument-property rows are the ones a gate can
fail. [`flip-fo-legs.py`](flip-fo-legs.py) is the tracked suite: it rebuilds a THROWAWAY copy of this directory
(plus `parity_row_contract.py`, the lane ledger and the two `.rs` files the source legs read) and flips the copy,
so the tracked halves are only ever READ - the run prints `tracked_halves_untouched=1` from a byte comparison
against the tracked artifacts before and after. The earlier `/tmp/fo-flip2.sh` edited the tracked halves in place
and restored them by snapshot, which meant an interrupted run left a faked capture stamp on disk as evidence.

| flip | exact edit | expected | measured |
| --- | --- | --- | --- |
| baseline | fresh copy, commit dated before the halves | `FO-15/16/17` CLOSED, `FO_TALLY rows=17`, rc 0 | OK (3 checks) |
| A | copy's `port-field-order.json` → `capturedAt` +600 s (> the 300 s window) | `FO-15` CLOSED→OPEN, rc 1, `closed_to_open=1` | OK |
| B | copy's `ref-field-order.json` → `rootFieldCounts.Mutation.withDeprecated += 1` | `FO-16` CLOSED→OPEN, rc 1 | OK |
| C1 | `git commit --amend` with `GIT_COMMITTER_DATE` AFTER the halves (the leg's authority is `git log -L`, so the flip moves a commit date, not a payload) | `FO-17` CLOSED→OPEN-EVIDENCE, `halves_stale=1`, rc 1 | OK |
| C2 | negative control: same future commit, both halves dated after it | `FO-17` stays CLOSED, `halves_stale=0`, rc 0 | OK |
| D | delete the copy's `port-field-order.json` | `FO_LEG_BROKEN=port-field-order.json absent`, rc 2 | OK |
| E | delete `served.sort_unstable();` from the copy's `operation_kind.rs` | `root_path_sort_sites` 1→0 | OK |
| F | inject a `.sort_unstable();` inside `type_fields_answer` on the copy's `selection.rs` | `field_path_sort_sites` 0→1 | OK |

`FO_FLIP_SUITE checks=10 soft=0 tracked_halves_untouched=1` (run 2026-12-06, workdir `/tmp/fo-flip-run4`).

`FO-17` is the leg that bites on PROVENANCE rather than on a payload: the row names the commit sha, the UTC
stamp and the read method (`-L` = the const span itself, `file` = the fallback), which no hand-written row
could invent. Running the C flip is how the leg was shown to change state under the only variable it claims.

`artifacts_identical=1` is a byte comparison against the copies in `/tmp/fo/backup`, not a `git checkout`: the
halves are untracked until this commit, so git could not have restored them. The divergent-order rows
(`FO-1..FO-14`) go CLOSED only when the authored registry order matches the reference per type, so the same
suite re-run after a real fix must print `open_to_closed>0` - and the residue row `FO-10` is keyed on the
divergent pairs MINUS the six pinned surfaces, so clearing a pinned type rotates nothing.

