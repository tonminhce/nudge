# #294 — the reference's `/rest/ai` controller, and the dashboard-duplication capability

Date 2026-12-04. Branch `feature/rest-dispatch-2`, base `7d2bcd69`, merged tip `c4004239`,
this folder landed in `ec11b58c`. Code: `rust/crates/server/src/routes/rest_app/ai_generate_text.rs`,
mount `rust/crates/server/src/routes/rest_app/mod.rs:68-71`, live pin
`rust/crates/server/src/routes/mod.rs` (`the_ai_mount_leaves_the_unauthenticated_frame_of_the_reference_alone`).

## Premise correction

The brief said the published ledger carries a `route-missing` row naming the AI controller, and that
`routes/mod.rs:32` is where the sibling mounts sit. Measured on the published block: **0**
`route-missing` rows and **no** `/rest/ai` row at all. `rust/UI_PARITY.md:9000` is prose in the
Residual section quoting a `REST_TODO_GROUPS` note. The route-missing leg in
`rust/tools/api-surface-diff.py` probes GET only, and `reference_handler_for` calls any
payload-bearing non-404/non-SPA answer "handler reached", so `POST /rest/ai/generate-text` was never
scored in either direction — it cannot be closed as a row, only implemented and captured.

## Reference half — `reference-probes.json`

`readProbe: true`, `window: 240`. The payloads for the non-GET legs are invalid by construction —
`{}`, `{"garbage":1}`, `[]` — no AI input DTO field appears, so no leg reaches a generation handler.
`{"garbage":1}` was sent twice, once with and once without `Content-Type: application/json`, because
the differ's own `http_probe` sends no content type for a non-GET verb and only the typed variant
would surface a 422.

| legs | reference answer |
| --- | --- |
| `POST /rest/ai/generate-text` (all payload variants, with or without content type) | 403, 131 B, `application/json; charset=utf-8`, keys `statusCode,error,messages,code`, `code=PERMISSION_DENIED` |
| `POST`/`GET` without a credential | 403, 92 B, bare `application/json`, keys `statusCode,messages,error` |
| `GET /rest/ai/generate-text`, `PUT`, `DELETE`, trailing slash | 400, 99 B, `BadRequestException` from the record dispatcher |
| `POST /rest/ai/generate-text []` | 400, 100 B, `Request body must be an object` |

No `Deprecation` header appears in any leg (`names` is the sorted header set of the raw response).

## Token-class attribution

The minted credential decodes to `type=ACCESS` with `userId`, `userWorkspaceId`,
`workspaceMemberId` — a **user session**, whose upstream policy entry is `{standard,
impersonated, playground, workspaceAgnostic:false}`. So the 403 is the `requiredPermissionFlags:[AI]`
check inside `AccessPolicyGuard`, not a principal-class refusal. The port therefore gates on the AI
permission flag and deliberately does not gate on `token_type`, which would deny an API-key caller
the reference accepts.

Flag source: `crate::permissions::current_user_workspace_permissions_for_auth` returns the metadata
shape whose `permissionFlags` is the array of granted flag names. The seeded roles in
`nudge_ui_parity` carry only `UPLOAD_FILE`, and no leg here needs the AI flag — the measured leg is
the refusal.

## Port half — NOT MEASURED

The capture scripts and the comparison are in `/tmp/rd2` (`ai294-port.py`,
`capture-ai294-green.sh`, `ai294-compare.py`). The port half could not be produced: the lane's build
target `/tmp/nudge-target-rest-dispatch-2` was deleted mid-turn (at 10:15 it was 7.8 GB with a
current binary; at 10:18 `rust/target` was a broken symlink and every cargo invocation failed with
`Not a directory (os error 20)`). Nothing in this lane deleted it.

One port capture ran at 10:12 against whatever binary the symlink still resolved to and showed
`POST /rest/ai/generate-text {}` answered **400/99 B** — the dispatcher, not the mount. That build
was f7's mount-removed binary and the read raced the restore, so the capture is **discarded as
non-decisive** and is not tracked here.

## Pins and flips

Battery `/tmp/rd2/ai294-suite.log` (green at 09:25Z: `GREEN_PINS_RC=0`, `GREEN_LIVE_RC=0`; build
`BUILD_RC=0`; final green 10:05Z `FINAL_PINS_RC=0`, `FINAL_LIVE_RC=0`, restored sources
`SRC_RESTORED_IDENTICAL=1`, `MNT_RESTORED_IDENTICAL=1`).

