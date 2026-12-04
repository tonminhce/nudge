# Ledger rows for the coordinator — meta-converge, 2026-12-03

Apply these to `rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` at merge time. This lane does not
touch those files (the batch chain stages a separate ledger patch, and a hand edit here collides).

## Closed by this branch

**#154 — the `/metadata` stub responder.** Verdict: the premise "defaults never take effect" is
**false on main today** and the row should be re-worded, not closed as a fix. The three-stage
`build_default_value` machinery in `metadata/input.rs` (marked `#[allow(dead_code)]`) is dead because
`argument_default` (`selection.rs:11613`) does its own scalar/list/object walk and is the only caller
(`handlers.rs:3795`). Measured inventory and the 70-case scored comparison are in
`stub-roots-154-2026-12-03.md`; artefacts in `reference-captures-2026-12-03/` and
`measures-2026-12-03/mc-score.txt`.
- Closed: the declared-default text is **byte-identical** to the reference for 25 of the 70 Query roots that
  were probed argument-less; 24 are `FORBIDDEN` on the reference's fixture workspace and cannot be
  compared read-only; 9 are rejected there; 6 are resolver-internal failures; 4 return real rows;
  2 have an argument *rule* the port does not implement.
- Landed 2026-12-03 (this branch): the two argument-rule roots now answer by **argument name**.
  `stub_argument_rule` + `stub_root_outcome` (`service.rs`, after `stub_root_value`) hold the
  reference's measured rule table for `findOneApplication` (arg-less → `BAD_USER_INPUT`/`INVALID_INPUT`
  "applicationId or applicationUniversalIdentifier is required unless the caller is an application";
  `id`/`universalIdentifier` supplied → `NOT_FOUND`/`APPLICATION_NOT_FOUND` with the id/undefined
  message template) and `findClaimableApplicationRegistration` (none → exclusivity `BAD_USER_INPUT`;
  `sourcePackage` only → null without error; `universalIdentifier` not a UUID → "universalIdentifier
  must be a UUID" with no subCode, evaluated **before** the exclusivity rule — measured on the
  both-supplied leg). `handlers.rs` `stub_root` delegates kind gating + rule + generic default to
  `stub_root_outcome`; the data/nulling shape derives from declared nullability through the existing
  dispatch match (`Application!` → `data: null` whole, nullable root → field-keyed null + errors).
  The earlier "needs a payload path that carries data and errors" premise is **stale**: the H2
  nullable-Err arm in `handlers.rs` dispatch already carries both. Pin:
  `service.rs db_tests::the_application_roots_answer_by_argument_name_not_by_return_type`
  (6 legs, wire-shaped through real `dispatch`); flips `flip-154-argument-rules.sh` f1-f4 all
  RED 101 → GREEN 0, log `/tmp/mc-flip-154.log`.
