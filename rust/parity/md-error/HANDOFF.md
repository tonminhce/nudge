# md-error lane — handoffs and measured residuals

Scope of the lane: the 16 `metadata/error` rows listed in `rust/parity/md-error/errrows.txt`, with the ledger slice they came from in `rust/parity/md-error/mderr-rows.txt`, plus the
union leaf/un-root rows they hang on. Files the lane may edit are
`metadata/api/page_layouts.rs`, `metadata/api/errors.rs`, `metadata/api/selection.rs`. Everything
below either needs a file another lane owns, or is a divergence this lane measured but did not
change; each item names the evidence and the exact line to start from.

## H1 — the differ's error-anchor self-check now points at literals this lane removed

`rust/tools/api-surface-diff.py:2358-2369` builds a `not_found` fixture whose anchor assertions
require whole-literal hits inside `INDEX_FILES`:

- `"subCode": "PAGE_LAYOUT_WIDGET_NOT_FOUND"` — after this lane the literal survives only in
  `rust/crates/server/src/rest_metadata/mod.rs:1527` and
  `rust/crates/server/src/rest_metadata/entities.rs:665`, and `INDEX_FILES`
  (`api-surface-diff.py:1472-1475`) globs `metadata/api/*.rs`, `metadata/*.rs`, `query/**`, `auth/*`,
  `routes/*`, `standard_objects/*`, `permissions/*` — `rest_metadata` is not in that list.
- `"message": "Page layout widget not found"` — the message is now
  `format!("Page layout widget with ID \"{}\" not found", …)` at
  `rust/crates/server/src/metadata/api/page_layouts.rs:219-222`, so no source line contains the old
  exact literal.

`value_line()` (`api-surface-diff.py`, the `valueLines` cache) returns `None` for both, so
`error_field_anchor("subCode"/"message"/"extensionKeys", not_found, "metadata")` falls back to the
shared envelope anchor and the self-check appends
`%s of a constructed error cites the shared envelope writer …`, which makes the differ refuse the
run. The fixture needs the new envelope: code `NOT_FOUND`, no `subCode`, keys
`["code","userFriendlyMessage"]`, `userFriendlyMessage: "An error occurred."`, and a message literal
that exists in a tabled file. Owner: the differ lane (`api-surface-diff.py` is outside this lane).

Reproduce: `python3 rust/tools/api-surface-diff.py --self-check-only` (or any full run) on this
branch and read the `failures` block.

## H2 — `getPageLayout` / `getPageLayoutTab` still answer the wrong not-found envelope

Measured live on the read-only reference on 2026-12-03 with
`rust/parity/md-error/probe-malformed.py /tmp/ref-token-creds.json`, output
`rust/parity/md-error/reference-malformed-id.json` + `_malformed.txt`:

| probe | reference answer |
| --- | --- |
| `getPageLayoutTab(id:"not-a-uuid"){ id }` | `NOT_FOUND`, `Page layout tab with ID "not-a-uuid" not found`, keys `code,userFriendlyMessage`, friendly `An error occurred.`, `data: null` |
| `getPageLayout(id:"not-a-uuid"){ id }` | `NOT_FOUND`, `Page layout with ID "not-a-uuid" not found`, keys `code,userFriendlyMessage`, friendly `An error occurred.`, `data` present |

The port instead answers `invalid_input("id must be a valid UUID")` for a non-UUID id
(`page_layouts.rs:189-194`, called at `:476`, `:499`, `:731`, `:757`, `:812`, `:865`, `:1195`) and,
when the id parses but the row is absent,
`layout_not_found` / `tab_not_found` (`page_layouts.rs:200-215`) emit a flat message plus a
`subCode`. Upstream gives both roots the same treatment the widget now has:
`page-layout.exception.ts:53` and `page-layout-tab.exception.ts:53` build
`` `Page layout with ID "${value}" not found` `` /
`` `Page layout tab with ID "${value}" not found` ``, and
`page-layout-graphql-api-exception-handler.util.ts:30` and `:45` rethrow them as
`new NotFoundError(error.message)`; the string branch of `BaseGraphQLError`
(`graphql-errors.util.ts:87`) sets `extensions = { ...extensions, code }`, so no `subCode` survives.

Two things this lane did not resolve and a fixer must:
1. `getPageLayout` returns `data` alongside the error while `getPageLayoutTab` returns `data: null`
   — the difference lives in the resolver/writer, not in the helper, and needs its own capture.
2. The `id` arguments are declared `String!` by the port
   (`selection.rs:5236`, `:5270`, `:5298` for the widget roots), so a UUID-shaped parse gate contradicts
   the port's own argument contract for the layout/tab roots too.

