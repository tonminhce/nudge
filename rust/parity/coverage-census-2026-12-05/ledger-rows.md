# Ledger rows proposed by the coverage census — 2026-12-05

These follow the ledger open-task convention. One row per divergence, with the port
`file:line` anchor and BOTH capture paths (reference + port) under
`rust/parity/coverage-census-2026-12-05/`. The coordinator splices these into
`rust/UI_PARITY.md` — the census does not edit that file.

State legend: `OPEN` = a measured two-sided difference that needs product work to close;
`OPEN-EVIDENCE` = a measured difference whose fix may be a fixture/seed or a client-side
decision rather than a wire change.

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-1 | OPEN | MCP_TOOL step dispatch — port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the `run_mcp_tool` early-return; the reference falls through the action factory to a `INVALID_STEP_TYPE` throw for a disabled step | `rust/crates/server/src/workflow/actions/live.rs:1116` → `:368-410` (pin `:1741`) | meta-workflow (engine) lane — decide whether a disabled MCP_TOOL step should throw like the reference factory or keep the disabled-message |
| CC-2 | OPEN | `McpServerTool` GraphQL type is present on the reference metadata plane and **absent** on the port metadata plane | `rust/crates/server/src/metadata/api/selection.rs` (no `McpServerTool` type spec) | meta-workflow (AI/MCP) lane — add the `McpServerTool` object to the metadata schema |
| CC-3 | OPEN | `mcpServers` query when the AI feature is OFF: reference answers `FORBIDDEN`, port answers `[]` (empty list, field resolved) | `rust/crates/server/src/metadata/api/selection.rs:4222` (`mcpServers`), service gate `:4810` | meta-workflow (AI/MCP) lane — gate `mcpServers` with a forbidden error when the flag is off, not an empty list |
| CC-4 | OPEN | Command-menu results listbox semantics — port emits `role=listbox` on `#command-menu-results` and `role=option` rows with label "Commands and records"; the reference emits plain buttons with no listbox/option roles | `rust/crates/front-app/src/command_menu.rs:1243` (`aria-label="Commands and records"`, role listbox/option) | frontend/UI (command-menu) lane — either drop the roles to match the reference or record them as an intentional a11y improvement |
| CC-5 | OPEN | Record side-panel interaction — port opens an in-page `aside[role=dialog][aria-label="Record details"]` on a row click; the reference navigates to the full record page | `rust/crates/front-app/src/side_panel.rs:1041` (`aside.record-side-panel[role=dialog]`, resizer `:1083`) | frontend/UI (records) lane — confirm the intended UX; if the reference is the contract, row click should navigate instead of opening the side panel |
| CC-6 | OPEN | Create-record affordance — port renders a `.record-table-add-new` toolbar button that opens a `record-create-panel[role=dialog]`; the reference has no toolbar Add-New button (creates inline/via command menu) | `rust/crates/front-app/src/record_index.rs:1812` (button), `:5236` (dialog), form `:5290` | frontend/UI (records) lane — decide whether the explicit Add-New button is a required feature or should match the reference |
| CC-7 | OPEN | Text caret color — port caret resolves `rgb(0,0,0)`; the reference caret resolves `color(display-p3 0.2 0.2 0.2)` | `rust/crates/front-app/src/command_menu.rs` input caret color (computed style) | frontend/design-token lane — align the caret color token to the reference |
| CC-8 | OPEN-EVIDENCE | `/home` shell — port renders the home page with an **empty document title**; the reference sets a title on the same route | `rust/crates/front-app/src/app.rs` (`/home` route), `views/mod.rs:682` | frontend/UI (shell) lane — set a home page title to match the reference |
| CC-9 | OPEN | Settings route resolution — `/settings/communications` is in the port `SettingsSection` enum but its content falls through to the first allowed section (Profile); the reference serves this surface at `/settings/emails` | `rust/crates/front-app/src/settings.rs:110-115` (`resolve_settings_section` fallback), slug list `rust/crates/front-core/src/access_context.rs:214` | frontend/UI (settings) lane — fix the `communications` section resolver (or rename the slug to `emails`) so the route renders its own content |

## Additional rows from the app-behavior + frontend-pages captures (this block)