- Stays open: 24 `FORBIDDEN` roots (need per-family permission checks, not a stub table), the 4
  row-bearing roots (need resolvers), the 6 resolver-internal errors (deployment bugs — do not copy),
  the UUID-coercion error-code mapping (reference `BAD_USER_INPUT` vs port `GRAPHQL_VALIDATION_FAILED`
  — error-contract owner), `locations` on error rows (#249).

**#136 — `__typename` beside a root field on `/metadata`.** Closed with no source change and now closed at
the response level too. main already implements it (`graphql.rs:275` `select_metadata_root` excludes
`is_meta_typename` from the single-root count (`:297-303`) and collects the type name; `metadata/api.rs:418-426` merges the
sibling key into `data`). The two-sided HTTP capture
`reference-captures-2026-12-03/mc-136-typename-two-sided.json` shows **8 of 8 cases identical on both
sides**: `differ-case`, `typename-last`, `typename-aliased` (`data keys=['objects','t']`), `typename-alone`,
`typename-beside-currentUser` all answer both keys; `__typename(x: 1)` reports
`Unknown argument "x" on field "Query.__typename".` with code `GRAPHQL_VALIDATION_FAILED` on both sides;
`__typename { bogus }` reports the `String!` no-subfields message on both sides; and the core-plane control
`{ __typename people(first:1){…} }` is rejected by both with
`This query cannot be executed as a single request.` Reference token was for the live app origin
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`), port
token for the branch binary served on `http://127.0.0.1:3051`.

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
| 168-a | `View` node missing `workspaceId`, `isSystemSideEffect` | GraphQL `/metadata` | CLOSED — two-sided HTTP capture, 11/11 keys, 0 deltas |
| 168-b | `ViewField` node missing `applicationId`, `universalIdentifier`, `workspaceId`, `isSystemSideEffect`, `isOverridden`, `aggregateOperation`, `createdAt`, `updatedAt`, `deletedAt` | GraphQL `/metadata` | CLOSED — two-sided HTTP capture, 19/19 keys, 0 deltas |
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

- #168 `workspaceId: null` on `Source::Metadata` entities — lives in `rest_metadata/**`, not this lane.
  The REST plane was re-measured, not guessed: a fresh GET-only port capture from this branch's binary
  (`rest-captures-2026-12-03/port`) diffed with `rust/tools/diff-rest-metadata-captures.py` against main's
  stored reference artifacts gives **20 surfaces compared, 0 key-order deltas**, with
  `views` row keys and `viewFields` row keys each `identical` (58 and 25 keys respectively, and the
  `viewFields` row counts match at 60/60). The `views` row
  *counts* differ (ref=28 port=25) because the two captures are from different workspaces —
  that is a fixture difference, not a DTO divergence. This confirms the GraphQL-plane edit in this lane
  does not move the REST passthrough shape; the `workspaceId: null` residual still sits in
  `rest_metadata/**`.
- #154 name-keyed argument rules for the two application roots — **LANDED 2026-12-03**, see the
  #154 row above (`stub_argument_rule`/`stub_root_outcome` in `service.rs`, flips f1-f4 red/green).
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
After `cargo fmt --all` collapsed one line in the new db test the same seven filters were re-run:
`running 7 tests` / `7 passed; 0 failed; 0 ignored; 2363 filtered out; finished in 2.00s`
(`measures-2026-12-03/mc-green-after-fmt.log`).

## Response-level two-sided captures (third draft)

Both were blocked on a branch-built server. The binary came from this worktree
(`/tmp/nudge-target-meta-converge/debug/nudge-server`, `BUILD_RC=0`) and was served read-only on
`:3051` by `serve-port.sh` (`PORT_READY=1 HTTP=200`, answer `{"data":{"__typename":"Query"}}`).

| probe | artefact | measured result |
| --- | --- | --- |
| `probe-typename-alongside-root.py` | `reference-captures-2026-12-03/mc-136-typename-two-sided.json` | 8/8 cases identical across `reference` and `port` (5 both-key data shapes, 2 identical validation messages, 1 identical core-plane rejection) |
| `probe-168-view-viewfield-keys.py` | `reference-captures-2026-12-03/mc-168-keysets-two-sided.json` | `view-flat` 11/11 both sides, `viewfield-nested` 19/19 both sides, `view-port-only` both sides reject all 5 names with the same `Cannot query field "X" on type "View".` messages → `delta ref-only=- port-only=-` on all three cases |
| `rust/tools/capture-rest-metadata-port.py` + `diff-rest-metadata-captures.py` | `rest-captures-2026-12-03/port/`, `rest-captures-2026-12-03/dto-diff-vs-batchN-reference.txt` | 20 surfaces compared, 0 key-order deltas |

A probe bug is worth recording so the numbers stay auditable: `first_node()` in
`probe-168-view-viewfield-keys.py` dropped the nested node's `id` key, which made the first run print
`missing=['id']` on *both* sides. That was the script, not the contract. Removing the exclusion re-ran to
19/19 with `missing=-`, and the final capture file is the corrected one. No token is stored in any
artefact: `grep` for the first 24 characters of each live token over `rust/parity/meta-converge/` returns
`PORT_LEAKS=0 REF_LEAKS=0`.

## H2 / H5 from the parked `feature/md-error-envelope` lane (fourth draft)

Both rows came with a handoff, so the lane read `rust/parity/md-error/HANDOFF.md` and its captures
before probing, then re-measured everything against **this** build. Artefacts:
`h2-envelope-2026-12-03/` (`before-two-sided.{json,txt}`, `after-two-sided.{json,txt}`,
`reference-rest.txt`, `rest-after.txt`, `nullable-roots.txt`, `NOT-FOUND-ENVELOPE.md`) and the two
probes `probe-h2-layout-tab-envelope.py` / `probe-h2-rest.py`.

| row | verdict | measured evidence |
| --- | --- | --- |
| **H2** — `getPageLayout`/`getPageLayoutTab`/`getPageLayoutWidget` not-found envelope | CLOSED, capture-backed | GraphQL `cases=17 matched=4` → `matched=15`; REST `paths=6 matched=3` → `matched=6`, byte-identical bodies including `"code":"PAGE_LAYOUT_NOT_FOUND"` |
| **H2(a)** — who decides `data` vs `data:null` | ANSWERED by capture, not inference | reference `{"getPageLayout":null}` / alias `{"a":null}` vs `data=null` on the non-null roots; the port's deciding site was `handlers.rs:284` + `ResponsePayload::errors` (`handlers.rs:97`), the nullability already sits in `ROOT_TYPE_TEXTS` (`selection.rs:4577`), 33/361 roots nullable |
| **H2(b)** — the UUID gate vs the port's own `String!` | CLOSED on both planes | `ARG_SPECS` declares `("id","String!",true,"")`; `layout-missing-arg`/`tab-missing-arg` still match the reference's `String!` message after the gate became opaque |
| **H5** — `PageLayoutWidget.position` union leaf | CLOSED, differ-measured | triple added at `selection.rs:3034`; the differ's union leg now prints `PageLayoutWidgetPosition via UNION_REGISTRY (3/3 members, 0 unvalidated root(s), 0 field(s) without a leaf pin)` — the `union-unvalidated` row naming it at `selection.rs:694` in `rust/parity/backend/api-surface-diff-2026-12-03-relation-aggs-after-ledger.md:50` no longer appears |
| **H1** — the differ fixture | NOT mine, handed over | `--differ-fidelity-selftest` rc 0 on main vs rc 1 here, one named failure; exact edit in `HANDOFF.md` §8 |

Full run on this branch: `rows=66 apiDivergences=66 dataDerived=0 gaps=0`, 51 groups, coverage
metadata `ops 477/477`, `args 569/569`, `dtoFields 3777/3777`; core `534/534`, `1296/1296`,
`15226/15226`. `UI_PARITY.md` was protected by `UI_PARITY_MD` pointing at an absent path — the run
logged `UI_PARITY.md not found; skipping ledger sync` and `rust/UI_PARITY.md` is untouched.

## Rows still OPEN after this draft

* **H3** (`INVALID_*` widget/tab/layout envelopes carrying a subCode the reference never sends, the
  pin at `page_layouts.rs:1572` `widget_configuration_rejects_the_cases_the_reference_rejects`).
  Unprovable read-only: reaching those writers needs a create/update on the reference, and the
  reference is strictly read-only. Left exactly as the parked lane described it, deliberately not
  edited, so the row cannot be closed by accident.
* **Write-root not-found messages** (`layout_to_update_not_found`, `layout_to_destroy_not_found`,
  `tab_to_update_not_found`, `tab_to_destroy_not_found`, `widget_to_destroy_not_found`,
  `page_layouts.rs:248-292`). The **envelope** is capture-backed and was applied file-wide; the
  **messages** come from the upstream flat-entity utils (`NOT-FOUND-ENVELOPE.md`, source map table)
  and are pinned by `write_root_not_found_messages_come_from_the_upstream_utils` — a source-equality
  pin, not a two-sided capture. A mutation against the reference would be needed to close it.
* **NEW: the metadata plane rejects multi-root documents.** `layout-beside-good` and
  `tab-beside-good` are the only two cases still `DIFF` in `after-two-sided.txt`, and they diverge
  for a reason unrelated to H2: `graphql.rs:383` raises
  `Operation "query" has more than one root field.` where the reference executes both roots and
  applies null propagation across them. This blocks measuring the sibling-data half of H2(a) on the
  port side, and it is the same seam `#136` was measured next to. Owner: whoever takes
  `metadata/api/graphql.rs` root-count validation.
* Carried from the earlier drafts, unchanged: #160 residuals 1–3,
  #168 `workspaceId: null` inside `rest_metadata/**`, #168-d, #227's behavioural test.

## Task #227 — the 19 public auth roots on `/metadata` (meta-converge, 2026-12-03)

Artefacts: `rust/parity/meta-converge/auth-roots-227/` (`PUBLIC-ROOTS-VERDICT.md`,
`probe-public-roots.py`, `render-capture.py`, `public-roots-two-sided.*` = before,
`public-roots-after.*` / `public-roots-final.*` = after, `md-error-lane/` = the parked lane's
reference-side capture). Flips: `rust/parity/meta-converge/flip-227-auth-roots.sh`.

| row | status | evidence |
| --- | --- | --- |
| the salvaged slice compiles | CLOSED | `stub_root` `service.rs:13646` and `stub_root_value` `service.rs:13650` are `pub`; `cargo clippy -p nudge-server --all-targets` rc 0 and `--bin nudge-server` build rc 0 on this branch. Clippy caveat (recorded 2026-12-03): that leg ran **without** `-D warnings` (`/tmp/mc-227-leg-c.log`, 08:20Z) and the flag-bearing tree prints 597 `result_large_err` mentions at warn level; the only `-D warnings`-claimed leg (`/tmp/mc-clippy.log`, 06:59:34Z) predates `bff1124b` and the 128-byte struct, so it never saw the lint. Superseded on main by the `extensions: Box<Value>` repair (`89d0dd71`) |
| #227 and #154 share one stub mechanism | CLOSED (no second path added) | `handlers.rs:1420 anonymous_stub_answer` → `STUB_ROOTS` `service.rs:11898`; the name/argument blindness is recorded once, in #154 |
| `checkWorkspaceInviteHashIsValid` answers the lookup, not a stub | CLOSED, two-sided | `handlers.rs:1841`; `POSITIVE checkWorkspaceInviteHashIsValid` matches in `public-roots-after.txt` with the live hash read from each side's own workspace and masked |
| `findWorkspaceFromInviteHash` answers the node + the miss envelope | CLOSED, two-sided | `handlers.rs:1862`; `FIELD`/`ALIAS`/`POSITIVE` and the `Workspace does not exist.` miss rows match |
| `signOut` answers `true` | CLOSED for the node, OPEN for the session | `handlers.rs:1906`; `signOut` row matches. `metadata/api.rs:351` passes no request parts, so no cookie/header reaches the handler and nothing is revoked |
| inviteHash argument gate | CLOSED, two-sided + flip-proven | `handlers.rs:1814`, `MIN_INVITE_HASH_LENGTH` `handlers.rs:1391`, gate at `:1824`. `public-roots-postfix.txt` (34 cases, binary 09:04Z): both `... empty hash` rows answer the reference's joined message `inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty` (the empty value breaks `@MinLength` and `@IsNotEmpty` at once) and both `... without the argument` rows match the `String!` validation message; f1 (gate removed) and f6 (join arm removed) flip red 101 naming `handlers.rs:6536`/`:6568`, green 0, `RESTORED_DIFF_LINES=0` |
| the metadata plane renders `userFriendlyMessage` as a string | CLOSED for the public path | `auth_graphql_error` `handlers.rs:1605` flattens the object from `metadata/api.rs:93-96`; `auth_friendly_message` `handlers.rs:1568` mirrors upstream `auth.exception.ts:44-100`; 9 public sites switched off `GraphQlError::from_auth_error`; f5 red 101 at `handlers.rs:6630` names `left: Null right: "User not found."` |
| 12 roots still behind the return-type-only stub | OPEN — needs resolver logic, not framing | see the "Still open" table in `PUBLIC-ROOTS-VERDICT.md`: token-verification group, the already-ported `/auth/*` password-reset group (`account_tokens.rs:929/:945/:949/:982`, helpers private), the config-gated sign-up group, the SSO/email group; 13 DIFF rows / 21 of 34 matched in `public-roots-postfix.json` |
| `getLoginTokenFromCredentials` answers `WORKSPACE_NOT_FOUND` where the reference answers `USER_NOT_FOUND` | OPEN, needs a decision | upstream calls `workspaceDomainsService.getWorkspaceByOriginOrDefaultWorkspace(origin)` (`twenty-v2.61.0 .../auth/auth.resolver.ts:292-294`) so an unknown `*.localhost` origin still resolves to the default workspace and reaches the credential check; the port fails at the workspace step. Same finding, independently measured, at `auth-roots-227/md-error-lane/PUBLIC-ROOTS.md:48` |
| `emailPasswordResetLink` stub matches the probe but skips the reset email | OPEN | the probe selects `__typename` only, so a match here is not parity |
| `from_auth_error` has no `SIGNUP_DISABLED` arm | OPEN, not this lane's file | `metadata/api.rs:81-88` vs upstream `auth.exception.ts:104-125` (403 → `FORBIDDEN`) — handoff row |

## `/metadata` commandMenuItems as a validated root (meta-converge, 2026-12-03)

Artefacts: `rust/parity/meta-converge/cmd-menu-233/` (`COMMAND-MENU-VALIDATION.md`,
`probe-command-menu.py`, `compare-sides.py`, `ref-command-menu.*`, `port-command-menu-before.*`,
`port-command-menu-after.*`, `compare.txt`). Flip: `rust/parity/meta-converge/flip-cmd-menu.sh`
(log `/tmp/mc-cmd-flip.log`, module legs `/tmp/mc-cmd-leg.log`, before-state leg
`/tmp/mc-233-leg-a.log`).

| row | status | evidence |
| --- | --- | --- |
| the reference contract for the root | CLOSED, two-sided, live | `[CommandMenuItem!]!` with **no** accepted arguments: `NO_SELECTION` publishes the full type text, `PAGING_ARG`/`FILTER_ARG`/`UNKNOWN_ARG` publish `Unknown argument "x" on field "Query.commandMenuItems".` (`ref-command-menu.txt`) |
| the front-app document passes `selection::validate` | CLOSED | `selection.rs:12768` asserts an empty error list and `!coerce` for the document main emits at `front-app/src/records.rs:62-64` (`query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields __typename } }`) |
| the root is validated at the wire | CLOSED | `selection.rs:4013` `ROOT_FIELDS`, `:4649` `ROOT_TYPE_TEXTS`, `:5228` `ARG_SPECS` (the `navigationMenuItems` idiom at `:4012/:4647/:5227`); pin flipped at `:12764`; 16 documents `matched_before=6 matched_after=16` (`compare.txt`), port-side rows captured live on `:3051` |
| each table entry independently load-bearing | CLOSED | `f-a-root-fields` red 101 at `selection.rs:12788` `left: []`; `f-b-root-type-texts` red 101 at `:14772` `left: []`; `f-c-arg-specs` red 101 at `:12796` with only the two `Cannot query field` messages; restored green `5 passed`, `RESTORED_DIFF_LINES=0` |
| the legacy connection caller now fails the way the reference fails it | CLOSED at the contract level, OPEN as a caller | before: `DATA {edges,totalCount}` and, for `paging:{first:100000}`, a port-only `BAD_USER_INPUT "Requested page size of 100000 exceeds the maximum size of 500"`; after: the reference's four messages in order. The stale caller `front-app/src/records.rs:62` on this branch is not this lane's file — main already emits the flat document, which is the one pinned above |
| `handlers.rs:3373 wants_connection` for this root | OPEN | unreachable from `/metadata` once the connection document is rejected before dispatch; whether the REST facade still needs it (`menus.rs:645` uses the same helper) is unmeasured — the reference answers 400 `{error,messages,statusCode}` for `/rest/metadata/commandMenuItems` |
| the DATA rows carry the reference's values | OPEN — fixture, not validator | the reference returns one `CommandMenuItem`, this workspace returns `list[0]`, so no projected field value is pinned either side |
| harness coverage of a caller regression on a validated root | OPEN — `metadata/api/test_support.rs:160 run()` goes parse → select → dispatch and never calls `selection::validate`, so the suite only sees this class of divergence through `selection.rs`'s own `probe()`/`messages()` helpers | converting `run()` needs a full `metadata::api` leg afterwards; not attempted in this slice |
| task #233 (a `commandMenuItems` root on the CORE plane) | WITHDRAWN, not implemented | `commandMenuItems` is absent from the vendored core-plane documents (`twenty-v2.61.0/packages/twenty-front/src/generated/schema.ts`, `generated/graphql.ts`) and present only in `generated-metadata/*`; upstream's query `findManyCommandMenuItems.ts:7` is argless and metadata-plane. Landing it would have published a root the reference does not have |
| task #136 (`__typename` beside a root field) | CLOSED on this tree, both levels | response level: 8/8 two-sided identical (`typename-beside-root-136-2026-12-03.md`, capture `reference-captures-2026-12-03/mc-136-typename-two-sided.json`); validator level: the front-app's exact document passes `selection::validate` (`selection.rs:12768`), because `validate_selection` (`selection.rs:11915`) skips `TYPENAME` siblings — the Subscription-gated `introspection_errors` branch (`selection.rs:12494`/`:12497`) is not the mechanism, and the leaf rule was not loosened |
| a document that OMITS the non-null `inviteHash` | OPEN — `locations` only | measured two-sided in `auth-roots-227/missing-arg-two-sided.txt`: same message and `GRAPHQL_VALIDATION_FAILED` on both sides, but the reference publishes a top-level `locations` array and the port does not. Both roots are validated roots (`selection.rs:4105`/`:5702`, `:4164`/`:5827`), so validation precedes dispatch — the `ok_or_else("inviteHash should not be empty")` branch at `handlers.rs:1819-1822` is unreachable through `/metadata` and stays defensive-only. The error-contract lane added `locations` to the core plane only |

## #267 — `/metadata` introspection for a token holder (meta-converge, 2026-12-03)

Artefact: `rust/parity/workflow-wake/wait-contract-2026-12-03.json` (7 legs, two-sided). Decision
row added by the lane the introspection refusal blocks; measured before any code move.

| row | status | evidence |
| --- | --- | --- |
| decision: `/metadata` should answer introspection for a token holder like the reference | OPEN — two-stage landing recorded, not yet implemented | the refusal fires unconditionally in `introspection_errors` (`metadata/api/selection.rs:12494`, push at `:12526`) while the handler branches on credential only to hide suggestions (`metadata/api.rs:264-266`), never to answer; both `has_bearer_token` (`api.rs:222`) and `authenticated` (`:221`) are already in scope at the call site |
| the credential-LESS refusal already matches the reference | CLOSED | pins `selection.rs:15396` (`__schema`) and `:15408` (`__type`) answer the reference's `GraphQL introspection has been disabled, but the requested query contained the field "…".`; the reference sends the same message without a credential (UI_PARITY.md:6368) |
| the reference ANSWERS for a token holder | CLOSED, measured | `__schema { types { kind name } }` on `/metadata` = 40,226 B, 730 entries (722 named: OBJECT 378 / INPUT_OBJECT 225 / ENUM 112 / SCALAR 12 / UNION 3); `__type(name:"WorkflowActionType") { kind name enumValues { name } }` = 643 B with the full value list (`wait-contract-2026-12-03.json` reference side) |
| stage 1: answer `__type` for a token holder from the existing tables | OPEN — lane's next implementation slice | the enum VALUES already live in the port's tables (`selection.rs:8683` `WorkflowActionType`); unblocks the 643 B `workflow-action-type-enum` leg; until the registry below lands, `__schema` keeps the token-holder refusal and the leg stays DIFF — recorded, not hidden |
| stage 2: the `__schema.types` registry | OPEN — bigger, separable | 632/722 reference names appear in `selection.rs`; 90 missing (Billing*, SSO*, ClientConfig*, Marketplace*, Usage*, AuthProviders, Support, Sentry, Captcha, ApiConfig families) — measured by string scan of the reference's 722 names against the file; ordering of the reference answer (insertion-order of upstream's schema map, starts `Links, String, SecondaryLink, …`) is not reproduced by any port table; unblocks the 40,226 B `wake-up-surface` leg |
| the two CORE-plane DIFF legs are scoreable now and NOT this lane's file | OPEN — handoff rows | `core-wake-up-surface` (`__schema` on `/graphql`): port 629 entries vs reference 664; port-only 21 including the meta-field names `queryType/mutationType/subscriptionType/types/directives` leaked into the type list plus `Date/RawJson/User/UserWorkspace/Search*/ObjectRecordFilterInput/RecordPermissions*`; reference-only ~56 (Filter inputs, `Boolean/Float/Int/ID`, `Cursor/ConnectionCursor`, `ActorFilterInput`…); order differs. `workflow-run-shape` (`__type(name:"WorkflowRun")` on `/graphql`): the only delta is `status` — port `String` scalar vs reference `NON_NULL → ENUM WorkflowRunStatusEnum` (18 fields, no other name or type diff). Both are `query/entry/**` |
| wake-contract scoring impact | 3 MATCH / 2 DIFF blocked / 2 DIFF scoreable | `wake-up-type-on-core` 26/26 B, `workflow-run-read` 41/41 B, `workflow-run-status-enum` 241/241 B match byte-for-byte; `wake-up-surface` (509 B errors vs 40,226 B data) and `workflow-action-type-enum` (512 B errors vs 643 B data) are the refusal-blocked pair |

