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

## Numbers this tier measures (2026-12-06, live two-sided)

- 294 divergent type/plane pairs: 190 `OBJECT.fields` of 249 resolvable, 104 `INPUT_OBJECT.inputFields` of
  225 (106 differ, 2 of those by members rather than order).
- 293 of the 294 port lists are alphabetical; the reference list is alphabetical in 0 of them.
- 1 exception: `UserWorkspace.fields` is neither the reference order nor sorted on the port.
- 2 member-set divergences, both port-only extras: `CreateViewInput` +3 (`isPrivate`,
  `isSystemSideEffect`, `universalIdentifier`), `UpdateViewInput` +1 (`isPrivate`).
- Mechanism: NOT a runtime sort. `type_fields_answer` emits `fields.to_vec()` — the order the static
  `TYPE_REGISTRY` array is written in — and the emission path between `type_fields_answer` and
  `introspected_type_ref_answer` contains zero `.sort` calls. The four `.sort*` sites in `selection.rs` are
  all suggestion paths (`known_type_names`, `enum_suggestion_from`, `did_you_mean`, `union_fragment_suggestion`).
- Measurement path: the port resolves `fields`/`inputFields` for 0 of its 620 `__schema{types}` entries, so a
  whole-schema walk yields names only; per-type `__type(name:)` is the only live way to get an order. The
  reference resolves 378 `fields` and 225 `inputFields` entries of its 730.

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
FO_TALLY rows=16 CLOSED=2 OPEN=14 CEILING=0 pairs_divergent=294 pairs_walked=474 member_set_diffs=2
    non_alphabetical=1 selection_sort_sites=4 field_path_sort_sites=0
FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=0 aggregate_resolved_port=0 anchors_missing=(none)
FO_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0
FO_LEG_RC=0  FO_BLOCK_UNCHANGED=1 rows=16
ROW_FAMILY_LEGS=4 ROW_FAMILY_REGRESSION=0 ROW_FAMILY_UNJUDGED=0
```

`inside_rows` in the ledger-grammar stamp moved 141 → 157 with this family, which is the point: the id regex in
`rust/tools/check-ledger-grammar.py` had to gain `FO`, otherwise the rows sit inside a recognised region that
matches no id pattern and are invisible to BOTH counters - the region looks clean because it is simply not read.

## How the family got its teeth (flip suite)

A tier whose every row is OPEN can never go red, so the two instrument-property rows are the ones a gate can
fail. Each flip edits a tracked half, runs the emitter, then restores the original bytes.

| flip | exact edit | expected | measured |
| --- | --- | --- | --- |
| A | `port-field-order.json` → `capturedAt` +10 min (600 s > the 300 s window) | `FO-15` CLOSED→OPEN, rc 1 | `FLIP_A_RC=1`, `FO_REGRESSION FO-15: ledger CLOSED -> measured OPEN`, `closed_to_open=1` |
| B | `ref-field-order.json` → `rootFieldCounts.Mutation.withDeprecated += 1` | `FO-16` CLOSED→OPEN, rc 1 | `FLIP_B_RC=1`, `FO_REGRESSION FO-16: ledger CLOSED -> measured OPEN`, `closed_to_open=1` |
| restore | both halves copied back | rc 0, movement all zero | `RESTORED_RC=0`, `FO_FLIP_SUMMARY a=1 b=1 restored=0 artifacts_identical=1` |

`artifacts_identical=1` is a byte comparison against the copies in `/tmp/fo/backup`, not a `git checkout`: the
halves are untracked until this commit, so git could not have restored them. The divergent-order rows
(`FO-1..FO-14`) go CLOSED only when the authored registry order matches the reference per type, so the same
suite re-run after a real fix must print `open_to_closed>0` - and the residue row `FO-10` is keyed on the
divergent pairs MINUS the six pinned surfaces, so clearing a pinned type rotates nothing.

