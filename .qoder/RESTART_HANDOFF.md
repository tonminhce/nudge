# Qoder restart handoff

Captured: 2026-11-30 18:03 UTC+7.

## Resume first

- Primary coordinator session: `bdc23a54-efd4-44d2-b988-0ae5bae04171` (`Đọc session ID zcode`).
- Authority endpoint for every Qoder session below: `1012f704-a240-44de-a56b-788814240c73`.
- Active goal: autonomous production-ready Rust migration of Twenty CRM 2.61.0 into Nudge.
- Goal progress at capture: 83/100 turns, 17 remaining. If restart pauses it, only the user can run `/goal resume`.
- After restart, tell the coordinator: `Read .qoder/RESTART_HANDOFF.md and resume the active migration goal. Preserve every worktree and uncommitted diff.`

## Verified baseline

- Main worktree: `/Users/tonminh-mac/Documents/GitHub/nudge`.
- Main branch: `main`.
- Main HEAD: `be6144dd3b09273fa6a50749e68303c6959e2967` (`Merge end-to-end email verification flow coverage`).
- Main status: only untracked `.qoder/`; no tracked source changes.
- Hosted CI run `46389178219`: success at `be6144d`; fmt/clippy/tests, auth e2e, and DB-gated suites passed.
- Exact upstream: `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0` at `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`.
- Reference container: `twenty-ref`, image `twentycrm/twenty:v2.61.0`, digest `sha256:4c18f083971ac3c2ce196f61bd0241658f682cdadddfb727a97029dd4ebe4842`, URL `http://127.0.0.1:3001`.
- Nudge release server: PID `22630`, `http://127.0.0.1:3000`, healthy.
- Merge scratch server: PID `60545`, `http://127.0.0.1:3023`, healthy.
- Additional debug server PID `50559` was present; identify before stopping.
- Disk after cache cleanup: about 85 GiB free. Removed only inactive `target/debug/incremental` caches, never source or databases.

## Qoder sessions currently running

### 1. Bulk record events / webhook role filtering

- Session: `16e85538-1471-5149-a6aa-c0bd051df570` (`Continue bulk-record-events work`).
- State: running; one background process; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-bulk-events`.
- Branch/HEAD: `feature/bulk-record-events` at `bf41c50655f8c3177c246775f3e2b571c003b472`.
- Dirty: 16 files, including webhook dispatch/service/queue, permissions, metadata handlers, GraphQL, docs.
- Implemented: webhook `roleTarget` resolution, no-role skip, per-role readable/masked event cache before queue, role-filtered webhook CRUD binding.
- Main review found a remaining critical bug and sent it to the session:
  - `dispatch_record_events` enqueues record events without pre-admission.
  - Record jobs are created with `rate_limit_admitted=false`; worker later admits them.
  - Must filter, admit, slice, then enqueue; admitted record jobs must be marked `rate_limit_admitted=true` and never re-admitted by the worker.
  - Add dispatch→queue→worker exhausted-bucket regression.
- Earlier queue test failure was cross-lane Redis pollution; session moved to isolated metadata Redis.
- Active test process at capture: `bash tools/test-workspace.sh` PID `67074`, child Cargo PID `67156` running `webhook::queue`.

### 2. File attachment lifecycle

- Session: `93d3b14b-6b81-5546-a5ee-47af98a04b5c` (`Finish file attachment work`).
- State: running; two background processes; no pending permission prompt.
- Worktree owned by Qoder: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-file-attachment`.
- Branch/HEAD: `feature/file-attachment-ui` at `eea6ddc10a3f1a8a0ae02f40f5b91bb4e05e6d19`.
- Dirty: 8 files in front-app, front-core, server upload and GraphQL.
- Independent reviewer completed and five blockers were sent:
  1. Register upload ID immediately after `createFileUpload` so unmount/navigation cancellation can abort in-flight uploads.
  2. Expiry cleanup must atomically condition row deletion on still-temporary/unexpired state before deleting objects; add claim race test.
  3. Abort must enforce uploader/principal ownership, not only workspace `UPLOAD_FILE`; define API-key behavior and add two-user test.
  4. Keep tombstone until storage deletion succeeds; abort retries must be idempotent; test injected storage failures.
  5. FILES projection must support partial/empty selections and emit `FileObject`, not `File`.
