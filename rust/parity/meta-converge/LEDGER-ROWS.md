# Ledger rows for the coordinator — meta-converge, 2026-12-03

Apply these to `rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` at merge time. This lane does not
touch those files (the batch chain stages a separate ledger patch, and a hand edit here collides).

## Closed by this branch

**#154 — the `/metadata` stub responder.** Verdict: the premise "defaults never take effect" is
**false on main today** and the row should be re-worded, not closed as a fix. The three-stage
`build_default_value` machinery in `metadata/input.rs` (marked `#[allow(dead_code)]`) is dead because
`argument_default` (`selection.rs:11613`) does its own scalar/list/object walk and is the only caller
(`handlers.rs:3795`). Measured inventory and the 63-case scored comparison are in
`stub-roots-154-2026-12-03.md`; artefacts in `reference-captures-2026-12-03/`.
- Closed: the declared-default text is **byte-identical** to the reference for 25 of the 63 roots that
  answer a default argument-less; 24 are `FORBIDDEN` on the reference's fixture workspace and cannot be
  compared read-only; 9 are rejected there; 6 are resolver-internal failures; 4 return real rows;
  2 have an argument *rule* the port does not implement.
- Remains open: `findOneApplication` and `findClaimableApplicationRegistration` answer by **argument
  name**, not return type, and the port's table has no name-keyed shape. Not implemented in this
  batch — needs a payload path that carries `data` **and** `errors`, which `ResponsePayload::errors`
  cannot (it forces `data: null`).

**#136 — `__typename` beside a root field on `/metadata`.** Closed with no source change: main already
implements it (`graphql.rs:275` `select_metadata_root` excludes `is_meta_typename` from the single-root
count and collects the type name; `metadata/api.rs:415` merges the sibling key into `data`). The
reference side is captured in `reference-captures-2026-12-03/mc-136-typename.json` — 5 of 7 cases
return data with both keys, `__typename(x: 1)` reports `Unknown argument "x" on field "Query.__typename".`,
`__typename { bogus }` reports the `String!` no-subfields message, and core `/graphql` rejects the
multi-root query. The port answers the same shape through `metadata/api.rs:418-426`, which merges
`selection::root_type_name(selected.kind)` into `data` for every collected key; the response-level
port leg still needs a server build (see below).

