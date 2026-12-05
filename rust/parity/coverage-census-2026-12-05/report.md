# Nudge coverage census — 2026-12-05

Evidence-backed work list for four previously-unmeasured tiers. This is a **census, not a
fix**: every row carries what the reference does, what the port does, the port `file:line`, a
verdict, and the saved two-sided capture. No product code was changed.

Method: reference = running Twenty 2.61.0 at `http://127.0.0.1:3001` (strictly read-only, never
written) probed live; port = the census-built binary (`CARGO_TARGET_DIR=/tmp/nudge-target-coverage-census`)
booted on private ports **3057/3058** (database `nudge_ui_parity`, never `:3040`, never
`test-workspace.sh`). Wire facts came from GraphQL introspection against both planes; DOM facts from
an authenticated headless page on each side. **Pixel/screenshot captures are NOT_MEASURED** — the
in-app browser viewport would not attach (`NATIVE_BROWSER_VIEWPORT_UNAVAILABLE`); DOM +
computed-style + bounding rects were used instead, which the brief allows.

Verdicts: `measured-equal` = two-sided live capture agrees; `diverges` = a concrete difference was
measured on both sides; `not-measured` = could not be put on a wire/DOM on either side (with reason).

---

## Tier 1 — Workflow engine

| item | reference (capture) | port file:line | verdict | port capture |
| --- | --- | --- | --- | --- |
| Action-type registry (23 members) | `WorkflowActionType.ref.json` | `workflow/actions/action_type.rs:8` (enum), `:5` `MAX=23`, `:34` `ALL[23]` | **measured-equal** (23/23, same order) | `WorkflowActionType.port.json` |
| Trigger types (DATABASE_EVENT/CRON/MANUAL/WEBHOOK) | `triggers/WorkflowTriggerType.ref.json` | `workflow/trigger.rs:117-122` | **measured-equal** (4/4) | `triggers/WorkflowTriggerType.port.json` |
| DatabaseEventAction set | `triggers/enumscan.ref.*.json` | `workflow/trigger.rs:7-24` (created/updated/deleted/destroyed/restored/upserted) | **measured-equal** | `triggers/enumscan.port.metadata.json` |
| Feature-flag registry | `FeatureFlagKey.refmetadata.json` | metadata `FeatureFlagKey` enum | **measured-equal** | `FeatureFlagKey.portmetadata.json` |
| MCP_TOOL dispatch channel | throws `INVALID_STEP_TYPE` at factory default | `workflow/actions/live.rs:1116` early-return → `run_mcp_tool:368-410` | **diverges** — port answers a disabled MCP step through its own `MCP_TOOL_DISABLED_MESSAGE` early-return, not the reference's factory `INVALID_STEP_TYPE` throw | `action-types/`, pin at `live.rs:1741-1742` |
| Per-step Handlebars/variable resolution | `resolveInput(toolInput, context)` (twenty-shared, dotted-path) — `ref-source.json` | `workflow/variable/template.rs:96` `parse_template_variable_with_fallback`, `{{name}}` `:100/:150`, `{{name \| default: "v"}}` `:146` | **not-measured** (dynamic) — no dry-run endpoint on either side + reference read-only; both are brace resolvers, neither is literal Handlebars | `handlebars/verdict.json` |
| Workflow run-status enum | `WorkflowRunStatusEnum` = 7 values `NOT_STARTED/RUNNING/COMPLETED/FAILED/ENQUEUED/STOPPING/STOPPED` (live `/graphql` __type) — `workflow/reach-final.json` | same 7, **live port boot** `mcp-ai/port-core-roots.json` (`graphql.rs:8105-8112`+pin `:8756-8766` are `#[cfg(test)]`, superseded) | **measured-equal** (7/7, live both sides) | `mcp-ai/port-core-roots.json` |

Tier 1: 7 items, 1 not-measured.

---

## Tier 2 — AI / agents / MCP surfaces