| flip | mutation | rc | failing test |
| --- | --- | --- | --- |
| f1-drop-path | `method == Method::POST && path == GENERATE_TEXT_PATH` → `method == Method::POST` | 101 | `the_ai_mount_only_takes_the_shape_the_reference_declares` |
| f2-drop-method | same conjunction → `path == GENERATE_TEXT_PATH` | 101 | `the_ai_mount_only_takes_the_shape_the_reference_declares` |
| f4-wrong-key | `permissionFlags` → `recordsPermissions` | 101 | `the_gate_reads_the_granted_flag_list_the_guard_declares` |
| f5-nest-frame | `application_error` → `nest_error` | 101 | `the_denied_leg_is_what_the_mount_emits_and_not_a_rewritten_nest_error` |
| f6-message-drift | `does not have permission"` → `does not have the permission"` | 101 | `the_ai_denial_is_the_reference_frame_key_for_key_and_byte_for_byte` |
| f3-any-flag | `.any(\|flag\| flag.as_str() == Some(AI_PERMISSION_FLAG))` → `!flags.is_empty()` | **not measured** — the `perl` pattern was missing one closing paren, `APPLIED=0`, and an unapplied mutant with rc 0 is not a leg | target `the_gate_reads_the_granted_flag_list_the_guard_declares` |
| f7-mount-removed | registration deleted from `routes/rest_app/mod.rs`, live pin only | **0 — NOT DECISIVE** | see below |
| f8/f9/f12 | flag literal, denial status, guard polarity | **not run** | the battery invocation was invalid (`cargo test` rejects multiple positional filters — every leg returned rc 1 from argument parsing, not from a test) and then the target directory was lost |

`f7-mount-removed` returned **0**, which is a real finding about the live pin: the no-auth
credential refusal is produced by `AuthContext::from_request_parts` before any handler runs, so
`the_ai_mount_leaves_the_unauthenticated_frame_of_the_reference_alone` proves the credential frame
survives the new mount — it does **not** prove the mount is registered. A pin that would be decisive
for the registration was written (inject an `AuthContext` extension so the extractor skips JWT
verification, then assert 403 + the 131-byte frame) but could not be compiled after the target was
lost, so it was **reverted rather than committed unverified**.

## Still open

- Port-half HTTP capture: needs a rebuilt binary (cold build, ~30 min at `-j 2`).
- Flips f3, f8, f9, f12 and the registration-decisive pin: same build.
- The AI-granted generation branch: the reference's handler reaches
  `AiDatasourceChatService.streamTextGeneration`, and the refusal for a missing model is
  unmeasurable with a GET-only or rejected-by-construction probe. Owned by the ai lane.
- The `Deprecation` header the framework attaches to an operation flagged `deprecateTo`: the probe
  carries no header, so the leg as run cannot decide it.
- Non-user principals (apiKey / oauthClient / application): a minted credential of those classes
  needs a write.
- Differ: no leg scores this POST, so the row count does not move when this lands.
- Surviving `framing` row on the merged tip `c4004239`:
  `| rest-framing | framing | framing | http 400 ct=application/json; charset=utf-8 len=111/111 |
  http 200 ... len=103/103 | rust/crates/server/src/routes/mod.rs:45 | 1 | the leg sends an empty
  JSON body: the reference rejects it at parse time, the port answers a GraphQL error payload |`.
  `routes/mod.rs:45` on that tip is `pub fn router(state: AppState) -> Router {` — the anchor points
  at the mount, but the deciding behaviour (empty-body parse rejection vs a 200 GraphQL error payload)
  lives in the GraphQL entry, not in `routes/**`. `POST /metadata` — the row I attributed to
  meta-converge on the pre-merge tree `7d2bcd69` — is **not** on `c4004239`. The exact path/method of
  the surviving leg is in the ledger artifact's `detail` list, which is not present in the tracked
  `*-seeded.json` files, so naming it needs a re-measure.
- #252 `route-missing:GET /rest/files/download` is **closed** on the published tree: 0
  `route-missing` rows there, and `download` appears once in `rust/UI_PARITY.md` (line 6419,
  Residual prose).

## Capability residual (recorded in `rust/UI_PARITY.md`, outside the GENERATED markers)

`POST /dashboards/duplicate/:dashboardId` — the reference implements dashboard duplication in
`modules/dashboard/services/dashboard-duplication.service.ts` (access-policy check, record-create
check, layout copy, `copyLabel`, orphan-layout rollback). The port declares no route and no metadata
operation, only a stub in the deprecation table at `metadata/api/service.rs:13347`. Per the
coordinator's decision 1, no stub route was registered.
