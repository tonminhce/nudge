# CC-17 — Evidence for the architecture owner

**Coordinator's ask:** produce the exact column list per port-only core table and
the reference's Redis-backed counterpart for each, so the architecture owner can
decide "intentional port storage choice" vs "must move to Redis".

> Every DB count below is a point-in-time measurement against `nudge_ui_parity`
> on `infra-db-1`. Re-measured 2026-12-05 17:47:44.746969+00 UTC via
> `information_schema.columns` (see `cc-1617-timestamped/`). Row counts and table
> sets drift between batches, so the timestamp is part of the claim; the earlier
> prose in `cc-17-evidence.md` said `queueJob` had 30 columns — the captured dump
> in `cc-17-port-only-tables-cols.txt` has 29 rows and the live count agrees at
> 29, so the prose was wrong by one and is corrected here.

## Port-only core tables (live-vs-live, `twenty_ref.core` vs `nudge_ui_parity.core`)

Full column-shape capture: `cc-17-port-only-tables-cols.txt` (from
`information_schema.columns` on `core` in `nudge_ui_parity`, ordered by
`ordinal_position`, pipe-delimited `column|type|null`). Reference-side check:
each of the four table names returns 0 rows in `pg_class` under
`twenty_ref.core` (verified via `SELECT count(*) FROM pg_class c JOIN
pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='core' AND relname =
'<name>' AND relkind='r'` → all zero). So all four are genuinely port-only.

### `queueJob` (29 cols)

```
id uuid NO
queue varchar NO
name varchar NO
payload jsonb NO
status varchar NO
attempts int NO
maxAttempts int NO
priority int NO
backoffType varchar Y
backoffDelayMilliseconds bigint Y
backoffJitter double precision Y
dedupeKey varchar Y
isSystemJob boolean NO
workspaceId uuid Y
applicationUniversalIdentifier uuid Y
broadcastTo jsonb Y
groupKey varchar Y
leaseToken varchar Y
workerId varchar Y
stalledCount int NO
progress double precision Y
failedReason text Y
returnValue text Y
runAt timestamptz NO
lockedAt timestamptz Y
startedAt timestamptz Y
finishedAt timestamptz Y
createdAt timestamptz NO
updatedAt timestamptz NO
```

**Reference's counterpart:** BullMQ Redis queues under the `bull:*` keyspace on
the shared `infra-redis-1` (measured via `redis-cli --scan --pattern 'bull*'` →
**48 keys** currently, including `bull:email-queue`, `bull:record-export-queue`,
`bull:campaign-engagement-queue`, `bull:task-assigned-queue`,
`bull:messaging-queue`, `bull:cron-queue`, `bull:web-push-queue`,
`bull:delete-cascade-queue`, `bull:application-upgrade-queue`,
`bull:application-lifecycle-hook-queue`, `bull:calendar-queue`,
`bull:contact-creation-queue`, `bull:workspace-destroy-queue`,
`bull:entity-events-to-db-queue`, `bull:ai-stream-queue` and their `:meta`,
`:id`, and job-id-keyed entries). The port's `queueJob` table is the SQL-backed
equivalent — the same fields (queue, name, payload, status, attempts,
maxAttempts, priority, backoff, timing columns, leaseToken/workerId for worker
ownership) that BullMQ keeps in Redis.

### `databaseEvent` (18 cols)

```
id uuid NO
workspaceId uuid NO
batchId uuid NO
eventName varchar NO
metadataName varchar Y
objectNameSingular varchar Y
objectMetadataId uuid Y
action varchar NO
userId uuid Y
userWorkspaceId uuid Y
workspaceMemberId uuid Y
payload jsonb NO
status varchar NO
attempts int NO
availableAt timestamptz NO
dispatchedAt timestamptz Y
createdAt timestamptz NO
actorSource varchar Y
```