These are concrete, two-sided divergences read directly off the saved captures, beyond the nine
headline rows. The `/settings/data-model` and `/settings/apps` entries in `port-routes.json` were the
census's **wrong test slugs** (the real port slugs are `objects`/`applications`,
`access_context.rs:208/212`), so they are NOT divergences and are deliberately not rows.

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-11 | OPEN | Column-drag handle shape — the port tags its 4 column handles with a `cell-drag` class (`record_index.rs:1808`), which the reference does not; the reference has a `record-index-container-gater-for-drag-scroll` node the port lacks; drag-handle-classed nodes 5 (ref) vs 14 (port) | `rust/crates/front-app/src/record_index.rs:1808` (`cell-drag record-table-column-drag-and-drop`), also `:2356/:2524/:2610` | frontend/UI (records) lane — align the column-drag class set (add the gater / drop the extra `cell-drag`) |
| CC-12 | OPEN | Toast stacking order — same region contract (`role=region`, `aria=Notifications`, `pos=fixed`) but the port stacks at z-index `2147483647` vs the reference `10002` | `rust/crates/front-ui/theme/generated/tokens-light.css:74` (`--t-last-layer-z-index: 2147483647`), viewport class `front-ui/src/components/toast.rs:68` | frontend/design-token lane — match the toast viewport z-index to the reference's stacking tier |
| CC-13 | OPEN | Focus/tabindex order — port `focusableCount` 121 and `negativeTabindex` 61 vs reference 35 / 5; port's command-menu button carries `tabindex=null` while the reference button is `tabindex=0` (a row node takes the port's `tabindex=0` instead) | `rust/crates/front-app/src/command_menu.rs` (button/tabindex emission), `front-app/src/record_index.rs` (row tabindex) | frontend/UI (a11y/focus) lane — reconcile the focusable set and the button `tabindex=0` |
| CC-14 | OPEN | Settings screen not served — the reference `/settings/workflows` renders (n2277); the port `SettingsSection` enum has **no** Workflows variant and no route, so the surface is unreachable on the port | `rust/crates/front-core/src/access_context.rs:172-185` (enum has no Workflows), generic route `front-app/src/app.rs:320` (`/settings/*rest`) | frontend/UI (settings) lane — add the workflows settings section if the reference contract is the target |
| CC-15 | OPEN | Settings screen not served — the reference `/settings/ai-templates` renders (n2277); the port has no AiTemplates `SettingsSection` variant / route | `rust/crates/front-core/src/access_context.rs:172-185` (enum has no AI-templates) | frontend/UI (settings) lane — add the ai-templates settings section |

Captures: `app-behavior/drag/{port,ref}.json` (CC-11), `app-behavior/toast/{port,ref}.json` (CC-12),
`app-behavior/focus-cursor/{port,ref}.json` (CC-13), `frontend-pages/{port-routes,ref-workspace}.json`
(CC-14/15). `/inbox` was checked and is **measured-equal** — both sides redirect `/inbox → /chat`
(`ref-workspace.json` `/inbox` has `url=/chat`).

## Reference core-plane surfaces (confirmed this block, read-only probe)

- **Reference CORE plane (`/graphql`)**: 0 `skill*` roots, 0 `mcp*` roots — the skill/MCP surface
  lives on the **metadata** plane only (7 skill roots there). Port is the same shape, so **no
  divergence** on core skill/mcp. Capture: `mcp-ai/ref-core-roots.json`.
- **Reference CORE plane agent family**: **21** agent roots = 7 entities
  (`agentChatThread`, `agentChatThreadParticipant`, `agentChatThreadTarget`, `agentMessage`,
  `agentMessagePart`, `agentMessageReaction`, `agentTurn`) × `findOne`/`findMany` + 7 `GroupBy`.
  Capture: `mcp-ai/ref-core-roots.json`, `workflow/reach-final.json`.

## CC-10 — agent core-plane ORM family — CLOSED measured-equal (live, both sides)

The coordinator's premise was that the port core plane has **zero** agent entity roots (agents only
on metadata). A **live** boot of the census-built port on a private port (never `:3040`, never
`test-workspace.sh`) disproves it:

- Reference core `/graphql` (live): **21** agent roots — 7 entities
  (`agentChatThread`, `agentChatThreadParticipant`, `agentChatThreadTarget`, `agentMessage`,
  `agentMessagePart`, `agentMessageReaction`, `agentTurn`) × findMany/findOne + 7 GroupBy.
  Capture: `mcp-ai/ref-core-roots.json`, `workflow/reach-final.json`.
- Port core `/graphql` (live `nudge_ui_parity`, :3058): the **identical 21** roots
  (`sorted(ref)==sorted(port)`, empty diff both directions).
  Capture: `mcp-ai/port-core-roots.json`.
- Root generator `query/entry/schema.rs:71-150` builds findMany/findOne/GroupBy/CRUD for **every**
  workspace object with **no `is_system` filter**; the 7 agent entities are in
  `STANDARD_OBJECTS` (`standard_objects/definitions.rs:15137`) and are seeded
  (`standard_objects.rs:948`; live `core.objectMetadata` carries all 7).

This is **not a divergence** — do not add it as an open ledger row. The metadata-plane agent ops the
coordinator listed (`agentRuns`/`agentChatChannels`/`findManyAgents`/`runAgent`) exist on **both**
sides AND do not preclude the core-plane ORM entity roots, which also match.

