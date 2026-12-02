# Metadata event plane evidence

## Reference, read-only

`reference-metadata-subscription-shape.py` and `reference-properties-type.py` run against
`http://127.0.0.1:3001` using the token in `/tmp/sub-ref-token.json` (origin `ws-17jjf9u2…`, minted
by the sign-in lane). They send introspection queries and one `POST /metadata` with
`accept: text/event-stream`; no mutation is sent and no row of the reference database changes.
Token values are kept out of the artifacts — both writers abort the dump if a token appears in the
serialised payload.

| artifact | content |
| --- | --- |
| `reference-metadata-subscription-shape-2026-12-02.json` | `EventSubscription`, `MetadataEvent`, the `/metadata` subscription root fields, the SSE response headers and the first stream lines |
| `reference-properties-type-2026-12-02.json` | `ObjectRecordEventProperties`, `MetadataEventAction`, `ObjectRecordEvent`, `JobStatus`, `ObjectRecordEventWithQueryIds` |

The declared shapes are transcribed in `rust/research/metadata-events.md` §11.

## Port, live

`capture-port-metadata-events.py` expects a lane server on `NUDGE_APP_URL` (default
`http://127.0.0.1:3041`) against the lane database in `/tmp/nudge-meta-event.env`. It signs up a
fresh workspace, opens `onEventSubscription` over `/metadata`, then runs
`createView` → `updateView` (real rename) → `updateView` (same value) → `destroyView`, and writes
every SSE frame plus a per-event property-key list to `port-metadata-event-frames.json`.

## Still open

- A reference frame whose `properties.diff` is non-empty needs a mutation on the read-only
  instance, so the emitted key order of the reference payload is unmeasured. The port order
  (`updatedFields`, `diff`, `before`, `after`) comes from the upstream source, not from a frame.
- The port's `role` mutations publish no metadata event at all (`metadata/api/roles.rs` has no
  `publish_metadata_event` call), so a live `metadata.role.updated` frame cannot be produced here.
- The reference projects the subscription payload to the selected fields; the port returns its
  fixed four-key payload (`metadata/api.rs:687-696`).
