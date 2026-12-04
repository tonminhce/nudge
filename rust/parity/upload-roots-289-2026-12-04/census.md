# Upload roots on the core plane (#289, #310 follow-up) — measured 2026-12-04

Three `op-extra` rows name upload mutations on the port's `core/Mutation` surface. Both sides were probed
with introspection only (`capture-reference-upload-roots.py`, output in `reference-roots.txt`), plus a source
grep of the vendored reference. No mutation was issued, so no row can be written on either side.

## What the reference publishes

| root | reference `/graphql` (core) | reference `/metadata` | reference source |
| --- | --- | --- | --- |
| `createFileUpload` | absent | present | `engine/core-modules/file/file-upload/resolvers/file-upload.resolver.ts:32`/`:50` |
| `completeFileUpload` | absent | present | same resolver `:78`/`:95` |
| `abortFileUpload` | absent | absent | **0 occurrences repo-wide** (excluding `node_modules`/`dist`) |

The core probe enumerated 418 reference `Mutation` fields and none matched `file|upload`; the metadata probe
enumerated 299 and matched the create/complete pair (plus logo/app-tarball variants). So `abortFileUpload` is
genuinely absent from the reference rather than renamed or moved to another plane, and create/complete are a
**placement** divergence, not a capability gap.

## Why the port keeps all three on core

The shipped frontend sends them to `Endpoint::Core`, i.e. `/graphql`:

- `rust/crates/front-core/src/file_upload.rs:246` (create), `:258` (complete), `:265` (abort) —
  `RequestOptions::new(Endpoint::Core)`;
- the endpoint→path mapping is `rust/crates/front-core/src/client.rs:18`/`:19` (`Metadata => "/metadata"`,
  `Core => "/graphql"`);
- the choice is itself pinned at `rust/crates/front-core/src/file_upload.rs:647`/`:663`/`:674`
  (`assert_eq!(options.endpoint, Endpoint::Core)`).

Removing any of the three core roots therefore breaks the port's own upload flow. They stay, and they are
pinned as deliberate port-side surface:

- `introspection_declares_the_upload_mutation_contract` — `rust/crates/server/src/query/entry/graphql.rs:7826`;
- `the_abort_file_upload_core_root_keeps_the_shape_its_caller_sends` — `graphql.rs:7889`, which asserts the
  single `fileId: String!` argument and the `Boolean!` return the caller at `file_upload.rs:15` sends.

## Open task, not closed here

The parity-correct end state is one of:

1. move the frontend's three calls onto `Endpoint::Metadata` (a `front-core` change, outside this lane's
   ownership) and then drop `createFileUpload`/`completeFileUpload` from the port's core `Mutation` spec
   (`graphql.rs:3831`/`:3832`, dispatch arms `:3885`/`:3905`, field entries `:5252`/`:5262`), or
2. keep core and record the placement divergence permanently.

`abortFileUpload` has no reference counterpart in any form, so it can only ever be a pinned port-side
extension (option 2); a reference-equivalent cleanup path would need the pending-upload cleanup behaviour the
reference runs as a scheduled service (`engine/core-modules/file/file-upload/services/pending-file-cleanup.service.ts`),
not as a client-callable root.