**Reference's counterpart:** the `bull:entity-events-to-db-queue:*` keyspace
(present in the same Redis scan — the reference queues "entity events to DB"
through BullMQ rather than persisting them in a `core.databaseEvent` table). The
port's `databaseEvent` is the SQL audit table for the same event stream — an
event has an `eventName`, `action`, `payload`, `status`, and delivery timing,
mirroring what the reference's BullMQ job carries.

### `messageView` (6 cols)

```
workspaceId uuid NO
messageCampaignId uuid NO
deliveryId uuid NO
eventId uuid NO
occurredAt timestamptz NO
activityClass varchar NO
```

**Reference's counterpart:** the reference has no `core.messageView` table and
does not appear to persist message-campaign views in the shared Redis under a
message-view keyspace (`redis-cli --scan --pattern '*message*'` returns 0
message-view-specific keys). The reference likely tracks message views via its
`messageChannelMessageAssociation` table (already on both sides) plus a separate
analytics path that this census cannot observe without firing a real message-
campaign event (mutating, per CC-18/CC-24). **This is a port-only persistence
table for the message-view signal that the reference tracks elsewhere.**

### `shortLinkClick` (7 cols)

```
workspaceId uuid NO
messageCampaignId uuid NO
shortLinkId uuid NO
deliveryId uuid NO
eventId uuid NO
occurredAt timestamptz NO
activityClass varchar NO
```

**Reference's counterpart:** same as messageView. The reference has no
`core.shortLinkClick` table; no dedicated short-link-click keyspace was found on
`infra-redis-1` (`redis-cli --scan --pattern '*short*'` returns 0 keys). The
port's `shortLinkClick` is a port-only audit trail for short-link activity.

## Reference-only core tables (for symmetry)

Full column-shape capture on the ref side: existing `cc-ref-core-cols.txt`
(1229 rows).

### `_typeorm_migrations` (TypeORM bookkeeping, not an object table)

Columns: `timestamp bigint NOT NULL, name character varying NOT NULL, context character varying`. The port is Rust with its own migration mechanism (see `rust/crates/server/src/**/migration*`), so this table is not required for parity — no product surface depends on it.

### `_typeorm_generated_columns_and_materialized_views`

Columns: `databaseName character varying NOT NULL, schemaName character varying NOT NULL, tableName character varying NOT NULL, name character varying NOT NULL, type character varying NOT NULL, isGenerated boolean, isMaterializedView boolean`. Same — TypeORM internal bookkeeping, no product dependency.

## The architecture decision

CC-17 needs an architecture owner call, not a lane fix:

1. **Keep the port's SQL-backed storage.** Then document `queueJob`,
   `databaseEvent`, `messageView`, `shortLinkClick` as **intentional port
   storage choices** in the parity ledger (like the `_probe` fixture), so the
   differ stops flagging them as data-derived noise. Cost: the port's queue
   state and event stream survive a Redis restart the reference's does not;
   the port pays SQL write cost where the reference pays Redis ops.
2. **Move to Redis like the reference.** Delete the port's four core tables and
   port the `queueJob`/`databaseEvent` semantics into the shared Redis
   keyspace, and drop `messageView`/`shortLinkClick` (or move them into the
   workspace-schema, where the reference tracks the same signal via its
   message-channel tables).

The reference's Redis-side surface is measurable right now via the shared
`infra-redis-1` (48 bull keys for the queue; the entity-events-to-db queue
present for events). Message-view and short-link-click tracking on the
reference is NOT measurable read-only (would require a real delivery event,
per CC-18/CC-24/CC-25's ceiling reasons) — that leg stays a ceiling.

## Evidence files

- `cc-17-port-only-tables-cols.txt` — full port column dump for the four tables.
- `cc-port-core-tables.txt` / `cc-ref-core-tables.txt` — table-name lists showing
  the two-sided set diff.
- `cc-port-core-cols.txt` / `cc-ref-core-cols.txt` — full `table.column` per side.