- Existing permission, S3, ownership, pending/reuse/detach work must be preserved.

### 3. Application rate limiting and agent identity

- Session: `eba35425-822a-5169-a544-5d528ec936f4` (`Port rate limiting to Rust`).
- State: running; one background process; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-rate-limits`.
- Branch/HEAD: `feature/rate-limiting` at `9e94dc97a6a9780f14f1832226469a5a57bedf08`.
- Dirty: 19 files across auth, permissions, rate-limit middleware, actors, create, webhook and docs.
- Independent reviewer completed and four blockers were sent:
  1. `agentId` currently replaces main member roles with agent limiting roles; retain member main roles, intersect application role, deny missing agent roles, check pending users first.
  2. Application-role intersection fails when member already has the role or has no roles; collapse to shared application role and never promote limiting roles into an existing main principal.
  3. Malformed present `agentId`/`userId`/`userWorkspaceId` silently become `None`; reject malformed claims.
  4. CI DB job does not run new auth/permission/create DB tests; add authenticated API-key test and dispatch→queue→worker no-re-admission test.
- Verified good: singular `workspaceMember`, Redis fail-closed behavior, webhook metadata pre-admission, actor serialization.
- Active targeted test process at capture: Cargo PID `70199`.

### 4. GraphQL GroupBy / channel visibility

- Session: `be961204-f833-5a81-a391-a718cb5a0b04` (`Finish GraphQL GroupBy resolver`).
- State: running; one background process; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-visibility`.
- Branch/HEAD: `feature/channel-visibility-completion` at `74dfe10dbe887cc7cc1df95d8079d4a4e8eeecdd`.
- Dirty: 14 files across CI, test results, permissions, GraphQL, filters, aggregate/group-by/find-many/RLS and test support.
- Implemented: deterministic per-group record pagination, typed GraphQL GroupBy inputs, REST option/order parity, relation target RLS, restricted-field fail-closed behavior.
- Removed 38 branch-added Rust comment lines after hard-rule review.
- Latest blocker was environmental `PoolTimedOut` while rate-limit/webhook lanes used the same Postgres container; rerun with isolated DB after restart.
- Active DB test process at capture: Cargo PID `74705`.

### 5. Kanban parity

- Session: `8d41a582-b19e-51bd-aaf2-37338788557f` (`Kanban parity work continuation`).
- State: running; four background processes; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-kanban`.
- Branch/HEAD: `feature/kanban-parity` at `3e74300ac37d196c429060ba4802b37155786ce0`.
- Dirty: 6 files plus untracked `rust/tools/verify-kanban-pagination.mjs`.
- Verified commits already on branch: API-key VIEWS principal, all view-child guards, private-view ownership, before-image locked-field denial.
- Remaining: per-column pagination/fetch-more, atomic filter/sort replacement/view copy, comment cleanup, final browser/gates.
- Session cleared its own stale incremental cache after ENOSPC and is rebuilding.

### 6. Standard application content seeding

- Session: `8cd14e45-f2e3-5e6b-a5f1-42492e041dff` (`Rust CRM content seeding worktree`).
- State: running; three background processes; four queued turns; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-standard-content`.
- Branch/HEAD: `feature/standard-application-content` at `10a54184844a36cfcc288feef585da747c01e8dc`.
- Dirty: 5 files: baseline JSON, seeder, generated definitions, capture and generator Python.
- Current uncommitted work adds recursive nested UUID markers; 71 widget markers are present.
- Main review confirmed three remaining blockers and sent them:
  1. `stored_row_id` can return an unrelated row occupying the deterministic ID; require workspace/UID/application identity match and add collision regression.
  2. Missing Admin role is still optional and commits; fail closed and add rollback test.
  3. Deferred update increments `metadataVersion` even when unchanged; update only distinct values and bump only for real changes.
