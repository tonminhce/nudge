# Porting status

Reference: Twenty CRM `twenty/v2.61.0`, commit
`4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`.

Status vocabulary: `NOT_STARTED`, `IN_PROGRESS`, `IMPLEMENTED`, `VERIFIED`, `BLOCKED`.
`VERIFIED` requires current evidence; stale screenshots and inherited counts do not qualify.

## Current baseline

- Workspace: `/Users/tonminh-mac/Documents/GitHub/nudge/rust`.
- Main-line baseline before the current icon slice: `aeb37cc`.
- Feature matrix: [FEATURE-PARITY.md](FEATURE-PARITY.md). At the baseline it contains
  44 `done` rows and 26 `part` rows; the matrix is authoritative over this summary.
- Full workspace gate at the baseline: 1,181 passed, 1 ignored, 0 failed
  (`bash tools/test-workspace.sh`, log `/tmp/email-durability-baseline.log`).
- Full workspace gate at the current slice: 1,328 passed, 1 ignored, 0 failed
  (`bash tools/test-workspace.sh`; nudge-core 5, front-app 94, front-core 88,
  front-ui 150, server 991).
- Record differential: 0 gaps / 0 diffs across 37 captures and 13 scenarios
  (`tools/record-parity.py`, recorded in FEATURE-PARITY.md).
- Metadata differential: 37 objects, 636 fields, 65 options, 123 indexes and
  34 search fields match the reference (`tools/metadata-parity.sh`).

## Frontend

| Unit | Status | Evidence / next action |
| --- | --- | --- |
| Complete Tabler catalog | VERIFIED | 4,187 definitions regenerated from the reference bundle; byte-identical to the previous catalog plus the upstream `data-twenty-icon` flag. Browser DOM matches for sampled icons. |
| Complete custom SVG catalog | VERIFIED | 46/46 assets pinned to the 2.61.0 commit; defaults, `IconLockCustom`, SVGR data attribute and illustration wrapper corrected. Built-reference browser differential covers 40 exported components plus three special icons; five tree-shaken assets match pinned source/raw SVG. |
| Runtime title and favicon | IMPLEMENTED | `crates/front-app/src/head.rs`; old `head-*` captures are not current certificates. |
| Dialog/Popover/Menu/Tabs | IMPLEMENTED | Shared portal/focus/keyboard contracts, nested overlay behavior, Tabs `ResizeObserver` and record-index integration are in place; browser behavior exercised. Authenticated zero-diff visual comparison and release timing remain. |
| Shared metadata/access context | IMPLEMENTED | Typed metadata extraction, single-flight workspace cache/invalidation, permission/feature context and conditional command evaluation are in place. Authenticated cache refresh remains to be exercised. |
| Record index/show | IMPLEMENTED | Metadata-derived labels, columns, show fields, search/sort, named views, the metadata filter builder, generic editors and routed record panel are in place and exercised in the browser against a live workspace session (`parity/ui/record-filter-evidence.json`); groups/aggregates/drag-and-drop remain. |
| Standard INDEX view seeding | VERIFIED | 25 deterministic workspace-scoped INDEX views and 146 ordered visible fields; idempotency, deleted-row and custom-row preservation tests pass. Pre-existing workspaces without views are repaired by the opt-in `NUDGE_STANDARD_VIEW_BACKFILL` sweep, verified on an isolated database. |
| Command menu and routed side panel | IMPLEMENTED | Metadata/object commands, context/permission/conditional filtering, hotkeys, shared overlay stacking, panel deep links/history/resize and focus restoration are in place. Authenticated visual parity remains. |
| Settings leaves | IMPLEMENTED | Seven permission-gated routes, real profile/data-model reads and persistent theme controls are in place. Members, Roles, API keys and General editors still need their backend modules. |
| Full UI/behavior/performance parity | IN_PROGRESS | See [UI_PARITY.md](UI_PARITY.md). |

## Backend

| Unit | Status | Evidence / next action |
| --- | --- | --- |
| Core schema and standard objects | VERIFIED | `tools/verify-core-schema.sh`, `tools/prove-attnum-parity.sh`, `tools/metadata-parity.sh`. |
| Record REST/GraphQL differential | VERIFIED | `tools/record-parity.py`: 0 gaps / 0 diffs at the baseline. |
| Permissions and channel visibility | IN_PROGRESS | Main read paths are wired. VERIFIED 2026-11-29 against the live reference: a criteria-limited role filters the collection read identically on both servers, and a rule without usable criteria denies it on both servers with `FORBIDDEN` / `PERMISSION_DENIED`. Channel-visibility field redaction remains. |
| Transactional email templates | VERIFIED | Golden SHA-256 table plus `tools/email-template-parity.cjs`. |
| Transactional email delivery | IMPLEMENTED | Redis-backed durable queue with a fenced worker lease, four bounded attempts, upstream backoff/jitter, retention receipts, lease renewal/recovery and a graceful drain; verified against isolated Redis 7 including an end-to-end delivery. Live SMTP parity with the reference container remains. |
| Webhook delivery | IMPLEMENTED | Record events enqueue into a Redis-backed lease/retry queue with deduplication and four workers; local delivery/retry tests pass. Live Redis/reference delivery parity remains. |
| File module | IN_PROGRESS | Local/S3 drivers, ranged reads, MIME sniffing and the SVG sanitizer are in place with traversal, symlink and SVG cases covered; remaining storage/upload behavior and live provider parity are open. |
| Wave 6/7 feature surface | IN_PROGRESS | See [BACKEND_PARITY.md](BACKEND_PARITY.md). |

## Next ordered work

1. Exact authenticated visual/interaction diff for overlays, command menu, routed
   record panel and settings; exercise metadata cache invalidation with a real session.
2. Groups, aggregates and drag/drop on top of the named views and filter builder.
3. Members, Roles, API keys and General settings backed by real APIs.
4. In parallel where file ownership permits: live SMTP delivery parity, live
   Redis/webhook parity, file-module hardening, then wave 6/7.
5. Release WASM size, initialization, frame-time, long-task and memory gates.

## Operating rules

- Read [RULES.md](RULES.md) before changing code.
- Use [PROMPT-NEXT-AGENT.md](PROMPT-NEXT-AGENT.md) when transferring the work.
- No comments in code. Prose belongs in Markdown.
- Commit and push green, independently verified slices on `main`.
- Never delete reference/test database rows or drop databases without explicit approval.
