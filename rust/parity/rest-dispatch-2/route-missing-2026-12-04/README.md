# #251 — the three `route-missing` ledger rows

Lane: `feature/rest-dispatch-2`, worktree `.worktrees/rest-dispatch-2`, code commit `1c41b3c8` on base
`6ee28d28` (main tip carrying the batch-AA ledger re-measure).

Ledger baseline read from the tracked artifact, not from prose:
`rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json` →
`totals.rows=69`, `groups=53`, `measurementGaps=6`, `totals.byKind["route-missing"]=3`,
`rest.dispatchCoveredMissing=30`, `rest.restMetadataAnchor=rust/crates/server/src/rest_metadata/mod.rs:54`.

The three rows, with the differ's own `gapAxis` text:

| case | gapAxis (baseline artifact) | port half (baseline) |
| --- | --- | --- |
| `missing-route:/rest/metadata/fields/{}` | `status code ref=400 port=404` | 404 `json[code,error,messages,statusCode]` |
| `missing-route:/rest/metadata/objects/{}` | `status code ref=400 port=404` | 404 `json[code,error,messages,statusCode]` |
| `missing-route:/rest/dashboards/{}/duplicate` | `error head truncated before the root closed ref=json[error,messages,statusCode] port=json[error,messages,statusCode]` | 400 `json[error,messages,statusCode]`, `refPartial=true` |

## What rows 1 and 2 actually are

Not missing routes. `entities::SPECS` registers `objects`
(`rust/crates/server/src/rest_metadata/entities.rs:379`) and `fields` (`:409`), so the differ marks both
`static_dispatch=true` and probes them; the row is emitted because the answers differ in kind. The port
looked the identifier up and refused with the custom-filter 404 envelope; the reference validates the
trailing segment and refuses with the Nest default pipe 400 body.

Upstream proof (read-only checkout `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0`):
`src/engine/metadata-modules/field-metadata/controllers/field-metadata.controller.ts:146/:196/:206/:216`
and `src/engine/metadata-modules/object-metadata/controllers/object-metadata.controller.ts:128/:199/:209/:219`
— each item verb carries `new ParseUUIDPipe()`. A grep of `ParseUUIDPipe` across every
`**/*.controller.ts` in `src` returns only those two controllers plus
`ai-front-component.controller.ts:53/:65`, which pipes `draftId`, not `id`. So the change belongs to the
FlatObject/FlatField specs only; the other 28 static paths keep their measured behaviour (their legs are
`the_collection_and_item_paths_split_on_the_measured_reference_shapes`,
`every_metadata_entity_exposes_the_reference_route_pair`, `the_delete_bodies_follow_the_upstream_controller_returns`).

The acceptance set is measured on the live reference, not copied from Nest: a full version/variant nibble
sweep (`uuid-nibble-sweep.json`, 38 values) plus a boundary census (`uuid-boundary.json`, 12 shapes).
It is the `uuid` crate's `validate()` rule, which is stricter on shape and looser on version than
Nest's pipe:

- accepted: five hyphen groups of 8-4-4-4-12 hex, version nibble `1..8`, variant nibble `8/9/a/b` (any case),
  plus `00000000-0000-0000-0000-000000000000` and `ffffffff-ffff-ffff-ffff-ffffffffffff`;
- rejected: version `0`, `9`-`f`, variant `0`-`7` and `c`-`f`, 32 bare hex, `urn:uuid:…`, braced, 4-group, non-hex.

The differ's `NULL_ID` (`api-surface-diff.py:1278`) has variant nibble `1`, which is why the reference
refuses it before any lookup — that single fact is the whole gap on those two rows.

