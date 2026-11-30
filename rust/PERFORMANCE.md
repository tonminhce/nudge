# Performance

No performance result is current unless it names the binary/build, dataset, hardware,
concurrency, command and date. Debug builds are not comparable to release builds.

## Existing reference point (historical, re-measure)

`tools/parity-bench.py` previously measured on the 10-core host:

| Scenario | Rust release | Node 2.61.0 |
| --- | --- | --- |
| healthz throughput | 2,789 rps | 1,155 rps |
| healthz p99 | 6.5 ms | 68.8 ms |
| GraphQL auth-error throughput | 7,985 rps | 2,411 rps |
| GraphQL auth-error p99 | 2.1 ms | 10.1 ms |

These figures predate the current main-line work and are not a current gate.

## Required measurements

### Backend

- Release build and `tools/parity-bench.py` per API scenario.
- p50/p95/p99, throughput, error rate, CPU, RSS, DB time and pool saturation.
- N+1 query counts and `EXPLAIN (ANALYZE, BUFFERS)` for record/list/relation paths.
- Queue latency, worker throughput and retry behavior for email/webhooks.

### Frontend

- Release WASM byte size and initialization time.
- Long-list render count and input latency on the record index.
- Main-thread long tasks, layout shifts, redundant DOM mutations and memory growth.
- Animation frame timing for menus, dialogs, side panels, toasts and skeletons.
- Network waterfalls and duplicate requests on navigation.

## Current overlay-slice concern

Dialog and Popover install document/window listeners per instance. Popover keeps an
empty portal container for the component lifetime while its content follows the
150 ms exit window. Tabs uses one `ResizeObserver` per tab list. Gallery/browser
runs used a debug build; no release WASM size, long-task, frame-time or memory
result is current. Measure repeated open/close cycles before optimizing listener
or portal ownership.

## Current record-metadata concern

Record index/show currently load object, view and view-field metadata in three
authenticated requests per page load, with no shared cross-route cache. Column and
show-field descriptors are computed once per metadata response, not per row, and
the 240-slot virtual window is unchanged. Measure navigation refetch cost and cache
invalidation before optimizing; workspaces without seeded view metadata use the
label-identifier plus `createdAt` fallback.

## Current icon-slice concern

The complete 4,187-icon catalog is statically embedded in the frontend crate. This is
correct for completeness but may increase WASM size. Measure the release binary before
and after any lazy-loading or asset-splitting change; do not trade missing icons for a
smaller bundle.

## Current release measurements — 2026-11-29

Host: macOS 15.7.4 ARM64, Apple M4, 10 logical CPUs, 17.2 GB RAM. Rust binary:
`target/release/nudge-server` at commit `81f617e`. Reference: Twenty 2.61.0 container `twenty-ref`.
Command: `python3 tools/parity-bench.py` (8 workers x 250 requests = 2,000 per scenario per side).
No database is used by these two scenarios. Raw results:
`parity/performance/backend-2026-11-29.json`.

| Scenario | Twenty rps | Nudge rps | Throughput | Twenty p99 | Nudge p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `GET /healthz` | 1,546.3 | 2,507.7 | 1.62x | 75.76 ms | 6.37 ms |
| unauthenticated `POST /graphql { __typename }` | 1,778.3 | 7,837.1 | 4.41x | 14.25 ms | 2.40 ms |

Both sides returned 0 errors. p50/p95 are in the evidence file. These are release-build results on the
host above, not the historical measurements and not debug-build numbers.

### Previous frontend measurements — 2026-11-29

Release bundle from `tools/build-frontend.sh` on commit `81f617e`:

- WASM: 3,442,819 bytes (3.28 MiB); JS glue 67,610 bytes; CSS 255,644 bytes.
- Qoder built-in browser, cold reload of `/objects/people`: response end 17 ms, DOMContentLoaded
  70 ms, first paint 604 ms, 427 DOM nodes, 6 MB JS heap, 0 long tasks over the measurement.
- View picker open/close and Columns menu open/close: 67 sampled frames, p50 13.3 ms, p95 14.2 ms,
  worst 14.3 ms, 0 frames above 50 ms, 3 MB JS heap after the interaction.
- The page issued 11 authenticated GraphQL/metadata requests on that load. This is measured but not
  yet reduced to a cross-route cache hit target.
- Evidence: `parity/ui/create-view-private-evidence.json` includes the functional flow; these
  performance numbers were read with the Performance API in the same browser session.

### Current frontend measurements — 2026-11-30

Release bundle from `tools/build-frontend.sh` on commit `dc96d4c`:

- WASM: 3,473,702 bytes (3.31 MiB), SHA-256
  `e51f8e63f45c98fc1980e02e6ec1938da63bfd54a329bab0d93ec0fabcfb2408`.
- JS glue: 67,610 bytes; CSS: 255,644 bytes across the five emitted stylesheets.
- Qoder built-in browser, cache-bypassing reload of `/objects/people`: response end 7.9 ms,
  DOMContentLoaded 28.0 ms, first paint/first contentful paint 188 ms, 421 DOM nodes,
  2.87 MB used JS heap, 25 resources totalling 1,261,171 transferred bytes.
