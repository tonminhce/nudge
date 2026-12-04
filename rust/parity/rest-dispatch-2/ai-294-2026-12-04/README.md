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

## Port half — MEASURED (round 2, 2026-12-04)

The first port capture in this round was invalid and is not tracked: `ai294-port.py` takes its target
from the `PORT_ORIGIN` environment variable (default `http://127.0.0.1:3082`) and ignores
`sys.argv`, so passing the port as an argument sent every leg to a free port and each leg recorded
`status=0`. The script was re-invoked with `PORT_ORIGIN=http://127.0.0.1:3068`.

The tracked capture (`port-probes-294-green.json`) ran against this lane's own binary
(`cargo build -j 2 -p nudge-server`, `BUILD_RC=0`, mtime 17:40:27) served on port 3068 after a bind
test showed it free, `/healthz` 200, with a token minted against that instance
(`authProvider=password`, `type=ACCESS`). The leg-by-leg comparison against the reference capture is
`comparison.json`: **6 of 10 legs agree on status, body bytes, content type and key order**, and the
four divergences are exactly the credentialed `POST` variants.

| legs | reference | port | agreement |
| --- | --- | --- | --- |
| `POST /rest/ai/generate-text` with `{}`, `{"garbage":1}`, `[]`, and the typed variant | 403 / 131 B | 400 / 99 B (94 B for `[]`) | status, bytes, key order differ — content type agrees |
| `POST` / `GET` without a credential | 403 / 92 B, bare `application/json` | **403 / 92 B, bare `application/json`** | all four axes |
| `GET /rest/ai` | 400 / 100 B | 400 / 100 B | all four axes |
| `GET /rest/ai/generate-text`, `PUT`, `DELETE` | 400 / 99 B | 400 / 99 B | all four axes |

The `no-auth` pair is the point: the port already reproduces the reference's credential-less frame
byte for byte, so the unauthenticated arm is at parity and the row's divergence is confined to what
the two accepted credentials are granted.

## Pins and flips

Battery `/tmp/rd2/ai294-round2.log`. Green before and after with the sources byte-identical:
`GREEN_MODULE=RC=0` (5 passed, 0 `^error` lines), `GREEN_LIVE=RC=0` (1 passed), `GREEN_AFTER=RC=0`
(5 passed), `SRC_FINAL=identical`, `MNT_FINAL=identical`, `fmt=0`.

### Round 3 - the same battery re-run on the merged tip `6665a4e5`

`/tmp/rd2/ai294-round3.sh` → `/tmp/rd2/ai294-round3.log`, started `11:27:18Z` with `avail_kib=13076980`.
The green legs and the first two flips completed, then the script's own per-leg floor (6,000,000 KiB,
stricter than the 8,000,000 KiB standing guard) stopped the rest: free space fell to `5520516` by the
f3 leg and to `2611912` by `END`, while four other lanes were compiling into their own `/tmp` targets.

| leg | result on the merged tip |
| --- | --- |
| `BUILD1` (cargo build --tests) | `0` |
| `GREEN_MODULE` | `RC=0 ERRS=0` - 5 passed, 0 failed, 2652 filtered out |
| `GREEN_LIVE` | `RC=0 ERRS=0` - 1 passed |
| `f1-drop-path` | `APPLIED=1 RC=101 ERRS=1`, fails `the_ai_mount_only_takes_the_shape_the_reference_declares` |
| `f2-drop-method` | `APPLIED=1 RC=101 ERRS=1`, fails the same pin |
| `f3,f4,f5,f6,f8,f9,f12,f13,f14` | `SKIPPED_DISK` - not run on this tip |
| `GREEN_AFTER` | `RC=0 ERRS=0` - 5 passed |
| `fmt` / `SRC_FINAL` / `MNT_FINAL` / `WORKTREE_DIRTY` | `0` / `identical` / `identical` / `0` |