Port change: `rust/crates/server/src/rest_metadata/mod.rs:166-191` adds `NIL_UUID`, `MAX_UUID` and
`pipe_accepts_uuid`; `:513` replaces the `Uuid::parse_str` guard inside `item_route` with
`if uuid_pipe && !pipe_accepts_uuid(id)` and returns the existing
`crate::routes::rest_app::uuid_rejection()` (`rust/crates/server/src/routes/rest_app/mod.rs:82`),
the same helper the record plane already uses, so the body, content type and length match without a new
abstraction. `is_valid_uuid` at `:146` (the pinned record-plane rule) is untouched.

## Side-by-side halves

`capture-before.json` — reference `:3001` read-only vs the port as it was before this commit.

| method | path | ref status | ref keys | port-before status | port-before keys |
| --- | --- | --- | --- | --- | --- |
| GET | `/rest/metadata/fields/11111111-1111-1111-1111-111111111111` | 400 | error,message,statusCode | 404 | code,error,messages,statusCode |
| GET | `/rest/metadata/objects/11111111-1111-1111-1111-111111111111` | 400 | error,message,statusCode | 404 | code,error,messages,statusCode |
| GET | `/rest/metadata/fields/not-a-uuid` | 400 | error,message,statusCode | 400 | error,messages,statusCode |
| POST | `/rest/dashboards/11111111-1111-1111-1111-111111111111/duplicate` | 404 | code,error,messages,statusCode | 400 | error,messages,statusCode |
| GET | `/rest/dashboards/{…}/duplicate` | 400 | error,messages,statusCode | 400 | error,messages,statusCode |
| GET | `/rest/dashboards` | 200 | data,pageInfo,totalCount | 200 | data,pageInfo,totalCount |
| GET | `/rest/companies` | 200 | data,pageInfo,totalCount | 200 | data,pageInfo,totalCount |

The neutral control the ledger rule needs (`dispatch_clear_outcome` requires the control leg to clear
too, `controlUsable=true` in both artifacts): `GET /rest/companies` answers 200
`json[data,pageInfo,totalCount]` on both sides, before and after.

`capture-after.json` — the same requests against this branch's own build
(`/tmp/nudge-target-rest-dispatch-2/debug/nudge-server`, `BUILD_RC=0`, instance on `:3055`, token minted
by `rust/tools/mint-port-token.py`), every leg `application/json; charset=utf-8`:

| method | path | status | keys |
| --- | --- | --- | --- |
| GET | `/rest/metadata/fields/{NULL_ID}` | 400 | error,message,statusCode |
| GET | `/rest/metadata/objects/{NULL_ID}` | 400 | error,message,statusCode |
| GET | `/rest/metadata/objects/00000000-…-000000000000` | 404 | code,error,messages,statusCode |
| GET | `/rest/metadata/objects/ffffffff-…-ffffffffffff` | 404 | code,error,messages,statusCode |
| GET | `/rest/metadata/objects/11111111-1111-6111-8111-111111111111` | 404 | code,error,messages,statusCode |
| GET | `/rest/metadata/objects/11111111-1111-9111-8111-111111111111` | 400 | error,message,statusCode |
| GET | `/rest/metadata/objects/11111111-1111-4111-c111-111111111111` | 400 | error,message,statusCode |
| GET | `/rest/metadata/fields/11111111111111111111111111111111` | 400 | error,message,statusCode |
| PATCH | `/rest/metadata/objects/{NULL_ID}` | 400 | error,message,statusCode |
| DELETE | `/rest/metadata/fields/{NULL_ID}` | 400 | error,message,statusCode |

`rule-table-after.json` is the set-equality check, not a sample: every reference answer recorded in
`uuid-boundary.json`, `uuid-nibble-sweep.json` and `record-path-uuid.json` was replayed against this
build. **80/80 metadata legs agree on status, 62 sweep comparisons with 0 mismatches, 8/8 record-path
legs agree.**

## Row 3 stays open, and it is the instrument

`dashboards-duplicate-legs.json` measures the exact bytes of the leg the differ probes:

- reference `GET /rest/dashboards/{NULL_ID}/duplicate` → 400, `application/json; charset=utf-8`, **228 bytes**, keys `[error,messages,statusCode]`;
- this build, same request → 400, same content type, **228 bytes**, and `identical=True` (byte-for-byte equal bodies).

