# port-only core roots, batch AB (2026-12-04)

Task #297. The AA artifact records `totals.byKind["op-extra"] = 6`, and `totals.byFamily` splits
them `core/Query/root-op-extra: 3` plus `core/Mutation/root-op-extra: 3`. Every one of the six
carries a `core/*` surface, so they are core-plane `/graphql` declarations, not `/metadata`
operations: the port's core plane declares `Query` 119 / `Mutation` 421 where the reference
declares `Query` 116 / `Mutation` 418.

`op-extra-leg.sh` mints one port token (published `:3000`) and one reference token
(`:3001`, `Host:` header) and runs `probe-op-extra.py` against four cells per root: port
`/graphql`, reference `/graphql`, port `/metadata`, reference `/metadata`. For each root the probe
asks both whether the name appears in `__type(name:"Query"|"Mutation").fields` with and without
`includeDeprecated: true`, and what the document answers. The mutation documents cannot persist
anything: `createFileUpload` omits the required `fileFolder`, and the two upload-id mutations name
`00000000-0000-0000-0000-000000000000`.

| captures | |
| --- | --- |
| `port-core-op-extra.txt` | `reference-core-op-extra.txt` |
| `port-metadata-op-extra.txt` | `reference-metadata-op-extra.txt` |

## Deprecation hiding ruled out

The reference answers `includeDeprecated: true` with the same counts and `deprecated=0` on both
core root types (`__type(Query, includeDeprecated) fields=116 deprecated=0`,
`__type(Mutation, includeDeprecated) fields=418 deprecated=0`), so none of the six is a member the
default view hides. Its `/metadata` plane does carry 11 deprecated roots (`listPlans`,
`enqueueJob`, `installMarketplaceApp`, `triggerInstallApplicationJob`, `triggerUninstallApplicationJob`,
`uploadAppTarball`, `uploadApplicationFile`, `uploadFilesFieldFileByUniversalIdentifier`,
`uploadNewWorkspaceLogo`, `uploadWorkspaceLogo`, `uploadWorkspaceMemberProfilePicture`) and none of
them is one of the six.

## Caveat on the port cells

`op-extra-leg.sh` sends the port half of its cells to the shared listener on `:3000`, which is PID
21317 running `/tmp/nudge-target-envelope/debug/nudge-server` — a long-lived process from another
lane's target. Its `__type(Query)`/`__type(Mutation)` lines therefore read `fields=0` with the
disabled-introspection wording, and every `declared=` line in `port-metadata-op-extra.txt` is derived
from that refusal. That is a stale-binary artifact: `ed75341b` ("Answer `__type` for token holders on
`/metadata`", 2026-12-03 18:24 +0700) is an ancestor of both this branch and `origin/main`, and
`metadata/api.rs:1046` `a_signed_introspection_outcome_answers_the_type_root` pins the answer on this
build. `rust/parity/metadata-errors-aa-2026-12-04/introspection-leg.sh` re-measures the same
endpoint on this worktree's own binary.

Nothing in the per-root decisions below depends on the port `/metadata` `declared` column: the
metadata-side entries are read from `ROOT_FIELDS` in the source, and the reference columns come from
`:3001`.


## Per-root decision

| root | port `/graphql` | reference `/graphql` | reference `/metadata` | port caller | branch taken |
| --- | --- | --- | --- | --- | --- |
| currentWorkspace | declared, answers a dict | `Cannot query field "currentWorkspace" on type "Query".` | declared (`name` rejected on `Workspace`) | none in `front-app`/`front-core` | removable, but not by this lane |
| recordPermissions | declared | absent | declared | `front-app/src/record_merge.rs:30`, sent `Endpoint::Core` at `:250` | keep, pinned divergence |
| search | declared, answers a connection | not in `__type(Query)`, yet the document executes: `search { edges { node { __typename } } }` returns data, only `id` is refused (`Cannot query field "id" on type "SearchRecord"`) | absent | `front-core/src/search.rs:52`, sent `Endpoint::Core` at `:57` | keep, pinned divergence |
| abortFileUpload | declared, `NOT_FOUND` | absent | absent (did-you-mean `createFileUpload`/`completeFileUpload`) | `front-core/src/file_upload.rs:265` `Endpoint::Core` | keep, pinned divergence |
| completeFileUpload | declared, `NOT_FOUND` | absent | declared (`FORBIDDEN`) | `front-core/src/file_upload.rs:258` `Endpoint::Core` | keep, pinned divergence |
| createFileUpload | declared, `BAD_USER_INPUT` for the omitted `fileFolder` | absent | declared (`id` rejected on `FileUploadTarget`) | `front-core/src/file_upload.rs:246` `Endpoint::Core` | keep, pinned divergence |

Four of the six are declared on the reference's `/metadata` plane, so the metadata-side entries
stay: `metadata/api/handlers.rs:251` dispatches `currentWorkspace`, `metadata/api.rs:781` allow-lists
it, and `metadata/api/selection.rs` `ROOT_FIELDS` carries `currentWorkspace` `:4023`,
`recordPermissions` `:4229`, `completeFileUpload` `:4284`, `createFileUpload` `:4313`.
`search` and `abortFileUpload` are absent from `ROOT_FIELDS` and from the reference `/metadata` on
both sides, so their rows are purely core-plane.

The core plane does not serve these four by accident either: `query/entry/graphql.rs:12512`
`the_core_root_catalog_matches_the_roots_the_handler_serves` asserts
`CORE_ROOT_FIELDS == ["currentWorkspace", "recordPermissions", "coreWorkflows",
"createFileUpload", "completeFileUpload", "abortFileUpload", "answerToolCall", "__typename"]` and
asserts `core_root_field("currentWorkspace")`. So every one of the six rows is pinned on the
core plane in a file outside this lane, and clearing them is a coordinated two-sided change
(remove the core entry and arm, move the caller to `Endpoint::Metadata`), not a deletion here.

The core-plane declaration sites are all outside this lane:
`query/entry/graphql.rs:3679` (`CORE_ROOT_FIELDS`), the dispatch arms at `:3729`, `:3736`, `:3756`,
`:3760`, the schema field entries at `:4855` (`search`, whose arguments are declared at `:4856-4866`)
`:4885`, `:5060`, `:5070`, `:5078`, the `search` handling at `:777`, and the SDL lines at
`query/entry/schema.rs:523`, `:524`, `:1320`.

`the_metadata_plane_keeps_the_roots_the_reference_declares_on_metadata` in
`metadata/api/selection.rs` pins the four `ROOT_FIELDS` entries so removing one to please a
`core/*` row fails with the caller file:line in its message; `flip-pins.sh` with `GROUP=root-fields`
deletes each entry in turn.

## What this block changes in the ledger

Nothing. No `op-extra` row names a `metadata/*` surface, and the six declarations live in
`query/entry/**`. Five roots have a live caller or (for `search`) a reference that executes the
root while omitting it from introspection, so the honest record is a pinned divergence per root
with the file:line above. `currentWorkspace` is the only one with no caller and its removal is a
`query/entry/**` edit, so it belongs to the core-plane lane as an open task rather than a closure
here.