| item | reference (capture) | port file:line | verdict | port capture |
| --- | --- | --- | --- | --- |
| `McpServerTool` type | present — `mcp-ai/type-presence.json` | **absent** on port | **diverges** — port metadata plane never declares `McpServerTool` | `mcp-ai/McpServerTool.port.json` |
| `mcpServers` query gate | `FORBIDDEN` when feature off — `mcp-ai/mcpServers-query.ref.json` | `[]` empty list — `selection.rs:4222/:4810`, `service.rs:13605` | **diverges** — port returns an empty collection where the reference refuses the field | `mcp-ai/mcpServers-query.port.json` |
| `McpServer` shape | `mcp-ai/McpServer-shape.ref.json` | `mcp-ai/McpServer.port.json` | **measured-equal** (field set) | — |
| `runAgent` input shape | `mcp-ai/runAgent.ref.json` | core `runAgent` Mutation arg | **measured-equal** | `mcp-ai/runAgent.port.json` |
| AI/MCP metadata surface | Mutation 27/27, Query 14/14 | metadata plane | **measured-equal** | `mcp-ai/type-presence.json` |
| `McpToolSettings` / `WorkflowMcpToolActionSettings` | `*.refmetadata.json` | metadata types | **measured-equal** | `*.portmetadata.json` |
| MCP_TOOL step **execution** semantics | no dry-run, read-only | `live.rs:368-410`, `mcp_client.rs` `call_tool`/`find_server_tool` | **not-measured** — cannot trigger a real MCP client call without mutating the reference | — |

Tier 2: 7 items, 1 not-measured.

---

## Tier 3 — App behavior (DOM level)

| item | reference (capture) | port file:line | verdict | port capture |
| --- | --- | --- | --- | --- |
| Command menu — core attrs | `command-menu/ref.json` | `command_menu.rs:1077` panel, `:1086` input | **measured-equal** — `data-testid=command-menu`, placeholder "Type anything...", input `aria-label=Search`, `position:fixed`, `z-index:21`, panel bg `color(display-p3 1 1 1)` all identical | `command-menu/port.json` |
| Command menu — ARIA result set | no `role=listbox`/`option` (plain buttons) — `command-menu/ref-tree.json` | `command_menu.rs:1243` `#command-menu-results role=listbox aria-label="Commands and records"`, `role=option` ×18 | **diverges** — port adds listbox/option roles + "Commands and records" label the reference does not expose | `command-menu/port.json` |
| Record side panel | name-cell click → **full-page nav** `/object/person/:id`, no aside — `side-panel/ref.json` | row click → in-page `aside.record-side-panel[role=dialog][aria-label="Record details"]` `side_panel.rs:1041`, resizer `:1083`, expand `:516`, close `:523` | **diverges** — same interaction, port shows a side panel, reference navigates | `side-panel/port.json` |
| Create record | **no toolbar Add New button**, 0 dialogs — `create-record/ref.json` | explicit `.record-table-add-new` button `record_index.rs:1812` → `div.t-dialog-popup.record-create-panel[role=dialog]` `:5236`, form `:5290` | **diverges** — port adds a labeled Add-New dialog; reference creates via inline row / command menu | `create-record/port.json` |
| Toast | notification region `role=region` `aria-label=Notifications` `z=10002` — `toast/ref.json` | `.t-toast-viewport[role=region][aria-label="Notifications"]` `toast.rs:141`, item `role=alert/status` `:250`, z=`2147483647` | **measured-equal** (region contract); z-index differs — **port item DOM not live-triggerable** (no UI action pushes a toast) so item shape is source-derived | `toast/port.json` |
| Focus / cursor | buttons `cursor:pointer`, caret `color(display-p3 0.2 0.2 0.2)` — `focus-cursor/ref.json` | buttons `cursor:pointer` (match); caret `rgb(0,0,0)` | **diverges** — caret color differs | `focus-cursor/port.json` |
| Column drag handle | `record-table-column-drag-and-drop` (13×34) + extra `record-index-container-gater-for-drag-scroll` — `drag/ref.json` | `cell-drag record-table-column-drag-and-drop` (13×34) `record_index.rs:1807/:2355` | **measured-equal** on the `record-table-column-drag-and-drop` handle + 13px width; port adds `cell-drag`; port lacks the drag-scroll gater | `drag/port.json` |
| Pixel comparison (all) | — | — | **not-measured** — browser viewport would not attach; DOM/computed-style/rects used | — |

