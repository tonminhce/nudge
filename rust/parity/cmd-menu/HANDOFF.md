# cmd-menu lane → meta-converge: server hunks this lane may not write

`435bdbe8` moved the front-app command-menu read onto the reference's live document (root, no
arguments, list-shaped, the shell's named `CommandMenuItemFields` fragment) and pinned it. Everything
below needs `metadata/api/**`, which meta-converge owns right now (`feature/meta-converge-2` @`9162a9af`
holds `metadata/api/**`), so it is written here as a patch description instead of an edit. None of it
is needed to unblock #246 — the new caller validates against the registries as they stand — but S2 is
needed for the menu to render the same items in a seeded workspace.

## S1 — the nested `Application.commandMenuItems` route is not usable by the caller

Measured 2026-12-03 (`plane-probe-2026-12-03.json`, both sides, read-only):

| probe | reference | port |
| --- | --- | --- |
| `POST /graphql { findManyApplications { … } }` | `Cannot query field "findManyApplications" on type "Query".` | same message |
| `POST /metadata { findManyApplications { id name commandMenuItems { … } } }` | Standard → `[]`, Custom → `["Go to Probes"]` | both applications → `commandMenuItems: null` |
| the reference's live `FindManyApplications` body (`parity/ui/objects-plane-reference-2026-12-01.json`) | selects `id name description logoUrl version universalIdentifier applicationRegistrationId applicationRegistration{…} requestedRoleId grantRoleId` — **no** `commandMenuItems` | — |

So the core plane has no applications root at all on either side (a `Endpoint::Core` read of the menu
cannot work), and the reference's own applications read never nests the menu. If the coordinator still
wants the nested route, the server half is: in `find_many_applications` (`collections.rs:257-315`) add a
`commandMenuItems` key per application resolved from `core."commandMenuItem"` filtered by
`"applicationId"` (the column is already in `COMMAND_MENU_ITEM_COLUMNS`, `handlers.rs:3146`), ordered by
`position, id` to match the root. Until that lands, a nested caller renders an empty menu on the port.

## S2 — the argless root is capped at ten rows

`list_command_menu_items` passes `MAX_COMMAND_MENU_PAGE_SIZE` (500) as the ceiling
(`handlers.rs:3158-3166`), but with no `paging` argument `parse_paging_with_max` takes
`limit = first.or(last).unwrap_or(DEFAULT_METADATA_PAGE_SIZE)` = 10 (`handlers.rs:3596`, constant at
`:3521`), and the SQL is `… ORDER BY position ASC, id ASC LIMIT $n` (`handlers.rs:3475`). Measured
against the seeded workspace in `parity/ui/port-command-menu-items.json`: `port-shape`
(`paging:{first:500}`) 113 rows, `reference-shape` (argless) 10 rows. The reference answers every item
for the argless query (`parity/cmd-menu/shell-document-2026-12-03.json`).

Fix: when `paging` is absent for this root, use `MAX_COMMAND_MENU_PAGE_SIZE` rather than the shared
default — either by passing a paging default into `list_ordered_page_with_options` for this handler or
by giving `commandMenuItems` an `ARG_DEFAULTS` entry of `{"first": 500}` (`selection.rs:7777+`, which
also needs the root tabled in `ARG_SPECS`, see S3). No collision with
`the_declared_cursor_paging_default_selects_the_reference_page_size` (`handlers.rs:4904-4918`), which
pins the ten-row default for `objects`/`fields` only.

## S3 — the reference's argument wording needs `ARG_SPECS`, not only `ROOT_FIELDS`

For the rejected shape the reference reports four messages (`shapes-2026-12-03.json`,
`plane-probe-2026-12-03.json`): `Unknown argument "paging" on field "Query.commandMenuItems".`,
`Unknown argument "filter" …`, `Cannot query field "totalCount" on type "CommandMenuItem".`,
`Cannot query field "edges" …`. Tabling the root in `ROOT_FIELDS` alone yields only the second pair,
because `validate_arguments` returns early when a root has no `ARG_SPECS` row
(`selection.rs:12240-12246`; the wording is at `:12256`). Add `("commandMenuItems", &[])` next to the
`("minimalMetadata", &[])` entry (`selection.rs:5225`), which also flips
`assert!(!is_validated_root("commandMenuItems"))` at `selection.rs:12751` — md-error's
`feature/md-error-envelope` already flips that assertion on its branch, so whoever merges the two must
reconcile one line, not two competing edits.

## S5 — two keys of the reference document cannot be answered from the port's SELECT list

`COMMAND_MENU_ITEM_COLUMNS` (`handlers.rs:3132-3147`) carries `universalIdentifier`,
`conditionalPinnedExpression` and the rest, but not `applicationId`, and there is no
`frontComponent` join. The reference answers `applicationId: "a9a498ba-1890-4c8f-9899-fcbd305fe99d"`
and resolves `frontComponent` for the same row (`shell-document-2026-12-03.json`), so the port returns
both keys as `null`. The menu does not read either field today
(`front-app/src/command_menu.rs:223-227` uses `payload["path"]`), so this is a wire- DTO divergence,
not a visual one: add `"applicationId" AS application_id` to the column list and a `frontComponent`
object built from `core."frontComponent"` keyed by `frontComponentId`, then drop
`isSystemSideEffect` from the same list (the reference rejects the field and nothing reads it).

## S4 — the settings collection count still sends the rejected argument

`load_collection_count` builds `query {{ {operation}(paging: {{ first: 500 }}) {{ totalCount }} }}`
(`front-app/src/settings.rs:1934-1935`, called for `commandMenuItems` at `:1971`) — exactly the shape
the reference rejects, and it works only because the port still serves a connection for this root. The
front-app file is this lane's, but changing it before S2 lands would make the tile read 10 instead of
the workspace total, so the edit belongs after S2. The port-side connection callers listed in
`parity/md-error/HANDOFF.md` H4 stay on the connection branch of
`wants_connection` (`service.rs:2238-2245`), so S2/S3 do not break them.