- Idle frame sample: 240 frames, p50 13.3 ms, p95 15.0 ms, p99 15.3 ms, worst 15.4 ms,
  0 frames above 50 ms and 0 long tasks.
- View picker open/close: 120 frames in each state, p50 13.3 ms, p95 14.7/14.9 ms,
  p99/worst 15.2 ms, 0 frames above 50 ms; Escape closed the menu.
- Repeated overlays: 20 view-picker cycles kept DOM nodes at 421 and JS heap moved from
  2.81 MB to 2.76 MB; 393 sampled frames had p99 14.3 ms and 0 long tasks. Twenty command-menu
  cycles kept DOM nodes at 421; the two 10-cycle heap samples moved 3.04→3.19 MB then
  3.34→2.89 MB, with p99 15.3 ms and 0 long tasks, showing no monotonic growth. Ten view-picker
  cycles produced layout-shift score 0.0101 total and 0.0099 maximum.
- The load issued 20 authenticated fetch/XHR requests. All 26 observed network entries
  returned 2xx, with 0 console errors. The only console warning is the existing Chromium
  `integrity` preload warning. The build still reports the known missing `target_features`
  warning caused by `strip = true`.

Still required after this measurement: N+1 counts and `EXPLAIN (ANALYZE, BUFFERS)` on
record/list/relation paths, queue latency and worker throughput, long-list render counts,
repeated overlay memory growth, layout shifts and full network waterfalls.

## Query-plan probe — 2026-11-30

The largest existing `person` table in `twenty_ref` has 12 rows, so plans on the live six-row
People workspace are not representative. A session-local temporary table with 100,000 rows,
the same `createdAt`/`deletedAt`/email/name columns and the existing partial unique email index
produced these `EXPLAIN (ANALYZE, BUFFERS)` results:

| Scenario | Plan | Execution |
| --- | --- | ---: |
| `ORDER BY createdAt DESC,id ASC LIMIT 60` | Seq Scan + top-N heapsort | 9.543 ms |
| live-row `count(*)` | Seq Scan + aggregate | 7.045 ms |
| three-field `%Dup%` ILIKE search plus sort | Seq Scan + top-N heapsort | 28.293 ms |

Adding a partial `(createdAt DESC,id ASC) WHERE deletedAt IS NULL` index changed the sort plan
to an Index Only Scan and reduced execution to 0.023 ms on the same temporary dataset. This is
synthetic evidence for the missing-sort-index hotspot, not a production latency gate; the temp
table was dropped with its session and no reference rows were modified.

## Security-updated release measurement — 2026-11-30

Release binary built after the dependency-security merge: 15 MiB, SHA-256
`4a86f2de57d3a0b00abac59c0368b746f0ea6e880e4c72d5d808f24438e2dcb9`. The running release
server passed `findMany-first2` with 0 differences and the authenticated People page loaded with
no console errors or failed requests.

Quiet-host benchmark (`tools/parity-bench.py`, 8 workers x 250 requests per scenario):

| Scenario | Twenty rps | Nudge rps | Throughput | Twenty p99 | Nudge p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `GET /healthz` | 2,492.0 | 3,398.8 | 1.36x | 15.52 ms | 5.35 ms |
| unauthenticated `POST /graphql { __typename }` | 1,313.2 | 8,845.8 | 6.74x | 92.53 ms | 1.86 ms |

Both sides returned zero errors. An earlier concurrent-build run was load-noise dominated and
is superseded by these quiet-host numbers. Frontend release WASM size, frame/long-task metrics,
N+1 counts and `EXPLAIN (ANALYZE, BUFFERS)` remain required on the final merged frontend.

## Webhook queue probe — 2026-11-30

Release server against isolated Postgres/Redis and a local HTTP sink:

- 30 `createCompany` mutations with 10 workers produced 30 deliveries in 881 ms (34.0/s).
  Event-to-receiver latency was p50 122.28 ms, p95 245.23 ms, p99/max 245.26 ms.
  All 30 event IDs were unique; all HMAC signatures, event names, record IDs and secret omission
  checks passed.
- A 200-record/20-worker run delivered 123 events within 60 seconds. The server log then showed
  roughly one delivery every 1.09 seconds after the initial burst, consistent with the configured
  per-webhook rate limit rather than worker starvation. This run is a rate-limit observation,
  not a 200-event throughput result.
- A 200-record `createCompanies` mutation produced zero webhook deliveries. The GraphQL
  `CreateMany` branch returns records but does not call `publish_record`; this is a correctness
  gap tracked separately, not a queue failure.

## Email queue retry probe — 2026-11-30

A verification email was queued with `IS_EMAIL_VERIFICATION_REQUIRED=true` against a local SMTP
sink that returned `451` for the first two recipient attempts and `250` on the third. The worker
attempted delivery at 0, 4,822.79 ms and 10,909.15 ms; retry delays were 4,822.79 ms and
6,086.36 ms, and the message was accepted after 10,909.89 ms. The subject was present and no
credential or token was printed.