## #155 — the `ARG_DEFAULTS` table pin (meta-converge, 2026-12-04)

Artefacts: `rust/parity/arg-defaults-155-2026-12-04/` — `arg-defaults-155-2026-12-04.md` (the
verification), `FLIP-MARKERS.txt` (raw markers), `flip-155-arg-defaults.sh` + `corrupt.py`.

| row | status | evidence |
| --- | --- | --- |
| #155: pin the table so a bad entry cannot disable itself silently | LANDED on this branch | `every_argument_default_parses_and_agrees_with_its_declared_type` (`metadata/api/selection.rs:13459`) — unique root, unique argument key, JSON parses, `argument_default` answers the same value, parsed kind agrees with the declared `ArgSpec` type, non-empty census. Base leg `PRE_GREEN_RC=0`, flips f1-f5 each `FLIP_RED_RC=101` with a named `... FAILED` line and `RESTORED_DIFF_LINES=0`, per-flip `FLIP_GREEN_RC=0`, `FINAL_GREEN_RC=0` over the four default pins, `FLIP_DONE=2026-12-04T00:54:46Z` |
| what main `90cabc50` already pinned | recorded so the row is not re-derived | `every_declared_default_names_a_tabled_argument` :13400 checks names only; `declared_argument_defaults_are_the_values_the_reference_omits` :13419 enumerates 10 of the 17 entries by hand; `defaulted_arguments_stay_omittable_and_still_type_check` :13459 runs four hard-coded documents and never reads the table. Nothing on main notices a repeated root row, a repeated argument key, or a default of the wrong JSON kind |
| why a bad entry was silent rather than loud | measured | `arg_default_text` :11687 resolves with `.find()` (first match wins) and `argument_default` :11698 ends in `.ok()`, while the required-argument waivers :12561 and :12591 test **text presence** — so an unparseable entry still waives `argument … is required, but it was not provided.` and then answers no value |
| `feature/deprecation-2` also carries a #155 pin | OPEN — coordinate the fold | `every_argument_default_literal_parses_to_the_value_the_table_ships` (`32dafc89:13440`) is not on main (one table loop at :13401 vs two at :13422/:13444). It covers the parse and lookup legs plus a `checked >= 17` census but not the duplicate/kind legs, and the pin here is its superset — take one, not both, or the file ends with two loops over the same table |
| do the table's VALUES match the reference | OPEN — blocked | needs the live `/metadata` leg on `127.0.0.1:3001`, down at 00:34:53Z (`/healthz` http=000, curl rc=7); the pin only proves the table is self-consistent with `ARG_SPECS` |