## Workflow READ surface — CLOSED measured-equal (live, both sides) — a closure, not a row

The coordinator's ask: state the workflow tier's READ surface as closed. Measured against a **live**
boot of the census-built port (`nudge_ui_parity`, :3058) and the **live** reference (`127.0.0.1:3001`,
`host: app.localhost:3001`), with the **same** substring filter on both legs:

- `workflowRun` core roots — reference **14**, port **14** (`findMany`/`findOne`/`GroupBy` +
  create/update/upsert/delete/destroy/restore), `sorted(ref)==sorted(port)`, empty diff both ways.
  Captures: `mcp-ai/port-core-roots.json`, `mcp-ai/ref-core-roots.json`.
  - **Filter-asymmetry trap caught here**: an earlier read used a **prefix** `startswith("workflow")`
    on the reference (3 roots) against a **substring** `workflowrun` on the port (14) and looked like a
    divergence. Re-probing the reference with the same substring yields **14** — the surfaces match.
  - `workflow/reach-final.json`'s `core_workflow_roots = [workflowRun, workflowRuns, workflowRunsGroupBy]`
    is the **prefix**-filtered subset; the 14-root substring set supersedes it for this closure.
- `WorkflowRunStatusEnum` — **7 == 7** values, same order, live both sides. `mcp-ai/port-core-roots.json`.
- Core `skill`/`mcp` roots — **0 == 0** both planes (the skill/MCP surface is metadata-only).
- Metadata `skill` roots — **7 == 7** (`activateSkill, createSkill, deactivateSkill, deleteSkill,
  skill, skills, updateSkill`).

This is the workflow tier's READ side fully closed with a two-sided live capture on every leg. The
run-status **enum shape** closes here; the run-status **value of an actual run** does NOT — that is a
ceiling (see the ceiling list), because neither side can produce a real run outcome without mutating
the reference.

**Related core-plane confirmations (live, both sides):**
- Port core skill roots = **0**, mcp roots = **0**; reference core skill = **0**, mcp = **0** — the
  skill/MCP surface is metadata-plane only on both. No divergence. `mcp-ai/port-core-roots.json`,
  `mcp-ai/ref-core-roots.json`.
- **`WorkflowRunStatusEnum`** re-verified against a **live port probe** (not the earlier `#[cfg(test)]`
  fixture): port live = `NOT_STARTED, RUNNING, COMPLETED, FAILED, ENQUEUED, STOPPING, STOPPED` ==
  reference live, same 7, same order. `mcp-ai/port-core-roots.json`.
  - Evidence correction: my first pass cited `graphql.rs:8105-8112` + pin `:8756-8766` for the port
    side; those are inside `#[cfg(test)] mod tests` (`graphql.rs:6139`). The **live** port capture
    replaces that — the enum is emitted at runtime from the seeded `workflowRun.status` options, so
    the measured-equal verdict stands, now wire-backed on both sides.
  - A first `:3057` read of "no workflowRun roots / no enum" was a **query artifact** — a combined
    `__schema`+`__type` multi-root operation the port parser rejects. A single-root query returns the
    full set (`workflowRun`, `workflowRuns`, `workflowRunsGroupBy` + CRUD).

## Newly measured this block (reach-expansion) — NOT divergences, closures

- **`WorkflowRunStatusEnum` measured-equal (live both sides)**: reference core (live `/graphql`)
  = ENUM with 7 values `NOT_STARTED, RUNNING, COMPLETED, FAILED, ENQUEUED, STOPPING, STOPPED`;
  port core (live boot, `nudge_ui_parity`) = the same 7 in the same order
  (`mcp-ai/port-core-roots.json`). The earlier `#[cfg(test)]` fixture/pin
  (`graphql.rs:8105-8112`, `:8756-8766`) is superseded by the live capture. Settles run-status
  without product work.
- **Reference action types actually exposed = 23**, matching the port registry exactly
  (`workflow/reach-actiontypes-ref.json`). The `WorkflowActionType` enum is a **metadata-plane**
  type (core `/graphql` __type returns null; `/metadata` returns the 23).
- **Skill roots parity**: reference metadata skill roots =
  `activateSkill, createSkill, deactivateSkill, deleteSkill, skill, skills, updateSkill` — same
  set the port registers (`mcp-ai/ref-roots-full.json`). Measured-equal.
- **Agent ORM family present on the port**: the reference core plane exposes 21 agent roots
  (`agentChatThread(s)`, `agentMessage(s)`, `agentMessagePart(s)`, `agentMessageReaction(s)`,
  `agentTurn(s)`, `agentChatThreadParticipant(s)`, `agentChatThreadTarget(s)` + GroupBy);
  the port declares the same entities as standard objects
  (`rust/crates/server/src/standard_objects/definitions.rs`), which the core plane turns into the
  equivalent ORM roots. Not a divergence.