The reference's 400 is its own record-plane fall-through (`Query path '…' invalid. Valid examples: …`),
so the port already answers this leg exactly. The row persists because of the capture windows:
`get()` keeps 200 bytes (`api-surface-diff.py:121` and `:123`) while `http_probe()` keeps 240 (`:138`/`:140`).
228 > 200 so `envelope_shape` cannot see the root close → `refPartial=true` → the #287 rule
(`dispatch_clear_verdict`, `:5310-5342`, and the "a truncated error head does not clear" case at
`rust/UI_PARITY.md`'s row text) refuses the clear no matter what the port does. Nothing in
`rest_metadata/**`, `query/entry/rest.rs`, `routes/**` or `files/**` can move this row.

Two ways forward, both yours to choose:

1. one number in your file — raise the `get()` window from 200 to 240 so both halves are read at the same
   length. The row would then clear on evidence (the `/rest/ai/generate-text` and `/file/record-export`
   rows show a `staticDispatcher=false` answer can be covered), and no route has to be invented;
2. port the feature — `dashboard.controller.ts:32` + `dashboard-duplication.service.ts` (source columns
   `id,title,pageLayoutId,position`, `DASHBOARD_NOT_FOUND`/`PAGE_LAYOUT_NOT_FOUND`, the `canAccessSomeRecords`
   pre-check, `pageLayoutDuplicationService.duplicate`, `appendCopySuffix`, same `position`, the rollback
   `destroy`, DTO `{id,title,pageLayoutId,position,createdAt,updatedAt}`). The port has none of that: a grep
   for `duplicate` in `rust/crates/server/src` returns only webhook dedup, workflow message classification
   and test names. Page-layout duplication lives in `metadata/**` (meta-converge owns it) and the insert in
   the workspace-schema layer, so this is a cross-lane block, not a lane task.

I did not register a stub route for it: a declared path with no duplication behind it would drop the row
without the capability existing, which is the metric-gaming this leg exists to catch.

## Writes issued

- reference `:3001`: `POST /metadata` sign-in + login-token exchange via
  `rust/tools/mint-reference-token.py`, and `GET`s only for the legs above — **with one deviation I own**:
  the first capture also sent `POST /rest/dashboards/{NULL_ID}/duplicate` to the reference. It answered 404
  `DASHBOARD_NOT_FOUND`, and `dashboard-duplication.service.ts:66-79` throws before any insert.
  `reference-dashboard-census.json` proves the consequence — `GET /rest/dashboards` on the reference answers
  200, `totalCount=0`, `data.dashboards=[]`, no `(Copy)`-suffixed row. Nothing was written.
  Every later leg (all of `rule-table-after.json`, `dash-legs`, `capture-after`) sends only `GET` to the reference.
- port: `POST /metadata` sign-in for the token, plus `POST /rest/dashboards/{NULL_ID}/duplicate`,
  `PATCH /rest/metadata/objects/{NULL_ID}` and `DELETE /rest/metadata/fields/{NULL_ID}` against this lane's
  own instances (`:3055`, `:3056`, `:3057`). All three are refused before any lookup, so they write nothing.

## Flip evidence (RED then GREEN, per mutant)

`/tmp/rd2/flip.log`, module `rest_metadata::`, `cargo test -j 2` from `<worktree>/rust`:

| mutant | what it breaks | rc | test named in the log |
| --- | --- | --- | --- |
| `revert_guard` | `item_route` back to `Uuid::parse_str` | 101 | `a_rejected_metadata_identifier_answers_the_measured_nest_pipe_body ... FAILED` |
| `version_1_to_5` | version nibble narrowed to Nest's set | 101 | `the_metadata_item_pipe_accepts_the_measured_uuid_validate_set ... FAILED` |
| `drop_nil_max` | the `MAX_UUID` acceptance arm dropped | 101 | `the_metadata_item_pipe_accepts_the_measured_uuid_validate_set ... FAILED` |
| `widen_variant` | variant nibble also accepts `c`/`C` | 101 | `the_metadata_item_pipe_accepts_the_measured_uuid_validate_set ... FAILED` |

Each leg ends with `RESTORED_IDENTICAL=<mutant>`; the closing run is `LEG=green_full RC=0` with
`test result: ok. 21 passed; 0 failed; 2583 filtered out` (`/tmp/rd2/test-green-1.log`, `TEST_RC=0`).
The two new pins are `rest_metadata/mod.rs:2002` and `:2037`; the wire helper is `:2063`.

## Ledger, measured through the sanctioned runner

`sh rust/tools/measure-batch-ledger.sh` from this worktree, `LOG=/tmp/rd2/ledger-after.log`, `:3001` up:
`TIP=1c41b3c8`, `BUILD_RC=0`, `GUARD=depinfo sources=315 newer_than_bin=0`, `BIN_FRESH=1`,
`SEED_READY=1 SEED_RC=0`, `MEASURE_RC=0`, `SEEDED_MEASURE_DONE=1`.

| | baseline `e7ec2eb7` | after `1c41b3c8` |
| --- | --- | --- |
| `rows=` | 69 | **67** |
| `totals.byKind["route-missing"]` | 3 | **1** |
| `apiDivergences` | 63 | 61 |
| `groups` / `measurementGaps` | 53 / 6 | 53 / 6 |
| `rest.dispatchCoveredMissing` | 30 | 32 |
| `rest.dispatchGapMissing` | 3 | 1 |

Artifacts: `rust/parity/backend/api-surface-diff-2026-12-04-1c41b3c8-seeded.{json,ledger.md,ui-parity-block.md}`.
`rest.restMetadataAnchor` moved `mod.rs:54` → `mod.rs:55` with the added import — recorded in
`rust/UI_PARITY.md` group examples, not part of any row identity.
`rust/UI_PARITY.md` is untouched in this worktree (`git diff --stat -- rust/UI_PARITY.md` is empty) —
the splice between the GENERATED markers is yours.

## Post-merge legs and the coordinator's own confirmation

`1c41b3c8` was folded into main by the batch AB merge `b109352b`, main then published the post-AB ledger as
`44edebe4`. This branch merged main (`196b0031`, merge of `b0c5c5fc`, which descends from `d6e57e35`) and the
module legs were re-run on the merged tip: `FMT_RC=0`, `TEST_RC=0`,
`test result: ok. 21 passed; 0 failed; 2585 filtered out`, `ERROR_LINES=0`
(`post-merge-legs.log`; the filtered count rose from 2583 to 2585 because main brought two new tests).

Main's published table independently confirms both metadata legs closed — `rust/UI_PARITY.md` on `44edebe4`
lists exactly one `route-missing` row (`:6512`, `/rest/dashboards/{}/duplicate`) and its dispatcher note
(`:6519`) reads "32 paths cleared as dispatcher/live-served", matching this lane's
`dispatchCoveredMissing` 30 → 32. The anchor string on main already carries the `mod.rs:55` drift.

## Two things measured on the way that are not in the brief

1. The reference runs **two different** identifier rules on its own two planes. The record plane accepts
   version `1..5` (`record-path-uuid.json`: `version-1` → 404, `version-6`/`8`/`9` → 400, `variant-c` → 400)
   which is what main's `query/entry/rest.rs:1097` `is_valid_uuid` already does, and it agrees 8/8.
   The metadata item pipe accepts `1..8` plus nil and max. One rule per plane, not one rule for the API.
2. The instance on `:3000` is not a valid port half: `record-path-uuid.json` shows it answering 400 for a
   version-1 record id where the reference answers 404, while this branch's build answers 404. If other
   lanes take their port half from `:3000`, they are measuring a stale binary.
