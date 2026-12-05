# Core-plane removal anchors — the three over-registered roots (meta-converge → core lane)

Produced by the read-only signed two-plane probe
(`op-extra-placement/probe-reference-placement-signed.py`, replayable) against the live
reference (:3001, Host `ws-17jjf9u2w16ju9hkk0noxopgi`), 2026-12-05. Line numbers are the
**current tip**, re-grepped, not the stale `UI_PARITY.md` batch numbers.

## Measured placement (reference)

| root | `/graphql` (core) | `/metadata` |
| --- | --- | --- |
| recordPermissions | ABSENT (`Cannot query field "recordPermissions" on type "Query"`) | served |
| createFileUpload | ABSENT (`... on type "Mutation"`) | served |
| completeFileUpload | ABSENT (`... on type "Mutation"`) | served |
| search | **SERVED** (`Field "search" argument "limit" ... required` — NOT a "Cannot query field") | — |

So the port over-registers the first three on the CORE transport; the reference only serves
them on `/metadata`. `search` is the reverse: the reference serves it on core but hides it
from its own `__schema` (publication is a third boundary) — the port must NOT remove it, and
the differ now suppresses its op-extra row (see CENSUS.md, DIFFER section).

## What the core lane removes from `query/entry/graphql.rs` (NOT meta-converge-owned)

Three roots leave the core transport; their `/metadata` registrations stay (mine).

- Root-name list: `graphql.rs:3940` `recordPermissions`, `:3942` `createFileUpload`,
  `:3943` `completeFileUpload`
- Dispatch arms: `graphql.rs:3988` `recordPermissions`, `:3994` `createFileUpload`,
  `:4014` `completeFileUpload`
- Schema/SDL declarations: `graphql.rs:5177` `recordPermissions`,
  `:5359` `field_entry("createFileUpload", non_null(named_type("FileUploadTarget")))`,
  `:5369` `completeFileUpload`

Core-lane-owned pins that reference these on `/graphql` (the lane's call to drop or retarget
to `/metadata`): `graphql.rs:6512`/`:6531`/`:6742`/`:7541`/`:7563`/`:9033`/`:9461`/`:12340`/
`:12355`/`:12360`/`:13470`/`:13472`/`:13473`.

## What meta-converge did instead (metadata-plane pins, already landed)

`selection.rs` pins assert the reference's `/metadata` type text for the three roots
(`[RecordPermissionsResult!]!`, `FileUploadTarget!`, `FileWithSignedUrl!`) and that
`search` is ABSENT from the metadata Query — the metadata side of the boundary. The differ
fix removes the one false op-extra row (search). The 3 real core over-registrations are the
core lane's removal, evidenced by the table above.