- Also finish prior application/deletion scoping, `viewFilter`/`viewGroup`, parity verifier and capture credential-handle cleanup.
- Preserve prior credential-default removal and fail-closed unresolved references.

### 7. Destructive merge UI

- Session: `06594a2f-93b8-55d1-a6d9-9bfd51ce31d3` (`Fix record table accessibility`).
- State: running; one background process; two queued turns; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-merge-ui`.
- Branch/HEAD: `feature/destructive-merge-ui` at `61f8dc15405f4f392d36a7e5cc7e9542cb141a5d`.
- Dirty: 11 files across merge UI, projection/query builder, GraphQL/REST entry, merge runner and CSS.
- Six-blocker fixes are present: survivor `/object/{singular}/{id}` route, strict boolean `dryRun`, destroy semantics, child affected-row checks, currency/rich-text presence predicates, child preview projection.
- Browser evidence:
  - Run 5 passed opening, conflict priority, Add/remove navigation and pointer hit-testing, then exposed a harness timing race.
  - Manual CDP click held Configure correctly.
  - Harness was changed to DOM click only after pointer hit-test.
  - Runs 6 and 7 failed earlier at fixture sign-up HTTP 500, so they are not product parity proof.
  - Latest log: `/tmp/merge-ui-check-run7.log`.
- Do not merge until a fresh full browser run proves preview, child effects, confirmation, permanent merge, survivor show route, index removal, child reparenting and physical deletion.

### 8. Workflow trigger pipeline

- Session: `d87dedfe-3709-5539-a5bb-8873a0470804` (`Port workflow trigger pipeline`).
- State: running; two background processes; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-workflows`.
- Branch/HEAD: `feature/workflow-trigger-pipeline` at `39e0b80e6af49f60e62de1dd5e96e3315084e512`.
- Dirty: 23 files across auth lifecycle, events, permissions and workflow implementation.
- Independent full-file reviewer completed: 117 workflow tests pass; full trigger/`nextStepIds` snapshots are fixed, but do not merge.
- Seven blockers were sent:
  1. No production run worker; queued runs stay `ENQUEUED`.
  2. Outbox/recovery not durable; creation/enqueue split, transient enqueue terminally fails, stale claim incomplete.
  3. Destroyed records bypass record ACL; evaluate `properties.before`.
  4. Run actor context is `{}`; persist workflow application identity and reject inactive apps.
  5. Per-rule field masks union all rules instead of matching rules only.
  6. Crash exhaustion resets through recovery; persist attempts and terminally fail exhausted DB runs.
  7. `APPLICATION_ACCESS` token unsupported; add independently of API speed limiting.

### 9. Runtime field validation

