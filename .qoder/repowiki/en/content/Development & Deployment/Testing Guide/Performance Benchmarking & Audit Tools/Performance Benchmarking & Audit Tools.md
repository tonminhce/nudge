# Performance Benchmarking & Audit Tools

<cite>
**Referenced Files in This Document**
- [perf-build-fixtures.py](file://rust/tools/perf-build-fixtures.py)
- [perf-seed-dataset.py](file://rust/tools/perf-seed-dataset.py)
- [perf-mint-token.py](file://rust/tools/perf-mint-token.py)
- [perf-record-query.py](file://rust/tools/perf-record-query.py)
- [perf-sql-proxy.py](file://rust/tools/perf-sql-proxy.py)
- [perf-sql-count.py](file://rust/tools/perf-sql-count.py)
- [perf-grid-scroll.mjs](file://rust/tools/perf-grid-scroll.mjs)
- [baseline-2026-12-01.json](file://rust/parity/performance/baseline-2026-12-01.json)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Performance Measurement Stack](#performance-measurement-stack)
3. [Dataset and Fixture Preparation](#dataset-and-fixture-preparation)
4. [Authentication and Token Minting](#authentication-and-token-minting)
5. [Record Query Replay](#record-query-replay)
6. [SQL Statement Counting](#sql-statement-counting)
7. [Grid Scroll Measurement](#grid-scroll-measurement)
8. [Baseline and After/Baseline Measurements](#baseline-and-afterbaseline-measurements)
9. [Workflow Diagrams](#workflow-diagrams)
10. [Operational Notes](#operational-notes)
11. [Limitations and Unsupported Claims](#limitations-and-unsupported-claims)
12. [Conclusion](#conclusion)

## Introduction

The performance measurement stack under `rust/tools` provides a deterministic workflow for comparing a Nudge port implementation with its reference counterpart. Rather than relying on manual timing, the tools combine seed data generation, authenticated GraphQL replay, database wire capture, SQL statement counting, and browser scroll profiling into repeatable JSON artifacts.

The baseline artifact `rust/parity/performance/baseline-2026-12-01.json` records dataset composition, server configuration, sequential and concurrent latency percentiles, statements per request, PostgreSQL execution plan buffers, CPU sampling attribution, and conclusions derived from the measured server binary. Subsequent measurements in the same directory are intended to be compared against this baseline while documenting their own label, date, and environment.

This document explains each tool’s purpose, inputs, outputs, and constraints. It also identifies where requirements from the prompt are directly verified by repository evidence and where they cannot yet be confirmed.

**Section sources**
- [baseline-2026-12-01.json:1-73](file://rust/parity/performance/baseline-2026-12-01.json#L1-L73)

## Performance Measurement Stack

The performance tools form one pipeline rather than isolated experiments.

| Step | Tool | Primary Responsibility | Principal Input | Principal Output |
|---|---|---|---|---|
| 1 | `perf-seed-dataset.py` | Create deterministic records under a workspace schema | PostgreSQL connection, target database name | Upserted company and person rows and metadata counts |
| 2 | `perf-mint-token.py` | Produce a persisted authentication token | Parity credentials file, port origin | File-mode `0600` token payload |
| 3 | `perf-build-fixtures.py` | Expand captured wire requests into scenario labels | Captured side fixtures | Labelled find and aggregate scenarios |
| 4 | `perf-record-query.py` | Measure sequential and concurrent GraphQL latency | Origin, token file, fixtures | Per-scenario percentiles and row totals |
| 5 | `perf-sql-proxy.py` | Log PostgreSQL Parse, Query, and Bind events | Proxy listen address, upstream PostgreSQL | Appended JSONL event lines |
| 6 | `perf-sql-count.py` | Attribute SQL statements to recorded HTTP samples | Bench module, fixtures, proxy log, state | Statement kinds, totals, and raw statements |
| 7 | `perf-grid-scroll.mjs` | Measure DOM mutations, frames, long tasks, and network activity during grid scrolling | DevTools port, origin, token state | Frame, mutation, scroll, and operation metrics |

The design deliberately separates timing-sensitive measurement from count-sensitive inspection:

- Latency and throughput run against the direct server port because `perf-sql-proxy.py` adds latency of its own.
- Statement counting runs through the proxy so that every statement-bearing message can be associated with a sample interval.
- Fixture expansion keeps both applications working from shape-compatible requests; only variable values differ per scenario.

```mermaid
flowchart TD
    Seed["perf-seed-dataset.py<br/>deterministic upsert"] --> Database["PostgreSQL workspace schema"]
    Credentials["Parity credentials"] --> Token["perf-mint-token.py"]
    Token --> StateFile["Token state file"]
    Capture["Captured wire requests"] --> Fixtures["perf-build-fixtures.py"]
    Fixtures --> Scenarios["Labelled scenario list"]
    Scenarios --> Bench["perf-record-query.py"]
    StateFile --> Bench
    Bench["Sequential and concurrent phases"] --> Timing["Latency JSON report"]
    Server["Nudge port server"] --> Proxy["perf-sql-proxy.py"]
    Proxy["Parse, Query, Bind log"] --> Counter["perf-sql-count.py"]
    Timing --> Baseline["rust/parity/performance/*.json"]
    Counter --> Baseline
    Browser["perf-grid-scroll.mjs<br/>CDP trace"] --> Baseline
```

**Diagram sources**
- [perf-seed-dataset.py:1-140](file://rust/tools/perf-seed-dataset.py#L1-L140)
- [perf-mint-token.py:1-74](file://rust/tools/perf-mint-token.py#L1-L74)
- [perf-build-fixtures.py:1-89](file://rust/tools/perf-build-fixtures.py#L1-L89)
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)
- [perf-sql-proxy.py:1-200](file://rust/tools/perf-sql-proxy.py#L1-L200)
- [perf-sql-count.py:1-140](file://rust/tools/perf-sql-count.py#L1-L140)
- [perf-grid-scroll.mjs:1-200](file://rust/tools/perf-grid-scroll.mjs#L1-L200)
- [perf-grid-scroll.mjs:201-300](file://rust/tools/perf-grid-scroll.mjs#L201-L300)

**Section sources**
- [perf-build-fixtures.py:1-89](file://rust/tools/perf-build-fixtures.py#L1-L89)
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)
- [perf-sql-proxy.py:1-200](file://rust/tools/perf-sql-proxy.py#L1-L200)
- [perf-sql-count.py:1-140](file://rust/tools/perf-sql-count.py#L1-L140)
- [perf-grid-scroll.mjs:1-300](file://rust/tools/perf-grid-scroll.mjs#L1-L300)

## Dataset and Fixture Preparation

### Deterministic Record Seeding

`perf-seed-dataset.py` connects to a PostgreSQL instance and performs idempotent seeding. Its documented behavior is:

- Discover the first workspace schema in the target database.
- Create or replace a deterministic UUID helper based on the input seed and integer position.
- Insert companies with decreasing timestamps relative to the current time.
- Insert people linked to a modulo-derived company, with deterministic names, job titles, positions, and emails.
- Use `on conflict` upserts so reruns land on the same rows.
- Print the schema name and final counts for people, companies, and people with a company.

Parameters:

| Argument | Type | Default | Behavior |
|---|---|---|---|
| `database` | positional | required | Target PostgreSQL database |
| `--people` | integer | `2000` | Number of person rows |
| `--companies` | integer | `200` | Number of company rows |

Environment and connection behavior:

| Setting | Source | Value when not set |
|---|---|---|
| `PG_HOST` | code | `127.0.0.1` |
| `PG_PORT` | environment `NUDGE_PG_PORT` | `5444` |
| `PG_USER` | code | `postgres` |
| `PG_BIN` | code | `/opt/homebrew/opt/postgresql@17/bin` |
| `PGPASSWORD` | environment | `postgres` |

The `perf_uuid` function derives a version-4–like UUID layout from MD5 substrings. Because it uses an immutable SQL function plus a fixed seed, repeated runs do not create duplicate identities unless the seed sequence changes.

A notable constraint is that the seed script targets only the port database. The reference instance is explicitly treated as read-only and is never modified by this script.

**Section sources**
- [perf-seed-dataset.py:1-140](file://rust/tools/perf-seed-dataset.py#L1-L140)

### Scenario Fixture Generation

`perf-build-fixtures.py` transforms captured grid-request payloads into label-driven scenarios. The captured format maps a side name to a list of GraphQL request bodies containing at least:

- `query`
- `operationName`
- `variables`

The fixture builder:

1. Selects one request that contains `edges`.
2. Selects one aggregate request that contains `totalCount` but no `edges`.
3. Declares variables by scanning `$` identifiers in the query header.
4. Produces six labelled scenarios per side:
   - `find_page1`
   - `find_filtered`
   - `find_deep_page`
   - `find_large_page`
   - `agg_all`
   - `agg_filtered`

Each output scenario contains:

- `label`
- deep-copied GraphQL `query`
- merged variables filtered through declared parameters
- optional null-valued variables removed before serialization

Arguments:

| Argument | Type | Default | Purpose |
|---|---|---|---|
| `--in` | path | required | Captured source fixtures |
| `--out` | path | required | Written scenario fixtures |
| `--limit` | integer | `60` | Default page limit |
| `--offset` | integer | `1500` | Deep pagination offset |
| `--filter-value` | string | `Role 3` | Job title prefix used by the filtered scenario |

The comment states that only variables change between sides, so both apps serve matching shapes while the row count is reported per side. This avoids comparing a port-specific query shape against a reference-specific one.

**Section sources**
- [perf-build-fixtures.py:1-89](file://rust/tools/perf-build-fixtures.py#L1-L89)

## Authentication and Token Minting

### Port Token Minting

`perf-mint-token.py` logs into the port server, exchanges the login response for access tokens, and writes them to a secure file.

Supported arguments:

| Argument | Environment Variable | Default | Behavior |
|---|---|---|---|
| `--origin` | none | required | Target server origin |
| `--workspace-id` | none | none | Optional workspace override |
| `--creds` | `NUDGE_CREDS` | `/tmp/nudge-parity-creds.json` | Parity credentials file |
| `--out` | none | `/tmp/nudge-token-perf.json` | Token output path |
| `--host-header` | `NUDGE_HOST_HEADER` | none | Host header forwarded to the port |

Minting flow:

```mermaid
sequenceDiagram
    participant User as "Perf runner"
    participant Creds as "Creds file"
    participant Port as "Port /auth/login-token"
    participant Tokens as "Port /auth/tokens"
    participant Disk as "Output token file"

    User->>Creds: Read email and password
    User->>Port: POST login-token body
    Port-->>User: Login token plus workspaceId when present
    User->>Tokens: Exchange login token
    Tokens-->>User: accessToken and optional refreshToken
    User->>Disk: Write origin, token, workspaceId, hostHeader
    Note over Disk: File permissions changed to 0600
```

Key security and transport behaviors:

- Credentials come from the supplied creds path or environment variable.
- The token is written in mode `0600`.
- Token contents are printed only as a destination path, not as token text.
- HTTP errors return status code and truncated body for debugging.
- A stored `hostHeader` is preserved alongside the token so later benchmarks reuse the same routing context.

The documentation objective mentions `mint-port-token.py`, but this repository only contains `perf-mint-token.py`. No separate `mint-port-token.py` was found in the analyzed tree. Any external command with that exact name is therefore not part of this repository’s verified toolset.

**Section sources**
- [perf-mint-token.py:1-74](file://rust/tools/perf-mint-token.py#L1-L74)

## Record Query Replay

`perf-record-query.py` measures two phases for each fixture request body:

1. Sequential latency with warmup.
2. Concurrent latency with pooled threads.

### Sequential Phase

The sequential phase:

- Sends `samples + warmup` requests.
- Discards warmup samples.
- Collects elapsed milliseconds.
- Records GraphQL error presence.
- Resolves row count for either `people.edges` or `people.totalCount`.

### Concurrent Phase

The concurrent phase creates `workers` threads, each issuing `per_worker` requests. It then computes:

- Latency percentiles
- Requests per second
- Failure counts grouped by failure reason

HTTP responses are normalized into three fields:

| Field | Meaning |
|---|---|
| Latency | Milliseconds computed from `time.perf_counter()` |
| Failure | `graphql-errors`, `http-N`, or exception type name |
| Payload | Response structure when present |

Row resolution supports:

- GraphQL `data.people.edges.length`
- GraphQL `data.people.totalCount`
- Missing or non-object payloads, which yield `None` and are excluded from result reporting

Percentile computation returns:

| Key | Calculation |
|---|---|
| `count` | Sample size |
| `p50_ms` | Median |
| `p95_ms` | Approximate 95th index |
| `p99_ms` | Approximate 99th index |
| `max_ms` | Last sorted value |
| `mean_ms` | Arithmetic mean |

Benchmarks include:

| Option | Default | Role |
|---|---|---|
| `--origin` | required | Target GraphQL origin |
| `--token-file` | none | Optional token file |
| `--fixtures` | required | Labelled scenarios |
| `--side` | required | Side key loaded from fixtures |
| `--samples` | `60` | Sequential samples after warmup |
| `--warmup` | `10` | Warmup requests |
| `--workers` | `8` | Concurrent thread pool |
| `--per-worker` | `25` | Requests per worker |
| `--out` | none | Optional report output |
| `--note` | empty | Human-readable note |
| `--host-header` | none | Request Host header |

The benchmark emits a line including sequential `p50`, `p95`, `p99`, and observed rows, which makes it suitable for quick console comparison across commits.

```mermaid
flowchart TD
    LoadFixture["Load fixtures<br/>and select side"] --> LoadToken["Load token and host header"]
    LoadToken --> ForEach["For each scenario"]
    ForEach --> Sequential{"Sequential phase"}
    Sequential --> Warmup["Skip warmup samples"]
    Warmup --> Samples["Collect samples"]
    Samples --> Percentiles["Compute percentiles"]
    ForEach --> Concurrent{"Concurrent phase"}
    Concurrent --> Workers["Start thread workers"]
    Workers --> Aggregation["Aggregate latencies and failures"]
    Aggregation --> Rps["Compute requests per second"]
    Percentiles --> Result["Scenario entry"]
    Rps --> Result
    Result --> Report["JSON report per side"]
```

**Diagram sources**
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)

**Section sources**
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)

## SQL Statement Counting

### Wire Proxy

`perf-sql-proxy.py` listens on a TCP socket, accepts a PostgreSQL client startup handshake, optionally negotiates SSL rejection (`N`), and forwards traffic to the real PostgreSQL server while logging statement-bearing messages.

It recognizes:

| Message | Code | Logged Information |
|---|---|---|
| Query | `Q` | Plaintext SQL |
| Parse | `P` | Prepared statement SQL |
| Bind | `B` | Parameter list |

Logging output is appended as JSONL lines:

| Field | Value |
|---|---|
| `t` | High-resolution monotonic timestamp |
| `wall_ms` | Wall-clock millisecond |
| `event` | `query`, `parse`, or `bind` |
| `sql` | Statement text |
| `params` | Bound parameter array or `null` |

Proxy behavior includes:

- Exact-length reads for extended-protocol headers.
- Best-effort Bind parameter decoding.
- Per-client threading so multiple bench clients can be measured concurrently.
- Downstream pump thread forwarding server responses.
- `SO_REUSEADDR` binding and graceful shutdown handling.

Important operational rule documented in the code: **the proxy adds latency**. Therefore, use the direct port for timing and the proxy port for statement counting. The default upstream remains `127.0.0.1:5444`; the default proxy listener is `127.0.0.1:5445`.

**Section sources**
- [perf-sql-proxy.py:1-200](file://rust/tools/perf-sql-proxy.py#L1-L200)

### Statement Classification and Counting

`perf-sql-count.py` combines the benchmark module with the proxy log to attribute statements to a specific fixture label.

Because the proxy continuously appends events, the counter maintains an offset file so the same JSONL stream can be reused without reprocessing earlier sections.

Statement normalization:

1. Collapse internal whitespace.
2. Extract leading verb from SQL keywords such as `select`, `insert`, `update`, `delete`, `with`, transaction verbs, DDL verbs, and other words when no keyword matches.
3. Extract the first quoted or unquoted table name after `from`.
4. Mark `count(*)` when detected.
5. Leave begin statements without a table marker.

The resulting key format is:

| Situation | Example form |
|---|---|
| Selection | `SELECT tablename` |
| Update | `UPDATE tablename` |
| Aggregate detection | `SELECT tablename count(*)` |
| Begin | `BEGIN` |
| Unknown verb fallback | First uppercased word |

Inputs:

| Argument | Default | Role |
|---|---|---|
| `--origin` | required | Bench endpoint |
| `--token-file` | none | Token payload |
| `--fixtures` | required | Scenario list |
| `--side` | required | Side key |
| `--label` | none | Restrict to one scenario or process all |
| `--wire` | `/tmp/perf-sql.jsonl` | Proxy log path |
| `--state` | `/tmp/perf-sql-offset.json` | Byte offset store |
| `--repeats` | `1` | How many times the label is replayed |
| `--host-header` | none | Override host header |
| `--out` | none | Optional statement report |

Reporting fields:

| Field | Meaning |
|---|---|
| `http` | List of `(latency_ms, failure_or_none, row_count)` tuples |
| `statement_total` | Number of classified events |
| `statement_kinds` | Grouped counts |
| `statements` | Normalized SQL strings in event order |

After processing each label, the tool prints total statements, kind groups, and HTTP tuples. When an `--out` path is given, it writes a compact JSON summary keyed by label.

One subtle detail: the state file stores an object whose keys are wire paths. If the same offset file is shared across different `--wire` files, the last processed entry for a given wire path will win.

**Section sources**
- [perf-sql-count.py:1-140](file://rust/tools/perf-sql-count.py#L1-L140)

## Grid Scroll Measurement

`perf-grid-scroll.mjs` drives a real Chrome session using the DevTools Protocol. It measures:

- Initial load requests
- First data row timing
- Skeleton row reappearance dips
- Frame intervals
- Long task durations
- MutationObserver volume
- Added node counts
- Top created DOM tag types
- Scroll events
- GraphQL and metadata round trips during load and scrolling
- Selected scroll host element geometry

Command-line options:

| Option | Default | Behavior |
|---|---|---|
| `port` | `9222` | Chrome DevTools WebSocket root |
| `origin` | required | Application origin |
| `state` | none | Token/workspace state file |
| `path` | `/objects/people` | Grid route |
| `label` | `subject` | Report label |
| `steps` | `24` | Scroll steps |
| `stepPixels` | `120` | Pixels advanced per step |
| `out` | none | JSON report path |
| `reference` | false | Use reference storage keys and skip seeding |
| `throttle` | `1` | CPU throttling rate applied via `Emulation.setCPUThrottlingRate` |

Initial setup steps:

1. Connect to `http://127.0.0.1:port/json/list`.
2. Find a non-devtools page.
3. Open a DevTools WebSocket.
4. Enable Network, Page, and Runtime domains.
5. Disable cache.
6. Optionally apply CPU throttling.
7. For non-reference sessions, navigate to `/welcome`, wait for complete, and write token, workspace ID, and server URL to `localStorage` using expected port keys.
8. Navigate to the requested path.
9. Wait for `document.readyState === 'complete'`.
10. Wait until more than two `[role="row"]` elements exist.

Before scrolling, the script collects a 50-sample timeline recording DOM row counts and skeleton row counts. It infers:

- `firstDataRowAtMs`: first sample where live rows exceed skeletons by more than five.
- `skeletonReappearances`: samples where skeleton count transitions from zero to nonzero.

Scroll loop:

For each step, the script captures mutation counters, added nodes, role row count, scrollTop, and scroll event count. It then increases scrollTop by `stepPixels`, waits `120 ms`, and samples again. Differences produce per-step statistics.

After scrolling completes, it disables observers and collects frame timing percentiles, long task durations, mutation totals, top eight node tags, selected scroll host element class and dimensions, skeleton rows, role rows, and cell rows.

Network interception tracks GraphQL and metadata requests, operation names, and root field names matched from the body query. The initial load section reports operations and their offsets relative to navigation. The scroll section reports additional requests issued during scrolling and per-step scroll measurements.

```mermaid
sequenceDiagram
    participant Runner as "perf-grid-scroll.mjs"
    participant DevTools as "Chrome /json/list"
    participant Page as "Browser Page"
    participant App as "Application"
    participant Backend as "GraphQL/metadata server"

    Runner->>DevTools: GET json/list
    DevTools-->>Runner: Target webSocketDebuggerUrl
    Runner->>Page: Enable Network/Page/Runtime
    Runner->>App: Navigate to welcome or path
    App-->>Backend: Load requests
    Backend-->>App: GraphQL and metadata responses
    Runner->>Page: Start frame, long task, and mutation observers
    Runner->>Page: Execute scroll steps
    Page-->>Runner: Row, mutation, and timing samples
    Runner->>Backend: Additional requests during scroll
    Backend-->>App: Responses during scroll
    Runner-->>Runner: Build and write JSON report
```

**Diagram sources**
- [perf-grid-scroll.mjs:1-200](file://rust/tools/perf-grid-scroll.mjs#L1-L200)
- [perf-grid-scroll.mjs:201-300](file://rust/tools/perf-grid-scroll.mjs#L201-L300)

**Section sources**
- [perf-grid-scroll.mjs:1-300](file://rust/tools/perf-grid-scroll.mjs#L1-L300)

## Baseline and After/Baseline Measurements

The baseline file documents the controlled starting point used for subsequent comparisons.

### Baseline Structure

| Section | Verified Content |
|---|---|
| `capturedAt` | ISO-like local timestamp |
| `dataset.database` | `nudge_perf` |
| `dataset.workspaceId` | Specific workspace ID |
| `dataset.schema` | Workspace schema name |
| `dataset.people` | `2001` |
| `dataset.companies` | `200` |
| `dataset.peopleWithCompany` | `2000` |
| `dataset.jobTitleBuckets` | `19` |
| `server.binary` | Release server binary path |
| `server.commit` | Git commit |
| `server.buildProfile` | `release` |
| `server.port` | `3199` |
| `server.poolMaxConnections` | `10` |
| `server.tokioWorkers` | `10` |
| `server.machine` | Apple M4, 10 cores |
| `reference.binary` | Twenty 2.61.0 node server |
| `reference.dataset` | One person row |
| `reference.aggregatePeopleP50Ms` | `14.7` |
| `reference.findManyPeopleP50Ms` | `17.28` |
| `reference.note` | Context-only comparison |
| `latencyMs` | Six labeled scenarios with p50, p95, p99, concurrent rps, concurrent P95 ms, and rows or total count |
| `fixedCostMs` | Small operation timings plus interpretation |
| `statementsPerRequest` | Statements per scenario and conclusion about no N+1 |
| `explainAnalyzeBuffers` | Execution and planning milliseconds with shared buffer hit counts |
| `cpuAttribution` | Sampling method, busy vs idle samples, allocator, lock wait, metadata clone/drop, JSON serde, and runner schema build percentages |
| `conclusions` | Four summary conclusions |

### Baseline Findings

The baseline confirms the following claims directly supported by the file:

- The dataset contains 2001 people, 200 companies, and 2000 people linked to a company.
- Job titles span 19 buckets.
- The measured Nudge port sends two SQL statements per cold grid page and effectively zero per row.
- The aggregate path can avoid an extra statement because a cached count matches the filter.
- The grid page selects nested relations with a single batched `ANY` array rather than one statement per row.
- CPU sampling attributes allocation and memory usage as roughly 52.2 percent of busy samples and lock waiting as roughly 32.0 percent.
- Throughput at eight concurrent requests is around 100 requests per second.
- The difference between port and reference is described as not caused by query shape.

### Other Performance Artifacts Listed by Glob

The repository snapshot shows these additional performance artifacts:

| Path | Likely Meaning Based on Name |
|---|---|
| [backend-2026-11-29.json](file://rust/parity/performance/backend-2026-11-29.json) | Earlier backend measurement |
| [cache-before-after-2026-12-01.json](file://rust/parity/performance/cache-before-after-2026-12-01.json) | Before and after cache comparison |
| [cpu-after-cache-2026-12-01.json](file://rust/parity/performance/cpu-after-cache-2026-12-01.json) | Post-cache CPU attribution |
| [fixed-cost-after-cache.json](file://rust/parity/performance/fixed-cost-after-cache.json) | Fixed cost after caching |
| [fixed-cost-fixtures.json](file://rust/parity/performance/fixed-cost-fixtures.json) | Fixed-cost test payloads |
| [grid-people-port-t1-after.json](file://rust/parity/performance/grid-people-port-t1-after.json) | Single-thread scroll measurement after change |
| [grid-people-port-t1-before.json](file://rust/parity/performance/grid-people-port-t1-before.json) | Single-thread scroll measurement before change |
| [grid-people-port-t6-after.json](file://rust/parity/performance/grid-people-port-t6-after.json) | Throttled-or-multi-thread scroll measurement after change |
| [grid-people-port-t6-before.json](file://rust/parity/performance/grid-people-port-t6-before.json) | Throttled-or-multi-thread scroll measurement before change |
| [query-port-after-cache.json](file://rust/parity/performance/query-port-after-cache.json) | Port query results after cache change |
| [query-port-after-row-json.json](file://rust/parity/performance/query-port-after-row-json.json) | Row JSON format variant |
| [query-port-before-2026-12-01.json](file://rust/parity/performance/query-port-before-2026-12-01.json) | Pre-change port query results |
| [query-port-cold-first-wave.json](file://rust/parity/performance/query-port-cold-first-wave.json) | Cold start wave |
| [worker-thread-spread-2026-12-01.json](file://rust/parity/performance/worker-thread-spread-2026-12-01.json) | Worker thread distribution |

These filenames imply before/after and CPU or threading investigations. However, their detailed contents were not read for this document, so assertions beyond naming are limited to what the file names indicate. They should be compared to the baseline when interpreting performance evolution.

**Section sources**
- [baseline-2026-12-01.json:1-73](file://rust/parity/performance/baseline-2026-12-01.json#L1-L73)

## Workflow Diagrams

### Complete Benchmark Pipeline

```mermaid
flowchart TD
    subgraph Data["Data preparation"]
        SeedScript["perf-seed-dataset.py"] --> DB["PostgreSQL workspace schema"]
    end

    subgraph Auth["Authentication"]
        Creds["Parity credentials"] --> Mint["perf-mint-token.py"]
        Mint --> State["Token state file"]
    end

    subgraph Fix["Fixtures"]
        Capture["Captured wire requests"] --> Builder["perf-build-fixtures.py"]
        Builder --> Scenarios["Labelled scenarios"]
    end

    subgraph Bench["Latency benchmark"]
        Scenarios --> RecordQuery["perf-record-query.py"]
        State --> RecordQuery
        RecordQuery --> Latency["Latency and throughput JSON"]
    end

    subgraph Sql["SQL inspection"]
        DirectServer["Direct server port"] --> Proxy["perf-sql-proxy.py"]
        Proxy --> Jsonl["Proxy JSONL"]
        Jsonl --> Counter["perf-sql-count.py"]
        Counter --> Statements["Statement totals and raw SQL"]
    end

    subgraph Ui["UI measurement"]
        GridScript["perf-grid-scroll.mjs"] --> Frames["Frame and mutation metrics"]
    end

    Latency --> Results["Performance artifacts"]
    Statements --> Results
    Frames --> Results
```

**Diagram sources**
- [perf-seed-dataset.py:1-140](file://rust/tools/perf-seed-dataset.py#L1-L140)
- [perf-mint-token.py:1-74](file://rust/tools/perf-mint-token.py#L1-L74)
- [perf-build-fixtures.py:1-89](file://rust/tools/perf-build-fixtures.py#L1-L89)
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)
- [perf-sql-proxy.py:1-200](file://rust/tools/perf-sql-proxy.py#L1-L200)
- [perf-sql-count.py:1-140](file://rust/tools/perf-sql-count.py#L1-L140)
- [perf-grid-scroll.mjs:1-300](file://rust/tools/perf-grid-scroll.mjs#L1-L300)

### SQL Count Flow

```mermaid
flowchart TD
    Fixture["Fixture request"] --> BenchSend["perf-record-query.send()"]
    BenchSend --> Server["Server GraphQL endpoint"]
    Server --> Proxy["perf-sql-proxy.py"]
    Proxy --> Postgres["PostgreSQL"]
    Postgres --> Proxy
    Proxy --> Events["Append parsed, query, bind events"]
    Counter["perf-sql-count.py"] --> Events
    Counter --> Offset["State file offset"]
    Counter --> Report["Label statement report"]
```

**Diagram sources**
- [perf-sql-proxy.py:1-200](file://rust/tools/perf-sql-proxy.py#L1-L200)
- [perf-sql-count.py:1-140](file://rust/tools/perf-sql-count.py#L1-L140)
- [perf-record-query.py:1-200](file://rust/tools/perf-record-query.py#L1-L200)

### Grid Scroll Metric Collection

```mermaid
flowchart TD
    Start["Navigate to grid"] --> Ready["Wait for ready state and rows"]
    Ready --> Observer["Enable frame, long task, mutation observers"]
    Observer --> Init["Capture pre-scroll counters"]
    Init --> Loop{"More scroll steps?"}
    Loop -->|Yes| Move["scrollTop += stepPixels"]
    Move --> Pause["Wait 120 ms"]
    Pause --> Capture["Capture mutation, row, and event deltas"]
    Capture --> Append["Store step stats"]
    Append --> Loop
    Loop -->|No| Final["Disable observers and collect totals"]
    Final --> Output["Build scroll, frame, network, and DOM report"]
```

**Diagram sources**
- [perf-grid-scroll.mjs:1-200](file://rust/tools/perf-grid-scroll.mjs#L1-L200)
- [perf-grid-scroll.mjs:201-300](file://rust/tools/perf-grid-scroll.mjs#L201-L300)

## Operational Notes

### Correct Port Ordering

The measurement tools depend on stable port conventions.

| Component | Default Address |
|---|---|
| Real PostgreSQL | `127.0.0.1:5444` |
| SQL proxy | `127.0.0.1:5445` |
| Nudge benchmark server | `3199` |
| Reference server | `3001` |
| Chrome DevTools UI | `9222` or custom `--port` |
| Parallel parity worktree server example | `3000` in mint documentation |

Always run timing against the real PostgreSQL and direct server ports. Always run SQL counting through `perf-sql-proxy.py`.

### Credential Storage

The parity credential and token files may contain secrets. `perf-mint-token.py` sets file mode `0600` for its output. Users should apply equivalent protections manually for the creds file referenced by `--creds`.

### Idempotence

`perf-seed-dataset.py` uses deterministic UIDs and `on conflict` upserts. Running it multiple times does not append identical identity rows, though timestamps change because they include `now()`.

### Offset State

`perf-sql-count.py` assumes one active `--wire` file at a time. Sharing the same state file across multiple distinct wire paths can cause incorrect byte ranges if the order of processing changes.

### Fixture Shape Compatibility

`perf-build-fixtures.py` depends on exactly one `edges`-containing request and exactly one `totalCount`-only request per side. If captured wire traces have more than one of either, `next()` raises `StopIteration`.

### Concurrency Assumptions

The default bench workload launches eight workers and twenty-five requests per worker, meaning approximately two hundred concurrent GraphQL samples are attempted while sharing one outbound HTTP context per request invocation but a global shared socket pool per Python process. The tool itself does not serialize the client library-level request queue; it relies on underlying network layer behavior.

### Reference Comparison Limitation

The baseline notes that the reference dataset contains only one person row and cannot be scaled. Therefore, absolute numeric gap analysis requires care. The stated conclusion treats the gap as unrelated to query shape, not as proof that latency numbers are equal across datasets.

## Limitations and Unsupported Claims

The repository does not verify every item suggested in the documentation objective. The table below distinguishes supported behavior from items that could not be confirmed.

| Claim from Objective | Verification Status | Evidence |
|---|---|---|
| `perf-build-fixtures.py` sets up deterministic fixtures | Supported | Creates label-driven scenarios from captured wire requests while keeping side query shape compatible |
| `perf-seed-dataset.py` seeds measurable record data | Supported | Uses `perf_uuid`, `generate_series`, and `on conflict` upserts |
| `perf-mint-token.py` mints auth tokens | Supported | Authenticates and writes token file in mode `0600` |
| `mint-port-token.py` exists | Not supported | No file with this exact name was found; only `perf-mint-token.py` exists |
| `perf-record-query.py` replays wire traces | Supported | Reads labelled GraphQL fixtures and replays them sequentially and concurrently |
| `perf-sql-proxy.py` counts SQL statements per request | Partially supported | The proxy counts statements by classifying logged events; actual per-request attribution is performed by `perf-sql-count.py` |
| `perf-sql-count.py` runs counts | Supported | Groups events by leading verb and table, marks aggregates, and reports totals |
| `perf-grid-scroll.mjs` measures Grid scroll CDP | Supported | Uses DevTools Protocol to observe frames, long tasks, DOM mutations, and GraphQL requests |
| Baseline file exists | Supported | `rust/parity/performance/baseline-2026-12-01.json` contains dataset, latency, statements, buffers, and CPU attribution |
| `cpu-after-cache-2026-2026-12-01.json` exists | Supported by filename listing | Present in the analyzed tree content |
| `worker-thread-spread-2026-12-01.json` exists | Supported by filename listing | Present in the analyzed tree content |
| All named after/baseline measurements are fully analyzed | Partially supported | Their filenames imply comparisons; most contents were not read here |

## Conclusion

The Nudge performance measurement stack provides a coherent path from deterministic data seeding to timed GraphQL benchmarks, statement classification, and browser-side scroll profiling. The baseline artifact establishes a clearly dated snapshot of dataset composition, server settings, latency percentiles, SQL shape, execution-plan buffers, and CPU attribution.

The strongest characteristics of the stack are:

- Deterministic record IDs so repeated runs produce comparable shapes.
- Separate timing and statement-collection paths so proxy overhead does not corrupt latency results.
- Fixture expansion that isolates differences to variable values rather than differing queries.
- Percentage-based percentile summaries for both sequential and concurrent phases.
- Class-based SQL grouping that keeps per-row queries together instead of inflating statement counts.
- Browser profiling of frame timing, long tasks, and mutation volume across defined scroll steps.

Future improvements should keep explicit documentation of versions, ports, dataset sizes, and commit hashes alongside each after-file. That approach preserves the clarity established in the December 1 baseline and makes subsequent before/after comparisons reliable.