## H3 — the `INVALID_*` widget/tab/layout envelopes carry a subCode upstream never sends

`page_layouts.rs:196-198` (`invalid_input`) and `:247-251` (`invalid_widget_data`) attach
`subCode`; the existing pin is `page_layouts.rs:1450`
(`assert_eq!(error.extensions["subCode"], "INVALID_PAGE_LAYOUT_WIDGET_DATA", …)`). Upstream maps
those codes through `UserInputError(error.message, { userFriendlyMessage: error.userFriendlyMessage })`
(`page-layout-graphql-api-exception-handler.util.ts:33-35`, `:47-49`, `:61-63`), and only the
CustomException-object branch of `BaseGraphQLError` (`graphql-errors.util.ts:69-70`) writes
`subCode`, so a string-message `UserInputError` yields keys `code,userFriendlyMessage` and keeps the
exception's own friendly text (`page-layout-widget.exception.ts:26-29`), not
`An error occurred.`.

This lane left it alone because it cannot be proven two-sided: every message in that family surfaces
only from `createPageLayoutWidget` / `updatePageLayoutWidget` / `destroyPageLayoutWidget`, and the
reference is read-only for this migration, so no capture exists for it. Closing it needs a writable
fixture and a decision on the pin at `:1450`.

## H4 — the front app's command-menu query shape collides with the now-validated root

Two-sided capture of the same 16 queries on both sides
(`rust/parity/md-error/compare.py` over `reference-readonly.json` and `port-after.json`, output
`_twosided.txt`): 13 labels agree field-for-field, 3 do not, and all three are the argument shape of
this root:

| label | reference | port after this lane | port before this lane |
| --- | --- | --- | --- |
| `command-menu-edges` | `Unknown argument "paging" on field "Query.commandMenuItems".` | `Cannot query field "edges" on type "CommandMenuItem".` | accepted, returned data |
| `command-menu-inline-fragment` | same `Unknown argument "paging" …` | accepted, returned data | accepted, returned data |
| `command-menu-args` (`commandMenuItem(id:"00000000-4000-8000-…")`) | accepted, returned data | `NOT_FOUND` + `subCode: COMMAND_MENU_ITEM_NOT_FOUND` | same |

Both sides now reject the connection-shaped query, but with different text, and the port used to
accept it — so this root's caller must move rather than the validator being relaxed. Upstream never
sends a root-level `commandMenuItems` query: it reads the items as an `Application` field,
`Application.commandMenuItems: [CommandMenuItem!]!`
(`packages/twenty-front/src/generated-metadata/graphql.ts:423`, `:425`, `:446`), which is the shape
this lane's existing nested tests already validate
(`selection.rs:15888-15945`, `findManyApplications{ commandMenuItems{ payload … } }`).

Candidate fixes, all outside this lane's files:
1. `rust/crates/front-app/src/records.rs:62` and the request at `:251-256`
   (`RequestOptions::new(Endpoint::Metadata)`) — load the items through the application-content
   read instead of the root, which is what the reference does.
2. Or table the port-only root for the shapes the app uses: `ARG_SPECS ("commandMenuItems", …)`
   plus a `CommandMenuItemConnection` return type in `ROOT_FIELDS`/`TYPE_REGISTRY`. This keeps a
   divergence from the reference metadata plane and re-opens the
   `union-unknown-type-condition:CommandMenuItemPayload` and
   `union-real-member-condition:CommandMenuItemPayload` rows, because the differ probes
   `commandMenuItems{ payload … }` directly
   (`api-surface-diff.py:1148`, `metadata_union_cases` at `:3510-3520`).
3. The singular `commandMenuItem` root needs its own measurement before anyone changes it: the
   reference answers data, the port answers `NOT_FOUND` with a subCode
   (`metadata/api/handlers.rs`, not owned here).

In-repo callers that still send the connection shape, none of which reaches `validate()` because
`test_support::run` dispatches directly (`metadata/api/test_support.rs:160`), so the harness stays
green while the live server would reject them:
`rust/crates/server/src/metadata/api/service.rs:5474`, `:5565`, `:5610`, `:5703`, `:5737`, `:5757`,
`:5782`, `:5830`, `:5850`, `:5896`, `:5920`,
`rust/crates/server/src/metadata/api/collections.rs:1446`,
`rust/crates/server/src/metadata/api.rs:1025` (routing assertion only,
`metadata/api.rs:1048-1049`).

`validate_arguments` returns early for a root with no `ARG_SPECS` entry
(`selection.rs:12240-12246`), and the `Unknown argument` wording comes from `:12256`, which is why
the port reports the field error instead of the argument error.