## #26 — the frontend metadata-query inventory pin (meta-converge, 2026-12-04)

Artefacts: `rust/parity/front-queries-26-2026-12-04/` — `FRONTEND-QUERIES-PIN-2026-12-04.md` (the
verification), `frontend-metadata-queries.py` (generator), `frontend-metadata-queries.json` (the
corpus, md5 `e09c88981091193bb165bc87ffc502a2`), `corrupt.py`, `flip-26-front-queries.sh`,
`out/` (raw flip logs).

| row | status | evidence |
| --- | --- | --- |
| #26: pin every metadata-plane document the frontend ships, one batch, break/restore proven | LANDED on this branch | `every_metadata_query_the_frontend_emits_meets_the_selection_validator` (`metadata/api/selection.rs:17453`) — 42-root identity :17514, `rows.len() == 50` :17516, piece-identity against the frontend source :17542, selection-clean per document :17592, `getRoles`-only bypass :17611, 12-row subfield residual :17636. `PRE_GREEN_RC=0`; f1 `ROOT_FIELDS` `==`→`!=` (`:13139`) RED 101 at :17604 / GREEN 0; f2 unknown-field push `!fields.contains`→`fields.contains` (`:12194`) RED 101 at :17589 / GREEN 0; f3 corpus root rename RED 101 at :17512 / GREEN 0; f4 corpus endpoint relabel RED 101 at :17516 / GREEN 0; f5 corpus piece suffix RED 101 at :17542 / GREEN 0; every `RESTORED_DIFF_LINES=0`, `CORRECTED_RED_LEG_COMPILE_ERRORS=0`, `FINAL_GREEN_RC=0`, `FMT_CHECK_RC=0`, `CLIPPY_RC=0` with 0 warning lines, `FLIP_DONE=2026-12-04T03:18:59Z` |
| row count vs `feature/md-error-envelope`'s 50 | stated, measured | 50 — the regenerated corpus is byte-identical to that branch's committed artifact (same md5), 62 constants scanned, 42 distinct metadata roots, 3 unattributed |
| why the pin is not just a green count | measured | the control leg invents a subfield inside each root selection and requires exactly one message naming it; `bogus_field_probe` (`:17431`) returns `None` rather than building a second root, because `select_operation` panics on `Operation "mutation" has more than one root field.` (caught in `out/mc26-measure.log`) |
| seven roots whose invented subfield the validator never reports | OPEN, pinned as a residual list | none of them has a row in `const ROOT_FIELDS` (`:4006`-`:4578`), so the `ROOT_FIELDS.iter().find` guard at `:13204` skips `validate_selection` entirely; `createValidationRule`/`updateValidationRule`/`deleteValidationRule` additionally declare return type `ValidationRule` with no `TYPE_REGISTRY` entry, so they would still hit the silent `else { return; }` at `:12178`. Fixing the coverage is a separate change: the residual assert turns RED the moment it improves |
| `getRoles` bypasses `validate` | OPEN, pinned | already the aggregate row md-error carried; the router never sends that root through the selection layer |
| `feature/md-error-envelope` carries the same two function names | FOLD CONFLICT — resolve by taking this branch | its `selection.rs:16074` `front_metadata_inventory` and `:16105` the same pin name fold onto this file as duplicate symbols; this copy is the superset (piece-identity leg, control leg, `getRoles` aggregate, residual list) |
| merge state | measured on the merged tree | main `c315292a` merged as `7726c2b1`, zero conflicts; `selection.rs` 17,639 lines; `every_argument_default_parses_and_agrees_with_its_declared_type` :13481, `a_union_member_publishes_its_deprecated_field_on_the_type_answer` :16659, this pin :17453 — each present exactly once, `grep` for duplicate `fn` names in the file returns nothing |
| #155's earlier "also on deprecation-2, take one" row above | corrected by measurement | deprecation-2 folded into batch Y without a collision: the two pins use different function names in the same file, and the coordinator's `cargo clippy -j 2 --workspace --all-targets -- -D warnings` read rc=0 on the folded tree |