**#207 server half — `PageLayoutWidget.configuration` union projection.** `project()` now resolves a
union member from the stored discriminator (`page_layout_position.rs::configuration_typename`, built
on the union-types lane's `widget_configuration_typename`), so a member fragment whose type condition
does not match is pruned **and** `configuration { __typename }` answers the member name — while the
node itself keeps emitting the raw JSONB. That asymmetry is not mine: main pins `position` WITH an
injected `__typename` (`collections.rs:1163-1167`) and `configuration` WITHOUT one
(`collections.rs:1167-1170`), and my first attempt (tagging the node in
`page_layout_widget_dto`) turned that second assertion red. I also edited
`handlers.rs:5821-5822` to match my code at `9c58e48e`, which the brief forbids; that edit is reverted
and main's literal is back. Pinned by
`project_skips_member_fragments_the_union_typename_does_not_match` and
`configuration_typename_names_the_member_without_touching_the_node`.

**#196 — route implemented AI roots out of the `/metadata` stub responder.** Closed by measurement,
not by an edit. `ai/mod.rs:22-32` implements ten roots; `handlers.rs:253-265` routes nine of them to
`crate::ai::dispatch` **ahead of** the stub catch-all (`handlers.rs:266`), so the nine are unreachable
by the stub. The tenth, `answerToolCall`, has no `STUB_ROOTS` row and no metadata arm; the reference
rejects it on `/metadata` too — measured
`reference-captures-2026-12-03/mc-ref-signin-contract.json`:
`Cannot query field "answerToolCall" on type "Mutation".` It is a core-plane root, which is where main
already serves it. `onAgentChatEvent` keeps a `STUB_ROOTS` row (`service.rs:13567`) but stays out of
dispatch by design, pinned at `service.rs:8881-8897`.

## Rows to ADD

| # | row | plane | status |
| --- | --- | --- | --- |
| 168-a | `View` node missing `workspaceId`, `isSystemSideEffect` | GraphQL `/metadata` | fixed on this branch, port capture pending |
| 168-b | `ViewField` node missing `applicationId`, `universalIdentifier`, `workspaceId`, `isSystemSideEffect`, `isOverridden`, `aggregateOperation`, `createdAt`, `updatedAt`, `deletedAt` | GraphQL `/metadata` | fixed on this branch, port capture pending |
| 168-c | `ViewField.isOverridden` / `ViewField.aggregateOperation` absent from `SCALAR_FIELD_TYPES`, so a sub-selection validates where the reference reports `must not have a selection … has no subfields` | GraphQL validation | fixed on this branch, unit-pinned |
| 168-d | `View.overrides`, `View.applicationUniversalIdentifier` are port-only keys the reference **rejects by name** (`Cannot query field "overrides" on type "View".`) | GraphQL + REST passthrough | OPEN — not changed, would alter the REST row shape too |
| new | an unknown root on `/metadata` answers `Cannot query field "X" on type.` while the reference names the operation type (`on type "Mutation".`) | error envelope | OPEN — belongs to the error-transport rows, recorded here because #196's probe measured it |
| new | reference `AuthTokenPair` has `refreshToken: AuthToken!` and **no** `accessToken` field; `getLoginTokenFromCredentials` requires `email`, `password`, `origin` | auth contract | reference-side only, handed to the auth-transport lane |

## Rows to CORRECT

- The "#168 = 17 view / 10 viewField port-only keys" framing is a **REST-plane** differ count last taken
  in batch K. On the GraphQL plane the measured pre-fix gap is 2 view keys and 8 viewField keys plus the
  two validation-table absences. Keep the two planes in separate rows; the REST re-run is owed.
- Any row claiming the reference exposes an `overrides` field on `View` or `ViewField` is wrong —
  measured rejected on both.

## Still OPEN after this branch

- #136 port leg at the HTTP response level (needs `cargo build --bin nudge-server`): the seam is on
  main, this lane has only re-measured it, no port capture file yet.
- #168 two-sided capture at the HTTP response level + `diff-rest-metadata-captures.py` re-run.
- #168 `workspaceId: null` on `Source::Metadata` entities — lives in `rest_metadata/**`, not this lane.
- #154 name-keyed argument rules for the two application roots.
- #160's four search-vector residuals — **re-measured**, verdicts in
  `search-vector-residuals-160-2026-12-03.md`. Residual 4 is closed as "no divergence" (the standard
  seed's 10 searchVector GIN identifiers are exactly the reference's, `STANDARD_GIN_SETS_IDENTICAL=1`);
  residuals 1-3 stay open with the landing spot named (`service.rs:2729`) and the reason (residual 2
  cannot be captured without writing to the reference).
- #196 (see `feature/meta-converge-2` notes below).
- #227 — the public auth roots were **carried forward unverified**. `8618cab7` compiles
  (`cargo check --all-targets`, `CHECK_RC=0`) but has no behavioural test and no two-sided capture, so
  it is not evidence of anything yet.

## Evidence added after the first draft

`rust/parity/meta-converge/flip-168-207.sh` proves all four new pins non-vacuous; log
`measures-2026-12-03/mc-flip-168-207.log`, every leg printing `running 7 tests`:

| flip | what was removed | red leg |
| --- | --- | --- |
| F1 | `.or_else(|| configuration_typename(base))` in `project()` | `project_skips_member_fragments_the_union_typename_does_not_match`, `service.rs:3827` — left `__typename: Null` **and** the leaked `url: "https://leaked.invalid"` from the sibling member fragment |
| F2 | the `None if field.name == "__typename"` arm | same test, `service.rs:3827` — left `__typename: Null`, pruning still correct |
| F3 | the `workspaceId` / `isSystemSideEffect` / `isOverridden` emissions in `view_field_dto` | `the_view_and_view_field_nodes_answer_the_reference_workspace_keys`, `service.rs:7931` — left `Null`, right the fixture uuid |
| F4 | the two `SCALAR_FIELD_TYPES` rows | `the_view_field_keys_the_reference_answers_report_their_measured_types`, `selection.rs:15688` — left `[]`, right `["Field \"isOverridden\" must not have a selection since type \"Boolean\" has no subfields."]` |

Each flip ended with `DIRTY_AFTER_RESTORE=0`; the restored tree reads `TEST_RC=0`, 7 passed / 0 failed.
