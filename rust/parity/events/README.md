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

`run-port-capture.sh` builds this branch's binary if needed, starts `nudge-server` on
`NUDGE_META_PORT` (default `3041`) with the lane database from `/tmp/nudge-meta-event.env`, and runs
the capture.

`capture-port-metadata-events.py` signs a fresh workspace up over `POST /auth/sign-up`, opens
`onEventSubscription` over `/metadata`, then runs `createView` (`isPrivate: true`) → `updateView`
(real rename) → `updateView` (same value) → `destroyView`, and writes every SSE frame plus a
per-event property-key list to `port-metadata-event-frames.json`. The writer aborts the dump if the
access token appears in it.

Measured on 2026-12-03: 4 frames reached the stream, `view.created` carries `properties.after` only,
`view.updated` carries `updatedFields`, `diff`, `before`, `after` in that order, and `view.deleted`
carries `before` only. The rename frame lists `updatedFields: ["icon","name"]` even though the UPDATE
bumped `updatedAt` between the two DTOs. Transcribed in `rust/research/metadata-events.md` §12.

## Artifacts added by the events-queue lane

| artifact | content |
| --- | --- |
| `metadata-name-census.py` / `metadata-name-census.json` | both-sides census of the metadata broadcast surface, plus per-name crud evidence |
| `capture-port-queue-job-frames.py` / `run-port-queue-job-capture.sh` / `port-queue-job-frames.json` | live two-process capture: `nudge-server` + `nudge-worker`, one addressed durable job and one unaddressed control |
| `HANDOVER-metadata-roles-publish.patch` / `HANDOVER-queue-consumer-namespace.patch` / `HANDOVER-sse-queue-job-frame-types.patch` / `HANDOVER-metadata-properties-null-keys.patch` | changes that land in files outside this lane's ownership; the last one is leg A and depends on the `events/gate.rs:100` guard change this branch carries as leg B |

The narrative, the measured tables, the corrections owed to `rust/research/metadata-events.md` and the
open rows are in `EVENTS-QUEUE-LANE.md`.