Tier 3: 8 items, 1 not-measured (pixel layer), plus 2 source-derived fallbacks.

---

## Tier 4 — Frontend pages (port routes vs reference counterparts)

Port routes from `app.rs:301-334`; reference counterparts confirmed by live navigation.

| page | port route | port render (live) | reference counterpart | verdict | capture |
| --- | --- | --- | --- | --- | --- |
| People index | `/objects/:plural` | 919 nodes, cols Name/Emails/Created by/Company/Phones | `/objects/people` renders (Name/Emails/Created by/Company/Phones/Creation date/Linkedin) | **measured-equal** | `frontend-pages/port-routes.json` |
| Companies | `/objects/companies` | 775 nodes "Companies" | `/objects/companies` | **measured-equal** | port-routes |
| Record show | `/object/person/:id` | 262 nodes "Bob Diaz" | `/object/person/:id` (name-cell nav) | **measured-equal** | port-routes |
| Workflows | `/workflows` | 248 nodes "Workflows" | `/workflows` renders (n1252) | **measured-equal** | `ref-workspace.json` |
| Agents | `/agents` | 256 nodes "Agents" | `/agents` renders (n1250) | **measured-equal** | ref-workspace |
| Chat | `/chat/*rest` | 343 nodes "New chat" | `/chat` renders (n1290) | **measured-equal** | ref-workspace |
| Inbox | `/inbox/*rest` | (redirect) | `/inbox` renders (n1227) | counterpart exists | ref-workspace |
| Home | `/home` | 210 nodes, **empty title** | `/home` renders | **diverges** — port home shell renders no page title | port-routes |
| Getting started | `/getting-started` | 216 nodes "Finish your setup" | counterpart | **measured-equal** | port-routes |
| Settings: Profile/Experience/General/Layout/Members/Developers/Ai/Community/Roles | `/settings/<slug>` | all render (`resolve_settings_section` `settings.rs:103`, slugs `access_context.rs:205-216`) | `/settings/*` | **measured-equal** | port-routes |
| Settings: Data model | `/settings/objects` | 469 nodes "Data model" | `/settings/objects` (n1649) | **measured-equal** | `port-settings-fix.json`, `ref-settings.json` |
| Settings: Apps | `/settings/applications` | 351 nodes "Applications" | `/settings/applications` (n1521) | **measured-equal** | port-settings-fix |
| Settings: Communication | `/settings/communications` | **falls through to "Profile"** (n386) | `/settings/emails` renders (n2277) | **diverges** — port route is in the enum (slug `communications`) but the section content does not resolve (falls to `allowed_settings_sections().first()`); reference uses slug `emails` | port-settings-fix |
| Dashboard | `/object/dashboard/:id` | renders only with a valid id (id=1 → NotFound) | — | **not-measured** — no seeded dashboard id on the port fixture | port-routes |
| Public pages | `/welcome`,`/plan-required`,`/book-call`,`/invite-team`,`/sync/emails`,`/create/profile`,`/authorize`,`/dpa`,`/gallery`,`/verify-email`,`/reset-password/:token`,`/invite/:hash` | render (e.g. gallery 2084 nodes, welcome 76) | counterparts exist | **measured-equal** (present) | port-routes |

Tier 4: 15 rows, 1 not-measured (dashboard needs a seeded id).

---

## Summary counts