## #160 residual 1 — the searchVector GIN seed (meta-converge, 2026-12-04)

Artefacts: `rust/parity/search-vector-gin-160-2026-12-04/` — `SEARCH-VECTOR-GIN-PIN-2026-12-04.md`,
`FLIP-MARKERS.txt`, `corrupt.py`, `flip-160-search-vector-gin.sh`. Product code:
`rust/crates/server/src/metadata/api/service.rs` +311, the only `.rs` this change touches.

| row | status | evidence |
| --- | --- | --- |
| #160 residual 1: a custom object create gains the reference's `searchVector` GIN index | LANDED on this branch in `e130a309` | builder `service.rs:1099`, uid fn `:361`, `INDEX_NAMESPACE` `:63`, third push `:2793`-`:2805` inside `seed_search_field_metadata` (`:2675`) with a per-object dedupe set `:2697`. Pins `:3335` (name pair), `:3361` (uid key), `:3386` (seeded action shape), `:3471` (id-labelled object seeds none); db leg `:6544` counts `core."indexMetadata"` at exactly one row `:6664`, asserts the name `:6678`, the type `:6682`, `pg_indexes.indexdef` containing `USING gin` `:6707`, and `remaining_indexes == 0` after `deleteOneObject` `:6752`. `PRE_GREEN_RC=0` (8 tests, both db legs `ok`), f1 drop-push / f2 `Gin→Btree` / f3 column literal / f4 namespace / f5 uid key order all `FLIP_RED_RC=101` with `RED_LEG_COMPILE_ERRORS=0`, every `RESTORED_DIFF_LINES=0`, `FINAL_GREEN_RC=0`, `FMT_CHECK_RC=0`, `CLIPPY_RC=0` with 0 warning lines, `FLIP_DONE=2026-12-04T03:47:28Z` |
| do the `db_tests` legs actually run | measured, not inferred | f1 takes the create gate down inside both db legs with the runner's own `createOneObject failed: {"message":"index action is missing its flat entity","extensions":{"code":"APPLICATION_INSTALLATION_FAILED"}}` at `:6783`/`:6568` — an env-gated early return cannot panic. Post-suite census of `nudge_mc160_flip`: `WORKSPACES=24`, `INDEXMETA_ROWS=13`, and `pg_indexes` carries `workspace_coq7ll0szgi8vrjb6oy0icvr4.IDX_50b86c7c7f9476ac406e9fcc425` |
| the index name is two-sided | measured | `IDX_dc40dda0466bb954260f5380eba` (reference `probe` object, read-only capture in `rust/parity/core-workflows/search-vector-seeding-2026-12-03.md`) reproduces from `generate_object_deterministic_index_name(nameSingular, app_uid, ["searchVector"], false, None)`, i.e. the digest input is the derived table name, not `targetTableName` |
| the index uid is NOT two-sided | OPEN, blocked on the reference | `:3001` reads `http 000` / `curl rc 7`, no listener, docker socket `rc 28`. `the_search_vector_index_identifier_is_keyed_by_object_and_generated_name` pins port-side digest equality against upstream `get-index-universal-identifier.util.ts` + `compute-deterministic-uuid.util.ts` only — a source-equality pin with red/green proof, not a wire match |
| residual 2 (extra outbox event per custom create) | still OPEN, and this change widens it | the seeder now adds a third action to the same batch, so the port side gains one more `indexMetadata:created`; closing the row needs a reference event-set capture, which requires writing to the reference — out of bounds |
| residual 3 (label-identifier moves on update) | untouched | `seed_search_field_metadata` is still called from the create normaliser only and skips non-`Create` actions |