So the pin set is proven to compile and pass on the merged tree and the two dispatch-shape flips still
bite there. The other nine rows above keep their round-1/round-2 attribution: `routes/**` is
byte-identical between those runs and this tip (the lane's `.rs` delta is one file, unchanged), but no
merged-tip rc was measured for them, and nothing was deleted to make room.

| flip | mutation | rc | failing test(s) | source |
| --- | --- | --- | --- | --- |
| f1-drop-path | `method == Method::POST && path == GENERATE_TEXT_PATH` → `method == Method::POST` | 101 | `the_ai_mount_only_takes_the_shape_the_reference_declares` | round 1 + round 3 |
| f2-drop-method | same conjunction → `path == GENERATE_TEXT_PATH` | 101 | `the_ai_mount_only_takes_the_shape_the_reference_declares` | round 1 + round 3 |
| f3-any-string | `flag.as_str() == Some(AI_PERMISSION_FLAG)` → `flag.is_string()` | 101 | `the_gate_reads_the_granted_flag_list_the_guard_declares` | round 2 |
| f4-wrong-key | `permissionFlags` → `recordsPermissions` | 101 | `the_gate_reads_the_granted_flag_list_the_guard_declares` | round 1 |
| f5-nest-frame | `application_error` → `nest_error` | 101 | `the_denied_leg_is_what_the_mount_emits_and_not_a_rewritten_nest_error` | round 1 |
| f6-message-drift | `does not have permission"` → `does not have the permission"` | 101 | `the_ai_denial_is_the_reference_frame_key_for_key_and_byte_for_byte` | round 1 |
| f8-flag-literal | `const AI_PERMISSION_FLAG: &str = "AI"` → `"Ai"` | 101 | `the_gate_reads_the_granted_flag_list_the_guard_declares` | round 2 |
| f9-denial-status | denial `StatusCode::FORBIDDEN` → `UNAUTHORIZED` | 101 | `the_denied_leg_is_what_the_mount_emits_and_not_a_rewritten_nest_error`, `the_mounted_path_denies_a_credential_whose_roles_lack_the_ai_flag` | round 2 |
| f12-guard-polarity | `if !ai_flag_granted(…)` → `if ai_flag_granted(…)` | 101 | `the_mounted_path_denies_a_credential_whose_roles_lack_the_ai_flag` | round 2 |
| f13-mount-unregistered | the `/rest/ai/generate-text` `.route(…)` deleted from `routes/rest_app/mod.rs` | 101 | `the_mounted_path_denies_a_credential_whose_roles_lack_the_ai_flag` | round 2 |
| f14-never-takes-over | `takes_over` body → `false` | 101 | `the_ai_mount_only_takes_the_shape_the_reference_declares`, `the_mounted_path_denies_a_credential_whose_roles_lack_the_ai_flag` | round 2 |

Every leg names the test that failed, which is what proves the mutant was applied as well as compiled:
a leg whose text was not edited cannot fail a test that passes unedited. The round-2 legs additionally
print `APPLIED=1` and a per-leg `^error` count, and the round-1 legs ran from
`/tmp/rd2/ai294-suite.log` under the same single-filter invocation.

### Why f13 replaced the earlier f7

`f7-mount-removed` (round 1, live pin only) returned **0**, which is a real finding about the live
pin: the no-auth credential refusal is produced by `AuthContext::from_request_parts` before any
handler runs, so `the_ai_mount_leaves_the_unauthenticated_frame_of_the_reference_alone` proves the
credential frame survives the new mount — it does **not** prove the mount is registered.
`the_mounted_path_denies_a_credential_whose_roles_lack_the_ai_flag` closes that hole: it injects an
`AuthContext` extension so the extractor skips JWT verification, POSTs `{}`, and asserts 403 with the
131-byte frame, so removing the registration (`f13`) makes the request reach the record dispatcher and
the pin fails. It is also the pin that f12 and f14 flip.

A first version of that pin used `super::routes()`, which does not resolve (inside
`ai_generate_text::tests`, `super` is `ai_generate_text`, not `rest_app`); it made the whole crate
fail to compile and every filtered leg in that round read rc 101, including the legs that were
supposed to be green — that round's numbers are void and are not reproduced above. The pin now uses
`crate::routes::rest_app::routes()`.

## Still open

- Nine flip legs still unmeasured on the merged tip `6665a4e5`: the run stopped itself when free space
  fell to 5.5 GiB (see "Round 3" above). The three green legs and f1/f2 completed there with the
  sources restored byte-identical and `fmt=0`. No target dir or artifact was deleted to continue.
- The AI-granted generation branch: the reference's handler reaches
  `AiDatasourceChatService.streamTextGeneration`, and the refusal for a missing model is
  unmeasurable with a GET-only or rejected-by-construction probe. Owned by the ai lane.
- The `Deprecation` header the framework attaches to an operation flagged `deprecateTo`: the probe
  carries no header, so the leg as run cannot decide it.
- Non-user principals (apiKey / oauthClient / application): a minted credential of those classes
  needs a write.
- Differ: no leg scores this POST, so the row count does not move when this lands.
- Surviving `framing` row, re-read on the merged tip `df47c2d7`: exactly one, at
  `rust/UI_PARITY.md:6756` -
  `| rest-framing | framing | framing | http 400 ct=application/json; charset=utf-8 len=111/111 |
  http 200 ... len=103/103 | rust/crates/server/src/routes/mod.rs:45 | 2 | the leg sends an empty
  JSON body: the reference rejects it at parse time, the port answers a GraphQL error payload |` -
  and the prose summary above it (`:6747`) reads `empty-body-acceptance 1, guard-order 1` over 51
  comparisons on 17 paths. So the one `guard-order` claim in the published ledger belongs to this same
  aggregated row, whose displayed pair is `ref=400 port=200` - a shape the `:5982` regex cannot produce.
  `routes/mod.rs:45` on that tip is `pub fn router(state: AppState) -> Router {` — the anchor points
  at the mount, but the deciding behaviour (empty-body parse rejection vs a 200 GraphQL error payload)
  lives in the GraphQL entry, not in `routes/**`. `POST /metadata` — the row I attributed to
  meta-converge on the pre-merge tree `7d2bcd69` — is **not** on `c4004239`. The exact path/method of
  the surviving leg is in the ledger artifact's `detail` list, which is not present in the tracked
  `*-seeded.json` files, so naming it needs a re-measure.
- Row census on the merged tip, read from the differ-owned block (`:6719-6811`, main's single
  snapshot): `route-extra 35`, `op-extra 6`, `error-contentType 2`, `introspection 1`, `framing 1`,
  `route-missing 0`.
- #252 `route-missing:GET /rest/files/download` is **closed** on the published tree: 0
  `route-missing` rows there, and `files/download` now appears **0** times in `rust/UI_PARITY.md` on
  the merged tip (it was one Residual-prose line at 6419 before main moved).

## Capability residual (recorded in `rust/UI_PARITY.md`, outside the GENERATED markers)

`POST /dashboards/duplicate/:dashboardId` — the reference implements dashboard duplication in
`modules/dashboard/services/dashboard-duplication.service.ts` (access-policy check, record-create
check, layout copy, `copyLabel`, orphan-layout rollback). The port declares no route and no metadata
operation, only a stub in the deprecation table at `metadata/api/service.rs:13347`. Per the
coordinator's decision 1, no stub route was registered.