| tier | items | measured-equal | diverges | not-measured |
| --- | --- | --- | --- | --- |
| 1 Workflow engine | 7 | 5 | 1 | 1 |
| 2 AI / MCP | 7 | 4 | 2 | 1 |
| 3 App behavior (DOM) | 8 | 3 | 4 | 1 |
| 4 Frontend pages | 15 | 12 | 2 | 1 |
| **Total** | **37** | **24** | **9** | **4** |

## Reach-expansion (2026-12-05 next block) — surfaces the first pass could not reach

Measured two-sided via live reference introspection + a **live boot of the census-built port**
(`CARGO_TARGET_DIR=/tmp/nudge-target-coverage-census`, private port 3058 against `nudge_ui_parity`,
never `:3040`, never `test-workspace.sh`):

- **Agent core-plane ORM family = measured-equal, live both sides**: reference `/graphql` core
  exposes 21 agent roots (7 entities × findMany/findOne + 7 GroupBy); the booted port exposes the
  **identical 21** (`sorted==sorted`, empty diff). The generator `query/entry/schema.rs:71` emits a
  root per workspace object with **no `is_system` filter**, and the 7 agent entities are seeded
  `STANDARD_OBJECTS`. `mcp-ai/port-core-roots.json`, `mcp-ai/ref-core-roots.json`. **Not a
  divergence.**
- **Core skill/mcp roots = 0 on both sides (live)** — the skill/MCP surface is metadata-plane only.
  `mcp-ai/port-core-roots.json`.
- **Reference action types actually exposed = 23**, identical to the port registry — the
  `WorkflowActionType` enum is a **metadata-plane** type (core `/graphql` __type = null;
  `/metadata` = the 23). `workflow/reach-actiontypes-ref.json`.
- **`WorkflowRunStatusEnum` = 7/7 measured-equal, live both sides**: the booted port emits the enum
  (`NOT_STARTED, RUNNING, COMPLETED, FAILED, ENQUEUED, STOPPING, STOPPED`) identical to the reference;
  the earlier `#[cfg(test)]` fixture/pin is superseded by this live capture. `mcp-ai/port-core-roots.json`.
- **Skill roots parity**: reference metadata skill roots =
  `activateSkill, createSkill, deactivateSkill, deleteSkill, skill, skills, updateSkill` = the port
  set. `mcp-ai/ref-roots-full.json`.
- **Settings have no server-side surface**: `settings` / `settingsByWorkspace` / `SettingsSection`
  appear in neither reference plane; the port `SettingsSection` enum is pure frontend, so Tier 4's
  client-route coverage already bounds the settings screens.

## Concrete divergences worth a follow-up (each has both captures)

1. **MCP_TOOL dispatch channel** — port early-returns a disabled message (`live.rs:1116`/`:368-410`) instead of the reference's factory `INVALID_STEP_TYPE` throw. [Tier 1]
2. **`McpServerTool` type absent on port** metadata plane. [Tier 2]
3. **`mcpServers` query** — port `[]` vs reference `FORBIDDEN` when the feature is off. [Tier 2]
4. **Command-menu ARIA** — port `role=listbox`/`role=option` + "Commands and records" (`command_menu.rs:1243`) that the reference does not emit. [Tier 3]
5. **Record side panel vs navigation** — port opens `aside[role=dialog]` "Record details" (`side_panel.rs:1041`), reference navigates to the full record page. [Tier 3]
6. **Create-record** — port's explicit `.record-table-add-new` → `record-create-panel[role=dialog]` (`record_index.rs:1812/:5236`); reference has no such toolbar button. [Tier 3]
7. **Caret color** — port `rgb(0,0,0)` vs reference `color(display-p3 0.2 0.2 0.2)`. [Tier 3]
8. **`/home` empty title** on the port. [Tier 4]
9. **`/settings/communications`** route falls through to Profile instead of rendering the section (slug/permission resolution at `settings.rs:110-115`); reference uses `/settings/emails`. [Tier 4]

## Not-measured (with reason) — reclassified this block