## #304a — the union member list behind `__Type.possibleTypes` (meta-converge, 2026-12-04)

Artefacts: `rust/parity/possible-types-304a-2026-12-04/` (`POSSIBLE-TYPES-304A-2026-12-04.md`,
`FLIP-MARKERS.txt`, `corrupt.py`, `flip-304a-possible-types.sh`). Coordinator split: `#304a` here,
`#304b` (the answering arm) to `core-introspection` after this lands on main.

| row | status | evidence |
| --- | --- | --- |
| #304a: publish the member list the registry already knows | LANDED on this branch in `5aecb0e2` | `pub fn union_member_types` `selection.rs:11555` resolving off `UNION_REGISTRY` (`:2621`) through `union_members` (`:11538`); pin `a_declared_union_answers_its_member_names_and_an_unknown_type_answers_nothing` `:17648` — goldens `:17649`/`:17657`, `WidgetConfiguration` 29/first/last `:17667`-`:17674`, negatives `Person` `:17676` and `BarChartConfiguration` `:17681`, registry walk summing to 34 `:17688`-`:17698`. `PRE_GREEN_RC=0`; f1 `None` / f2 fixed-union / f3 dropped member / f4 `Some([])` for a non-union / f5 `.rev()` all `FLIP_RED_RC=101` with `RED_LEG_COMPILE_ERRORS=0`; every `RESTORED_DIFF_LINES=0`; `FINAL_GREEN_RC=0`; `FMT_CHECK_RC=0`; `cargo clippy -j 2 --workspace --all-targets -- -D warnings` rc 0, 0 error, 0 warning lines; module leg `META_RC=0` prints **359** passed against 358 before the pin, `FLIP_DONE=2026-12-04T04:00:48Z` |
| why the signature is `Option<Vec<&'static str>>` and not the borrowed slice proposed in the routing note | stated | `UnionMember = (&'static str, &'static [UnionField])`, so member names are interleaved with each member's field list — no contiguous `&'static [&'static str]` exists to borrow |
| the port's `/metadata` wire answer | OPEN, not this lane | `"possibleTypes" => Value::Null` at `query/entry/graphql.rs:5617`, inside the arm loop at `:5598`/`:5600` over `spec`; schema side declares it at `:4297`, my registry row is `selection.rs:12677`. Handoff shape in `POSSIBLE-TYPES-304A-2026-12-04.md` |
| what Twenty answers for `possibleTypes` | OPEN, blocked on the reference | `:3001` reads `http 000` / `curl rc 7`, no listener, docker socket `rc 28`; no two-sided claim made or possible from this branch |
| interfaces' `possibleTypes` (implementors) | OPEN by construction | the port has no interface registry, so the fn covers unions only and the non-union `None` is the current answer rather than a finished contract |

## #310 metadata half — `RichTextBody` and `IndexFilter` declared (meta-converge, 2026-12-04)

Artefacts: `rust/parity/type-absent-310-2026-12-04/` — `TYPE-ABSENT-310-METADATA-2026-12-04.md`,
`FLIP-MARKERS.txt`, `MEASURE-MARKERS.txt`, `PORT-LEG-MARKERS.txt`, `corrupt.py`,
`flip-310-type-absent.sh`, `probe-type-contract.py`, `port-type-leg.sh`, `diff-types.py`,
`reference-metadata.txt`, `reference-metadata-default-view.txt`, `reference-core-control.txt`,
`port-metadata.txt`, `port-metadata-default-view.txt`, `TYPE-DIFFS.txt`. Product code:
`rust/crates/server/src/metadata/api/selection.rs` only (+122/−1, 17,703 → 17,824).

| row | status | evidence |
| --- | --- | --- |
| `type-absent:RichTextBody` + `type-absent:IndexFilter` (metadata plane) | CLOSED by measurement on `485309d3` | `totals.byKind["deprecation-unmeasurable"]` 4 → **2**, `rows=` 69 → **67**, `groups` 53 → 52, `gaps` 6 → 4, `totals.byFamily` loses `metadata/deprecation` entirely and keeps `core/deprecation: 2` (`type-absent:RichText`, `type-absent:RichTextFilterInput` — core lane). All eight other kinds identical to the baseline, so the −2 is exactly these two markers |
| the two members moved from skipped to scored | measured, not inferred | per-class summary at `api-surface-diff.py:4450`-`4456` reads `metadata deprecation: field 0/30 (30 row(s)) … inputField 0/8 (8 row(s)) (+0 unmeasurable marker row(s), 0 naming a type no other leg filed)` against the baseline's `field 0/30 (29 …) inputField 0/8 (7 …) (+2 …, 2 …)` in `rust/parity/backend/measure-ledger-2026-12-04-e7ec2eb7.log:46` — 30 of 30 fields and 8 of 8 input fields now compared, still zero divergence rows |
| the dispatched shape was a default-view probe | corrected before implementing | the brief said `RichTextBody = markdown, tiptap` and `IndexFilter = and, or, id` with no deprecated member. Live `__type` with `includeDeprecated: true` (`reference-metadata.txt`) gives `blocknote String DEPRECATED("Use markdown or tiptap instead. …")` and `isCustom BooleanFieldComparison DEPRECATED("Derived from applicationId and removed in 2.54: …")`; `reference-metadata-default-view.txt` reproduces the briefed lists, and main's own tracked capture already listed both rows (`reference-live-2026-12-03.json:125`-`127`, `:227`-`230`). Declaring the briefed shape would have left both markers alive |
| declarations | LANDED | `TYPE_REGISTRY:513`, `SCALAR_FIELD_TYPES:3610`-`:3612`, `FIELD_DEPRECATIONS:7849`, `INPUT_TYPES` `IndexFilter` block `:9217`-`:9235`, `INPUT_FIELD_DEPRECATIONS:7889`-`:7893`. `isCustom` is `BooleanFieldComparison` (not `Boolean`) and reuses the `I:`-prefixed convention of `FieldFilter.isActive` (`:9185`-`:9190`); `and`/`or` already self-referenced `[IndexFilter!]` |
| pin | `the_type_answer_publishes_the_rich_text_body_and_index_filter_contracts` `selection.rs:16725` | whole-array equality on both the default and the `includeDeprecated` views (order + flags + literal reasons), the ordered `name:type_ref` projection of `input_fields("IndexFilter")`, `scalar_field_type` per member, and `__type(name:"RichText")` → `Value::Null` so the fix cannot merge the two planes' names |
| flip proof | 7 labels, all biting | every `FLIP_RED_RC=101` with `RED_LEG_COMPILE_ERRORS=0` and one FAILED test, every `RESTORED_DIFF_LINES=0`, every `FLIP_GREEN_RC=0`, `PRE_GREEN_RC=0`, `FINAL_GREEN_RC=0`, module leg **360 passed / 0 failed** before and after, `FMT_CHECK_RC=0`, `CLIPPY_RC=0` with 0 warning lines, `FLIP_DONE=2026-12-04T07:47:34Z`. Restores from a saved copy, not `git checkout`, because the declarations under test were themselves uncommitted at that point |
| existing literal moved: `assert_eq!(paired, 48)` → 50 | measured, and the guard still binds | the verbatim-capture test went red with `left: 50 / right: 48` at `:16980` while its `mismatched` assertion stayed green — two more reference rows now name a declared member and both reasons match the capture verbatim. The sibling equality at `:16981`-`16988` (registries carry no member the reference does not deprecate) still compares the same total |
| wire parity of the type references | OPEN, recorded not claimed | the port's `/metadata` cannot answer `__Field.type` / `__InputValue.type`: `member_answer` (`:13058`-`13088`) handles `name`, `isDeprecated`, `deprecationReason`, `args` and its catch-all at `:13081` returns `Null`, while `META_TYPES` declares `ofType` (`:12696`) as a legal selection. `TYPE-DIFFS.txt` therefore differs only in that column; the refs are pinned at the registry the differ reads |
| `RichTextBody` reachability | note, not a row | no port root or field returns the type, so it is reachable through `__type(name:)` only; no differ leg scores reachability on this plane, which is why the marker still clears |
| `:3001` availability | UNBLOCKED | `healthz=200` and `/metadata=200` over a live listener (checked while this block ran, not timestamped), so the previously reference-blocked two-sided legs (#27 anonymous-auth, #230a/b, #283, #297, #160 uid, #304 wire semantics) are measurable again |