- Session: `31f849c5-d280-56ba-a1ce-dedbbf0b9afb` (`Continue field validation work`).
- State: running; two background processes; one queued turn; no pending permission prompt.
- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-validation`.
- Branch/HEAD: `feature/field-validation-rules` at `b966de93509b95faf0b969c5ef8c4f769e7d8372`.
- Dirty: 21 files across metadata, query runners, validation and untracked live tooling.
- Current reported state: merge preserved, clippy clean, 76 validation tests passed; relation snapshot key mismatch was found and fixed.
- Remaining: finish upsert/nested-relation atomicity, option fallback/inactive/override semantics, evaluator parity, soft-deleted relation targets, live GraphQL/REST parity tests and full gates.

### 10. Coordinator / integration

- Session: `bdc23a54-efd4-44d2-b988-0ae5bae04171` (`Đọc session ID zcode`).
- State: running; this is the primary review/integration session.
- Responsibilities: independent review, gate verification, merge/push only verified progress, maintain evidence and handoffs.
- Do not delegate understanding; inspect actual diffs and test results before merging.

## Ready/cold project sessions

- `0f9f6087-fc36-52ae-a748-c43c3e3e9474` (`Animation parity work`): ready, no processes. Session reports pushed `19c7ffd` with all gates green; local animation worktree currently shows `fe7e04d`, so verify remote/local state after restart before further work.
- `4aa78389-c45b-52d8-aad5-6daf2755c479` (`Fix SAML test gaps`): cold, no processes. Auth e2e real verification flow is already merged into main; no current action.
- `3ac07819-7b15-4f65-b948-c0e8da03f952` (`Rust port continuation`): cold, no processes. Older interrupted view-mutation work; do not resume unless explicitly needed.

## Validation-management review

- Worktree: `/Users/tonminh-mac/Documents/GitHub/nudge-wt-validation-management`.
- Branch/HEAD: `feature/validation-rule-management` at `b2968a8c0df441fac8f338e2c1aa1b832abeb07c`.
- Dirty: 9 files across frontend settings/validation UI and metadata API.
- A new independent reviewer was running when this handoff was captured. Its result was not yet available; rerun this review after restart.
- Earlier review already requested: strict boolean `isActive`, nonblank name/message, description field, delete confirmation, create/update error propagation, exact GraphQL schema/auth tests.

## Codex/GPT lanes outside Qoder

- Codex app was at usage limit; do not assume queued input was submitted.
- `Add file attachment UI` session had the five new file blockers typed but unsent because quota exhausted.
- GPT worktree `/Users/tonminh-mac/Documents/GitHub/nudge-wt-file-attachment-gpt` is dirty on `feature/file-attachment-hardening-gpt` at `2cccf0c`.
- GPT visibility worktree `/Users/tonminh-mac/Documents/GitHub/nudge-wt-visibility-gpt` is dirty on `feature/visibility-hardening-gpt` at `457c14b`; latest Codex status was Docker API 500 during isolated DB creation.
- GPT Kanban worktree `/Users/tonminh-mac/Documents/GitHub/nudge-wt-kanban-gpt` is dirty on `feature/kanban-hardening-gpt` at `a10a50b`; latest Codex status was rebuilding after ENOSPC.
- Codex destructive-merge session reports pushed `c8b97a3`, but Qoder merge worktree has newer uncommitted six-blocker changes; do not overwrite either line.

## Clean branches already pushed

- `feature/export-records` at `fb598ac`.
- `feature/metadata-event-completion` at `4aadb53`.
- `feature/parity-harness-token-fix` at `d99a1db`.
- `feature/security-advisory-fixes` at `8813999`.
- `feature/webhook-regression-coverage` at `d91286f`.
- `feature/email-templates` at `72ffa6e`.

## Hard constraints

- Never automate credential entry in the browser; secret-bearing login requires user handoff.
- Never print or commit credentials/secrets, including `provider_config.json`, `credentials.json`, or local router database.
- Extract `APP_SECRET` programmatically without echoing it; credential handles in `/tmp` must be mode 0600 and deleted at run end.
- No writes/deletes to `twenty_ref`.
- Do not drop the 42 Postgres databases without explicit confirmation.
- Do not delete reference/test database rows without explicit approval.
- No force-push, no `--no-verify`, no amending published commits.
- No code comments, mocks or placeholders.
- Commit/push only after verified gates; main agent must inspect actual changes.
- Do not claim full completion until quality, integration, e2e, schema-equivalence, UI, backend, security and performance gates pass.

## Standard gates

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p nudge-front-app --target wasm32-unknown-unknown
bash tools/test-workspace.sh
cargo audit
```

## Immediate next actions after restart

1. Read this file in the coordinator session and confirm goal state.
2. Collect/re-run the validation-management review.
3. Check bulk-events pre-admission fix and isolated Redis test result.
4. Check rate-limit role-intersection/malformed-claim fixes.
5. Check standard-content collision/Admin/metadataVersion fixes.
6. Check file-attachment five lifecycle fixes.
7. Check workflow seven production blockers.
8. Re-run merge browser suite with a fresh fixture after confirming sign-up is healthy.
9. Merge only clean, independently reviewed, fully gated branches; rebuild release server afterward.