`WorkflowRunStatusEnum` moved out of not-measured to measured-equal (see Reach-expansion). The
remaining not-measured items, classified by whether they settle without a product change
(full table in `ledger-rows.md`):

- **Needs the dry-run-endpoint product decision** (cannot settle from source, reference is
  read-only): **Handlebars per-step resolution** and **MCP_TOOL step execution** — both only produce
  an observable value inside a real run; the honest options are a port-side dry-run endpoint whose
  answer is compared to the captured reference behaviour, or publishing the port resolver as a
  clearly-labelled source-derived contract.
- **Non-mutating measurement gaps** (no product decision required): **pixel/screenshot comparison**
  across Tier 3 (re-attempt with the in-app Browser panel attached — `NATIVE_BROWSER_VIEWPORT_UNAVAILABLE`
  blocked it; DOM + computed-style + rects are already two-sided); **port dashboard id** (read an
  existing dashboard record id and navigate); **toast item DOM / reference snackbar item** (fire a
  clipboard-only action that raises a toast without writing a row — region contract is measured-equal,
  item shape is currently source-derived from `toast.rs`).

## Ledger rows

The 9 divergences are written as open-task rows in `ledger-rows.md` (same
`| # | state | measured divergence | anchor | who can close it |` convention), each with the port
`file:line` and both capture paths. The coordinator splices those into `rust/UI_PARITY.md`; the
census does not edit that file.

---

## Backend census (2026-12-05 next block)

Five backend surfaces the four frontend/GraphQL tiers never covered — **webhooks, events, job queue,
migrations, permission rules** — measured with the same discipline. Reference = live read-only Twenty
2.61.0 (`127.0.0.1:3001`, parity-workspace Host). Port = the census-built binary (`CARGO_TARGET_DIR=
/tmp/nudge-target-coverage-census`, cold `-j 1` build beside the live BL gate, own target dir, never the
canonical `rust/target`), booted on a private port against `nudge_ui_parity` for read-only `/metadata`
introspection. Migrations = read-only `information_schema` diff of `twenty_ref` vs `nudge_ui_parity`.

### Tier 5 — MIGRATIONS (two-sided, DB-only)

| item | verdict | measured |
| --- | --- | --- |
| Workspace object tables | **measured-equal** | ref `workspace_17jjf9u2` 41 (40 real + shared `_probe`) == port `workspace_51n8` 41, same set |
| Workspace column full signature | **measured-equal** | 880 == 880; `type|null|varchar-len` diff = **0 lines** |
| Core shared tables | **measured-equal** on the 81 shared tables | 0 per-table column differences |
| Core tables absent on port | **diverges (architectural)** | `_typeorm_migrations`, `_typeorm_generated_columns_and_materialized_views` — TypeORM bookkeeping, port is Rust |
| Core tables extra on port | **diverges** | `queueJob` (29 cols), `databaseEvent` (18 cols), `messageView` (6), `shortLinkClick` (7) |
| Baseline-vs-live fidelity | **diverges** | tracked `workspace-schema-2.61.0.sql` (Debian pg_dump of `twenty_ref.workspace_6n57znb4w89f8r7xudebmf0`, still 39 tables on the live ref, no `accessGroupState`) is 1 product table behind BOTH live sides. Live port `workspace_51n8` = 41 (40 real + `_probe`); live ref parity `workspace_17jjf9u2` = 41 (40 real + `_probe`); both sides carry `accessGroupState` with identical column shape + `accessGroupState_pkey` + `accessGroupState_id_check`; 0 materialized views on either side → NOT a PG-internal artifact. **Live-vs-live workspace set: 0 port-only, 0 ref-only** — this is NOT the same class as CC-17 |

The record-parity object schema is byte-for-byte equal **live vs live**. The actionable finding (CC-16)
is baseline staleness: the tracked `.sql` is a snapshot of a different reference workspace (`6n57znb4…`)
that was provisioned before the reference's own `accessGroupState` migration ran. Fix = re-dump the
baseline from a current reference workspace (e.g. `17jjf9u2…`), do NOT add the table to the port (it
already has it) and do NOT drop it (the reference has it too). The core-plane deltas are the port's
own SQL-backed queue/event persistence vs the reference's Redis/BullMQ approach → CC-17 (genuinely
port-only core tables).

