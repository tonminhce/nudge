# CC-18 / CC-24 / CC-25 — measured ceiling evidence (2026-12-05, this pass)

The three backend ceiling rows previously read as "cannot observe without mutating
the reference". Each is now attached to a specific measurement that says WHY no
read-only observation exists.

## CC-18 — Webhook DELIVERY wire contract

**Measured:** `SELECT count(*) FROM core.webhook` on `twenty_ref`:

```
twenty_ref@2026-12-05T19:02:52.464549+00  ->  0 rows
nudge_ui_parity@2026-12-05T19:02:52.488538+00  ->  12 rows (port control — the port has real webhooks)
```

The reference has **zero webhook rows provisioned** in its live database. That
means there is no reference-side delivery to capture even if the brief permitted
mutating the reference — the outbound request would have to be invented, not
observed. The reference's `Webhook` CONFIG object shape (10 fields) is measured
two-sided (`cc-ref-schema-metadata.json`); the DELIVERY contract is not.

The port's own outbound shape is source-derived, not two-sided wire parity:
- `rust/crates/server/src/webhook/sender.rs:127` `POST` + `:128` `application/json`
- `:140-150` `X-Twenty-Webhook-{Timestamp,Signature,Nonce,Delivery-Id}`
- `rust/crates/server/src/webhook/signature.rs:5-14` HMAC-**SHA256** (`Hmac<Sha256>`)
- payload built in `rust/crates/server/src/webhook/payload.rs` with `event_id`

**Ceiling reason (measured):** reference has 0 webhook rows AND firing a real
delivery requires either (a) a `createWebhook`/`updateWebhook` mutation writing to
`twenty_ref` (forbidden) or (b) a listener capturing the reference's outbound
HTTP (not a read-only GraphQL/REST surface on the reference). **Do not assert
`X-Magic-Secret-Key` as the reference's header — that is prior knowledge, not
measured.**

## CC-24 — Live EVENTS emission shapes

**Measured (workflow lane, `ceiling-2026-12-05/CEILING-VERDICT.md:46` and
`ref-run-census.txt`):** the reference exposes **995 GraphQL roots** with
`{__schema{queryType{fields{name}}}} ∪ {mutationType} ∪ {subscriptionType}`, and
**none of them is a dry-run / test / execute / simulate root** that renders a step
without writing. The event plane on the reference is:
- subscription roots (`onEventSubscription`, `logicFunctionLogs`, `onAgentChatEvent`,
  `eventLogsLive`, `exportRecords`) yield only when an event is already on the wire;
- to put an event on the wire requires a `createOnePerson` / `updateOneObject` /
  similar **mutation** that writes to `twenty_ref`, which the read-only rule forbids.

The reference's event TYPE shapes (EventSubscription 4 fields, ObjectRecordEvent 6,
MetadataEvent 5) ARE measured two-sided via introspection (see CC-20). What is not
measurable read-only is the **runtime payload** a real event carries.

**Ceiling reason (measured):** 995 roots on the reference, 0 emit-only/test/dry-run
roots; every event-producing path is a mutation into the reference DB (forbidden).

## CC-25 — Live JOB-QUEUE runtime message shapes

**Measured (workflow lane, same census):** the reference's workflow runs are
**0 rows** across 63 per-workspace `workflowRun` tables
(`ref-run-census.txt`: `run_tables=63, TOTALS runs=0 with_step_logs=0 with_state=0
completed=0`). Definitions exist (`core.workflow=2 rows`, `core.workflowVersion=2
rows`), executions do not.

Enqueuing a job on the reference requires an `enqueueJobs` /
`TriggerAddPeopleToMessageListJob` **mutation** — writes to `infra-redis-1`'s BullMQ
keyspace (mutates shared state). The reference does not hold a queue row that can
be read without firing. Reading `infra-redis-1` directly is the fleet's shared
Redis (per `AGENTS.md`), and the reference's own queue keyspace mixes with the
port's under that shared instance — a `bull:*` key cannot be attributed to the
reference alone.

The queue TYPE shapes (JobStatus 8 fields, JobState 7 enum values, EnqueueJobsResult
6 fields) ARE measured two-sided via `/metadata` introspection.

**Ceiling reason (measured):** reference has 0 stored runs / 0 enqueued jobs;
enqueuing requires a mutation into the shared Redis that the fleet also owns;
introspection covers the type shape but not a live message payload.

## Instrument note

The three counts (`core.webhook = 0`, 995 roots, 63 run tables / 0 runs) are read
from live sources, not derived from prose. The workflow lane's 995-root census
lives at `rust/parity/workflow/ceiling-2026-12-05/CEILING-VERDICT.md` +
`no-dryrun-proof.json`. My `core.webhook` count is the raw psql output above; the
`nudge_ui_parity` side is the control that shows the query is non-vacuous (a
mis-typed table name would give 0 on both sides).

## Reference re-measurement timestamps

- `2026-12-05 19:02:52.464549+00` — `twenty_ref.core.webhook` count
- `2026-12-05 19:02:52.488538+00` — `nudge_ui_parity.core.webhook` control
- workflow lane's `ref-run-census.txt` and `CEILING-VERDICT.md` — measured 2026-12-05 (lane workflow's own stamp)
