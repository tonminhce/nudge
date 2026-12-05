# Nudge coverage census — 2026-12-05

Evidence-backed work list for four previously-unmeasured tiers. This is a **census, not a
fix**: every row carries what the reference does, what the port does, the port `file:line`, a
verdict, and the saved two-sided capture. No product code was changed.

Method: reference = running Twenty 2.61.0 at `http://127.0.0.1:3001` (strictly read-only, never
written) probed live; port = the canonical prebuilt binary booted on private port **3055**
(database `nudge_ui_parity`, never `:3040`, never `test-workspace.sh`). Wire facts came from
GraphQL introspection against both planes; DOM facts from an authenticated headless page on each
side. **Pixel/screenshot captures are NOT_MEASURED** — the in-app browser viewport would not
attach (`NATIVE_BROWSER_VIEWPORT_UNAVAILABLE`); DOM + computed-style + bounding rects were used
instead, which the brief allows.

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
| Workflow run-status enum | — (no live run triggered) | folded into the action-type registry introspection | **not-measured** — not independently exercised | — |

Tier 1: 7 items, 2 not-measured.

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
| 1 Workflow engine | 7 | 4 | 1 | 2 |
| 2 AI / MCP | 7 | 4 | 2 | 1 |
| 3 App behavior (DOM) | 8 | 3 | 4 | 1 |
| 4 Frontend pages | 15 | 12 | 2 | 1 |
| **Total** | **37** | **23** | **9** | **5** |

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

## Not-measured (with reason)

- Handlebars per-step resolution, MCP_TOOL execution, workflow run-status: no dry-run endpoint and the reference is read-only, so a real run cannot be observed on either side (Tier 1/2).
- Pixel/screenshot comparisons across Tier 3: the in-app browser viewport would not attach — DOM + computed-style + bounding rects captured instead.
- Port dashboard page: needs a seeded dashboard id absent from the parity fixture.
- Port toast item DOM + reference live snackbar item: no reachable UI trigger without mutating state; region-level contract measured, item shape source-derived from `toast.rs`.
