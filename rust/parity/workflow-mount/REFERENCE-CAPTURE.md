# Reference (`:3001`, read-only) WAIT/TIME representation — STEP 3

Date 2026-12-03. Reference host: `ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001` (Twenty 2.61.0, read-only, no writes, no token printed).

## Two-sided evidence that DOES exist

### The `core."pendingWakeUp"` row (the resume anchor)
The prior `workflow-wake` lane captured the reference's own wake table, SELECT-only, via
`docker exec infra-db-1 psql -d twenty_ref`:
`reference-pending-wake-up-ddl-2026-12-03.txt` (copied here; provenance: `feature/workflow-wake`).

Reference columns: `workspaceId, id, ownerType, ownerId, ownerKey, condition(jsonb), eventName,
resumeAt(timestamptz), createdAt, payload(jsonb)`.
Reference constraints/indexes: PK(id), UQ_PENDING_WAKE_UP_OWNER(ownerType,ownerId,ownerKey),
IDX_PENDING_WAKE_UP_RESUME_AT(resumeAt), IDX_PENDING_WAKE_UP_WORKSPACE_EVENT_NAME(workspaceId,eventName).
Reference row count: 0 (no live waiting runs in the parity workspace).

This confirms the reference represents a WAIT step as a persisted `pendingWakeUp` row keyed by
`(ownerType, ownerId, ownerKey)` and scheduled by `resumeAt` — the exact shape the port's
`pending_wake_up.rs` writes (`INSERT INTO core."pendingWakeUp"` at `pending_wake_up.rs:550`,
same key columns, same `resumeAt` sweep column). The step/wait contract itself is in
`wait-contract-2026-12-03.json`.

### The resume cadence (port-side, code-true; behavior-matched)
- Consumer loop `run_workflow_wake_job_consumer` ticks every 200ms
  (`wake.rs:540` + `WORKFLOW_RUN_POLL_INTERVAL_MS=200`, `executor.rs:29`), drains up to 4/tick
  (`WORKFLOW_WAKE_CLAIMS_PER_TICK=4`, `wake.rs:54`, loop `wake.rs:461`).
- Overdue sweeper `run_overdue_wake_up_sweeper` every 300s
  (`wake.rs:557`, `WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS=300`, `wake.rs:55`).
- The `workflow-wake` README documents the identical lifecycle against this same port code.

## Evidence ceiling (NOT two-sided observable) — stated honestly

The reference's PUBLIC GraphQL has introspection disabled. Raw probe (this lane, tokenless):
`reference-introspection-disabled-raw.txt` returns
`"GraphQL introspection has been disabled..."` `GRAPHQL_VALIDATION_FAILED` for both `__schema`
and `__type(name:"Workflow")`. So the schema surface of the WAIT step is not discoverable on the
public reference without an authed concrete-field query, and the reference's queue internals
(stream key name, per-tick claim size, sweeper period) live in its Node/BullMQ worker, which is
not reachable via the read-only public API and is not touched (no reference redis/db writes).

Consequences for a parity claim:
- The `pendingWakeUp` TABLE representation is two-sided and matches (above).
- The port's Redis queue keys (`WORKFLOW_WAKE_JOB_EVENT = "Workflow Wake Job"` at `wake.rs:53`,
  `nudge:workflow:wake:v1` at `queue.rs:466`) and the numeric claim/sweep constants are
  PORT-INTERNAL engine choices. The reference achieves the same observable effect (row created on
  WAIT, row claimed away on resume) without exposing those names publicly. Claiming key-name or
  constant parity against the reference would be unsupported — so it is NOT claimed. The parity
  assertion is limited to: same persisted wake-row contract + same suspend→resume behavior.

## The part the reference capture does NOT resolve (this lane's real question)

Whether the reference's worker process is actually launched is the reference's deployment concern.
This lane's finding is about the PORT: the port's consume=true mount (the only place the loops
spawn) is reached only by `nudge-worker`, and this repo's Dockerfile / prod-compose / harness / CI
never start it. See `MOUNT-VERDICT.md`.