- **Settings have no server-side surface**: `settings`/`settingsByWorkspace`/`SettingsSection`
  do not appear in either reference plane (`workflow/reach-final.json`). The port `SettingsSection`
  enum is a pure frontend construct, so there is no additional reference settings screen to census
  beyond the client routes already covered in Tier 4.

## Classification of the remaining not-measured items (ask #2)

| item | settles without product change? | non-mutating measurement path |
| --- | --- | --- |
| Per-step Handlebars/variable resolution | **No — needs the dry-run-endpoint decision.** Both sides are dotted-path brace resolvers (`template.rs:96` vs twenty-shared `resolveInput`); per-step output only exists inside a real run, which the read-only reference cannot produce. | A port-side dry-run endpoint whose rendered step output is compared against the reference's already-captured behaviour — OR publish the port resolver contract as source-derived (clearly labelled, not a wire parity). |
| MCP_TOOL step execution semantics | **No — needs the same product decision.** Executing an MCP_TOOL step opens an outbound client to a real MCP server; triggering it mutates external state and the reference is read-only. | Dry-run endpoint that reports the resolved tool call without dispatch, compared to a captured reference trace; otherwise keep as source-derived contract. |
| Pixel / screenshot comparison (all Tier 3) | **Yes — tooling gap, not product.** | Re-attempt with the in-app Browser panel attached (`NATIVE_BROWSER_VIEWPORT_UNAVAILABLE` blocked capture); DOM + computed-style + bounding rects are already two-sided. No code change needed. |
| `/home` empty title (CC-8) | **Yes — client-side decision.** | Already captured two-sided; closing it is a title-set edit, not a measurement. |
| Toast item DOM / reference live snackbar | **Yes — non-mutating trigger exists.** | Fire a clipboard-only action (e.g. copy-record-link) that shows a toast without writing a row, then capture the item node on both sides; region contract is already measured-equal. |
| Port dashboard id (Tier 4) | **Yes — fixture seed, not product.** | Read an existing dashboard record id via a non-mutating query and navigate to it; the dashboard route renders once a valid id is supplied. |

Net: of the original 5 not-measured, **run-status ENUM shape now settles (measured-equal, see the
workflow READ closure)**; **2 remain blocked on the dry-run-endpoint product decision** (Handlebars
per-step, MCP_TOOL execution); **2 are non-mutating measurement gaps** (pixel capture via an attached
viewport, dashboard id via an existing-record read) that need no product change.

## Ceilings — items that cannot be measured without mutating the reference (with proof)

Proof artifact: `workflow/no-dryrun-proof.json`. The reference's **full live root census** (995 roots:
core 534 + metadata 461, token minted through the tracked `mint-reference-token.py`) was grepped for
`dry` / `preview` / `simulate` / `test` / `execute`. The only hits are:

- `executeOneLogicFunction` — runs a **code** step, not a template/MCP step, and needs a real function.
- `getAiSystemPromptPreview`, `gettingStartedWorkflowPreviews` — **preview cards**, not a workflow run.
- `previewMessageCampaignAudience`, `previewMessageCampaignSend` — **campaign** previews, not workflow.
- `sendMessageCampaignTest` — a campaign **send** (mutating), not a read.

There is **no** root that renders a workflow step or reports a `WorkflowRun`'s outcome from inputs
alone, so these are genuine ceilings — no read-only path exists on either side:

1. **Handlebars / per-step variable resolution** — the rendered value of a step exists only inside a
   real run; the reference is read-only, so it cannot be observed. Source shows both sides are
   dotted-path brace resolvers (`workflow/variable/template.rs:96` vs twenty-shared `resolveInput`),
   which is a **source-derived** contract, not a wire parity.
2. **MCP_TOOL step execution semantics** — dispatching opens an outbound client to a live MCP server;
   triggering it mutates external state. Cannot be observed without a mutation or a dry-run endpoint.
3. **A workflow run's status VALUE** (the runtime transition of `WorkflowRunStatusEnum`, distinct from
   the enum **shape** which closed 7==7) — needs a real run to advance, which the read-only reference
   cannot produce.

**Discrepancy reconciled honestly:** the coordinator's own grep reported the hits as
`agentRuns / agentRunInsights / agentRunSummaries / workflowRun(s) / workflowRunsGroupBy / enum` (all
**read** roots — none is a dry-run). My grep (`no-dryrun-proof.json`) additionally names the
`execute*`/`preview*`/`*Test` roots above. The two agree on the conclusion: **none of them renders a
workflow step or reports a run's outcome from inputs alone**, so the three items stay ceilings. The
open question that would convert them into measurements is a **port-side dry-run endpoint** — a product
decision, recorded in CC-1 and the classification table above.