### Tiers 6–9 — webhooks / events / job queue / permission rules (live two-sided, booted port)

Both planes introspected live (`__schema` + per-type `__type`): reference at `127.0.0.1:3001`, port
booted on private **:3061** against `nudge_ui_parity`. The port's cold `-j 1` build finished at
`BUILD_RC=0 2026-12-05T15:37:09Z`; `APP_SECRET` resolved via `nudge_app_secret_env` to `/tmp/acs-lane.env`;
the port token came from `mint-port-token.py` (len 590). Reference token len 668 (minted before the
block). Never `:3040`, never the canonical harness.

**Root-set parity (all four families):** EXACT on both planes.
- metadata query roots: ref **162** / port **162** (0 set diff)
- metadata mutation roots: ref **299** / port **299** (0 set diff)
- metadata subscription roots: ref **5** / port **5** (same names)

**Type-set parity:** ref **730** types / port **603** (129 ref-only, 2 port-only `Timestamp`, `Void`).
Eleven of the 129 are inside the objective's backend families and are the concrete divergences
CC-19..CC-22. Every present type in these families carries the reference's field set.

| tier | items | measured-equal | diverges | ceiling |
| --- | --- | --- | --- | --- |
| 5 Migrations | 6 | 3 | 3 (CC-16/CC-17 + baseline staleness) | 0 |
| 6 Webhooks | 3 | 2 (roots, inputs) | 1 (CC-19 `Webhook` type absent) | 1 (CC-18 delivery wire contract) |
| 7 Events | 3 | 2 (subscription roots, EventSubscription shape) | 1 (CC-20 five payload types absent) | 1 (CC-24 live emission) |
| 8 Job queue | 4 | 3 (roots, `JobStatus`/`JobState`, enqueue I/O) | 1 (CC-21 `EnqueuedJob` absent) | 1 (CC-25 live queue content) |
| 9 Permissions | 3 | 2 (roots, core CRUD shapes) | 1 (CC-22 four permission types absent) | 0 |

**The precise failure pattern:** the port's metadata plane registers the CRUD **mutations**, the
subscription **roots**, the **input** types (`CreateWebhookInput`, `UpsertObjectPermissionsInput`,
`RowLevelPermissionPredicate`/`Group`), the response wrappers (`EnqueueJobsResult`,
`RecordPermissionsResult`), and the enums (`JobState`, `PermissionFlagType`) — but not several of the
**object return types**: `Webhook`, `ObjectRecordEvent`, `ObjectRecordEventProperties`,
`ObjectRecordEventWithQueryIds`, `MetadataEvent`, `EventLogPageInfo`, `EnqueuedJob`, `PermissionFlag`,
`MarketplaceAppRoleObjectPermission`, `MarketplaceAppRoleFieldPermission`,
`UpsertRowLevelPermissionRulesResult`. That is why `__type(name:"Webhook")` returns null while
`createWebhook` is present as a mutation root — the mutation references a type name that is not in the
port's `schema_type_specs()` table.

**Ceilings, honestly labelled:** the webhook DELIVERY wire contract (headers, method, signature scheme,
payload body) and the runtime event/queue contents cannot be observed read-only on the reference —
firing a delivery is an outbound POST; the subscription only yields when a real record mutation is
published; the reference's BullMQ queue contents require enqueuing a job. The schema-level shapes ARE
measured two-sided. Port side of the delivery contract is **source-derived**: `sender.rs:127` POST,
`signature.rs:5-14` HMAC-SHA256 with headers `X-Twenty-Webhook-{Signature,Timestamp,Nonce,Delivery-Id}`.
Whether the reference uses the same header name is NOT measured — recorded as CEILING, not divergence.