## H5 — `union-leaf` rows for the other flattened unions

`selection.rs` now carries `("PageLayoutWidget","position","PageLayoutWidgetPosition")` (added next
to the `configuration` triple at `:3033-3034`), which is the triple the differ's pinned-pairs leg
looks for (`api-surface-diff.py:2864-2905`, `union_leaf_verdict` at `:1125-1136`). Any union that
still shows `union-field-without-leaf-pin` needs the same one-line triple for its owner field; the
member-selection behaviour itself already routes through `UNION_REGISTRY`
(`selection.rs:2620+`). `PageLayoutWidget.gridPosition` → `GridPosition` is not such a case: the
reference does not declare `GridPosition` as a union (`reference-introspection.json`).


## H6 — #246 release proof, and the correction to H4's first candidate fix

Measured 2026-12-03, full evidence in `rust/parity/md-error/FRONT-QUERY-ACCEPTANCE.md`.

H4 candidate fix 1 is wrong as written. The reference does serve a root-level `commandMenuItems` on
`/metadata`: anonymous probes of the argless list document answered `Missing authentication token` on
`:3001` (it passed validation, so the root exists) while `findManyApplications` is not a root on
either plane. H4 candidate fix 2's `CommandMenuItemConnection` half is also wrong: the reference
answers a list (`rust/parity/ui/reference-command-menu-items.json`, `payload-type` →
`shape "list"`), and upstream declares `@Query(() => [CommandMenuItemDTO])` with no GraphQL args
(`command-menu-item.resolver.ts:142-149`).

The caller moved instead, which is what this handoff needs from the cmd-menu lane (#233):
`feature/cmd-menu-callers` `47d5a228` rewrites `rust/crates/front-app/src/records.rs:63-71` as the
argless list root plus a named `CommandMenuItemFields` fragment, and that document is accepted by
both sides (`Missing authentication token`, no selection error; bogus field rejected identically). It
is pinned in this lane by `the_command_menu_read_the_cmd_menu_lane_sends_validates`
(`metadata/api/selection.rs:16182`), and every other metadata-plane document the frontend emits is
pinned by `every_metadata_query_the_frontend_emits_meets_the_selection_validator`
(`metadata/api/selection.rs:16066`), which reads
`rust/parity/md-error/frontend-metadata-queries.json` (40 rows, 33 roots) and calls
`selection::validate` directly rather than through `test_support::run` (`metadata/api/test_support.rs:160`).
So #233 owns no part of the merge condition any more; it only has to land its own branch for the
frontend to stop sending the rejected shape.

Two rows this lane measured and did not take:

1. **argument arity on `commandMenuItems`.** The port accepts `paging`/`filter` where the reference
   emits `Unknown argument "paging" on field "Query.commandMenuItems".` and the same for `filter`
   (`validate_arguments` returns early for a root with no `ARG_SPECS` entry, `selection.rs:12240-12246`;
   wording from `:12256`). One line closes it — `("commandMenuItems", &[]),` beside the other zero-arg
   metadata roots (`selection.rs:5221-5227`). It was left off because it changes a contract a live
   caller uses: the service-layer command-menu tests drive the root through `run_query`
   (`metadata/api/service.rs:5474`, `:5565`, `:5610`, `:5703`, `:5757`, `:5830`, `:5896`), which never
   reaches `selection::validate`, so a red gate would not catch a caller that still sends the
   arguments, and the differ battery gains three messages for the root. Whoever takes it should sweep
   `Endpoint::Metadata` senders first (`python3 rust/parity/md-error/frontend-metadata-queries.py`).
2. **`getRoles` bypasses the validator.** It is the only metadata root the frontend reads that is in
   neither `ROOT_FIELDS` nor `ARG_SPECS`, so the router skips `selection::validate` for
   `rust/crates/front-app/src/settings.rs` `ROLES_QUERY` entirely; the test pins that exception set at
   `metadata/api/selection.rs:16177` so adding or dropping a root from the tables shows up as a red
   run. Registering the root is meta-converge's (#168 owns the `/metadata` view/role read paths).
3. **selection errors carry no `locations`.** For the same rejected document the reference emits
   `locations: [{line: 1, column: 26}]` (and `:50`, `:64`) on each `GRAPHQL_VALIDATION_FAILED` error
   while the port emits the `extensions.code` only
   (`rust/parity/md-error/command-menu-items-envelope-2026-12-03.txt`). The field and the builder exist
   (`metadata/api/errors.rs:26`, `:40`); `GraphQlError::validation` (`:97`) leaves it `None`, so this is
   the error-transport lane's constructor work, not a table change.
