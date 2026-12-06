# Ledger rows proposed by the coverage census — 2026-12-05
AI_TALLY rows=11 CLOSED=9 OPEN=1 OPEN-SCOPE=0 CEILING=1 probed_types=13 port_missing=0 fields=13/13 resolved_port=1 resolved_ref=13
AI_XCHECK port_locations=2 ref_locations=2 dup_sha_equal=0 empty_dirs=2 core_mcp=0/0 meta_mcp_port=6 meta_mcp_ref=6
AI_IDS persisted=True path=rust/parity/coverage-census-2026-12-05/mcp-ai/ai-row-ids.json
AI_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0 tracked_rows=11 measured_rows=11

These follow the ledger open-task convention. One row per divergence, with the port
`file:line` anchor and BOTH capture paths (reference + port) under
`rust/parity/coverage-census-2026-12-05/`. The coordinator splices these into
`rust/UI_PARITY.md` — the census does not edit that file.

State legend: `OPEN` = a measured two-sided difference that needs product work to close;
`OPEN-EVIDENCE` = a measured difference whose fix may be a fixture/seed or a client-side
decision rather than a wire change. `CLOSED`, `CEILING` and any `OPEN-<TOKEN>` are the only other
cells the tally reads — a state cell holding prose (`CLOSED by BM8`, `SPLIT: …`) counts as neither
open nor closed, so the explanation belongs in the row's description cell.

`CC-` is this file's family: `CC-1`..`CC-30` are written here and scored by the census legs. Nine of
those ids — `CC-4`..`CC-9` and `CC-11`..`CC-13` — also exist as rows in
`rust/parity/frontui/2026-12-05-ledger-rows.md`, where they are that lane's verification notes for the
same findings (each is already folded into the row here, which is why these state cells read
`CLOSED`/`OPEN-DOM` rather than prose). After a fold both copies score, so the published tally counts
those nine ids twice. The surviving rows are the ones in this file; the front-ui copies need re-keying
to its own `FU-` family, which it already uses for `FU-1`..`FU-28`.

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-1 | OPEN | MCP_TOOL step dispatch — port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the `run_mcp_tool` early-return; the reference falls through the action factory to a `INVALID_STEP_TYPE` throw for a disabled step. **The premise under this row changed on `2026-12-06T13:53:44Z` and the divergence did not:** the port now declares `McpServerTool` with the reference's own four fields in the reference's own order, so the disabled-step difference is no longer explainable as "the port has no tool type to render" — it is the dispatch path itself. Dispatch still cannot be observed read-only: an MCP_TOOL step is not rendered by any dry-run root the reference serves, and enabling it means writing to the read-only host (`AI-11` is that ceiling) | `rust/crates/server/src/workflow/actions/live.rs:1116` → `:368-410` (pin `:1741`); type evidence `rust/parity/coverage-census-2026-12-05/mcp-ai/McpServerTool.{port,ref}.json` | meta-workflow (engine) lane — decide whether a disabled MCP_TOOL step should throw like the reference factory or keep the disabled-message |
| CC-2 | CLOSED | **Re-measured `2026-12-06T13:53:44Z` on this branch (`d59ff449`, port binary built `13:38:35Z` — newer than the last `selection.rs` touch `badc0d81` at `13:14:32Z`, no dirty `.rs`), both planes in one window under live tokens: `__type(name:"McpServerTool")` answers the same four field names in the same order on both sides — `name, description, inputSchema, annotations`.** The BM8/BM12 readings that kept this row open had the port alphabetical (`annotations description inputSchema name`) against the reference's declaration order; that split is gone on the merged registry, so the per-type path now agrees with the aggregate path (`FO` tier) instead of diverging from it. What this row does NOT claim: it is a field-ORDER reading, not a tool-list reading — with the MCP flag off neither server produces a populated list, which is `AI-5`'s bound and stays open as a ceiling | `rust/crates/server/src/metadata/api/selection.rs` (`McpServerTool` field list, now authored in declaration order); evidence `rust/parity/coverage-census-2026-12-05/mcp-ai/McpServerTool.{port,ref}.json`, `mcp-ai/type-presence.json` | closed by measurement — no owner action left. Re-open it if a re-capture shows the port sorting this list again |
| CC-3 | CLOSED | **Re-measured `2026-12-06T13:53:44Z`: the same `mcpServers` document now answers `FORBIDDEN` on BOTH planes (`data: null`, extension code `FORBIDDEN`, the same `IS_MCP_SERVERS_ENABLED` flag named in both messages).** The census filed this as direction-reversed because the port returned `data.mcpServers: []` — a resolved field with an empty list — while only the reference refused. The port refuses too, so the guard exists on both sides. Bound kept: with the flag off on both planes there is still no reading of what a populated MCP server list looks like on either server, so this closes the error-frame question and not the contents question (`AI-9` scores the root names, `AI-11` is the behavioural ceiling) | `rust/crates/server/src/metadata/api/selection.rs` (`mcpServers` root plus its service gate — line anchors move with every fold, so the artifact pair is the citation), evidence `rust/parity/coverage-census-2026-12-05/mcp-ai/mcpServers-query.{port,ref}.json` | closed by measurement — no owner action left. The contents leg needs the feature flag enabled on a host this lane may write to |
| CC-4 | CLOSED | **Closed two-sided by the front-ui lane; my row was one scalar read on one side.** The `role=listbox`/`role=option` the census reported were ALREADY gone on the served bundle. The live deltas were three combobox attributes on the search input (`aria-activedescendant`, `aria-autocomplete`, `aria-controls`) and four `div.command-menu-section[role=group][aria-label=<section>]` wrappers the reference does not have — the reference's `aside` subtree (n=113) exposes `{"button":7,"div":34,"input":1,"path":21,"span":41,"svg":9}` and **no group role at all**. Both halves dropped: post-fix `sem-port.json` reads **0 group nodes / 0 combobox attributes** against `sem-reference.json` 0 / 0. Flip-proven: legs `f5`/`f6`/`f7` (input attributes) and `g5-section-group-role-back` (the pin's fifth arm) all `rc=101`, restored `rc=0`. The reference's per-button `aria-disabled=false` (6 nodes) was measured and deliberately **not** copied — absent and `false` are the same state to an assistive tech, so copying it chases the capture, not the tree. **Residue moved out, not absorbed:** the record-index toolbar's 34 `menu`/`menuitem`/`menuitemradio` nodes while closed (reference 0) is scored as **FU-14** in `rust/parity/frontui/2026-12-05-ledger-rows.md`, and the command-menu ARIA zeros as **FU-21**. | Product fix: `rust/crates/front-app/src/command_menu.rs` (section roles + input attributes removed), pins `rust/crates/front-app/src/main.rs`. Instrument + captures (front-ui's, read-only here): `rust/parity/frontui/cc4-9/probe-semantic-legs.sh` → `rust/parity/frontui/cc4-9/sem-{port,reference}.json`, scorer `rust/parity/frontui/cc4-9/score-semantics.py`, flip suite `rust/parity/frontui/cc4-9/flip-cc4-9-pins.py`; full measurements in the spliced `ui-parity-diff` block, section "CC-4..CC-9 re-measured two-sided on the current tip". Successor row: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-1**. | nobody — closure row. The surviving menu-role class belongs to front-ui as **FU-14**; no backend work. |
| CC-5 | CLOSED | **Closed as the trigger row, and SPLIT — two halves now live as their own rows.** The census wording ("the reference navigates to the full record page") was wrong on the reference half: the URL protocol was already identical, both sides write `?panel=%2Fobject%2Fperson%2F<uuid>` on `/objects/people`. The real defect was activation breadth — the reference opens only from the name cell (`row-centre`: url unchanged, `+54` els; `third-cell`: `+0`), the port opened from all three (`dialogs 0→1` each). Fixed at `record_index.rs:2548` (activation out of the row click); post-fix `dialogs 0→0` and `panel=no` on both non-name legs, `els 658→658`. Pinned by `a_row_click_does_not_open_the_record_panel` (`record_index.rs:7371`), three arms each flip-proven `g2`/`g3`/`g4` `bite=yes rc=101`. The refactor also renamed `panel_routes_keep_plural_and_record_ids` → `panel_history_navigates_to_the_record_route_it_was_opened_with` (`side_panel.rs:1309`) and made `parse_panel_overlay` return a `PanelTarget` so a singular panel value decodes instead of falling through (arms `the_reference_spells_the_panel_value_with_the_record_route`, `either_object_spelling_resolves_the_panel_record`, flips `f10`/`f11` `rc=101`). **The split:** panel `role=dialog` semantics → **FU-15**, the reference's `<a href="/object/person/<id>?viewId=…">` name cell → **FU-16**, both in `rust/parity/frontui/2026-12-05-ledger-rows.md`. My earlier prose called the split children "CC-27/CC-28" — those two numbers are GraphQL rows in this block, see the id-collision note below. | `rust/crates/front-app/src/record_index.rs:2548` (fix), pin `record_index.rs:7371`; `side_panel.rs:1309`, `:197`/`:201`. Captures/flip suite as CC-4 (`rust/parity/frontui/cc4-9/sem-*.json`, `rust/parity/frontui/cc4-9/flip-cc4-9-pins.py`). Successor rows: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-2** (this row's closure), **FU-15**, **FU-16**, **FU-23**. | nobody for the trigger half — closed. The two split halves are front-ui's (FU-15 needs a lane decision on `role=dialog`+`aria-modal`; FU-16 needs the singular→plural panel helper that does not exist in `front-app`/`front-core`). |
| CC-6 | CEILING | **Split by the front-ui lane: the behaviour half is un-measurable, the element half stays open as FU-3b.** The census premise ("the reference has no toolbar Add-New button") is refuted — BOTH sides render 4 "Add New" nodes at `y=154/162` (`paird-reference.json`: `div.sr6iurn`/`div.s1q977n` + `span.s1heixcv`; `paird-port.json`: `button.record-table-add-new` + `div.record-table-add-new-cell` + `span.record-table-add-new-label`). Two facts decide the two states. (1) CEILING: what the reference's affordance DOES cannot be captured without writing to the read-only host — clicking it persists an empty person row, and the api-surface battery already wrote 4 people that way, so no reference click-result artifact exists by design. (2) OPEN, carried elsewhere: the surviving delta is the element/role contract (reference `div` chain, no `button`, no `role`; "Add column" is `div[role=button][aria-haspopup=dialog]` there vs `span[role=img][aria-label="Add column"]` here). **The state cell holds the ceiling because that is what the row itself is about**; the open half is its own row so a tally never reads a ceiling as a closed finding. | Port node: `rust/crates/front-app/src/record_index.rs:1855` (the button), rule at `:6785`. Captures: `rust/parity/frontui/cc4-9/paird-{port,reference}.json`. Ceiling witness: the reference write path (see `~/.qoder` memory note "Reference mutations persist") and `rust/tools/measure-batch-ledger.sh`'s create-person battery. Successor rows: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-3** (this ceiling) and **FU-3b** (the element half, OPEN). | fixture/reference-host owner for the behaviour half (a non-writeable reference, or a decision to score it port-side only); front-ui for FU-3b. |
| CC-7 | CLOSED | **Premise corrected, closed two-sided.** The census's two numbers were never the same element — a stale bundle read, the same class as CC-12. On the current served bundle `caret == color` holds on BOTH sides for every measured field: command-menu input `0.922 == 0.922`, profile text inputs `0.506 == 0.506`, file input `0.922`, switch checkboxes `rgb(255,255,255)`. The port's rule is now `input, textarea { caret-color: currentColor }` — the previous `var(--t-font-color-primary)` made the caret diverge from the element's own text colour on disabled fields, which is what the old capture caught. The pin was renamed with the correction it forced: `the_caret_draws_in_the_reference_primary_font_colour` → `the_caret_follows_the_text_colour_the_reference_computes` (`main.rs:199`), asserting both the `currentColor` rule and the ABSENCE of the token rule; re-proven end-to-end by `flip-caret.sh` (`BASE_RC=0`, `C1_RC=101` declaration dropped, `C2_RC=101` token restored, both restores `rc=0`, `FLIP_DONE`). Cross-reference: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-4**. | `rust/crates/front-app/assets/style.css:58` (the rule); pin `rust/crates/front-app/src/main.rs:199`; instrument `rust/parity/frontui/caret/flip-caret.sh`, captures `rust/parity/frontui/caret/caret-{port,reference}.json`. | nobody — closure row, no product work outstanding. |
| CC-8 | CLOSED | **Closed on the measured rule; the `H1` delta is its own row (`rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-17**), not absorbed here.** The census read "/home renders with an EMPTY document title" is refuted — the port's title was `'People'` (`sem1-port.json`). The reference's rule is `{view} - {object}` with a collapse case when the view is named after the object (`'All People - People'`, `'All Probes - Probes'`), so the port's post-fix `'All People - People'` is RIGHT and the original expectation was wrong. Wired at `record_index.rs:1780` (`record_index_document_title`) into the page's `PageTitle` at `:4879`; four contract cases plus the wiring arm, flip-proven `f1`/`f1b`/`g1` — and the instrument lesson: `f2-title-callsite` reported `bite=NO` because an `include_str!` pin over its own file matched the needle twice (call site + the test's own `assert!`), so that arm was permanently satisfied; region-slicing the page builder made the same flip bite. **Surviving delta moved out:** the port emits `H1.settings-page-title` on every settings page and an `H1` on the record index where the reference emits **no `h1`** (`h1 = []`, headings start at `H2 … Picture`) — that is FU-17. | `rust/crates/front-app/src/record_index.rs:1780` (rule) pushed at `:4879` (page wiring); pin `the_record_index_title_names_the_view_and_the_object`; captures `rust/parity/frontui/cc4-9/sem1-port.json` (pre-fix) and `rust/parity/frontui/cc4-9/sem-port.json` (post-fix, `pages['/home'].body.documentTitle`). Successor row: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-5** (closure), **FU-25** (the Tier 3 `/home` wording), **FU-17** (the open H1 half). | nobody for the title rule — closed; front-ui owns FU-17. |
| CC-9 | CLOSED | **Closed; the census ALSO had the route wrong.** I wrote "the reference serves this surface at `/settings/emails`" — measured, the reference serves `/settings/communications`, and its `/settings/emails` answers the reference's OWN not-found card (same bytes as its unknown-slug control), so a rename would have created a divergence. The real port defect was a permission gate: the section was gated on `PermissionFlag::ConnectedAccounts`, which the reference account does not hold (proved by `rust/parity/frontui/cc4-9/perm-flags-compare.py`: no `CONNECTED_ACCOUNTS` entry in `currentUserWorkspace.permissionFlags` and every messaging client-config boolean false). Gate removed; slug, ungated render and nav-membership asserted in `settings::tests::the_communication_section_needs_no_connected_accounts_flag`, with flips `f8-comm-flag` (flag restored) and `f9-comm-slug` (slug singular) both `rc=101` and restores `rc=0`. Post-fix the five sections render in the reference's order: Channels, Sync, Blocklist, Tracking, Unsubscribe. Cross-reference: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-6**. | `rust/crates/front-core/src/access_context.rs:303` (`access_rule`), ungated arm `:317`, justification comment `:313`–`:316` — **anchor correction against my own earlier text**: front-ui's first write-up cited `:311-316`, which lands two lines early on the current tip; the re-derived range is above. Pins `rust/crates/front-app/src/settings.rs:3655`, `:3722`. | nobody — closure row, no product work outstanding. |

## Additional rows from the app-behavior + frontend-pages captures (this block)

These are concrete, two-sided divergences read directly off the saved captures, beyond the nine
headline rows. The `/settings/data-model` and `/settings/apps` entries in `port-routes.json` were the
census's **wrong test slugs** (the real port slugs are `objects`/`applications`,
`access_context.rs:208/212`), so they are NOT divergences and are deliberately not rows.

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-11 | OPEN | **Narrowed to 2 nodes by the two-sided re-measure; the census's handle counts are refuted.** My row said the port tags 4 column handles with `cell-drag` which the reference lacks and implied a handle-population gap ("5 vs 14"). Measured with one un-truncated aligned selector on both surfaces: `cell-drag` port **3** / reference **0**; `columnDragDropClass` **3 == 3**; grips **8 == 8**; `[data-dnd-sortable-handle]` **7 == 7** — so the draggable POPULATION is equal and the original 5-vs-14 was a truncated read. Two real DOM deltas survive: the `cell-drag` class hook itself (a port-only attribute), and the reference's `#record-index-container-gater-for-drag-select` node (reference 1, port 0) which carries `gaterDragSelect=1` and **changes no computed value** — it is a styled-components name that exists only at the reference's runtime (`grep -c gater rust/crates/**/*.rs` = 0). Keeping the row OPEN without a fix: adding a wrapper node to match the gater would be a capture-shaped change, not parity; the `cell-drag` hook is the part a later batch can close. Cross-reference: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-7**. | Port tag sites (four, three rendered on the people grid): `rust/crates/front-app/src/record_index.rs:1850` / `:2399` / `:2565` / `:2651`; grips `:1609` / `:2582`; pins `:6524`, `:6592`. My original anchor `record_index.rs:1808` was the `cell-drag` TAG SITE on an older tip — the anchors lag merges, which is why the numbers are re-derived here. Captures: `rust/parity/frontui/drag-handle/recount-cc11-{port,reference}.json`. | frontend/UI (records) lane — close the `cell-drag` hook only; the gater node is deliberately not copied. |
| CC-12 | CLOSED | **Premise correction (stale bundle + token/component conflation).** My original row read `z=2147483647` for the port's `.t-toast-viewport` and told a lane to "match the toast viewport z-index to the reference's stacking tier". Both halves were wrong. **`2147483647` is the token `--t-last-layer-z-index`** (`tokens-light.css:74`, also `tokens-dark.css:74`), consumed by 8 modal rules (`grep -n 'var(--t-last-layer-z-index)' rust/crates/front-ui` on main). **The port's toast viewport rule already carries `z-index: 10002`** at `rust/crates/front-app/assets/style.css:158` and mirrored at `rust/crates/front-app/src/main.rs:435`, landed at `5acc3433` (`Sat Dec 5 00:50:49 +07`, `Port Twenty 2.61 animation transitions` → `Match Twenty auth flow and toast behavior`). My capture `app-behavior/toast/port.json` ran on a bundle baked BEFORE that source landed; the reference half of the same capture (`ref.json z="10002"`) matches what the port source now says. Front-ui's live re-measure in the same round as CC-13 (`dragfocus2`, `style-bd62a87801a1bff9.css`, `SERVED_BUNDLE_STALE=0`, 2026-12-05T17:03:01Z) also reports `.t-toast-viewport { z-index: 10002 }` on the served port page. **Do not tell any lane to change the toast viewport's z — it already matches.** | `rust/crates/front-app/assets/style.css:158` (`.t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: 10002; …}`), `rust/crates/front-app/src/main.rs:435` (same literal), `rust/crates/front-ui/theme/generated/tokens-light.css:74` (the token, NOT the toast rule). Captures: `app-behavior/toast/{port,ref}.json` (my original, port stale-bundle), `rust/parity/frontui/settings-sections/` + `rust/parity/frontui/drag-handle/dragfocus2-port.json` (front-ui's fresh round) | closed on the port source — no product work; the row itself was a mis-scoped token/component read |
| CC-13 | OPEN-DOM | **Re-measured with a reachability split; the direction in my own row was wrong twice over.** My row read "the port has MORE tabbables (71 vs 52) and its 30 negatives are eagerly-mounted menu DOM". Adding the reachability test (`closest('[hidden],[inert]')` + `checkVisibility`) to the same pair inverts the conclusion: port `focusables 71` but **`reachable 32`**, reference `52` / **`51`** — the port has FEWER reachable tab stops, and its `tabindex=-1` 30 nodes are **0 reachable**, i.e. the eagerly-mounted menu is DEAD DOM (`{"div[role=menu][hidden][inert]": 32, "css-invisible": 2}`), not extra tab stops. So the parked unmount refactor is **not** applied and cannot be justified by a tab-stop claim. Two further legs this row cannot decide: the composition gap (`div[tabindex=0][role=button]` port 9 vs reference 26) and `/settings/profile`, which is not comparable at all (reference 1333 focusables / 1332 reachable vs port 44 / 37) — both scored as their own rows in `rust/parity/frontui/2026-12-05-ledger-rows.md` (**FU-10**, **FU-11**). `button[tabindex=0]` is 7 == 7 and the tabindex leg stays closed (`layout.rs:1050`/`:1065`/`:1185`, `record_index.rs:1857`, pins `layout.rs:1421` + `record_index.rs:6123`, flip-tested `rc=101`). | `rust/crates/front-ui/src/components/menu.rs:206` (`mounted`), `:248`/`:262` (set/clear), `:475` (`inert`), `:476` (`hidden`); instrument `rust/parity/frontui/drag-handle/probe-drag-and-focus.mjs`, pair `dragfocus2-{port,reference}.json`, tally `dragfocus2-score.log`. Successor rows: `rust/parity/frontui/2026-12-05-ledger-rows.md` **FU-9** (dead-DOM finding), **FU-10**, **FU-11**. | frontend/UI (a11y/focus) lane — the reachable-tab-stop composition gap, not the menu mount. Do NOT re-justify the unmount patch from the tab-stop number. |
| CC-14 | CLOSED | **Premise correction: the reference does NOT serve this screen.** My original row said "reference `/settings/workflows` renders (n2277)" and told a frontend/UI lane to **"add the workflows settings section"** — both halves are wrong. **The reference has no Workflows screen**: re-running an un-truncated selector over front-ui's tracked `settings-sections/` captures (`ref-settings-workflows.json` and `ref2-settings-workflows.json` from the round stamped `2026-12-05T17:47Z`, `SERVED_BUNDLE_STALE=0`) returns the **same** bytes for every unlisted slug: 1142 `<` nodes, 589 `<[a-z]` tags, 2256 chars of innerText, 0 h1/h2/h3 headings, URL unchanged. Control `/settings/profile` returns 1197 / 613 / 4000 / 6 headings (a real page). The `n2277` in my original row is a truncated/derived count that does not reproduce. The port's real divergence was the **redirect** (URL rewritten to the first permitted section, `/settings/workflows → /settings/profile`), which front-ui closed at `dce62690` by adding the `unresolvable_leaf` branch at `front-app/src/settings.rs:504-505` rendering `NotFoundPage()` and returning `Option<SettingsSection>` from `resolve_settings_section` at `:104`. Two pins flip-tested: `a_denied_or_unknown_leaf_resolves_to_no_section_and_bare_settings_to_the_first_allowed` (rc 101 on flip 1) and `an_unresolved_settings_leaf_renders_the_not_found_card` (rc 101 on flip 2), both restored byte-identical (rc 0). After the fix the port renders 539 / 245 / 335 / 0 on `/settings/workflows` — not-found card, URL unchanged. Card node-count differs from the reference's 1142 because the reference's card mounts over a **Companies** index (`All Companies · 599`, `[role=row]`=0 on every route on both sides), not the people table my earlier note claimed. **Do NOT add a Workflows `SettingsSection` variant or route — the reference has none, adding one creates a divergence.** | `front-app/src/settings.rs:104` (`resolve_settings_section` returns `Option<SettingsSection>`), `:326-331` (redirect effect), `:504-505` (`} else if unresolvable_leaf() { NotFoundPage().into_any() }`); pins at `:3777+` (contract) + `:3813+` (source-shape). Captures: `rust/parity/frontui/settings-sections/{port,ref,ref2}-settings-workflows.json` (three rounds agree byte-for-byte on the ref side). | closed on the port side by `dce62690`; no product work; the row itself was mis-premised on the reference |
| CC-15 | CLOSED | **Premise correction (same class as CC-14).** Reference `/settings/ai-templates` is measured-equal to `/settings/workflows`: un-truncated selector on `ref2-settings-ai-templates.json` (2026-12-05T17:47Z, same round) returns **1142 `<` / 589 `<[a-z]` / 2256 chars / 0 h1-h3 / URL unchanged** — the same not-found card, not a real screen. The census's `n2277` figure also fails to reproduce here. After `dce62690`, the port's `ref2-settings-ai-templates` measurement is 539 / 245 / 335 / 0 with URL unchanged — matching the reference's fallback contract. **Do NOT add an AiTemplates `SettingsSection` variant.** Same two pins from CC-14 cover this row (both legs flip-tested to rc 101, restored rc 0 byte-identical). | `front-app/src/settings.rs:504-505` (branch), `:104` (resolver). Captures: `rust/parity/frontui/settings-sections/{port,ref2}-settings-ai-templates.json`. `/settings/emails` is the same card (unlisted slug), measured in the same round. | closed on the port side by `dce62690`; no product work |

Captures: `app-behavior/drag/{port,ref}.json` (CC-11), `app-behavior/toast/{port,ref}.json` (CC-12,
superseded by `rust/parity/frontui/settings-sections/` + `rust/parity/frontui/drag-handle/dragfocus2-*.json`
in front-ui's `dce62690` round — see the row for what the stale-bundle read cost),
`app-behavior/focus-cursor/{port,ref}.json` (CC-13, superseded by the same `dragfocus2` round),
`frontend-pages/{port-routes,ref-workspace}.json` (CC-14/15, superseded by
`rust/parity/frontui/settings-sections/{port,ref,ref2}-settings-*.json`). `/inbox` was checked and is
**measured-equal** — both sides redirect `/inbox → /chat` (`ref-workspace.json` `/inbox` has
`url=/chat`).

### CC-12/13/14/15 verification pass (2026-12-06, this session)

The four rows above were originally filed from truncated or stale-bundle reads. Per the coordinator's
rule ("một hàng census lấy cảm hứng từ số cắt chuỗi có thể không reproduce"), I re-scored every
number on the un-truncated bytes in front-ui's tracked captures before flipping state. The selector
is Python over `rust/parity/frontui/settings-sections/*.json` fields `html` (raw bytes) and `text`
(capped innerText) — no truncation, no proxy count.

| file | href after settle | `<` | `<[a-z]` | innerText | not-found copy | h1/h2/h3 |
| --- | --- | --- | --- | --- | --- | --- |
| `port-settings-workflows.json` (post `dce62690`) | `/settings/workflows` | 539 | 245 | 335 | yes | 0 |
| `port-settings-ai-templates.json` | `/settings/ai-templates` | 539 | 245 | 335 | yes | 0 |
| `port-settings-emails.json` | `/settings/emails` | 539 | 245 | 335 | yes | 0 |
| `port-settings-zz-not-a-section.json` | `/settings/zz-not-a-section` | 539 | 245 | 344 | yes | 0 |
| `port-settings-profile.json` (control) | `/settings/profile` | 738 | 337 | 839 | no | 8 |
| `ref-settings-workflows.json` (round 1) | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `ref-settings-profile.json` (round 1, control) | unchanged | 1197 | 613 | 4000 (cap) | no | 6 |
| `ref2-settings-workflows.json` (round 2, same round as port) | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `ref2-settings-ai-templates.json` | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `ref2-settings-emails.json` | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `ref2-settings-profile.json` (control) | unchanged | 1197 | 613 | 4000 (cap) | no | 6 |

Two-sided equality is confirmed at the fallback CONTRACT level (URL unchanged + not-found copy + 0
headings for the four unlisted slugs on both sides, real content for `/settings/profile` on both).
Node-count differs (539 vs 1142) because the reference's card mounts over a Companies index — see the
CC-14 row. My original `n2277` does not appear in any of these files (round 1 or round 2), so it
stands refuted.

**CC-12 token/component check** (from the same grep pass): `grep -rn 'z-index' rust/crates/front-ui`
on main returns the token `--t-last-layer-z-index: 2147483647` at `tokens-light.css:74` /
`tokens-dark.css:74` and nothing else — no `.t-toast-viewport` rule reads that token. `grep -rn 10002
rust/crates` returns the toast rule at `front-app/assets/style.css:158` and `front-app/src/main.rs:435`
(plus a color token `#91110002` unrelated to z-index). Reference `ref.json z="10002"` in my own capture
matches the port's source-baked `z-index: 10002` — no divergence to close.

**CC-13 flip suite evidence** (tracked at `rust/parity/frontui/drag-handle/flip-tabindex.sh`, output
`rust/parity/frontui/ui-parity-diff.md:1443+`): baseline rc 0, `FLIP1_LANDED search_tabindex_now=0`
rc 101 (`layout::tests::every_search_trigger_is_an_explicit_tab_stop`), `RESTORE1_BYTE_IDENTICAL=1`,
`FLIP2_LANDED value_flip_only` rc 101 (`record_index::tests::the_command_menu_kebab_is_an_explicit_tab_stop`),
`RESTORE2_BYTE_IDENTICAL=1`, restored rc 0. 541 filtered out on both flipped legs proves each red came
from the named pin, not a compile error.

**CC-14/15 flip suite evidence** (tracked at `rust/parity/frontui/settings-sections/flip-settings-leaf.sh`,
output `rust/parity/frontui/ui-parity-diff.md:1321+`): baseline rc 0 running=1 passed=35, `FLIP1_LANDED
or_else_now=1` rc 101 on `a_denied_or_unknown_leaf_…`, `RESTORE1_BYTE_IDENTICAL=1`, `FLIP2_LANDED
branch_now=1` rc 101 on `an_unresolved_settings_leaf_renders_the_not_found_card`, `RESTORE2_BYTE_IDENTICAL=1`,
restored rc 0 passed=35. First flip run reported `flip2 rc=0` on a non-landing edit — the driver now
partitions at `#[cfg(test)]` and asserts on the product half only, so an un-landed edit is visible as an
instrument event rather than a green leg.

## Reference core-plane surfaces (confirmed this block, read-only probe)

- **Reference CORE plane (`/graphql`)**: 0 `skill*` roots, 0 `mcp*` roots — the skill/MCP surface
  lives on the **metadata** plane only (7 skill roots there). Port is the same shape, so **no
  divergence** on core skill/mcp. Capture: `mcp-ai/ref-core-roots.json`.
- **Reference CORE plane agent family**: **21** agent roots = 7 entities
  (`agentChatThread`, `agentChatThreadParticipant`, `agentChatThreadTarget`, `agentMessage`,
  `agentMessagePart`, `agentMessageReaction`, `agentTurn`) × `findOne`/`findMany` + 7 `GroupBy`.
  Capture: `mcp-ai/ref-core-roots.json`, `workflow/reach-final.json`.

## CC-10 — agent core-plane ORM family — CLOSED measured-equal (live, both sides)

| CC-10 | CLOSED | The premise "the port core plane has zero agent entity roots" is disproved live. | 21 agent roots on core `/graphql` = 7 entities (`agentChatThread`, `agentChatThreadParticipant`, `agentChatThreadTarget`, `agentMessage`, `agentMessagePart`, `agentMessageReaction`, `agentTurn`) × findMany/findOne + 7 GroupBy | the identical 21 (`sorted(ref)==sorted(port)`, empty diff both directions), live `nudge_ui_parity` on a private port | `mcp-ai/ref-core-roots.json`, `workflow/reach-final.json` | rows: 21==21 |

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

---

# Backend census (2026-12-05 next block) — webhooks, events, job queue, migrations, permissions

The objective's backend scope names five surfaces the four frontend/GraphQL tiers never covered:
**webhooks, events, job queue, migrations, permission rules**. Same method: reference = live read-only
Twenty 2.61.0 at `127.0.0.1:3001` (Host = the parity workspace subdomain); port = the census-built binary
booted on a private port against `nudge_ui_parity` (read-only schema introspection + read-only DB). No
product code changed. Migrations are a pure two-sided DB read (no boot); the four GraphQL tiers are
two-sided live `/metadata` introspection (booted port vs live reference).

## TIER 5 — MIGRATIONS (schema parity) — measured two-sided, no build required

**Env fingerprint:** single Postgres `infra-db-1` @ `127.0.0.1:5432`; reference DB `twenty_ref` (read-only,
NEVER altered), port DB `nudge_ui_parity`; captured 2026-12-05. The reference parity workspace is
`workspace_17jjf9u2w16ju9hkk0noxopgi` (41 tables); the port's fully-provisioned parity workspace is
`workspace_51n8pnntqxxbuzejsyqz4ltnn` (41 tables). Both carry a shared fixture table `_probe` (present in
BOTH — not a real Twenty table, excluded from the "real" count). Baseline artifact: the repo-tracked
`rust/baseline/workspace-schema-2.61.0.sql`.

| item | reference (capture) | port file:line / source | verdict | port capture |
| --- | --- | --- | --- | --- |
| Workspace object tables | `workspace_17jjf9u2` = **41** tables (40 real + `_probe`) | live port `workspace_51n8` = **41**, same table set | **measured-equal** | DB `information_schema` diff 0 |
| Workspace columns (full signature: type + nullability + varchar length) | **880** columns | **880** columns, `diff` of `table.col | type | null | len` = **0 lines** | **measured-equal** | DB dump |
| Core shared tables (80 tables both sides) | 82 core tables | 84 on the port, 80 shared, **0** per-table column differences | **measured-equal** on the shared set | live `pg_class` relkind r/p census `2026-12-06T13:51:44Z`, read-only. A filter that also admits views reads **81** shared: `deferredWorkspaceMigrationAction` (VIEW, 10 columns) exists on both planes and is not a table |
| Core tables absent on port | `_typeorm_migrations`, `_typeorm_generated_columns_and_materialized_views` | port is Rust, no TypeORM — uses its own migration mechanism | **diverges (architectural)** — ORM bookkeeping tables, NOT object-model divergence | `queue MIG-1` |
| Core tables extra on port | (absent) | `queueJob` (29 cols), `databaseEvent` (18 cols), `messageView` (6), `shortLinkClick` (7) | **diverges** — port SQL-backed queue/event persistence the reference keeps elsewhere (Redis/BullMQ, no core table) | `queue MIG-2` |
| Baseline-vs-live fidelity | reference live parity workspace `workspace_17jjf9u2` = **41** tables (40 real + `_probe`), carries `accessGroupState` | tracked `workspace-schema-2.61.0.sql` (Debian pg_dump of `twenty_ref.workspace_6n57znb4w89f8r7xudebmf0`, still 39 tables on the live ref, no `accessGroupState`) | **diverges** — the tracked baseline is 1 product table behind BOTH live sides (port live = 41, ref live parity = 41, both `+accessGroupState`). Live-vs-live workspace set is measured-equal; only the tracked artifact drifted | `backend/cc-{port,ref}-ws-tables.txt`, `backend/cc-ref-ws-pgclass-live.txt`, `backend/cc-baseline-tables.txt`, `backend/cc-agstate-cols.txt`, `backend/cc-agstate-constraints.txt` → **CC-16** |

The workspace object schema (the part that matters for record parity) is a clean **measured-equal**:
byte-for-byte identical tables and column signatures on both live sides (41 rows each including our
`_probe` fixture, 40 real each after excluding it; 880 columns each, diff 0). The core-plane
differences are real but explainable: the port drops two TypeORM bookkeeping tables and adds four of
its own persistence tables (a SQL job queue, a SQL database-event audit, message view, short-link
click) → CC-17. The one actionable finding is **CC-16**: the repo's own
`workspace-schema-2.61.0.sql` baseline is a Debian-postgres pg_dump of `twenty_ref.workspace_6n57znb4…`
(one of 52 reference workspaces, still 39 tables), taken **before** the reference's `accessGroupState`
migration ran. Both live sides (port `51n8pnn…` and current ref parity `17jjf9u2…`) carry
`accessGroupState` with identical column types + pkey + id check constraint, and no materialized views
sit behind it — so it is a real product table present on both sides, NOT a port-only divergence.
Live-vs-live workspace table set: 0 port-only, 0 ref-only.

## TIER 6 — WEBHOOKS (metadata plane, live two-sided)

Reference side (live, `/metadata` introspection): webhook roots `webhook`, `webhooks` (query) +
`createWebhook`, `deleteWebhook`, `updateWebhook` (mutation); type **`Webhook`** fields
`id, targetUrl, operations, description, secret, applicationId, createdAt, updatedAt, deletedAt, role`;
**`CreateWebhookInput`** input fields `id, targetUrl, operations, description, secret, roleId`.
Port side (live booted `/metadata`) + source anchors below.

## TIER 7 — EVENTS (metadata plane, live two-sided)

Reference subscriptions (live, the only subscription roots on either plane): `onEventSubscription`,
`logicFunctionLogs`, `onAgentChatEvent`, `eventLogsLive`, `exportRecords` (5 total). Event message shape
type **`EventSubscription`** fields `eventStreamId, objectRecordEventsWithQueryIds, metadataEvents,
queueJobEvents`; **`ObjectRecordEvent`** fields `action, objectNameSingular, recordId, userId,
workspaceMemberId, properties`; **`MetadataEvent`** fields `type, metadataName, recordId, properties,
updatedCollectionHash`. Port side live + `queue/databaseEvent` persistence (`webhook/../query/entry/record_events.rs`).

## TIER 8 — JOB QUEUE (metadata plane + port core table, live two-sided)

Reference roots (live): `getJobs`, `enqueueJobs`, `TriggerAddPeopleToMessageListJob`,
`findInstall/Uninstall/UpgradeApplicationJobStatus`. Types **`JobStatus`** fields `jobId, state,
attemptsMade, failedReason, progress, enqueuedAt, startedAt, finishedAt`; **`JobState`** ENUM
`COMPLETED, FAILED, ACTIVE, WAITING, DELAYED, PRIORITIZED, WAITING_CHILDREN`; **`EnqueueJobsResult`**
fields `enqueued, logicFunctionUniversalIdentifier, enqueuedJobsCount, jobIds, jobs, availableBytes`.
Port side live + `core.queueJob` table (29 cols, listed above).

## TIER 9 — PERMISSION RULES (metadata plane, live two-sided)

Reference roots (live): queries `getPermissionFlags`, `recordPermissions`; mutations
`upsertObjectPermissions`, `upsertFieldPermissions`, `upsertRowLevelPermissionRules`,
`upsertPermissionFlags`, `approveApplicationIframeMediaPermissions`, `updateWorkspaceIframeMediaPermissions`.
Types: **`ObjectPermission`** `objectMetadataId, canReadObjectRecords, canUpdateObjectRecords,
canSoftDeleteObjectRecords, canDestroyObjectRecords, unreadableFields, uneditableFields,
rowLevelPermissionPredicates, rowLevelPermissionPredicateGroups`; **`FieldPermission`** `id,
objectMetadataId, fieldMetadataId, roleId, rowLevelPermissionPredicateGroupId, canReadFieldValue,
canUpdateFieldValue`; **`RowLevelPermissionRule`** `id, objectMetadataId, canCreateRecords,
canReadRecords, canUpdateRecords, canSoftDeleteRecords, canDestroyRecords`; **`PermissionFlag`** `id,
universalIdentifier, key, label, description, icon, permissionType, applicationId, createdAt, updatedAt`.
Port side live.

### Backend divergence rows (open-task convention)

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-16 | OPEN | **Live-vs-live workspace table SET is measured-equal (0 port-only, 0 ref-only, 41==41 rows incl. `_probe` = 40 real each)**. The DIVERGENCE is between the tracked baseline artifact and BOTH live sides: `workspace-schema-2.61.0.sql` (Debian-postgres 16.16 pg_dump of the ref's workspace `6n57znb4w89f8r7xudebmf0`, 39 CREATE TABLE) is **1 product table behind** the CURRENT live reference parity workspace (`17jjf9u2…`, 41 with `_probe`) and the live port parity workspace (`51n8pnn…`, 41 with `_probe`) — the missing table is `accessGroupState` (`id smallint NOT NULL`, `generation bigint NOT NULL`, `materializedGeneration integer NOT NULL`, `accessGroupState_pkey`, `accessGroupState_id_check`, 0 materialized views on either side). This is NOT a port-only divergence and NOT the same class as CC-17. Fresh `pg_class` re-count `2026-12-05T17:47:34Z`: port `workspace_51n8pnntqxxbuzejsyqz4ltnn`=41 rows, ref `workspace_17jjf9u2w16ju9hkk0noxopgi`=41 rows, `comm -3` diff empty | `rust/baseline/workspace-schema-2.61.0.sql` (39 CREATE TABLE; header `Dumped from database version 16.16 (Debian 16.16-1.pgdg13+1)` → dumped from a workspace on the `twenty-ref` container's shared `infra-db-1` Postgres, database `twenty_ref`). Port live schema: `nudge_ui_parity.workspace_51n8pnntqxxbuzejsyqz4ltnn`. Ref live schema: `twenty_ref.workspace_17jjf9u2w16ju9hkk0noxopgi`. Ref source-of-baseline schema (still exists, still 39 tables, still no `accessGroupState`): `twenty_ref.workspace_6n57znb4w89f8r7xudebmf0`. Captures: `backend/cc-{port,ref}-ws-tables.txt` (41 rows each), `backend/cc-ref-ws-pgclass-live.txt` (41, fresh), `backend/cc-{port,ref}-baseline-tables.txt` (39), `backend/cc-agstate-cols.txt` (port + ref, identical), `backend/cc-agstate-constraints.txt` (port + ref, identical pkey+check), `backend/cc-{port,ref}-sig.txt` (880 cols each, diff 0). **Timestamped re-capture 2026-12-05 17:47:34 UTC**: `backend/cc-1617-timestamped/port_ws_tables.txt` (41) and `ref_ws_tables.txt` (41), plus `port_now.txt` / `ref_now.txt` for the `now()::text` stamps. Reference measured: 40 real workspace tables (excluding our `_probe`); the port matches at 40 real | migrations/baseline owner — re-dump the tracked baseline from a reference workspace that has run 2.61.0's `accessGroupState` migration (e.g. `workspace_17jjf9u2…`) so the artifact matches what BOTH live sides currently carry. Do NOT add the table to the port (it already has it) and do NOT drop it (the reference has it too) |
| CC-17 | OPEN | **Core-plane set divergence, both directions measured, and the shared count now settled by mechanism rather than by re-counting.** Port core tables (`pg_class` relkind r/p) = **84**, reference = **82**, shared = **80**. Port-only: `queueJob` (29 cols), `databaseEvent` (18), `messageView` (6), `shortLinkClick` (7) — SQL-backed queue/event persistence the reference keeps in Redis/BullMQ with no core table; all four are plain relations (`relkind = r`), so none of them is a view counted as a table. Reference-only: `_typeorm_migrations`, `_typeorm_generated_columns_and_materialized_views` — TypeORM bookkeeping (the port is Rust and migrates its own way). The shared 80 carry identical column sets, and the `1280` vs `1229` core-column totals are fully attributed to the tables only one side has (`DB-6`), so nothing hides in the difference. **The row used to claim "81 shared": that 81st relation is `deferredWorkspaceMigrationAction`, a VIEW (10 columns) present on both planes, admitted by a relation filter that includes views.** Re-measured read-only `2026-12-06T13:51:44Z` against live `nudge_ui_parity.core` and `twenty_ref.core`; the filter is now pinned in the instrument so the next reader does not "fix" the number by widening it | No single `.rs` — schema built across `rust/crates/server/src/query/**` migration + `queue/**` + `webhook/queue.rs` + `events/**`. Halves: `backend/cc-{port,ref}-core-tables.txt`, `backend/cc-{port,ref}-core-cols.txt`; the filter, the excluded views and the timestamp are recorded in `backend/cc-halves-stamp.json` (`core_tables`, `core_non_tables.shared_views`). Reference measured: **0** of the four port-only tables exist in `twenty_ref.core`; **2** ref-only tables; **1** shared core view on both sides | architecture owner — decide whether the port's SQL-backed queue/event tables are intentional storage choices (then document as a known non-parity divergence, not a bug) or must move to Redis like the reference. The measurement side is finished; only the decision is outstanding |

### Backend CEILING — webhook delivery wire contract

| # | state | measured item | port source (derived) | why CEILING |
| --- | --- | --- | --- | --- |
| CC-18a | CEILING | **Superseded framing of CC-18 — kept for the source anchors; the measured reason now lives in the row below this table (the `CC-18` row in the batch-pass section), which is the row to read.** Webhook DELIVERY contract — outbound HTTP method, headers, signature scheme, payload body. | `webhook/sender.rs:127` POST + `:128` `application/json`, `:140-150` `X-Twenty-Webhook-Timestamp/Signature/Nonce/Delivery-Id`; `webhook/signature.rs:5-14` HMAC-**SHA256** (`Hmac<Sha256>`); payload built in `webhook/payload.rs` with `event_id` | The reference's *delivered* request is observable only by firing a real delivery — that POSTs to an external URL and mutates external state, on a strictly read-only reference. No read-only capture of the reference's sent headers/body exists. The port's own contract is **source-derived** (not a two-sided wire parity); closing it needs a port-side capture endpoint or a controlled listener (a product decision). The reference webhook CONFIG surface (`Webhook` type fields) IS measured two-sided (Tier 6). |

Note the header-name signal: the port signs with `X-Twenty-Webhook-Signature`. Whether the reference uses
the same header name is **NOT measured** — it is only observable from the reference's outbound request,
which cannot be read without firing a delivery. So this is recorded as a **CEILING**, explicitly **not** a
`diverges`: claiming a header mismatch here would require a two-sided capture this census cannot take
read-only.

### Backend closures (live two-sided, `/metadata` introspection)

**Env fingerprint:** reference `127.0.0.1:3001` (parity-workspace Host), token minted via tracked
`mint-reference-token.py` (len 668); port = the census-built binary (`/tmp/nudge-target-coverage-census`,
cold `-j 1` build), booted on private **:3061** against `nudge_ui_parity`, token via
`mint-port-token.py` (len 590). Never `:3040`, never `test-workspace.sh`, never the canonical
`rust/target`. Captured 2026-12-05 while gate BL was running (low-footprint build, own target dir).

| leg | reference | port | verdict |
| --- | --- | --- | --- |
| Metadata **query roots** | 162 | 162 | **measured-equal** (exact set match, `set(ref)==set(port)`) |
| Metadata **mutation roots** | 299 | 299 | **measured-equal** (exact set match) |
| Metadata **subscription roots** | 5 (`onEventSubscription`, `logicFunctionLogs`, `onAgentChatEvent`, `eventLogsLive`, `exportRecords`) | 5 (same names) | **measured-equal** (exact set match) |
| **Webhook CRUD roots** | `webhook`, `webhooks`, `createWebhook`, `deleteWebhook`, `updateWebhook` | same | **measured-equal** on the ROOT set |
| **Webhook input types** | `CreateWebhookInput` = `id, targetUrl, operations, description, secret, roleId`; `UpdateWebhookInput` = `id, update`; `UpdateWebhookInputUpdates` = `targetUrl, operations, description, secret, roleId` | identical field sets | **measured-equal** |
| **EventSubscription shape** | 4 fields `eventStreamId, objectRecordEventsWithQueryIds, metadataEvents, queueJobEvents` | identical field set | **measured-equal** on the EventSubscription field list |
| **Job queue root set** | `getJobs(jobIds: [String!]!)` → `[JobStatus!]!`, `enqueueJobs` → `EnqueueJobsResult` | same root names, same list/non-null wrappers | **measured-equal** |
| **JobStatus type** | 8 fields `jobId, state, attemptsMade, failedReason, progress, enqueuedAt, startedAt, finishedAt` | 8 identical fields | **measured-equal** |
| **JobState ENUM** | 7 values `COMPLETED, FAILED, ACTIVE, WAITING, DELAYED, PRIORITIZED, WAITING_CHILDREN` | 7 identical values (order-independent set match) | **measured-equal** |
| **EnqueueJobsResult / EnqueueJobInput / EnqueueJobItemInput** | 6 / 5 / 2 fields respectively | same field sets | **measured-equal** |
| **Permission mutation root set** | `upsertObjectPermissions`, `upsertFieldPermissions`, `upsertRowLevelPermissionRules`, `upsertPermissionFlags`, `approveApplicationIframeMediaPermissions`, `updateWorkspaceIframeMediaPermissions` | same | **measured-equal** on the root set |
| **Object/Field/RowLevelPermissionRule + Input types + Predicate/Group** | 9 / 7 / 7 fields + inputs | same field sets | **measured-equal** |
| **RecordPermissionsResult / RecordPermissionsDTO / PermissionFlagType** | 3 / 4 / ENUM 27 | same | **measured-equal** |

So the metadata-plane **root** parity is exact on both counts and sets for all four tiers, and every
present type carries the reference's field names. The **object return types** are where the port
diverges — see CC-19..CC-22 below.

### Backend divergence rows (open-task convention)

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| CC-19 | OPEN-ORDER | **BM12 re-measure on `9307903d`: `PORT_ORDER_DIFF` — 10==10 fields, port `applicationId createdAt deletedAt description id operations role secret targetUrl updatedAt` vs reference `id targetUrl operations description secret applicationId createdAt updatedAt deletedAt role`.** BM8 fold registered `Webhook` on the port `/metadata` plane (live `__type(name:"Webhook")` non-null, 10 fields). Field SET matches the reference exactly, but the port emits them alphabetically (`applicationId createdAt deletedAt description id operations role secret targetUrl updatedAt`) vs the reference's declaration order (`id targetUrl operations description secret applicationId createdAt updatedAt deletedAt role`) → set-equal, order-divergent. Merged into the CC-30 field-order family. **Pre-fold framing**: the port's `/metadata` plane had no `Webhook` OBJECT type — `__type(name:"Webhook")` returned null and the port's type list did not carry the name — even though `createWebhook` / `deleteWebhook` / `updateWebhook` / `webhook` / `webhooks` roots resolved. **Reference measured**: `Webhook` object with 10 fields `id targetUrl operations description secret applicationId createdAt updatedAt deletedAt role` | `rust/crates/server/src/metadata/api/selection.rs` (`schema_type_specs` carries a `"Webhook"` entry after BM8; the field-list is alphabetical — reorder to match declaration order). **Captures**: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → per_type.Webhook` (port 10 vs ref 10, same set, alphabetical); pre-fold reference `backend/cc-ref-schema-metadata.json` + `backend/cc-ref-types.json`; pre-fold port `backend/cc-port-schema-metadata.json` + `backend/cc-port-types.json` | meta-converge lane — reorder the `Webhook` field list to the reference's declaration order (systematic fix under CC-30) |
| CC-20 | OPEN-ORDER | **BM12 re-measure on `9307903d`: `EventLogPageInfo` `PORT_MATCHES` (2==2, same order), the other four `PORT_ORDER_DIFF` — `ObjectRecordEvent` 6==6, `ObjectRecordEventProperties` 4==4, `ObjectRecordEventWithQueryIds` 2==2, `MetadataEvent` 5==5; every port list is alphabetical, the reference keeps declaration order.** BM8 fold registered all 5 event-payload types on the port `/metadata`. Live verdicts: `EventLogPageInfo` **CLOSED measured-equal** (2 fields, both sides `endCursor hasNextPage` in that order — coincidentally already alphabetical). `ObjectRecordEvent`, `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`, `MetadataEvent` — **all 4 set-equal, ORDER-DIVERGENT** (port alphabetical). Merged into the CC-30 field-order family. **Pre-fold framing**: five event payload OBJECT types the reference declared were absent on the port's `/metadata` type list | `rust/crates/server/src/metadata/api/selection.rs` (BM8 declared the 5; the 4 with >2 fields emit alphabetically). **Captures**: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → per_type.{ObjectRecordEvent,ObjectRecordEventProperties,ObjectRecordEventWithQueryIds,MetadataEvent,EventLogPageInfo}`; pre-fold reference `backend/cc-ref-schema-metadata.json` + `backend/cc-ref-types2.json`; pre-fold port `backend/cc-port-schema-metadata.json` + `backend/cc-port-types2.json` | meta-converge lane — reorder the 4 event payload field lists to the reference's declaration order (systematic fix under CC-30) |
| CC-21 | CLOSED | **Measured-equal; see the BM8 post-fold pass.** BM8 fold registered `EnqueuedJob` on the port. Live two-sided `__type(name:"EnqueuedJob")` on port: 2 fields `jobId sizeBytes`; reference: same 2 in the same order. Name present, set equal, order equal → CLOSED. **Pre-fold framing**: `EnqueuedJob` OBJECT type absent on the port's `/metadata` type list. **Reference measured**: `EnqueuedJob` with 2 fields `jobId, sizeBytes` (returned inside `EnqueueJobsResult.jobs`) | `rust/crates/server/src/metadata/api/selection.rs` — no further work for this type. **Captures**: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → per_type.EnqueuedJob.verdict = PORT_MATCHES` | nobody — closure row |
| CC-22 | OPEN-ORDER | **BM12 re-measure on `9307903d`: all four still `PORT_ORDER_DIFF` — `PermissionFlag` 10==10, `MarketplaceAppRoleObjectPermission` 6==6, `MarketplaceAppRoleFieldPermission` 5==5, `UpsertRowLevelPermissionRulesResult` 3==3; port alphabetical, reference in declaration order.** BM8 fold registered all 4 permission types on the port. Live verdicts: `PermissionFlag` (10 fields, port-alphabetical vs ref-declaration order), `MarketplaceAppRoleObjectPermission` (6 fields), `MarketplaceAppRoleFieldPermission` (5 fields), `UpsertRowLevelPermissionRulesResult` (3 fields). All 4 name+set-equal, all 4 order-divergent. Merged into the CC-30 field-order family. **Pre-fold framing**: four permission-related OBJECT types the reference declared were absent on the port's `/metadata` type list. **Reference measured**: `PermissionFlag` (10 fields `id universalIdentifier key label description icon permissionType applicationId createdAt updatedAt`), `MarketplaceAppRoleObjectPermission` (present in ref type list), `MarketplaceAppRoleFieldPermission` (present in ref type list), `UpsertRowLevelPermissionRulesResult` (return type of `upsertRowLevelPermissionRules`). The core CRUD permission shapes (`ObjectPermission`, `FieldPermission`, `RowLevelPermissionRule` + inputs + `RowLevelPermissionPredicate`/`Group` + `RecordPermissionsResult`/`RecordPermissionsDTO` + `PermissionFlagType` enum) all matched field-for-field on the port pre-fold too | `rust/crates/server/src/metadata/api/selection.rs` (all 4 registered; each field-list is alphabetical). **Captures**: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → per_type.{PermissionFlag,MarketplaceAppRoleObjectPermission,MarketplaceAppRoleFieldPermission,UpsertRowLevelPermissionRulesResult}` | meta-converge lane — reorder the 4 field lists to match declaration order (systematic fix under CC-30) |
| CC-23 | OPEN-EVIDENCE | **BM12 recount on `9307903d`: port `__schema{types}` = 620 names vs reference 730 → ref-only 129 (pre-fold) → 117 (BM8) → 114 (BM12). Beyond the 12-name cluster, BM12 also closed `AccessGroupPropagationProgress`, `FieldConnection`, `ValidationRule`. Port-only stays 2 (`Timestamp`, `Void`). Full 114-name list: `backend/ref-only-post-bm12.txt`.** **Fresh post-BM8 recount (two independent runs)**: pre-fold port 605 (tracked artifact `backend/cc-23-port-types-kinds.json` recomputed live; the ledger's earlier "603" was stale prose) vs post-fold port 615. Reference 730 unchanged (re-measured this pass). **Ref-only type names: 129 → 117 (12 closed by BM8)**. Port-only 2 unchanged (`Timestamp`, `Void`). All 12 closed names are the CC-19..CC-22 + CC-2 (`McpServerTool`) cluster — the (e)-open family. The 117 remaining ref-only names break down (unchanged families) into: 4 (a-null: `Webhook` now closed, so `ValidationRule`, `BillingSubscriptionItem`, `BillingSubscriptionSchedulePhase` — but only 3 remain here; recount pending — see note) + 34 (a-unlisted) + 4 (d-scalar: `BigInt`, `ConnectionCursor`, `JSONObject`, `Upload`) + 2 (c: GraphQL spec-meta ENUM `__DirectiveLocation` + `__TypeKind`) + 2 (f: pagination wrappers `FieldConnection`, `SSOConnection`) + 73 (e-closed). Note: the pre-fold family-a-null bucket counted `Webhook`; post-fold `Webhook` is present so the 4-name a-null family reduces to 3 and the totals shift. Full recount of the 117 into families is pending (next batch owns it). **Pre-fold framing** (retained as history): 603/605 port introspectable types vs 730 ref (aggregate 129 ref-only, 2 port-only). Family split of the 129 (see `backend/cc-23-family-census.md` + `backend/cc-23-family-e-residual.md`): 52 OPEN + 77 CLOSED | Anchor: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → summary` (`port_name_count_fresh=615`, `ref_name_count_fresh=730`, `ref_only_fresh=117`, `port_only_fresh=2`). **Captures**: pre-fold reference `backend/cc-ref-schema-metadata.json` (730) and `backend/cc-23-ref-types-kinds.json` (730); pre-fold port `backend/cc-23-port-types-kinds.json` (recomputes to 605 names, not 603 — prose correction logged here); post-fold fresh ref + port via single-root `__schema{types{name}}` queries at 19:25Z. Port anchor: `metadata/api/selection.rs::schema_type_specs()` (aggregate) | meta-converge lane — the 117 (e)-closed are done; the 4 (a-null)+34 (a-unlisted)+4 (d-scalar)+75 (c/f/e-closed) still need triage. Next batch re-splits the 117 into the same family buckets |

### Backend ceilings (with reason)

| # | state | measured item | why CEILING |
| --- | --- | --- | --- |
| CC-18 | CEILING | Webhook DELIVERY wire contract (headers, method, signature scheme, payload body) | **Measured reason:** `twenty_ref.core.webhook = 0 rows` (live `SELECT count(*)` at `2026-12-05T19:02:52.464549+00`; control: `nudge_ui_parity.core.webhook = 12 rows` at `+52.488538+00`). The reference has no webhook row provisioned — no delivery to capture even if firing were allowed. Firing needs a `createWebhook`/`updateWebhook` mutation writing to `twenty_ref` (forbidden) OR a listener on the reference's outbound HTTP (not a read-only GraphQL/REST surface). The reference's `Webhook` CONFIG object fields (10) ARE measured two-sided (Tier 6). Port source-derived: `webhook/sender.rs:127` POST + `:140-150` `X-Twenty-Webhook-{Signature,Timestamp,Nonce,Delivery-Id}`, `signature.rs:5-14` HMAC-SHA256. **Not asserting `X-Magic-Secret-Key` as the ref's header — prior knowledge, not measured.** Evidence: `backend/cc-182425-ceiling-evidence.md` |
| CC-24 | CEILING | Live EVENTS emission shapes (`ObjectRecordEvent` / `MetadataEvent` **runtime values**) | **Measured reason:** the reference exposes **995 GraphQL roots** (workflow lane's `ceiling-2026-12-05/CEILING-VERDICT.md:46` + `no-dryrun-proof.json`), and none of them is a dry-run / test / execute / simulate root that emits an event without a mutation. Publishing requires (a) a record mutation (`updateOnePerson`/`createOnePerson`/`deleteOnePerson` write to `twenty_ref.workspace_17jjf9u2.person`, forbidden — reference DB is read-only) or (b) a metadata mutation writing to `twenty_ref.workspace_17jjf9u2` metadata tables (also forbidden). `onEventSubscription` yields only when a real event is already on the wire. The event TYPE shapes and field lists (EventSubscription 4 fields, ObjectRecordEvent 6, MetadataEvent 5) ARE measured two-sided via introspection (see CC-20). Evidence: `backend/cc-182425-ceiling-evidence.md` |
| CC-25 | CEILING | Live JOB-QUEUE runtime message shapes (BullMQ payload bytes on the reference's queues) | **Measured reason:** the reference has **0 stored workflow runs** across its 63 per-workspace `workflowRun` tables (`ceiling-2026-12-05/ref-run-census.txt`: `run_tables=63, TOTALS runs=0 with_step_logs=0 with_state=0 completed=0`; `core.workflow = 2 rows`, `core.workflowVersion = 2 rows` are definitions only). Enqueuing a job requires a mutation writing to the shared `infra-redis-1` BullMQ keyspace (mutates shared fleet state), and reading `infra-redis-1` directly cannot attribute a `bull:*` key to the reference alone. The queue TYPE shapes (JobStatus 8, JobState 7 enum values, EnqueueJobsResult 6) ARE measured two-sided via `/metadata` introspection. Evidence: `backend/cc-182425-ceiling-evidence.md` |

### Final per-tier counts

| tier | items | measured-equal | diverges | not-measured / ceiling |
| --- | --- | --- | --- | --- |
| 5 Migrations | 6 | 3 | 3 (MIG-1..MIG-3) | 0 |
| 6 Webhooks | 3 | 2 (roots, inputs) | 1 (CC-19 `Webhook` object absent) | 1 (CC-18 delivery wire contract, CEILING) |
| 7 Events | 3 | 2 (subscription roots, EventSubscription shape) | 1 (CC-20 five payload types absent) | 1 (CC-24 live emission, CEILING) |
| 8 Job queue | 4 | 3 (roots, JobStatus/JobState, Enqueue inputs/result) | 1 (CC-21 EnqueuedJob absent) | 1 (CC-25 live queue content, CEILING) |
| 9 Permissions | 3 | 2 (roots, core CRUD shapes) | 1 (CC-22 four permission types absent) | 0 |

**Net:** the metadata-plane ROOT surface is exactly equal on both sides (162/299/5, same names). The
divergence pattern is precise: **the port declares the CRUD mutations, the subscription roots, the
input types and the response wrappers — but not several of the OBJECT return types** (`Webhook`, the
five event payload types, `EnqueuedJob`, `PermissionFlag` and three siblings). That is why
`__type(name:"Webhook")` returns null while `createWebhook` is listed as a root: the root references a
type name that is not in the port's type registry.


## TIER 10 — GraphQL `/metadata` enum LABEL census (2026-12-05, this pass) — CLOSED measured-equal

The 129-name gap in CC-23 is a NAME-level diff; it says nothing about whether the enums that
**are** shared carry the same labels. Re-instrumented both planes with
`__type(name:X){ enumValues(includeDeprecated:true){name deprecationReason} }` for every ENUM name
in the union of the two `__schema.types` walks.

- reference `/metadata` enum names: **112** (`backend/cc-23-ref-types-kinds.json` re-walk)
- port `/metadata` enum names: **110** (`backend/cc-23-port-types-kinds.json`)
- shared names: **110** — every port enum is also on the reference
- ref-only names: **2** — `__DirectiveLocation`, `__TypeKind` (GraphQL spec meta, already bucketed as
  family (c) in `cc-23-family-census.md`)
- port-only names: **0**
- **shared enums whose label list differs (either content or order): 0 / 110**
- sum of labels across the 112 ref enums: **770**; across the 110 port enums: **742**; the 28-label
  gap is exactly `__DirectiveLocation` (20) + `__TypeKind` (8)
- instrument: single-root query loop (the port's parser rejects multi-root); captures at
  `backend/cc-enum-labels-ref.json`, `backend/cc-enum-labels-port.json`,
  `backend/cc-enum-divergences.json`, `backend/cc-enum-divergences.md`
- sanity controls (see `cc-enum-divergences.md`): 0 null `__type()` responses, 0 zero-label
  entries, shared-enum label-count histogram spans 1..87 (so the capture is not truncated), and the
  diff is order-sensitive (an ORDER-only divergence would have surfaced with `order_only_diff=true`)
- seed cross-check: for the coordinator's 11 missing-object types and the 4 element types
  (`Role`, `RowLevelPermissionRule`, `RowLevelPermissionPredicate`,
  `RowLevelPermissionPredicateGroup`), every enum-typed field the reference lists resolves on the
  port with a byte-identical label set — `DatabaseEventAction` 6==6, `MetadataEventAction` 3==3,
  `RowLevelPermissionPredicateOperand` 16==16, `RowLevelPermissionPredicateGroupLogicalOperator`
  2==2. So CC-19..CC-22 remain object-shape gaps (the port still fails to declare the OBJECT
  types), but their enum dependencies are NOT a hidden divergence.

### CC row

| # | state | measured divergence | anchor | who can close it |
| CC-26 | CLOSED | GraphQL `/metadata` ENUM LABEL layer across 110 shared enum names: 0 label divergences, 0 order divergences. The 2-name gap in the ref-only bucket is GraphQL spec meta (`__DirectiveLocation`, `__TypeKind`) and closes as intentional absence (already bucketed as CC-23 family (c)). Enum-typed fields on the CC-19..CC-22 seed types and on `Role` / `RowLevelPermissionRule` / `RowLevelPermissionPredicate` / `RowLevelPermissionPredicateGroup` resolve on the port and match reference labels byte-for-byte | instrument: `/tmp/cc-enum-census.py` (extends the pattern in `rust/tools/capture-missing-type-shapes.py` — walks the whole `__schema.types` list, not a fixed `TYPES = [...]` array). No `.rs` anchor: the census confirms the port's enum declarations in `rust/crates/server/src/metadata/api/selection.rs` `schema_type_specs()` already match. **Captures**: `backend/cc-enum-labels-ref.json` (112 entries), `backend/cc-enum-labels-port.json` (110 entries), `backend/cc-enum-divergences.json` (`shared=110, divergent=0`), `backend/cc-enum-divergences.md` (narrative + sanity + seed cross-check). Reference measured: sum of ref labels 770 vs port 742; the 28 gap is spec meta. | nobody — closure row; no code change required |
| CC-27 | OPEN-EVIDENCE | **BM12 re-measure on `9307903d` re-confirms this row is evidence, not a divergence class: the 12 types are all live on the port, 10 of 12 order-divergent.** That 10-of-12 is a reading of `cc-field-shapes-*` on `9307903d`; the FO family on the `2026-12-06T14:19:44Z` halves reads `pairs_divergent=0 pairs_walked=480` for the same types because `366d3b73` authored the registry in declaration order, so this row is not quotable as an order claim until its own artifact is re-captured. **Not a new divergence class.** The original framing said the `/metadata` FIELD-SHAPE layer was unmeasured — that was CO-3 (my premise, withdrawn at `d59dc227`). The instrument `rust/tools/api-surface-diff.py:266` `BULK_TYPES` already introspects `fields/includeDeprecated/enumValues/possibleTypes` and emits `dto-field-*` / `enum-value-*` rows; today those classes are all closed in the ledger. What my field-shape pass contributes is not a new class but **the concrete actionable evidence for CC-19..CC-23** — the specific names the port references but does not register. Headline from `cc-field-enum-divergences.json`: **43 `Mutation` return types** resolve to null on the port (`{kind:"NON_NULL", name:null, ofType:null}`): `createCommandMenuItem`, `updateCommandMenuItem`, `createViewFieldGroup`, `upsertRowLevelPermissionRules`, `trackAnalytics`, `deleteViewFilter`, `resetCommandMenuItem` … each row carries `ret_name` and `selection_rs_lines` (already in `cc-23-family-a-null-anchors.txt`, now cross-verified two-sided). Beyond `Mutation`, **160 shared OBJECT types on the port** return every field's `type=null`, **40 more** are partial-null, **49/249** resolve fully — reference 249/249 (0 nulls). After factoring those nulls out: **0 field-name divergences**, 2 arg names ref-only (`Object.indexMetadatas(filter, paging)`), 11 arg names port-only, 4 input names port-only (`CreateViewInput.isPrivate/isSystemSideEffect/universalIdentifier`, `UpdateViewInput.isPrivate`), 0 real type mismatch. Real shape differences the differ may not catch under its "no introspection at /metadata" assumption are covered by **CC-29** (the (e)-open 10) and **CC-28** (6 spec meta OBJECTs), not by this row | Anchor: `rust/crates/server/src/metadata/api/selection.rs::schema_type_specs()` returns `None` for type names referenced by a field or mutation but not registered; the resolver emits the outer `NON_NULL` wrapper and drops the inner type on the floor. Per-name selection.rs lines for the 43 Mutation nulls are in `cc-23-family-a-null-anchors.txt`; the whole 43-row bucket with `ret_name` and `selection_rs_lines` is in `cc-field-enum-divergences.json → buckets.mutation_null_returns`. **Captures**: `backend/cc-field-shapes-ref.json` (480 entries, 0 nulls), `backend/cc-field-shapes-port.json` (480 entries, 921/2140 null fields), `backend/cc-field-enum-divergences.json`, `backend/cc-field-enum-divergences.md`, `backend/cc-ref-measured-at.json` / `cc-port-measured-at.json` (`referenceMeasuredAt = portMeasuredAt = 2026-12-05T17:55:50Z`). Instrument: `/tmp/cc-ref-halves.py` + `/tmp/cc-port-halves.py` + `/tmp/cc-diff-reframed.py` (curl per type, single-root, 4-level `ofType` walk, `Connection: close`) | **Not a row anyone "closes"** — this is the evidence file that supports closing CC-19, CC-20, CC-21, CC-22, CC-23 and CC-29. MC (meta-converge) does the `schema_type_specs()` work using these lists. |
| CC-28 | OPEN | Six GraphQL spec meta OBJECT types present in the port's aggregate `__schema.types` walk (`__Directive`, `__EnumValue`, `__Field`, `__InputValue`, `__Schema`, `__Type`) return `{"data":{"__type":null}}` on the port's per-type probe. Reference resolves all 6 fully (field lists: `__Directive` 7 fields, `__EnumValue` 4, `__Field` 7, `__InputValue` 6, `__Schema` 6, `__Type` 11). **The differ excludes `__`-prefixed names on both sides** (`rust/tools/api-surface-diff.py:290` `is_meta`, `:295` `strip_meta`), so this class is genuinely outside its coverage — not another CO-3. Not to be confused with the CC-26 closure: `__DirectiveLocation` and `__TypeKind` (the ENUMS) are the spec-meta entries the aggregate name-set already bucketed as family (c); their OBJECT containers are the new gap | Port anchor: `rust/crates/server/src/metadata/api/selection.rs` (aggregate `__schema.types` walk lists the six `__X` names; per-type `__type(name:"__X")` resolver returns null — likely reads only `schema_type_specs()` which is app types, not GraphQL spec meta). **Captures**: `backend/cc-field-shapes-port.json` — six entries each `{present: false, errors: null, kind: null, fields: null, inputFields: null}`; `backend/cc-field-shapes-ref.json` — same six names resolve with full field lists. Instrument pass shares CC-27's timestamps. | meta-converge lane (or an architectural decision recorded here if the intended behavior is aggregate-only) — either register the 6 spec meta OBJECTs so per-type introspection works, or explain in code that the aggregate path is the intended one. If the port deliberately exposes only aggregate `__schema.types` and refuses per-name `__type("__X")`, that is a design decision to file here rather than a bug MC needs to fix |
| CC-29 | CLOSED | **BM12 re-measure on `9307903d` holds the closure: all 10 names answer a non-null live `__type` with the reference's field SET (ordering is CC-30's, not a missing type).** **Family (e) residual 10-name subset** — all 10 are now registered on the port `/metadata` plane after BM8. Live two-sided `__type(name:…)` per name at 19:25Z on the folded tree: `ObjectRecordEvent` present (6 fields), `ObjectRecordEventProperties` (4), `ObjectRecordEventWithQueryIds` (2), `MetadataEvent` (5), `EventLogPageInfo` (2), `EnqueuedJob` (2), `PermissionFlag` (10), `MarketplaceAppRoleObjectPermission` (6), `MarketplaceAppRoleFieldPermission` (5), `UpsertRowLevelPermissionRulesResult` (3). All 10 name+set-equal to the reference. **The `PermissionFlag` rename concern (port previously exposed `RolePermissionFlag` with 3 fields)**: BM8 registered `PermissionFlag` (10 fields) as the reference's name AND keeps `RolePermissionFlag` — the 2 co-exist as different types (this is what the reference does too). **Field-ORDER divergence for 8 of 10** is folded into CC-30, not this row — the type-registration contract that CC-29 asked for is met. **Pre-fold framing** (retained as history): family (e) residual 10-name subset, port declared a containing-type field that should return one of them but did not register the field-type triple or the type entry. The 10: `ObjectRecordEvent`, `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`, `MetadataEvent`, `EventLogPageInfo`, `EnqueuedJob`, `PermissionFlag`, `MarketplaceAppRoleObjectPermission`, `MarketplaceAppRoleFieldPermission`, `UpsertRowLevelPermissionRulesResult`. Pre-fold verification: a per-name `grep -n` over `rust/crates/server/src/metadata/api/selection.rs` for the five names `MetadataEvent` / `ObjectRecordEvent` / `EnqueuedJob` / `PermissionFlag` / `UpsertRowLevelPermissionRulesResult` returned 0 hits | Anchor: `rust/crates/server/src/metadata/api/selection.rs` after BM8 (`git diff --numstat origin/main..HEAD -- …` = `+915 -0`). **Captures**: post-fold `backend/post-fold-bm8/re-measure-2026-12-06.json → per_type`; pre-fold `backend/cc-23-family-e.txt` (83), `backend/cc-23-family-e-residual.md` (10-row table), `backend/cc-field-shapes-port.json` (per-type null proof), `backend/cc-field-shapes-ref.json` | nobody — closure row; field-order work is under CC-30 |
| CC-31 | OPEN | **`/metadata` introspection reports every UNION type with zero members, and two union names appear twice in `__schema{types}`.** Live two-sided on the published tree (port 620-entry list at 01:42:55Z, reference at 01:44:21Z): the port and the reference both declare the same **3** unions (`CommandMenuItemPayload`, `PageLayoutWidgetPosition`, `WidgetConfiguration`), the reference answers `possibleTypes` of **2 / 3 / 29** members and the port answers **0 / 0 / 0** for all three. Two of the three names are additionally listed **twice** in the port's aggregate list — once `kind=UNION`, once `kind=OBJECT` — so the port's list is 620 entries over **618 unique names** while the reference's 730 entries are 730 unique names. The union members are known to the port's validator (`selection.rs` carries pins whose expected messages name `PageLayoutWidgetGridPosition`, `IframeConfiguration`, …) so the model has the members and the introspection output drops them. **Impact on CC-23: the published port figure 620 is a list length, not a name count** — the unique-name figure is 618, and the 114 ref-only set-diff is unaffected (a set-diff ignores duplicates) | `rust/crates/server/src/metadata/api/selection.rs:783` (`PageLayoutWidgetPosition` union entry), `:986` (`WidgetConfiguration` union entry), `:778`/`:780` (the field-type pairs), `:11965` `union_member_types("WidgetConfiguration")` (the members exist in the model), `:2782`/`:2796` (the second, `OBJECT`-kind registration) | meta-converge lane — emit `possibleTypes` from `union_member_types()` in the `__type`/`__schema` answer and stop registering a parallel OBJECT entry for a union name. Prove with a live `__type(name:"WidgetConfiguration"){possibleTypes{name}}` = 29 on both sides and `__schema{types}` list length == unique count |
| CC-32 | CLOSED | **The workflow tier's READ surface is closed two-sided live — and until now the closure existed only in a heading that literally read "a closure, not a row", so no tally could see it and it could regress silently.** Measured with the SAME substring filter on both legs: `workflowRun` core roots reference **14 == port 14, sorted-equal, empty diff both ways**: 3 queries (`workflowRun`, `workflowRuns`, `workflowRunsGroupBy`) and 11 mutations (`create`/`update`/`delete`/`destroy`/`restore` each singular+plural, plus `mergeWorkflowRuns`) — note there is **no** `upsertWorkflowRun` on either side; `WorkflowRunStatusEnum` **7 == 7 in the same order** (`NOT_STARTED RUNNING COMPLETED FAILED ENQUEUED STOPPING STOPPED`). **Two traps recorded so the number is not re-lost:** (1) an earlier read compared a PREFIX `startswith("workflow")` on the reference (3 roots) against a SUBSTRING match on the port (14) and looked like a divergence; (2) a first reading of "no workflowRun roots / no enum" came from a multi-root `__schema`+`__type` query the port parser rejects, not a missing surface — the capture's own `note` field says so. The run-status **enum shape** closes here; the run-status **value of a real run** does not (CC-34). | `mcp-ai/port-core-roots.json` (`captured = 2026-12-05 live port core plane /graphql, nudge_ui_parity, private :3058`; `port_core_workflowRun_roots` n=14, `port_WorkflowRunStatusEnum` n=7) vs `mcp-ai/ref-core-roots.json` (`core_workflowRun_roots_substring` n=14, `core_skill_roots` n=0, `core_mcp_roots` n=0). `workflow/reach-final.json` holds the **prefix**-filtered 3-root subset (`core_workflow_roots = [workflowRun, workflowRuns, workflowRunsGroupBy]`) and is superseded for this closure by the 14-root substring set. Evidence correction against my own earlier text: the port half was first cited from `query/entry/graphql.rs:8105-8112` + pin `:8756-8766`, which sit inside `#[cfg(test)] mod tests` (`graphql.rs:6139`) — replaced by the live capture. | nobody — closure row. The un-observable half is CC-34. |
| CC-33 | CLOSED | **The reach-expansion confirmations are closures, not divergences, and were prose-only too.** `WorkflowActionType` (metadata plane) **23 == 23, same order, set-equal, empty diff both ways**. The enum is **metadata-plane only** — `__type(name:"WorkflowActionType")` on the reference core plane returns null (`reach-final.json` `enum_WorkflowActionType = null`), which is why a core-only probe reads as absence. Metadata skill roots **7 == 7 as a named set** (`skill`, `skills`, `activateSkill`, `createSkill`, `deactivateSkill`, `deleteSkill`, `updateSkill`) and metadata workflow roots **2 == 2** (`gettingStartedWorkflowPreviews`, `prepareGettingStartedWorkflow`), both measured off the two full metadata dumps rather than a hand-listed probe — those dumps also carry **162 query / 299 mutation fields on each side**, so the two halves are the same shape at the same depth. Core agent ORM family **21 == 21 sorted-equal**; core-plane `skill`/`mcp` roots **0 == 0** on both sides. **This row also refutes the "4 trigger kinds" claim with a two-sided capture instead of an inference:** `__type(name:"WorkflowTriggerType")` is null on BOTH sides, and no `SettingsSection` type exists on either metadata plane (the only `Setting*` types are `SettingsMenuItem`, `SettingsMenuItemScope`, `UpdateInboxNotificationSettingsInput`, `UpdateWorkspaceMemberSettingsInput`, `UpsertViewWidgetViewSettingsInput` — identical lists), so the port's `SettingsSection` is a frontend construct with no server counterpart on either side. | `workflow/action-types/WorkflowActionType.{port,ref}.json` (23 each, same order); `workflow/triggers/WorkflowTriggerType.{port,ref}.json` (both `{"data":{"__type":null}}`); `backend/cc-port-schema-metadata.json` and `backend/cc-ref-schema-metadata.json` (605 vs 730 types, 162/299 root fields each); `mcp-ai/{port,ref}-core-roots.json` (agent 21 == 21); `workflow/reach-final.json` | nobody — closure row. Scope note so it is not read wider than measured: the settings leg is closed for the metadata plane on both sides and for the reference core plane (`reach-final.json` `core_has_settings_query=false`, `core_settings_like_roots=[]`, `settings_section_type=null`); the port core plane was not probed for settings roots, so no claim is made about it. |
| CC-34 | CEILING | **Three workflow-tier items cannot be observed without mutating the reference — a property of the harness, not a port gap.** The reference's live root census is **995 roots (core 534 + metadata 461)**, and the roots whose names contain dry/preview/simulate/test/execute are **6**: `executeOneLogicFunction`, `getAiSystemPromptPreview`, `gettingStartedWorkflowPreviews`, `previewMessageCampaignAudience`, `previewMessageCampaignSend`, `sendMessageCampaignTest`. **My earlier prose said that count was 0 — it is 6, and the correction matters: none of the six renders a workflow step's output** (they belong to logic functions, the AI prompt, and message campaigns), and the same six names are present on **both** metadata dumps, so this is not asymmetry between the port and the reference. Blocked: (a) per-step Handlebars/variable resolution (both sides are dotted-path brace resolvers — `template.rs:96` vs twenty-shared `resolveInput` — and a rendered step only exists inside a run), (b) `MCP_TOOL` step execution, (c) the run-status VALUE of an actual run. **What this row waits on is a decision, not lane effort:** either the port publishes a dry-run endpoint whose per-step output is compared against the reference's captured behaviour, or the resolver contract is published as source-derived and labelled as such — never as wire parity. | Proof artifact `workflow/no-dryrun-proof.json` (`captured = 2026-12-05 reference live read-only`, `core_root_count = 534`, `metadata_root_count = 461`, `dry_preview_simulate_test_execute_hits` = the 6 names above, `conclusion = no read-only dry-run/test/execute root exists on either reference plane -> a workflow run outcome cannot be observed without mutating the reference`); the six-name cross-check re-measured off `backend/cc-{port,ref}-schema-metadata.json`; port resolver anchor `rust/crates/server/src/workflow/variable/template.rs:96` (re-anchored 2026-12-06: the row carried `workflow/template.rs`, a path that has never existed — the file is the `variable` submodule, and the capture names it correctly). | product decision (owner: coordinator) — the ceiling lifts only when one of the two paths above is chosen. No lane should fire a reference run to close this: it writes rows to the read-only host. |
| CC-30 | CLOSED | **CLOSED on the `2026-12-06T14:19:44Z` halves: `FO_TALLY pairs_divergent=0 pairs_walked=480`, `FO_FRESHNESS object_equal=246/246 input_equal=216/225 non_alphabetical=0` - main authored the static registry in declaration order (`366d3b73`), so the ordering mechanism this row filed is gone. What survives on the input plane is a MEMBER gap, and that is FO-3/FO-12/FO-13, not an order claim.** **One mechanism, and the scope was 294 type/plane pairs, not 10 names.** The 10-name figure below is what one batch could see because it counted the twelve types BM8 happened to register; the FO family now scores this tier from two fresh tracked halves, and the same mechanism showed on **294 divergent pairs** (190 `OBJECT.fields` of 249 resolvable, 104 `INPUT_OBJECT.inputFields` of 225) before the reorder. See the `census-fo-rows` region at the end of this file. **Field-list ordering divergence on the port `/metadata` plane**. Across the 12 types that BM8 registered (see CC-2, CC-19, CC-20, CC-22), **10 emit fields alphabetically** while the reference emits them in **declaration order**. Only the two 2-field types (`EnqueuedJob`, `EventLogPageInfo`) that happen to be alphabetical in the reference match exactly. The divergence is a single systematic mechanism, but NOT the one first filed: as of `b479fa00` the port does not sort at runtime. `type_fields_answer` emits `fields.to_vec()` — the order the static registry array is WRITTEN in — and the emission path between `fn type_fields_answer` and `fn introspected_type_ref_answer` contains **0** `.sort` calls, while the file's four `.sort*` sites are all suggestion paths (`known_type_names`, `enum_suggestion_from`, `did_you_mean`, `union_fragment_suggestion`). So the alphabetical output is authored in the registry declarations, which changes what a fix has to touch: the emission is not the bug, the arrays are. Both facts are re-measured every batch by `FO_TALLY` (`selection_sort_sites`, `field_path_sort_sites`). The reference (Twenty TS) preserves the class-decorator order. The 10 affected types with their `port → ref` orders: **Webhook** `[applicationId, createdAt, deletedAt, description, id, operations, role, secret, targetUrl, updatedAt]` → ref `[id, targetUrl, operations, description, secret, applicationId, createdAt, updatedAt, deletedAt, role]`. **ObjectRecordEvent** `[action, objectNameSingular, properties, recordId, userId, workspaceMemberId]` → ref `[action, objectNameSingular, recordId, userId, workspaceMemberId, properties]`. **ObjectRecordEventProperties**, **ObjectRecordEventWithQueryIds**, **MetadataEvent**, **PermissionFlag**, **MarketplaceAppRoleObjectPermission**, **MarketplaceAppRoleFieldPermission**, **UpsertRowLevelPermissionRulesResult**, **McpServerTool** `[annotations, description, inputSchema, name]` → ref `[name, description, inputSchema, annotations]`. Field SETS all match — only the ORDER differs. **BM12 re-measure on `9307903d` (port live at 01:42:55Z, reference live at 01:44:21Z)** reproduces all 10 verdicts byte-for-byte, and the two `CLOSED` rows in this family (`EventLogPageInfo` `endCursor, hasNextPage`; `EnqueuedJob` `jobId, sizeBytes`) are closed only because a 2-field alphabetical list happens to equal the declaration order — they are not evidence that declaration order is preserved. Practical impact: introspection-driven codegen (GraphQL Code Generator, Apollo Sandbox, altair schema tree) renders port fields in a different visual order than the reference; any test that pins field order via `__type.fields.map(f => f.name).join(',')` (a common assertion pattern) fails | Anchor: `rust/crates/server/src/metadata/api/selection.rs:13494` (`let mut names: Vec<&'static str> = fields.to_vec();` inside `type_fields_answer`, line 13485) and `:13542` (`input_fields_answer`) — the emission is a verbatim copy of the registry array, so the per-type fix site is the `TYPE_REGISTRY` / `INPUT_TYPES` declaration itself. **Captures**: `field-order/ref-field-order.json` + `field-order/port-field-order.json` (tracked, names-only, both captured 2026-12-06T03:39:17Z); instrument `field-order/emit-field-order-rows.py`, wired as the fourth row-family leg of `rust/tools/measure-batch-ledger.sh`. The older `backend/post-fold-bm8/re-measure-2026-12-06.json` still stands for the 12-name subset | meta-converge lane — re-author the field arrays in declaration order (or stop emitting `fields.to_vec()` for a sorted container) and prove it with the FO leg: `FO_TALLY pairs_divergent` must fall from 294 and `FO-4..FO-9` (the six pinned surfaces) must go CLOSED, with a control on a pre-existing type like `Role` whose reference order is not alphabetical |



## Tier wiring status (prose, not counted rows)

Three of these statements used to be table rows with seven cells, so no tally counted them while the file
still looked like it was making a verdict - and the numbers inside them were the ones pasted at authoring
time, not the ones the legs print (the KS line still said `rows=30` and the PR line `rows=94`). They are
bullets now, one per wired family, and each quotes the markers of a
`ROW_FAMILIES_ONLY=1` run of `bash rust/tools/measure-batch-ledger.sh`, which any reader can reproduce:

- `KS` - the leg runs BEFORE the build (`ROW_FAMILIES_ONLY=1` needs no binary, port or database) and
  `rust/tools/batch/publish.sh` aborts a publish when `KS_LEG_RC` is absent from the measure log.
  Measured: `KS_LEG_RC=0`, `KS_BLOCK_UNCHANGED=1 rows=39`,
  `KS_TALLY rows=39 combos=30 CLOSED=8 OPEN=21 OPEN-DOC=5 OPEN-PORT=1 OPEN-ALT=1 OPEN-SCOPE=1 CEILING=2`.
  Rows `KS-2`..`KS-40`.
- `MO` - same wiring; a transition regression can fail a gate from the next batch onward, and the leg
  still bites (`MO-15`/`MO-17` flipped to CLOSED in a scratch ledger copy print `MO_MOVEMENT
  closed_to_open=2` with `MO_LEG_RC=1`). Measured: `MO_LEG_RC=0`, `MO_BLOCK_UNCHANGED=1 rows=17`,
  `MO_TALLY rows=17 CLOSED=2 OPEN=7 OPEN-VIS=5 OPEN-COUNT=1 CEILING=2 pairs=2 surfaces_ref=6
  surfaces_port=7 shared=6`, `MO_XCHECK tracked_table=AGREES`. Rows `MO-2`..`MO-18`.
- `PR` - the scoring half landed earlier; the region is written only by the in-window `--live` pass, so an
  offline run judges without rewriting it (`PR_BLOCK_WRITE_DEFERRED=1`). Measured: `PR_LEG_RC=0`,
  `PR_TALLY rows=114 CLOSED=47 OPEN=29 OPEN-PLANE=3 CEILING=35 leg_files=8 live=0`, and the offline
  judgement prints `PR_MOVEMENT closed_to_ceiling=31` - thirty-one rows the published region scores CLOSED
  are CEILING to a run with no booted port, which is the reason this leg never writes its region offline.
  The tier stays a CEILING on the reference half: scoring enforcement on `twenty_ref` needs a permission
  WRITE and the reference is read-only by rule. Rows `PR-2`..`PR-116` printed as 114: `PR-85` is the
  `live|rls-behaviour` claim, which only the in-window `--live` pass emits, so an offline region holds the id in
  its map (`permissions/permission-row-ids.json` keys 115 claims, numbers 2..116 with none reused) and prints no
  row for it.
- `FO` - the field-ORDER tier, scored from the tracked shape pair, no server. Measured on the
  `2026-12-06T14:19:44Z`/`14:19:47Z` two-sided halves (`FO_MOVEMENT` all-zero, `FO_XCHECK
  shared=480 ref_only=0 port_only=0 window_delta_s=3`): `FO_LEG_RC=0`,
  `FO_TALLY rows=17 CLOSED=13 OPEN=4 CEILING=0 pairs_divergent=0 pairs_walked=480 member_set_diffs=2
  non_alphabetical=0 selection_sort_sites=13 field_path_sort_sites=0`,
  and `FO_XCHECK ... anchors_missing=(none)` - the emitter resolves its `selection.rs` line numbers from the tree
  on every run, so a re-worded emission path prints a missing anchor instead of publishing a rotted number.
- `UI` - three tracked DOM/geometry runs, not a live boot. Measured on 2026-12-06 with the re-pointed checker:
  `UI_LEG_RC=0`, `UI_TALLY rows=22 CLOSED=7 OPEN=2 OPEN-SCOPE=5 OPEN-CAP=1 OPEN-DOM=1 OPEN-EVIDENCE=1 CEILING=5
  scenarios=5 runs=2`, `UI_MOVEMENT closed_to_open=0 open_to_closed=1 untracked_new=3 tracked_absent=0
  closed_to_ceiling=0`. Four `node-scope` CEILINGs became CLOSED on a measured head/body split and `UI-19`
  (stability) became CLOSED on the capture-mode proof, so the tier is no longer mostly undecided: 5 ceilings of 22
  are the restated scenario, the mispaired selector, and the two attribute-slot legs, plus `/objects/people` which
  cannot be probed without writing auth rows on the read-only reference. PREDICTED, not measured: the next batch
  prints `UI_BLOCK_UNCHANGED=0 rows=22` because this region changed; if it prints `rows=19` the batch is running an
  older emitter than the one in this fold.
- `DB` - the backend plane (schema, introspection type lists). Measured: `DB_LEG_RC=0`, `DB_BLOCK_UNCHANGED=1
  rows=24`, `DB_TALLY rows=24 CLOSED=11 OPEN=10 OPEN-SCOPE=2 CEILING=1 shared_types=480 unresolved_types=200
  ref_only_types=129`, `DB_XCHECK type_list_port=603 union_port=620 ws_rows=41 core_rows=84`.
- `WF` - the workflow engine's schema tier. Measured: `WF_LEG_RC=0`, `WF_BLOCK_UNCHANGED=1 rows=18`,
  `WF_TALLY rows=18 CLOSED=8 OPEN=4 OPEN-SCOPE=2 CEILING=4 action_types=23 aggregate_enum_labels=0/110
  ref=112/112`.
- `AI` - the MCP/AI surface. Measured: `AI_LEG_RC=0`, `AI_BLOCK_UNCHANGED=1 rows=11`, `AI_TALLY rows=11
  CLOSED=3 OPEN=6 OPEN-SCOPE=0 CEILING=2 probed_types=13 port_missing=1 fields=13/13 resolved_port=0
  resolved_ref=13`, `AI_XCHECK port_locations=2 ref_locations=5 ... core_mcp=0/0 meta_mcp=6`.
- `AB` - the app-behavior pages/routes tier. Measured: `AB_LEG_RC=0`, `AB_BLOCK_UNCHANGED=1 rows=21`,
  `AB_TALLY rows=21 CLOSED=2 OPEN=7 OPEN-SCOPE=8 CEILING=4 scenarios=6 zero_shared_pairs=2 routes_port=23
  routes_ref=6 routes_both=3`.
- `CC` - the census findings themselves, and the only family that JUDGES without writing a region
  (`CC_BLOCK_VERIFY_ONLY=1`): its rows stay in the narrative tables above because splicing them out of their own
  prose is the damage `f79d6ef4` undid. What the leg asserts is that a published row still cites something that
  exists: a backticked `rust/...` path must be in the tree, and a `file:line` anchor must land on a real,
  non-blank line. A CLOSED row that loses its citation measures `OPEN-EVIDENCE` and returns rc 1. Measured on the
  merged tree: `CC_LEG_RC=0`, `CC_TALLY rows=35 CLOSED=14 OPEN=15 CEILING=6 anchors_checked=80 dead=0
  narrative_rows_no_artifact=7`, `CC_XCHECK ids_published_by_family_legs=300 ids_cited=20 ids_unresolved=2
  (FU-7 FU-9)` - those two are front-ui rows whose state cells are prose (`OPEN (narrowed to 2 nodes)`), so no
  strict counter anywhere can resolve them; that is their file's defect, recorded here, not a dead citation.
  `CC_SELFCONTRADICTION=5` is report-only by design: a closed parent legitimately names its own open split halves
  (CC-5 -> FU-15/FU-16/FU-23, CC-8 -> FU-17). The leg was written the day it caught its first instance: CC-34
  cited `rust/crates/server/src/workflow/template.rs:96`, a path that has never existed - the resolver is
  `workflow/variable/template.rs`, which the tracked `workflow/handlebars/port-source.json` names correctly - and
  every existing leg stayed green on it. Re-anchored in this batch. Proof the rc is reachable, three cases on a
  scratch copy (`--ledger`): path removed -> `CC_MOVEMENT closed_to_open=1`, `CC_LEG_RC=1`; anchor pushed past EOF
  -> `closed_to_open=1`, `CC_LEG_RC=1`; untouched control -> `CC_LEG_RC=0` with `dead=0`.

All ten legs on this tree: `ROW_FAMILY_LEGS=10 ROW_FAMILY_REGRESSION=0 ROW_FAMILY_UNJUDGED=0`, and the in-window
PR pass against a booted port (`ROW_FAMILIES_LIVE_ORIGIN=http://127.0.0.1:3079`) prints `PR_LIVE_LEG_RC=0`,
`PR_LIVE origin=http://127.0.0.1:3079 answered=yes mutation_fields=299 query_fields=162 reason=ok`,
`PR_BLOCK_UNCHANGED=1 rows=114` and `PR_MOVEMENT closed_to_ceiling=0` - the offline reading's 31 downgrades are all
answered CLOSED by the live pass, which is why `PR-2`/`PR-4`/`PR-8`/`PR-10`/`PR-12`/`PR-14`/`PR-24`/`PR-26` stay
OPEN on a measurement rather than on a memory: the live tally is `CLOSED=78 OPEN=29 OPEN-PLANE=3 CEILING=4`, and
none of the eight closes until the port's `recordPermissions` resolver stops answering one empty list
(`PR-MERGE-GATE`, server half owned by meta-converge).


Coordinator filed this tier at `766244e0` (inside the `coordinator-rows` block of
`rust/UI_PARITY.md`) — 0 rows across every `BEGIN GENERATED`/`END GENERATED` region
mention a hotkey or shortcut. The tier survives in prose + 5-day stale captures
(`rust/parity/ui/hotkey-capture-{port,reference}-2026-12-01.json`,
`hotkey-parity-table-2026-11-30.md`). The evidence for this block lives in
`hotkeys/` (`README.md`, `ref-hotkey-registry-2026-12-06.json`,
`enum-ref-hotkeys.py`). Method + full combo list are in that README; this section
files the divergences as scored rows.

Reference-side enumeration: 31 unique combos registered across 99 sites in the
shipped bundle (`/assets/index-D_gRoLXE.js`, `TabListHeight-CV3HImi6.js`,
`useCombinedFindManyRecords-BcNPx0MU.js`, `SidePanelOptionsDropdown-IHXc_1jf.js`,
`Dropdown-DcLRluPS.js`, `DropdownMenuInnerSelect-DNWoa6bM.js`,
`FormRichTextFieldInput-DWzT56rJ.js`, `SettingsTextInput-BFUd0Mml.js`,
`DialogInstance-BYLFSVA3.js`, `useRegisterInputEvents-zXymIwDN.js`,
`setNestedValue-Bie6abv0.js`). Reference has a shortcut dialog rendered from
three arrays in `index-D_gRoLXE.js`: `Lte` (2 rows: `Mod+K`, `Shift+F`),
`kte` (4 rows: `esc`, `⌫`, `↑`/`↓`, `↵`), `Mte` (3 rows: `→`, `←`, `esc`) — 9
rows / 3 groups.

Port-side inventory (from source, no build): `SHORTCUT_GROUPS` at
`hotkeys.rs:199-218` renders 8 rows / 3 groups (Table: `↓/j`, `↑/k`, `x`, `⌘A`,
`esc` — Side Panel: `esc` — General: `⌘K`, `⇧/`). Eight `HotkeySpec::parse`
call sites at `record_index.rs:3617` + `:3699-3705` and `record_views.rs:1036-1039`
install the actual handlers. One hand-rolled keydown listener at
`command_menu.rs:711` (`(meta||ctrl) && 'k'`) exists OUTSIDE the parser. An
`aria-keyshortcuts` attribute on the kanban card at `record_views.rs:1309` lists
`Space Enter Escape ArrowLeft ArrowRight ArrowUp ArrowDown x shift+x ctrl+a meta+a`.

### KS-1 row family proposal (design history, not counted rows)

*Superseded by the generated family further down: `emit-hotkey-rows.py` scores this tier as `KS-2`..`KS-40`, so this heading is design history. The shipped shape differs from the proposal in one way worth naming — its rows key on **combos**, not on actions, because the reference registers combos (`ref-hotkey-registry-2026-12-06.json`: 31 unique combos across 99 registration sites) and an action-keyed row could never compare against it.*

**Shape** — one generated row per action, keyed `hotkey-<action-slug>`, columns
`(action, port_combos, ref_combos, port_dom_delta, ref_dom_delta, verdict)`. A
row is GREEN iff `port_dom_delta == ref_dom_delta` on a shared combo, or the
action is intentionally absent on one side with the reason recorded here. A
regression (port stops opening the command menu on `Cmd+K`, or a `HotkeySpec`
parse typo) makes the delta string differ and the row goes red — same shape as
the DT-style counting rules.

**Instrument location** — sibling script `rust/tools/hotkey-surface-diff.py`.
Reads two sides:
- **Reference**: fetches the shell HTML from `twenty-ref:3001`, extracts
  `/assets/*.js`, runs the enum-ref-hotkeys.py pass (bundled as a
  subprocess/helper), and reports the 31-combo list per chunk.
- **Port**: parses `rust/crates/front-app/src/hotkeys.rs::SHORTCUT_GROUPS`
  (help-modal rows), `HotkeySpec::parse("…")` call sites under
  `rust/crates/front-app/src/**.rs`, the raw keydown handler at
  `command_menu.rs:711`, and every `attr:aria-keyshortcuts="…"` in the port
  source. This is a static read; no build required.

**DOM/state delta** — an accompanying browser leg re-runs the existing
`rust/tools/hotkey-capture.mjs` with a steps file so each combo records
`(focusedRowIndex, checked, pageChecked, dialogOpened, commandMenuOpen,
sidePanelOpen, url)` before and after the key press. The instrument fails the
row if either side's delta is missing on a shared combo.

**Splice site** — a `BEGIN GENERATED hotkey-surface-diff` / `END GENERATED
hotkey-surface-diff` marker pair inside `rust/UI_PARITY.md`, adjacent to the
existing api-surface-diff block. Batch orchestration (`rust/tools/batch/fold.sh`)
splices both, so a fold that regresses a hotkey fails on the same marker
contract the API ledger already enforces.

**Owner** — a future batch. The census lane produces the enumeration and the
diff; the instrument itself is a `rust/tools/**` change and belongs to whichever
lane is next assigned the batch harness (`auth` or `front-ui`, both of which own
files this pass cites).

### KS-1 census findings (history, not counted rows)

Demoted 2026-12-06: `hotkeys/emit-hotkey-rows.py` now scores this tier, so the region between
`<!-- BEGIN census-ks-rows -->` and its END marker is the counted statement of these findings. The
text below is kept because it records *how* each was measured (chunk names, grep results, byte
lengths) - evidence a generated row cell cannot hold. Each entry names the scored row(s) that now
carry it; `(unscored)` would mean the instrument cannot reach the claim, and after the wiring pass no
entry below reads that way.

- `KS-1a` (census state at capture time: OPEN; scored by KS-33, KS-40)
  - claim: The reference's shortcut dialog renders 3 groups / 9 rows with hashed Lingui ids (`d8DZWS`, `yYix7P`, `Jl31c+`, `Zbxovm`, `/QJE1J`, `+ZIxiw`, `Ubl2by`, `iSLA/r`, `FBIuPX`, headings `Weq9zb`, `uVg8dY`, `4hJhzz`). The `en-US-BoHqetsm.js` chunk is a date locale only (5 769 bytes) so the shipped bundle does NOT inline the English text — the ids resolve at runtime through a catalog fetch. **This census has the row shape and the key glyphs but not the semantic labels.** The port's help modal renders the SAME shape (3 groups) but a different row count (8 vs 9) and different groups (`Table`, `Side Panel`, `General` vs the reference's hashed ids)
  - anchor: Reference `chunks/index-D_gRoLXE.js` `Lte`/`kte`/`Mte` arrays (byte-quoted in `hotkeys/README.md`). Port `hotkeys.rs:199-218` (`SHORTCUT_GROUPS: [ShortcutGroup; 3]`). **Captures**: `hotkeys/ref-hotkey-registry-2026-12-06.json` (31 combos, 99 sites), `hotkeys/README.md` (extraction method + array tables)
  - who can close it: front-ui lane — the instrument that closes this needs a browser leg that opens the dialog on the reference (`pressKey("?", {shift:true})` against the reference) and reads the visible DOM (`aria-label` + text per row). Once captured, add those labels as the pin values in `hotkeys.rs` so the port help modal matches the reference's user-visible strings
- `KS-1b` (census state at capture time: OPEN; scored by KS-32)
  - claim: The reference dialog's `Lte` group renders `Shift+F` (row `{label:{id:"yYix7P"},shortcuts:[["⇧",me("F")]]}`) — but the bundle's `keys:[…]` enumeration across all 966 chunks contains NO `Shift+f` combo. Either (i) the row is a display for a handler registered outside a `keys:[…]` object (e.g. a string-literal `useHotkeys("shift+f", …)`), (ii) the display is aspirational, or (iii) my regex missed a variant form. Not closeable from static grep alone
  - anchor: Reference `chunks/index-D_gRoLXE.js` (`Lte` array). Enumeration script `hotkeys/enum-ref-hotkeys.py`. Registry `hotkeys/ref-hotkey-registry-2026-12-06.json` (31 combos, none is `Shift+f`)
  - who can close it: front-ui lane — a browser leg on the reference: press Shift+F on `/objects/people` and record whether anything changes (Ask AI page, filter panel, etc.). If nothing fires, that is a reference bug and this row is CLOSED as reference-internal
- `KS-1c` (census state at capture time: OPEN; scored by KS-5, KS-6, KS-34 (no combo row for: space - a key the port never binds is not a row key))
  - claim: The port's kanban card declares `attr:aria-keyshortcuts="Space Enter Escape ArrowLeft ArrowRight ArrowUp ArrowDown x shift+x ctrl+a meta+a"` at `record_views.rs:1309`, but the port installs NO handler for `Space`, `ArrowLeft`, `ArrowRight` on the board — `HotkeySpec::parse` call sites cover only `x`, `shift+x`, `ctrl+a/meta+a`, `Escape`, `ArrowUp/k`, `ArrowDown/j`, `ctrl+Enter/meta+Enter` (`record_index.rs:3699-3705`, `record_views.rs:1036-1039`). Pressing Space on a focused board card does nothing. Reference: `Space` is not in the reference bundle registry either — so this is a PORT-ONLY aria mismatch (the attribute promises keys the app does not honour)
  - anchor: `rust/crates/front-app/src/record_views.rs:1309` (aria attribute) vs `:1036-1039` (installed handlers). Registry `hotkeys/ref-hotkey-registry-2026-12-06.json` (no `Space`, `ArrowLeft`, `ArrowRight` on the reference board either — reference has these in `useCombinedFindManyRecords-BcNPx0MU.js` for the TABLE, not the KANBAN)
  - who can close it: front-ui lane — either drop the uninstalled tokens from `aria-keyshortcuts` or wire them. An instrument that pins the attribute content against the `HotkeySpec::parse` set per component catches the class
- `KS-1d` (census state at capture time: OPEN; scored by KS-26, KS-19, KS-25, KS-35)
  - claim: The port help modal lists "Keyboard shortcuts `⇧/`" (`hotkeys.rs:216`) and installs `HotkeySpec::parse("shift+?, shift+/")` at `record_index.rs:3617` — but the reference dialog's group heading `Weq9zb` (with rows `Mod+K`, `Shift+F`) has NO shortcut row for opening the dialog itself. The reference registers `["shift+?","meta+?"]` (from `chunks/index-D_gRoLXE.js`, `qte=()=>{const{toggleKeyboardShortcutMenu:e}=MI(),{closeSidePanelMenu:t}=tt();return xo({keys:["shift+?","meta+?"],callback:()=>{t(),e()…`), which is **shift+? OR meta+?**, not shift+? OR shift+/**. Two different combos on either side of the same action. The port also calls the same action with `shift+/` — reference has NO `shift+/` handler
  - anchor: Port `hotkeys.rs:216` (help modal), `record_index.rs:3617` (installed combo). Reference `chunks/index-D_gRoLXE.js` `qte=…xo({keys:["shift+?","meta+?"]…`. Registry `hotkeys/ref-hotkey-registry-2026-12-06.json` shows `Shift+?` and `Meta+?` in the unique combos but no `Shift+/`
  - who can close it: front-ui lane — either drop `shift+/` from the port parser (and the help modal) or add `meta+?`. The reference's help-open combo is `Shift+?` or `Meta+?`; the port's is `Shift+?` or `Shift+/` — different alternates
- `KS-1e` (census state at capture time: OPEN; scored by KS-9, KS-20, KS-33)
  - claim: The port help modal lists "Select all `⌘A`" (`hotkeys.rs:206`) as the only alternate, but the parser accepts `HotkeySpec::parse("ctrl+a, meta+a")` at `record_index.rs:3701` — so `Ctrl+A` works but the modal does NOT list it. The reference dialog `Lte`/`kte`/`Mte` rows do not include a Select-all row at all; the reference registers `Ctrl+a` AND `Meta+a` in `useCombinedFindManyRecords-BcNPx0MU.js`. So the port modal UNDER-reports what it installs, and the reference dialog does not surface this action
  - anchor: Port `hotkeys.rs:206` (label), `record_index.rs:3701` (parser). Reference `useCombinedFindManyRecords-BcNPx0MU.js` (`keys:[["ctrl+a","meta+a"]]` per registry)
  - who can close it: front-ui lane — either widen the label to `⌘/Ctrl+A` or drop one handler. A `hotkey-<action>` row keyed to "Select all" with `port_combos=["cmd+A"]` `ref_combos=["Ctrl+A","Meta+A"]` `port_dom_delta=checked=0→n` `ref_dom_delta=checked=0→n` catches both the label gap and the missing alternate
- `KS-1f` (census state at capture time: OPEN; scored by KS-5, KS-6)
  - claim: The reference dialog's `Mte` group has an `→` row (label id `Ubl2by`) and a `←` row (label id `iSLA/r`) — arrow-key navigation that opens/closes the side panel. Registry: `ArrowLeft` is in `TabListHeight-CV3HImi6.js` + `useCombinedFindManyRecords-BcNPx0MU.js`; `ArrowRight` in the same two chunks. Port has NO `HotkeySpec::parse` for `ArrowLeft` or `ArrowRight` (only `ArrowUp`/`ArrowDown` at `record_index.rs:3703-3704`), so pressing Left/Right on a focused row does not touch the side panel
  - anchor: Port `record_index.rs:3703-3704` (up/down installed, no left/right). Reference registry (both `ArrowLeft` and `ArrowRight` present)
  - who can close it: front-ui lane — decide whether the reference's Left/Right opens/closes the side panel on the port too (would need `HotkeySpec::parse("ArrowRight")` on row focus + `HotkeySpec::parse("ArrowLeft")` on open panel). Row: `hotkey-side-panel-open-arrow-right` and `hotkey-side-panel-close-arrow-left`
- `KS-1g` (census state at capture time: OPEN; scored by KS-13, KS-24)
  - claim: Reference registers `Ctrl+o` / `Meta+o` in `SidePanelOptionsDropdown-IHXc_1jf.js` (opens the side panel options dropdown). Port has NO handler for `ctrl+o` or `meta+o` anywhere in `front-app/src/**` (verified by grep: `grep -rnE 'ctrl\+o|meta\+o|cmd\+o' rust/crates/front-app/src/` returns 0 hits)
  - anchor: Reference `chunks/SidePanelOptionsDropdown-IHXc_1jf.js` (`keys:["ctrl+o","meta+o"]`); port inventory from grep of `rust/crates/front-app/src/**` (0 matches). Registry `hotkeys/ref-hotkey-registry-2026-12-06.json` (`Ctrl+o`, `Meta+o` entries)
  - who can close it: front-ui lane — either install the combo on the port's side-panel options trigger, or record that this is an intentional port-side UI divergence
- `KS-1h` (census state at capture time: OPEN; scored by KS-11, KS-22)
  - claim: Reference registers `Ctrl+j` / `Meta+j` in `chunks/index-D_gRoLXE.js`. Port has NO handler (grep: `grep -rnE 'ctrl\+j|meta\+j' rust/crates/front-app/src/` → 0 hits in `HotkeySpec::parse` sites)
  - anchor: Reference `chunks/index-D_gRoLXE.js` (`Ctrl+j`, `Meta+j` in registry)
  - who can close it: front-ui lane — determine what Ctrl+J opens in the reference (likely Tasks or a jump-to view) via a browser leg, then install or file the divergence
- `KS-1i` (census state at capture time: OPEN; scored by KS-8, KS-14)
  - claim: Reference registers `Backspace` and `Delete` in `useCombinedFindManyRecords-BcNPx0MU.js` (row delete action). Port has neither combo. Reference dialog `kte` group also lists `⌫` as a visible row
  - anchor: Reference `chunks/useCombinedFindManyRecords-BcNPx0MU.js`; port inventory (no `HotkeySpec::parse("Backspace")` or `Delete` anywhere in `front-app/src/`)
  - who can close it: front-ui lane — install a delete handler for a focused row, or record the intentional absence (deletion in the port may live behind a context menu)
- `KS-1j` (census state at capture time: OPEN; scored by KS-2, KS-3, KS-36)
  - claim: Reference registers `/` and `@` in `chunks/index-D_gRoLXE.js` (`/` = global search focus? `@` = mentions?). Port has neither combo in `HotkeySpec::parse`, but the port's help modal lists `⇧/` (KS-1d covers the combo mismatch). Reference dialog shows neither combo in the visible `Lte`/`kte`/`Mte` rows — they are wired but not documented in the dialog. That asymmetry (bundle-registered but not shown) is itself a divergence shape the port should not replicate blindly
  - anchor: Reference `chunks/index-D_gRoLXE.js` (`/`, `@`); port inventory
  - who can close it: front-ui lane — browser leg on the reference pressing `/` on `/objects/people` (does focus move to a search input? does a menu open?), then decide whether the port needs the same wiring. If the reference has these but hides them from the dialog, the port should too (parity of what is SHOWN, not what is registered)
- `KS-1k` (census state at capture time: OPEN; scored by KS-30, KS-28)
  - claim: Reference registers `Tab` / `Shift+Tab` in `useRegisterInputEvents-zXymIwDN.js` and `tab`/`Shift+tab` (lowercase variants) in `TabListHeight-CV3HImi6.js` + `useCombinedFindManyRecords-BcNPx0MU.js`. The port uses the browser-native Tab/Shift+Tab through DOM focus order and never installs a `HotkeySpec::parse("Tab")` handler — so pressing Tab on a focused row does not move row selection (only DOM focus). Reference's `keys:["tab","Shift+tab"]` on the record table implies row-level Tab navigation. This is a semantic difference (DOM focus vs row selection) that only a browser capture exposes — the port's row focus tracking uses `focusedRowIndex` state, not `document.activeElement`
  - anchor: Reference `chunks/TabListHeight-CV3HImi6.js`, `useCombinedFindManyRecords-BcNPx0MU.js`, `useRegisterInputEvents-zXymIwDN.js`; port `record_index.rs` (state model, no Tab parse)
  - who can close it: front-ui lane — decide whether Tab/Shift+Tab should move `focusedRowIndex` (and how that interacts with keyboard-only navigation into the next field cell). Row `hotkey-tab-move-focus` with `port_dom_delta=document.activeElement moves, focusedRowIndex stays -1` vs `ref_dom_delta=focusedRowIndex: -1 → 1` (verify)
- `KS-1l` (census state at capture time: OPEN; scored by KS-37)
  - claim: The port help modal lists "Open command menu `⌘K`" (`hotkeys.rs:216`) and installs it at `command_menu.rs:711` via a RAW `addEventListener("keydown", …)` outside the `HotkeySpec` parser. Two consequences: (i) the shortcut handler is invisible to a `hotkey-<action>` instrument that only greps `HotkeySpec::parse`; (ii) the reference registers `Ctrl+k`/`Meta+k` via `useGlobalHotkeys` (`chunks/index-D_gRoLXE.js`) — same combo, different wiring. A scored instrument that reads BOTH sources is required, otherwise the row silently drops
  - anchor: Port `command_menu.rs:711` (raw handler). Reference `chunks/index-D_gRoLXE.js` (`Ctrl+k`, `Meta+k` in registry)
  - who can close it: whoever builds the `hotkey-surface-diff` instrument — it MUST parse both `HotkeySpec::parse(…)` AND raw `addEventListener("keydown", …)` bodies AND `aria-keyshortcuts` attributes for the port side, otherwise (c) and (d) of this census's inventory stay invisible to the batch gate


## BM8 post-fold measurement pass (2026-12-06, this session — coordinator directive at ~19:15Z)

Coordinator folded the meta-converge cluster into the local main tree at `8ff7a39a` (unpushed;
the leg is red on one auth-carrier pin, so nothing published). Measured on that tree:
`git diff --numstat origin/main..HEAD -- rust/crates/server/src/metadata/api/selection.rs`
= `+915 -0`, and 12 names now have declarations and real usage in `selection.rs`. The directive
was explicit: "a declaration on disk is not a registered schema type; the live `__type` answer is
the contract" and "Where the port answers a type but with a different field set, that is a NEW open
row with the field diff, not a closure". So this pass measures each of the 12 live two-sided.

### Method

1. Waited for `pgrep -f 'test-workspac[e].sh'` to be empty (the BM8 harness leg ended at
   `19:16:07+07 = 12:16:07Z`; the ledger was red on one auth-carrier pin per coordinator, so no
   publish happened and no push followed — that leg is dead now, no harness running as of 19:17Z
   when I began).
2. Built `nudge-server` at `-j 1` into `CARGO_TARGET_DIR=/tmp/nudge-target-coverage-census`
   (`Finished dev profile target(s) in 1m 07s`, 19:24:23Z). Never touched `rust/target`.
3. Booted the port on my assigned `NODE_PORT=3079` against `nudge_ui_parity` (`PG_DATABASE_URL
   = postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity`). `APP_SECRET` came from
   `/tmp/acs-lane.env` (the `pg-shared.sh::nudge_app_secret_env` helper locates the file whose
   APP_SECRET's sha256 prefix `c4bba86f` matches `nudge_ui_parity.core.signingKey` active
   envelope). `/tmp/nudge-server-ui-parity.env`'s `lane-secret-auth-legs` is stale for this DB —
   sign-in returns `INTERNAL_SERVER_ERROR: no encryption key matches the envelope key id`.
4. Signed in through the port's own `/metadata` (per `rust/tools/auth-e2e.sh::meta_post`) with
   the tracked parity fixture creds (`paris@acme.localhost` / `Password123!`) →
   `signIn{...availableWorkspacesForSignIn[0].loginToken}` → `getAuthTokensFromLoginToken(loginToken,
   origin: "http://localhost:3079")` → bearer token (len 427).
5. Read the reference's own bearer at `/tmp/ref-token-creds.json` (coordinator minted at 19:11Z,
   valid to ~19:41Z — read only, did NOT mint over per directive).
6. For each of the 12 names, issued ONE `__type(name:"X"){name kind fields(includeDeprecated:true)
   {name}}` per side (port's `/metadata` rejects multi-root per memory rule), compared name+set+order.
7. Also re-counted CC-23 with fresh single-root `__schema{types{name}}` on BOTH sides at 19:25Z
   (reference still alive on the same bearer, port live on my server), so the "before/after" is
   two runs (the tracked `cc-23-port-types-kinds.json` from ~17:xxZ pre-fold + my fresh
   `re-measure-2026-12-06.json → summary` at 19:25Z post-fold), not arithmetic.

### Per-type live verdicts (all 12)

| type | ref fields | port fields | verdict |
| --- | --- | --- | --- |
| Webhook | 10 | 10 | ORDER-DIVERGENT (port = alphabetical) |
| ObjectRecordEvent | 6 | 6 | ORDER-DIVERGENT |
| ObjectRecordEventProperties | 4 | 4 | ORDER-DIVERGENT |
| ObjectRecordEventWithQueryIds | 2 | 2 | ORDER-DIVERGENT |
| MetadataEvent | 5 | 5 | ORDER-DIVERGENT |
| EventLogPageInfo | 2 | 2 | **CLOSED measured-equal** (both `endCursor, hasNextPage`) |
| EnqueuedJob | 2 | 2 | **CLOSED measured-equal** (both `jobId, sizeBytes`) |
| PermissionFlag | 10 | 10 | ORDER-DIVERGENT |
| MarketplaceAppRoleObjectPermission | 6 | 6 | ORDER-DIVERGENT |
| MarketplaceAppRoleFieldPermission | 5 | 5 | ORDER-DIVERGENT |
| UpsertRowLevelPermissionRulesResult | 3 | 3 | ORDER-DIVERGENT |
| McpServerTool | 4 | 4 | ORDER-DIVERGENT |

**All 12 names present. 0 absent. 2 fully match. 10 order-divergent with identical field SETS.**

The order-divergent pattern: **port = alphabetical, reference = declaration order**. Verified
for each of the 10 (see `re-measure-2026-12-06.json → per_type[*].port.fields == sorted(…)` —
10/10 True). The 2 types that DO match (`EventLogPageInfo` `endCursor < hasNextPage`;
`EnqueuedJob` `jobId < sizeBytes`) are the ones where the reference's own declaration order
coincides with alphabetical. This is a single systematic mechanism in
`metadata/api/selection.rs::schema_type_specs()` — not per-type bugs — filed as **CC-30**.

### CC-23 fresh recount (two runs)

| run | timestamp | ref count | port count | ref-only | port-only |
| --- | --- | --- | --- | --- | --- |
| pre-fold (tracked artifact, this lane's earlier session) | ~2026-12-05T17:xxZ | 730 | **605** | 129 | 2 (`Timestamp`, `Void`) |
| post-fold (this pass, live) | 2026-12-06T19:25Z | 730 | **615** | **117** | 2 (`Timestamp`, `Void`) |

Delta: port +10 (605→615); ref-only −12 (129→117); all 12 delta entries are the CC-19..CC-22 +
CC-2 (`McpServerTool`) cluster now registered on the port. The two 605 vs "603" in the ledger
prose was pre-existing stale arithmetic — my tracked artifact's `data.__schema.types` list
recomputes to 605 on the same bytes; the ledger's 603 line is now corrected here.

### Ledger edits this pass

- CC-2 → `ORDER-DIVERGENT → see BM8 post-fold pass`.
- CC-19 → `ORDER-DIVERGENT → see BM8 post-fold pass`.
- CC-20 → `SPLIT (1 CLOSED + 4 ORDER-DIVERGENT) → see BM8 post-fold pass` (`EventLogPageInfo`
  fully matches; the other 4 event payload types are order-divergent).
- CC-21 → `CLOSED measured-equal → see BM8 post-fold pass`.
- CC-22 → `ORDER-DIVERGENT (all 4) → see BM8 post-fold pass`.
- CC-23 → `OPEN-EVIDENCE → SPLIT → REDUCED after BM8 fold`: ref-only 129 → 117; the pre-fold
  "603" is corrected to the tracked artifact's actual 605 in this row's prose.
- CC-29 → `CLOSED by BM8` (all 10 e-open names now registered; the field-order residual is
  lifted into CC-30, not held here).
- **CC-30 (new)** → systematic field-list ordering divergence on 10 of 12 BM8-registered types
  (alphabetical vs declaration). Superseded on 2026-12-06: the `14:19:44Z` halves read
  `pairs_divergent=0 pairs_walked=480` because `366d3b73` authored the registry in declaration order, so
  the row now reads CLOSED and the figure above is what BM8 measured, not what the tier measures.

### Counts the coordinator asked for

- **How many of CC-19..CC-22 are closed**: 2 (`EnqueuedJob` fully; `EventLogPageInfo` fully).
  The remaining 9 event/payload/permission types + CC-19's `Webhook` + CC-2's `McpServerTool`
  = **10 are present with correct field SETS but ORDER-DIVERGENT**.
- **How many became field-level rows**: 1 systematic row (CC-30) covering all 10, since they
  share one mechanism in `schema_type_specs()` — not 10 individual rows.
- **New ref-only type count**: **117** (measured fresh, down from the pre-fold artifact's 129).

### Artifacts

- `backend/post-fold-bm8/re-measure-2026-12-06.json` — full per-type dump (12 entries +
  summary with fresh counts).
- `backend/post-fold-bm8/ref-typenames-fresh.txt` — the 730-name reference list from the same
  live bearer query.
- `backend/post-fold-bm8/ref-mcp-shape.json` — the `McpServerTool` reference `__type` capture
  (this name is NOT in the saved `rust/parity/metadata-missing-types/ref-type-shapes.json`
  seed set, so it was probed live against the running reference).
- `backend/post-fold-bm8/re-measure.py` — the instrument (batches 12 single-root `__type` +
  two aggregate `__schema{types{name}}`).
- `backend/post-fold-bm8/boot-and-login.sh` — the sign-in / token flow used to authenticate
  against the port's `/metadata`.

### Sanity checks

- **The reference bearer was still alive at 19:25Z** (19:11 mint, 29.9-min TTL, expiry ~19:41Z):
  the 730-name count matches the tracked `cc-23-ref-types-kinds.json` byte-for-byte, and the
  live 12-type field-shape answers match the same file's `data.__type.fields[].name` list
  (verified: `EventLogPageInfo` `endCursor, hasNextPage` on both runs; `EnqueuedJob` `jobId,
  sizeBytes` on both runs). The reference side is trustworthy.
- **The port's server is mine**: `NODE_PORT=3079`, PID captured in
  `/tmp/cc-hk/boot-022431.log` (killed after measurement; not shared with any lane's port).
- **No `.rs` edit was made this pass** — this is a pure measurement pass on the folded tree.
- **`git worktree` isolation respected** — this session's writes are inside
  `.worktrees/coverage-census/rust/parity/coverage-census-2026-12-05/` only.


---

## BM12 post-fold re-measure (two-sided live, tree `9307903d` = published `origin/main`)

**What was measured and on which tree.** The coordinator asked for the numbers on the tree BM12 is
publishing, not on the BM8 tree. This section is now taken on that tree: `origin/main` moved to
`9307903d` ("Publish the BM12 verdict") while the pass was in flight, so the port was rebuilt from it and
re-measured. **Two runs are on record and they agree exactly:**

| run | port tree | port booted from | stamp | 12-type verdicts | port list | ref-only |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `ee768905` (pre-fold) | `-j 1` build in `/tmp/nudge-target-coverage-census` | 2026-12-06T01:29:25Z | 10 `PORT_ORDER_DIFF` + 2 `PORT_MATCHES` | 620 | 114 |
| 2 | `9307903d` (**the published fold**) | same target dir, rebuilt (binary mtime 08:42:31 local) | 2026-12-06T01:42:55Z | **identical, 12/12** | 620 | 114 (name list byte-identical: `diff` → no output) |

Run 2 is what `backend/measure-bm12.json` now carries (`port_tree = 9307903d…`). **The fold could not have
moved these numbers, and that is provable rather than assumed**: `git diff --name-only ee768905..9307903d --
'*.rs'` = 3 files (`auth/routes.rs`, `auth/two_factor.rs`, `metadata/api/handlers.rs`), and the only hunk in
a scored plane is inside `metadata/api/handlers.rs`'s `mod tests` (`ON CONFLICT` idempotency for the
two-factor arming inserts, +4/−1) — no `/metadata` type registration changed. `rust/crates/front-app/src/**`
has **0** delta, which is why the KS/MO instruments re-ran byte-identical on this tree (`KS_TALLY` and
`MO_TALLY` unchanged, `*_IDS new=0`).

**Instrument**: `backend/measure-post-fold-types.py` → artifact `backend/measure-bm12.json`. Twelve
single-root `__type(name:"X"){name kind fields(includeDeprecated:true){name}}` queries against a live
booted port, plus one aggregate `__schema{types{name}}`. Multi-root is not possible on the port
(`/metadata` rejects more than one root field), so each type is its own request.

**Port side**: booted on `:3079` against `nudge_ui_parity` with its own `CARGO_TARGET_DIR` (`-j 1`, never
`rust/target`), seeded through the tracked `rust/tools/seed-parity-fixture.py`. No `test-workspace.sh`, no
db_test leg - a canonical harness was live the whole pass (`pgrep` saw `gate-batch.sh BM11` +
`test-workspace.sh` at the start and at the end), so the gate's database `nudge_workspace_test` was never
touched.

**Reference side: re-captured live, so every verdict is two-sided.** The first run could not do this —
`/tmp/ref-token-creds.json` probed DEAD at `2026-12-06T01:27Z` (`UNAUTHENTICATED: Token has expired`, `exp`
14 340 s in the past), and writing an artifact from a dead token would have replaced an intact half with an
error frame. The token was re-minted at 01:43Z and gated with a countable read before anything was written
(`backend/measure-ref-halves-live.py`: `REF_GATE mutation_fields=299 errors=[]`), then the 12 shapes and the
aggregate census were captured **read-only**:

- 11 of the 12 halves agree with the tracked `metadata-missing-types/ref-type-shapes.json` on **both set and
  order**; `McpServerTool` has no half in that file by design (it lives in
  `backend/post-fold-bm8/ref-mcp-shape.json`, captured live at 19:25Z) and its live answer matches it too.
- The aggregate is **730 names, 0 movement** against `backend/post-fold-bm8/ref-typenames-fresh.txt`
  (`closed_in_live=none new_in_live=none`), so the reference half of CC-23 is confirmed, not inherited.
- The capture writes to `/tmp` by default; `--install` is refused unless all 12 halves came back clean, and
  it backs each tracked file up as `.bak-pre-bm12-live` first. Artifact: `backend/ref-live-halves.json`.

**Two environment facts worth recording, because they read as tooling bugs otherwise:**

1. `nudge_ui_parity` arrived with 0 `core.signingKey` rows, 5 "Sign In Test" workspaces and neither of the
   two known parity workspaces - someone had recreated it without seeding. `measure-batch-ledger.sh:110`
   would therefore exit 3 on `ENV_APP_SECRET_MISMATCH` for BM12's own measure step. It is recreated,
   migrated and re-seeded now, and the active key id is `c4bba86f` = `/tmp/nudge-server.env`, which is what
   that instrument reads by default.
2. Booting the recreated database needs `SKIP_MIGRATIONS=false`. `measure-batch-ledger.sh:177` boots with
   `SKIP_MIGRATIONS=true` because it assumes a pre-migrated database; copying that into a cold-database boot
   produced `SEED_RC=1 relation "core.user" does not exist`, which is a fixture-order event, not a product
   regression.

### Per-type live verdicts on `9307903d`

Both halves are live and near-simultaneous (port 01:42:55Z, reference 01:44:21Z). `first_diff` is the index
of the first position where the two lists disagree, so it says where a lane should look rather than only
that "the order differs".

| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| Webhook | OPEN-ORDER | same 10 names, first diff at index 0 | `id targetUrl operations description secret applicationId createdAt updatedAt deletedAt role` | `applicationId createdAt deletedAt description id operations role secret targetUrl updatedAt` (alphabetical) | `metadata/api/selection.rs` `schema_type_specs()` | rows: 10==10 |
| ObjectRecordEvent | OPEN-ORDER | same 6 names, first diff at index 2 (`properties` moved forward) | `action objectNameSingular recordId userId workspaceMemberId properties` | `action objectNameSingular properties recordId userId workspaceMemberId` | as above | rows: 6==6 |
| ObjectRecordEventProperties | OPEN-ORDER | same 4 names, first diff at index 0 | `updatedFields before after diff` | `after before diff updatedFields` | as above | rows: 4==4 |
| ObjectRecordEventWithQueryIds | OPEN-ORDER | same 2 names, first diff at index 0 | `queryIds objectRecordEvent` | `objectRecordEvent queryIds` | as above | rows: 2==2 |
| MetadataEvent | OPEN-ORDER | same 5 names, first diff at index 0 | `type metadataName recordId properties updatedCollectionHash` | `metadataName properties recordId type updatedCollectionHash` | as above | rows: 5==5 |
| EventLogPageInfo | CLOSED | **coincidental match** — the declaration order is already alphabetical | `endCursor hasNextPage` | `endCursor hasNextPage` | as above | rows: 2==2 |
| EnqueuedJob | CLOSED | **coincidental match** — same reason | `jobId sizeBytes` | `jobId sizeBytes` | as above | rows: 2==2 |
| PermissionFlag | OPEN-ORDER | same 10 names, first diff at index 0 | `id universalIdentifier key label description icon permissionType applicationId createdAt updatedAt` | `applicationId createdAt description icon id key label permissionType universalIdentifier updatedAt` | as above | rows: 10==10 |
| MarketplaceAppRoleObjectPermission | OPEN-ORDER | same 6 names, first diff at index 0 | `universalIdentifier objectUniversalIdentifier canReadObjectRecords canUpdateObjectRecords canSoftDeleteObjectRecords canDestroyObjectRecords` | `canDestroyObjectRecords canReadObjectRecords canSoftDeleteObjectRecords canUpdateObjectRecords objectUniversalIdentifier universalIdentifier` | as above | rows: 6==6 |
| MarketplaceAppRoleFieldPermission | OPEN-ORDER | same 5 names, first diff at index 0 | `universalIdentifier objectUniversalIdentifier fieldUniversalIdentifier canReadFieldValue canUpdateFieldValue` | `canReadFieldValue canUpdateFieldValue fieldUniversalIdentifier objectUniversalIdentifier universalIdentifier` | as above | rows: 5==5 |
| UpsertRowLevelPermissionRulesResult | OPEN-ORDER | same 3 names, first diff at index 0 | `rules predicates predicateGroups` | `predicateGroups predicates rules` | as above | rows: 3==3 |
| McpServerTool | OPEN-ORDER | same 4 names, first diff at index 0 | `name description inputSchema annotations` | `annotations description inputSchema name` | as above | rows: 4==4 |

**No type changed verdict between BM8 and BM12.** Ten of the twelve are name-present, field-set-equal,
order-divergent; two 2-field types match exactly. The verdicts are `PORT_ORDER_DIFF` x10 and
`PORT_MATCHES` x2 in the artifact. `port_is_alphabetical` is True for all twelve, which is what makes
CC-30 one systematic mechanism rather than ten findings — and what makes the two `CLOSED` rows above weak
evidence: a 2-field alphabetical list cannot distinguish "declaration order preserved" from "sorted".

**The same pass found a second, unrelated `/metadata` divergence, filed as CC-31:** the port answers
`possibleTypes` = 0 for all three UNION types (`CommandMenuItemPayload`, `PageLayoutWidgetPosition`,
`WidgetConfiguration`) where the reference answers 2 / 3 / 29, and two of those names are listed **twice** in
the port's aggregate list (once `kind=UNION`, once `kind=OBJECT`). Census: `backend/union-census.json`
(port `list=620 unique=618 unions=3 unions_with_no_members=3` / reference
`list=730 unique=730 unions=3 unions_with_no_members=0`).

### CC-23 recount on the same capture

| run | port types | reference types | ref-only | port-only |
| --- | --- | --- | --- | --- |
| pre-fold (`backend/cc-23-port-types-kinds.json`, 605 names) | 605 | 730 | 129 | 2 |
| BM8 fold (`backend/post-fold-bm8/re-measure-2026-12-06.json → summary`) | 615 | 730 | 117 | 2 |
| **BM12 fold (`9307903d`, `backend/measure-bm12.json`)** | **620 (618 unique — CC-31)** | **730 (live re-capture, 0 movement)** | **114** | **2** |

**Provenance of the pre-fold row**: the 605 figure recomputes from the tracked
`backend/cc-23-port-types-kinds.json`; the `summary.pre_fold_port_count = 603` field inside the BM8 artifact
is stale prose carried over from an earlier ledger row (recorded in `backend/MANIFEST.md`). Neither number is
the folded tree, and neither changes the published `129 → 117 → 114` sequence, which is computed from the
ref-only name sets.

Fifteen names closed between the 129-name capture and this one, and the full list is in the diff of
`backend/cc-23-ref-only.txt` (kinds stripped) against `backend/ref-only-post-bm12.txt`: the 12-type cluster
(`Webhook`, `ObjectRecordEvent`, `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`,
`MetadataEvent`, `EventLogPageInfo`, `EnqueuedJob`, `PermissionFlag`,
`MarketplaceAppRoleObjectPermission`, `MarketplaceAppRoleFieldPermission`,
`UpsertRowLevelPermissionRulesResult`, `McpServerTool`) plus **3 beyond it** —
`AccessGroupPropagationProgress`, `FieldConnection`, `ValidationRule`. **Zero names went the other way**
(`comm -13` → empty), so no row re-opened. The 12 → 15 split also cross-checks the arithmetic:
129 − 12 = 117 (the recorded BM8 figure) and 117 − 3 = 114. Port-only stays `Timestamp`, `Void`. The
surviving 114-name list is tracked at `backend/ref-only-post-bm12.txt`; per-name kinds are in
`backend/measure-bm12.json` → `port_schema`.

### Cross-lane id ownership — who owns CC-4..CC-9, CC-26..CC-30 and the `FU-` family (a report about other files, not counted rows)

Two lanes numbered the same findings, which is how a ledger drifts. Measured on this tree, ownership is:

- **CC-4..CC-9 are owned here**, in `coverage-census-rows`. They now read `CLOSED` (CC-4, CC-5, CC-7, CC-8,
  CC-9) and `CEILING` (CC-6) on the front-ui lane's two-sided captures, and each row names the front-ui row
  carrying the measurement (``rust/parity/frontui/2026-12-05-ledger-rows.md`` **FU-1**..**FU-6**, **FU-21**, **FU-25**). Nothing was duplicated and
  nothing was deleted in favour of a pointer: `rust/parity/frontui/block-state-tally.py` measures the spliced
  `front-ui-rows` block at **0 state rows** (their own file says so under "How these rows count"), so moving
  these findings over there would take them out of the ledger entirely. Reconciling the state in place is the
  only option that keeps each finding counted once.
- **CC-26..CC-31 are owned here and are GraphQL `/metadata` items** (enum-label closure, field-shape evidence,
  the spec-meta OBJECTs, family-(e) residual registrations, the field-order family). front-ui's prose uses the
  same numbers for UI findings and states that "CC-29 and CC-30 do not exist on main" — **that is out of
  date**: `git show origin/main:rust/parity/coverage-census-2026-12-05/ledger-rows.md` carries `CC-29` and
  `CC-30` as countable rows (published in the spliced block at `2221bdf8`). Their UI findings are **FU-14..FU-17**
  and **FU-26**, and citing the FU id is the only correct way to point at them. So when front-ui writes "CC-5
  split into CC-27 and CC-28", the split children are **FU-15** and **FU-16**; and CC-8's `H1` residue is
  **FU-17**, which its row points at rather than absorbs.
- **CC-6's open half is not hidden by its ceiling**: the element-type residue is **FU-3b**, a row of its own.
  One state word per row is the grammar rule; a finding that needs two states is two rows.

**The cross-references are checked, not assumed.** `ledger-state-tally.py` used to read any id whose row lives
in another lane's file as an unscored finding in this one. It now resolves the pointer instead — the target
file must exist and carry a *countable* state row for that exact id — so a stale pointer still goes red while a
legitimate one stops inflating my gap count. Its default map is symmetric (`CC` -> this file, `FU` -> the
front-ui source), and a prefix whose owner is the file being tallied is skipped, otherwise the instrument would
mark a prose-padded row as satisfied and hide the very defect it exists to print. Measured both directions:

A *row* pointing at another lane's row is a dependency; *prose* naming another lane's ids is a report about
their file. The tally now separates the two, so writing about their broken rows does not inflate this ledger's
own gap count:

```
this file  : EXTERNAL_POINTERS=18 POINTER_RESOLVED=16 POINTER_UNRESOLVED=2 FU-7 FU-9
             EXTERNAL_PROSE_MENTIONS=7 PROSE_RESOLVED=1 PROSE_UNCOUNTABLE_THERE=6 FU-8 FU-18 FU-19 FU-20 FU-26 FU-28
             IDS_WITHOUT_COUNTABLE_ROW=1 UI-1        ID_ROW_DUPLICATES=(empty)
             STATE_ROWS=314 UNCOUNTED_STATE_CELLS=0 PROSE_PADDED_CELLS=0
             HISTORY_EXEMPT_IDS=19  MINTED_NOT_EMITTED=4 PR-85 UI-3 UI-10 UI-17
their file : EXTERNAL_POINTERS=17 POINTER_RESOLVED=17 POINTER_UNRESOLVED=0
             STATE_ROWS=19 {'CLOSED': 8, 'CEILING': 1, 'OPEN': 10}   IDS_WITHOUT_COUNTABLE_ROW=1 UI-1
             UNCOUNTED_STATE_CELLS=20   PROSE_PADDED_CELLS=11
```

`FU-7` and `FU-9` are the only two pointers that do not resolve, and they fail for the reason this instrument
exists to catch: their state cells are prose-padded — `OPEN (narrowed to 2 nodes)`, `OPEN (magnitude corrected,
mechanism found)`. The same is true of six more rows that my prose merely names rather than points at.
Counting their source with my counter reads **`PROSE_PADDED_CELLS=11`** on their side and only 19 of their rows
countable, while `UNCOUNTED_STATE_CELLS=20` are rows whose second cell is not a state at all — and that is where
the duplicate `CC-` ids come from, measured rather than asserted:

* `CC-11`, `CC-12`, `CC-13` appear TWICE in the published `rust/UI_PARITY.md`: once in my spliced block
  (`coverage-census-rows@8901`, `@8902`, `@8903`, six-cell rows with a real state cell) and once in theirs
  (`front-ui-rows@9894`, `@9893`, `@9895`). Their source rows are
  `.worktrees/front-ui/rust/parity/frontui/2026-12-05-ledger-rows.md:366-368`, and the table they sit in has the
  header `| row | census wording | measured state | ledger operation |` at line 365 — four columns, claim in
  column 2. So the collision is not two lanes disagreeing about a finding, it is their *narrative* table reusing
  my *scored* ids, and the grammar checker reads their claim as a state cell (`CC-12:port toast \`z-index
  2147483647\` vs refer…`).
* their source file carries **no** `<!-- BEGIN census-*-rows -->` markers, which is why the whole file is spliced:
  `batch/fold.sh` wraps whatever it reads (`block = open(src).read()` then the `GENERATED front-ui-rows` pair), so
  every narrative table in it becomes region content.
* the fourth duplicate the checker prints, `CC-18` (`coverage-census-rows@9203` and `@9253`), is inside MY
  published snapshot only. This file has `cc_rows=35 cc_ids=35 dup={}` and `ID_ROW_DUPLICATES=` empty, so the
  next fold removes that one without any edit to `rust/UI_PARITY.md`.

`UI-1` resolves in neither lane's source: its row lives in the spliced `ui-parity-diff` block, so it
is not a dangling pointer.

**The pointer path was proved, not trusted.** Deleting exactly two rows (`| FU-15 |`, `| FU-21 |`) from a scratch
copy of their file and pointing `EXTERNAL_LEDGERS` at it moved `POINTER_RESOLVED` 16 -> 14 and
`POINTER_UNRESOLVED` 2 -> 4 naming `FU-15 FU-21`, while every other line of the tally stayed identical. The
scratch copy was deleted after the reading.

Fixing their cells is front-ui's edit in their file — their own note says the lane cannot renumber unilaterally
— so it is filed here for the coordinator to order, not made here. **Re-measured after batch BM13 (`94c3dd17`),
still identical**: `check-ledger-grammar.py` on the merged `rust/UI_PARITY.md` prints `dups=4[CC-11 CC-12 CC-13
CC-18]`, and the three `front-ui-rows` copies sit at L9893/L9894/L9895. The ordered change is one line per row in
`.worktrees/front-ui/rust/parity/frontui/2026-12-05-ledger-rows.md:366-368` — move the id out of the first cell
(`| re: CC-12 |` , or re-key the row to the `FU-` id that already carries the measurement) so the table stays
narrative. `CC-18` needs no edit: it is a duplicate inside my own published snapshot, this file has 35 distinct
CC ids, and the next fold of `coverage-census-rows` removes it.

### Row grammar: what a strict counter sees (instrument readings, not counted rows)

`ledger-state-tally.py` was itself part of the problem: it matched state cells with a **prefix** regex, so
six cells shaped like `OPEN (systematic)`, `CLOSED measured-equal`, `CLOSED — premise correction (…)` read
as counted here while a batch counter matching `| ID | STATE |` never saw them. The regex is now exact, and
prefix-only cells are reported on their own `PROSE_PADDED_CELLS` line so the drift cannot hide again. Those
six cells (plus the CC-13/CC-23/CC-27 narrative states and the CC-2/CC-19/CC-20/CC-22
`ORDER-DIVERGENT → see …` states) were rewritten into vocabulary tokens with the prose moved into the
divergence column.

| strict-counter reading | published `9307903d` | after the BM12 pass | today (this tree) |
| --- | --- | --- | --- |
| countable state rows | 28 | 151 | **314** |
| uncounted state cells | 14 | **0** | **0** |
| prose-padded cells (prefix-match only) | 8 | **0** | **0** |
| duplicate id rows | `CC-18` ×2 (→ `CC-18a`) | **none** | `ID_ROW_DUPLICATES=` (empty) |
| ids named with no countable row | 2 (`CC-10`, `KS-1`) | **0** | **1** (`UI-1`) |
| headings / with no row under them / pure-narrative | 33 / 25 / 13 | 39 / 26 / 11 | 60 / 43 / 10 |

**The 151 → 314 step is not 163 rows of new findings, and saying so is the point.** Two instrument changes
landed in the same commit as this table:

* the tally's id class was `(FU|CC|UI|MO|PR|KS|DB|A)` while `rust/tools/check-ledger-grammar.py` had already
  grown `WF`, `AI`, `AB`, `FO` - so the four newest families were invisible to this script and visible to the
  grammar checker, and the two numbers were never comparable. `ID_CLASS` is now shared by `ID_ROW` and
  `ID_ANYWHERE` in this file's own tally (the checker's `bad_cells`/`inside_rows` were measured with the wider
  class all along: `regions=9 inside_rows=279 bad_state=0 bad_cells=0`).
* the tier's own regions grew as families were wired: `WF=18 AI=11 AB=21 FO=16` rows, which is the 66-row
  difference between the old class and the new one (`STATE_ROWS` read 248 immediately before the class was
  widened and 314 after, on the same file).

**`IDS_WITHOUT_COUNTABLE_ROW=1` today, and the survivor is explained rather than dropped.** `UI-1` is the
coordinator's tier-level claim row; it lives in the spliced `ui-parity-diff` block, so it resolves in neither
lane's source and the tally counts it as a mention without a row here by design. `KS-1` left the list when its
two census sections declared themselves history: that id is a superseded proposal heading, not a row anyone owes.
The candidates that used to inflate this line are separated into their own stamps instead of being subtracted
silently: `HISTORY_EXEMPT_IDS=19` (ids named only inside a section whose own heading says "not counted rows" -
the demoted `KS-1a`..`KS-1l` census labels, `KS-1`, `PR-85`, and the five `FU-` ids that appear nowhere but the
cross-lane report) and `MINTED_NOT_EMITTED=4` (`PR-85`, `UI-3`,
`UI-10`, `UI-17` - numbers a tracked `*/*row-ids.json` holds while the current mode prints no row). A family
directory that is not in `ID_MAP_FAMILIES` is reported as `unmapped_dirs=...`, so a new emitter cannot quietly
widen the exemption.

`HEADINGS_WITH_NO_STATE_ROW=43` of 60 is layout plus history, not 43 unscored findings: the tally attributes a row
to its **nearest preceding heading**, so a tier heading whose rows live in the consolidated numbered tables reads
empty, and `NARRATIVE_HEADINGS=10` are headings that enumerate reference surfaces rather than divergences. The two
lines that assert the strong version of that claim are `HEADINGS_WITH_AN_ID_THAT_HAS_NO_ROW=2` - both of the two
left name `UI-1` and nothing else - and `ID_ROW_DUPLICATES=` empty. No row was invented to lower a
number in this table; the 151 → 314 pair is the instrument seeing rows it had been told to ignore.

### The region writer searched for its marker as a substring and ate 402 lines of history (2026-12-06, instrument note, not counted rows)

`write_region()` in `rust/tools/measure-batch-ledger.sh` counted its markers with an anchored regex
(`^<!-- BEGIN census-ks-rows -->$`, `re.M`) but then located the span with `text.index(BEGIN)`, which is
unanchored. The `### KS-1 census findings` section above quotes that very marker in backticks, so the first
substring hit is that sentence, not the block. Measured on this tree: the KS leg printed
`KS_BLOCK_WRITTEN=1 rows_before=442 rows_now=39` as a success while deleting every line between the quoted
mention and the real END marker - the whole `KS-1 census findings` bullet list, `## BM8 post-fold measurement
pass` and `## BM12 post-fold re-measure` - 402 lines, none of them rows. `rows_before=442` is the tell: the
region held 39 rows, so a writer that counted 442 lines as "the old region" was never inside the region.

Fixed by resolving both markers with the same anchored search and requiring the END to follow the BEGIN
(`KS_BLOCK_ORDER=1` refuses the write otherwise). Proof the fix bites, same file and same emitter input both
times: before `KS_BLOCK_WRITTEN=1 rows_before=442` and the file went 2436 → 2034 lines; after, the run prints
`KS_BLOCK_UNCHANGED=1 rows=39` and the file is still 2436 lines with `ROW_FAMILY_LEGS=9
ROW_FAMILY_REGRESSION=0 ROW_FAMILY_UNJUDGED=0`. `rust/UI_PARITY.md` has the same hazard waiting: the
api-surface-diff section quotes `<!-- END GENERATED api-surface-diff -->` in prose at line 15668, and
`batch/fold.sh` spliced with unanchored `text.index` for both the UI block and the rows blocks - now anchored
there too (measured today it happens to land correctly because the real marker is earlier in the file, at line
6981; ordering is not a safety property).

---

## KS tier — generated scored rows

Produced by `hotkeys/emit-hotkey-rows.py` (offline: reads the tracked reference bundle registry and the
port's three registration sources; `--json` writes `hotkeys/ks-rows.json`). Ids come from the tracked map
`hotkeys/hotkey-row-ids.json`, so a row keeps its number across batches and a diff shows real movement.

| id | state | verdict | reference combo | port bind | help modal |
| --- | --- | --- | --- | --- | --- |
<!-- BEGIN census-ks-rows -->
| KS-2 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `/`; dialog omits it | port bind rust/crates/front-app/src/command_menu.rs:685, modal label (not listed), aria none | rust/crates/front-app/src/command_menu.rs:685 |
| KS-3 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `@`; dialog omits it | port bind rust/crates/front-app/src/command_menu.rs:686, modal label (not listed), aria none | rust/crates/front-app/src/command_menu.rs:686 |
| KS-4 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `arrowdown`; dialog shows it | port bind rust/crates/front-app/src/record_index.rs:3743, modal label Move through list items, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:3743 |
| KS-5 | OPEN | the reference registers it, the port has no `HotkeySpec::parse` binding | reference registry lists `arrowleft`; dialog shows it | port bind (none), modal label Move left, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-6 | OPEN | the reference registers it, the port has no `HotkeySpec::parse` binding | reference registry lists `arrowright`; dialog shows it | port bind (none), modal label Move right, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-7 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `arrowup`; dialog shows it | port bind rust/crates/front-app/src/record_index.rs:208, modal label Move through list items, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:208 |
| KS-8 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `backspace`; dialog shows it | port bind rust/crates/front-app/src/command_menu.rs:688, modal label Go back when search is empty, aria none | rust/crates/front-app/src/command_menu.rs:688 |
| KS-9 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `ctrl+a`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3737, rust/crates/front-app/src/record_views.rs:1038, modal label (not listed), aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:3737 |
| KS-10 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `ctrl+enter`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3744, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:3744 |
| KS-11 | OPEN | the reference registers it, the port has no `HotkeySpec::parse` binding | reference registry lists `ctrl+j`; dialog omits it | port bind (none), modal label (not listed), aria none | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-12 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `ctrl+k`; dialog omits it | port bind rust/crates/front-app/src/command_menu.rs:684, modal label (not listed), aria none | rust/crates/front-app/src/command_menu.rs:684 |
| KS-13 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `ctrl+o`; dialog omits it | port bind rust/crates/front-app/src/side_panel.rs:567, modal label (not listed), aria none | rust/crates/front-app/src/side_panel.rs:567 |
| KS-14 | OPEN | the reference registers it, the port has no `HotkeySpec::parse` binding | reference registry lists `delete`; dialog omits it | port bind (none), modal label (not listed), aria none | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-15 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `enter`; dialog shows it | port bind rust/crates/front-app/src/record_index.rs:191, modal label Open selected list item, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:191 |
| KS-16 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `escape`; dialog shows it | port bind rust/crates/front-app/src/command_menu.rs:687, rust/crates/front-app/src/record_index.rs:3738, modal label Clear selection, Clear search, go back, or close, aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/command_menu.rs:687 |
| KS-17 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `j`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3743, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:3743 |
| KS-18 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `k`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:208, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:208 |
| KS-19 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `meta+?`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:204, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:204 |
| KS-20 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `meta+a`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3737, rust/crates/front-app/src/record_views.rs:1038, modal label (not listed), aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:3737 |
| KS-21 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `meta+enter`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3744, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:3744 |
| KS-22 | OPEN | the reference registers it, the port has no `HotkeySpec::parse` binding | reference registry lists `meta+j`; dialog omits it | port bind (none), modal label (not listed), aria none | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-23 | CLOSED | the port binds it and lists it in the help modal | reference registry lists `meta+k`; dialog shows it | port bind rust/crates/front-app/src/command_menu.rs:684, modal label Open search, aria none | rust/crates/front-app/src/command_menu.rs:684 |
| KS-24 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `meta+o`; dialog omits it | port bind rust/crates/front-app/src/side_panel.rs:567, modal label (not listed), aria none | rust/crates/front-app/src/side_panel.rs:567 |
| KS-26 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `shift+?`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:204, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:204 |
| KS-27 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `shift+enter`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:208, modal label (not listed), aria none | rust/crates/front-app/src/record_index.rs:208 |
| KS-28 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `shift+tab`; dialog omits it | port bind rust/crates/front-app/src/hotkeys.rs:160, modal label (not listed), aria none | rust/crates/front-app/src/hotkeys.rs:160 |
| KS-29 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `shift+x`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3736, rust/crates/front-app/src/record_views.rs:1037, modal label (not listed), aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:3736 |
| KS-41 | OPEN-PORT | the port binds it through parse, the reference registry has no such combo | reference registry has `space`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:191, modal label (not listed), aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:191 |
| KS-30 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `tab`; dialog omits it | port bind rust/crates/front-app/src/hotkeys.rs:160, modal label (not listed), aria none | rust/crates/front-app/src/hotkeys.rs:160 |
| KS-31 | CLOSED | the port binds it; the reference dialog never teaches it, so the help modal omits it too - the binding is the parity surface here | reference registry lists `x`; dialog omits it | port bind rust/crates/front-app/src/record_index.rs:3735, rust/crates/front-app/src/record_views.rs:1036, modal label (not listed), aria `rust/crates/front-app/src/record_views.rs:1309` | rust/crates/front-app/src/record_index.rs:3735 |
| KS-32 | OPEN | the reference dialog renders 1 glyph that the bundle registry this instrument reads never registers (`shift+f`) - either the dialog teaches a key the shipped registration enumeration does not carry, or the enumeration missed a site; both readings keep the combo rows above from closing it | reference dialog 10 glyphs / 3 groups, registry 29 combos | port modal 8 rows / 3 groups, 25 combos bound | rust/parity/coverage-census-2026-12-05/hotkeys/README.md:47 |
| KS-33 | OPEN-SCOPE | the two help surfaces teach different key sets: 0 combos the port modal lists that the reference dialog never renders (none), and 1 combo the reference renders that the port modal omits (`shift+f`) - so a modal row is not evidence about the other side's modal | reference 3 groups / 10 glyphs (`arrowdown`, `arrowleft`, `arrowright`, `arrowup` (+5 more)) | port 3 groups / 8 rows (`arrowdown`, `arrowleft`, `arrowright`, `arrowup` (+4 more)) | rust/crates/front-app/src/hotkeys.rs:263 + rust/parity/coverage-census-2026-12-05/hotkeys/README.md:47 |
| KS-34 | OPEN | tokens in the port's own `aria-keyshortcuts` with no `HotkeySpec::parse` site: `arrowleft`, `arrowright` - assistive tech is told a shortcut exists that the parser cannot find bound | reference dialog shows `arrowdown`, `arrowleft`, `arrowright`, `arrowup` (+5 more); the bundle has no aria-keyshortcuts leg in this census | port 11 aria tokens, 2 unbound | rust/crates/front-app/src/record_views.rs:1309 |
| KS-35 | CLOSED | both sides accept the same alternates for the shortcut dialog | reference registers `meta+?`, `shift+?` | port binds/lists `meta+?`, `shift+?` | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json + rust/crates/front-app/src/hotkeys.rs:263 |
| KS-36 | OPEN | the reference's own shell chunk registers combos its dialog never lists: `/`, `@`, `ctrl+enter`, `ctrl+j` (+5 more) - undiscoverable on the reference, so a port row that only lists what its modal shows is not the whole behaviour | reference 12 shell combos, 9 absent from the dialog | port modal lists 8 combos across 8 rows: `arrowdown`, `arrowleft`, `arrowright`, `arrowup` (+4 more) | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json + rust/parity/coverage-census-2026-12-05/hotkeys/README.md:47 |
| KS-37 | OPEN | files with a raw keydown listener and no parse site: `auth_pages` - whatever they bind is invisible to a `HotkeySpec::parse` census, so a combo this instrument reports as unbound may be bound by hand | reference 99 registration sites across 966 chunks scanned | port 3 raw listener files, 1 with no parse site | rust/crates/front-app/src/auth_pages.rs:526 |
| KS-38 | CEILING | the reference registry was committed 16h before the last commit touching the port front-end sources - the CLOSED rows in this region are then claims about a reference state that is no longer current, so they need a re-capture rather than a code fix | reference registry last committed 2026-12-06 | port sources last committed 2026-12-06 | rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json |
| KS-40 | CEILING | the reference dialog's group headings are recorded as hashed message ids (3 hashed ids of 3 headings) and the tracked capture has no decoded English text, so the label half of help-modal parity cannot be judged offline - closing it needs a catalog fetch or a browser snapshot of the opened dialog, not a port-side change | reference 3 hashed ids, 0 decoded headings | port titles `Table`, `Side Panel`, `General` | rust/parity/coverage-census-2026-12-05/hotkeys/README.md:47 + rust/crates/front-app/src/hotkeys.rs:263 |
| KS-39 | CLOSED | every input this instrument reads was parseable this run | reference registry readable, dialog table 3 groups parsed | port 25 combos bound, 11 aria tokens, 8 modal rows | rust/parity/coverage-census-2026-12-05/hotkeys |
<!-- END census-ks-rows -->
KS_TALLY combos=30 CLOSED=2 OPEN=17 OPEN-DOC=10 OPEN-PORT=1 raw_listener_files=3 ref_registry_combos=29
KS_IDS map=created new=30 path=rust/parity/coverage-census-2026-12-05/hotkeys/hotkey-row-ids.json

All three tier instruments share one exit contract, implemented once in `../parity_row_contract.py` so a batch
leg means the same thing in each: **0** = no row moved against the published ledger, **1** = a row the ledger
scores `CLOSED` is open in this measurement, **2** = the leg could not judge (the ledger was unreadable). The
17 `OPEN` combos above are already published as `OPEN`, so they are not a gate failure — a leg that is red from
the day it is spliced tells the batch nothing. Measured on this tree: `--check` and bare both give rc 0 with
`KS_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 tracked_rows=30
measured_rows=30`, and the leg bites — with one ledger row (`KS-2`) rewritten to `CLOSED` in a scratch copy,
the instrument returns rc 1 naming `KS_REGRESSION KS-2: ledger CLOSED -> measured OPEN`. Same proof run for
`MO-3` and `PR-10`. `--check` never enters the decision: it only suppresses writing the id map.

**Wired into the batch instrument.** `rust/tools/measure-batch-ledger.sh` runs all three emitters before the
build leg, so a batch still gets them when the build is skipped, and `ROW_FAMILIES_ONLY=1` runs nothing but
these three legs - no binary, no port, no database. Each leg stamps `<FAM>_LEG_RC` plus its own
`<FAM>_MOVEMENT`/`_TALLY`/`_REGRESSION` lines and then refreshes its own marker-delimited region in this file,
so a published row is the row the code produces now rather than a paste from an earlier pass. `ROW_FAMILY_LEGS=3
ROW_FAMILY_REGRESSION=<n> ROW_FAMILY_UNJUDGED=<m>` are the summary stamps: a `1` is a code verdict, an
`UNJUDGED` counts the rc-2 legs and is an environment event only. The region write is refused (and stamped
`<FAM>_BLOCK_UNMARKED` / `<FAM>_BLOCK_EMPTY`) unless the file holds exactly one whole-line BEGIN/END pair for
that family and the emitter actually printed rows - rule 3, and a guard against a silently renamed id prefix
deleting every published row for the family. Measured on this tree with the tracked ledger:
`KS_LEG_RC=0 KS_BLOCK_UNCHANGED=1 rows=30`, `MO_LEG_RC=0 MO_BLOCK_UNCHANGED=1 rows=17`,
`PR_JSON_TARGET=scratch published_artifact_present=1`, `PR_BLOCK_WRITE_DEFERRED=1`,
`ROW_FAMILY_REGRESSION=0 ROW_FAMILY_UNJUDGED=0`. Wiring the legs added no open rows on the first pass - the
emitters reproduced the published KS/MO rows byte-for-byte, so the wiring only made drift visible. The MO
region has since grown 13 → 17 because the tier now scores its second tracked capture pair: +2 `OPEN`-family
rows for `/objects/people:tooltip`, which the base pair could only call `CEILING`, +1 `OPEN` for a surface the
two captures disagree about, +1 `CLOSED` for the surfaces they agree on. The PR scratch target is the fix for a
clobber this leg used to cause, described in the PR tier below. Those
three regions between the `census-ks-rows` / `census-mo-rows` / `census-pr-rows` markers are now
instrument-owned: hand-edits inside them are overwritten by the next batch run, so prose goes outside. Those
markers deliberately omit the word `GENERATED`: `fold.sh` splices this whole file into the
`GENERATED coverage-census-rows` span of `rust/UI_PARITY.md`, and a whole-span reader closes a block at the
first `END GENERATED` line it meets. Measured with the word present - the published census block reported
`lines=893 STATE_ROWS=50` and counted `census-ks-rows`/`census-mo-rows`/`census-pr-rows` as sibling blocks, so
the fold looked like it had deleted 104 rows. With the plain `<!-- BEGIN census-ks-rows -->` form the block
reads whole and the nested comments are inert.

**PR is written by its own pass inside the seeded window, never by the pre-build leg.** That leg reads captures only,
so it scores the 22 role/permission root-surface rows `CEILING`; the in-window pass boots the port and asks
`__schema{mutationType{fields{name}}}` plus the query twin for real, then rewrites those rows `CLOSED` -
`PR_LIVE origin=http://127.0.0.1:3094 answered=yes mutation_fields=299 query_fields=162 reason=ok`,
`PR_TALLY rows=94 CLOSED=68 OPEN=13 OPEN-PLANE=2 CEILING=11 live=1`, `PR_BLOCK_WRITTEN=1 rows_before=94 rows_now=94`
(the RLS round trip added the first five behaviour rows, the field-permission round trip added five more, and the
port halves of the four reference-only captures added the census-root row. The CEILING count is 11 rather than the 2
that the first port-half pass published because that pass compared a port *core* frame with a *metadata* reference
frame - see the plane-scoped paragraph below; `rows_before` read 93 on the run that introduced `PR-96` and 94 on every
run since, because the row count is the constant the instrument is asserting).
Before the deferral the pre-build leg overwrote that region right after: measured `PR_BLOCK_WRITTEN=1 rows_before=84
rows_now=84` while the resolved-answer phrasing went from 22 to 0 - the same row count, so every movement term that
then existed read `0` and the ledger downgraded silently. Two changes make that class visible rather than merely
forbidden: the leg now stamps `PR_BLOCK_WRITE_DEFERRED=1` (and `PR_REGION_UNREFRESHED=1` when the live pass is
refused), and the shared contract gained a `closed_to_ceiling=<n>` term with one `<FAM>_CEILINGED <id>` line per row
- it reads `37` for an offline PR pass (`PR_TALLY rows=94 CLOSED=37 OPEN=13 OPEN-PLANE=2 CEILING=42 live=0`,
`PR_MOVEMENT … closed_to_ceiling=36`) and `11` for the live one. A CEILING is still not a regression, so `publish.sh`
warns on it instead of aborting, and aborts on `ROW_FAMILY_LIVE_REGRESSION=1`.

**The live pass now also drives the enforcement round-trip, and that is what makes the tier scoreable.** `rls_legs()`
flips one object-level permission on the seeded workspace's own Admin role, adds a row-level rule, reads the record
list through the running port after each step, and restores. Measured on this tree:
`PR_RLS legs=5 live=2/4 marked=2/2 denied=403(PERMISSION_DENIED) control=0 narrow=2/4 restore=2/2 rule_sql=1
pred_sql=1 swept_persons=0 swept_perm=0 swept_rules=0 target=1->1 echo=False verdicts=deny:PASS control:PASS
narrow:PASS restore:PASS`. Two things worth keeping from the runs that produced it. (1) The `deny` reading is not a
zero-row answer: the role carries `canReadAllObjectRecords=true`, so a single object-level read-off producing
`403 PERMISSION_DENIED` proves the object permission narrows a role that can otherwise read everything - the half
of the model the Rust pins never exercise (`rls.rs` asserts rendered SQL only). (2) The leg writes, so its cleanup is
part of the measurement, not a courtesy: the sweep is scoped to what the leg is identifiable by (its marker
`jobTitle`, its two predicate values, and the exact four-false permission signature) and it refuses the whole tier
rather than deleting state it cannot attribute (`PR_RLS_ABORTED`). Reproduced both ways - a scratch copy of the
emitter with its restore block removed left `restricted=1 rules=1 preds=1 marked=2`, and the tracked run on top of
that swept exactly `swept_persons=2 swept_perm=1 swept_rules=1`, still read `denied=403`, and ended at
`restricted=0 rules=0 preds=0 marked=0 persons=2`. The same residue without the sweep is what made an earlier run
report `denied=200` and a false `deny:FAIL`: the leftover rule matched the two seeded marker rows, so the port was
correctly serving them and the instrument was measuring its own previous run.

Two instrument bugs surfaced by those runs and fixed in the emitter: the predicate census was built with `%`
formatting whose LIKE pattern is full of literal `%` (raised `ValueError: stray % at position 82` and the leg
degraded to five CEILING rows), and `psql -tA -c 'delete ... returning id'` still prints the command tag when
nothing matched, so a clean run reported `swept_persons=1` while its own detail line said `persons=[DELETE 0]` -
the returned rows are now filtered through `_rows()` before being counted.

**The per-field permission model is now driven the same way.** `field_legs()` writes one
`upsertFieldPermissions` row against the seeded workspace's own Admin role and reads the record surface four ways:
measured `PR_FIELD legs=5 base=2/2 mask=3/0 ask=400('fields' parameter invalid. Unknown or unreada…) clean=200
write=403(PERMISSION_DENIED) sibling=200 read_on=3/3 write_after_read_on=403 label=3/3 label_ask=200
label_write=403 restore=2/2 left_perm=0 swept_perms=0 swept_persons=0 target=1->1 verdicts=mask:PASS reject:PASS
write:PASS label:PASS restore:PASS`. Each reading says something the Rust pins do not: a `canReadFieldValue=false`
row removes the **key**, not the record (`PR-91`: 3 records still served, `jobTitle` on none of them, 15 keys per
record against the baseline 16), so it is a column mask rather than an object denial; naming the hidden field in
`?fields=` is refused and the refusal **names** it (`PR-92`), where the port folds "unreadable" into the same 400
as "unknown" - a caller cannot tell a masked field from a typo; `canUpdateFieldValue=false` makes that field's
`PATCH` a `403 PERMISSION_DENIED` (`no permission to write field "jobTitle" on "person"`) while a sibling write on
the same record answers 200, and with read back ON and write still OFF the field is served again yet the write is
still refused (`PR-93`), which is what proves the two flags are separate controls; and a read-off on the object's
`labelIdentifierFieldMetadataId` does **not** hide the label - `restrict.rs:67-71` converts it into an update
restriction, measured as the label served on 3/3 records with `?fields=id,name` answering 200 while `PATCH name`
is the 403 (`PR-94`).

Two things the first probes got wrong and the emitter now records. The REST update body has to be
`{"data":{...}}` (`rest.rs:890`): a bare payload answers `400 updateOne requires data`, which is an envelope error
and was read as a permission refusal. And the restore must go through the **mutation** - the permission cache is
version-keyed and only `invalidate_workspace` bumps the version (`permissions/mod.rs:90`), so a bare `delete from
core."fieldPermission"` leaves the mask answering for the rest of the run (measured: `RESTORE_sql_only … job_n=0`
after the row was already gone). One absence worth noting so nobody files it as a field-mask gap: the port's 162
query roots contain no `person`/`people` field, so the named-selection half of the mask is only observable through
the REST `?fields=` path, not through GraphQL.

**Eight rows sat at `CEILING` because four root-surface captures had a reference half and no port half.**
`permissions/capture-port-permission-shapes.py` boots the port against `nudge_ui_parity`, mints a pinned fixture token, and
re-asks the legs `capture-record-permissions-shape.py`, `capture-record-permissions-dto.py`,
`legs-record-permissions-leaf-selection.txt` and `legs-record-permissions-nesting.txt` asked on `twenty_ref`. It *appends*
rather than rewrites, so each artifact stays a history and the reader's last-reading-per-key rule takes the new line; two of
its sections land in new files (`legs-record-permissions-dto-port.txt`, `legs-record-permissions-typerefs-port.txt`) because
the reference captures they mirror are separate files. Measured on the live pass, once the frames are matched plane for
plane: `PR_TALLY rows=94 CLOSED=68 OPEN=13 OPEN-PLANE=2 CEILING=11 live=1` with `PR_MOVEMENT closed_to_open=3
open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=5`. Nine of the eleven CEILINGs are the price of that
correction, not new gaps: they are the `|core` legs of `contract.txt` and `nesting.txt`, whose reference halves were never
taken off the core plane, so an instrument that refuses to compare across planes can only call them unasked. The two
reference-side ones are `PR-37` (`RESOLVE_REF` never found a real
object/record pair, so its `rp-real-pair-sub` leg asked with the literal string `unresolved` and scores UUID coercion rather
than nesting) and `PR-90` (the `rules[].predicates = null` echo, whose reference half needs a permission write).

**Frame equality is now wording equality.** `frame_sig()` carries the quoted tokens out of each leg's `msgs=` field and
`agrees()` requires the envelope *and* that set, because the port answers the same `400`/`errors:1` shape with a different
sentence often enough that envelope-only matching was scoring a refusal as parity. A leg whose envelope matches and whose
wording does not is `OPEN-WORDING` rather than `CLOSED`; the live tally above contains no such row, so the stricter rule
reopened nothing that the loose one had closed - every metadata-plane match reproduced its quoted strings too (`PR-16`
… `PR-19` read `same quoted wording`, and `PR-17` matches on `['Boolean!', 'canRead']`).

**`PR-25` first read as a port-side regression. It is not one, and the row is now `CEILING` for a different reason.** The
nesting artifact holds its own before/after in one file: line 16 (landed `68797938`, 2026-12-04) answers
`plane=core leg=rp-unknown-pair-sub … len=232 data:recordPermissions[1]{…}`, and the appended re-run answers
`len=173 data:data=None errors=1 codes=[GRAPHQL_VALIDATION_FAILED/None] msgs=Cannot query field "recordPermissions" on type "Query"`.
That pair proves the port moved, not that the port broke: the reference's *core* plane never served the root either
(`mcp-ai/ref-roots-full.json`: `roots_graphql q len=116 has_recordPermissions=False`, and the port's own `/graphql`
`__schema` census now returns 116 query roots without it), so the core refusal is the reference's own arrangement and the
move closed a gap rather than opening one. What the plane-scoped rule then shows is a missing half: `nesting.txt` carries
no `side=ref plane=core` line, so `PR-23` and `PR-25` cannot decide wording and read `CEILING`, and `contract.txt` is in
the same state for its seven `|core` legs (`PR-3`, `PR-5`, `PR-7`, `PR-9`, `PR-11`, `PR-13`, `PR-15`). Only
`legs-record-permissions-raw.txt` has a reference core half, and it is where the surviving core-plane rows live.

**The core planes refuse the same query with different error counts, and the obvious reading of that is wrong.** For
`one-unknown`, `two-unknown`, `null-entry` and `empty`, `side=ref/core` answers `errors=2` - `Unknown type
"RecordTargetInput"` followed by `Cannot query field "recordPermissions" on type "Query"` - while `side=port/core`
answers `errors=1`, the field message alone. Two validation errors where the reference reports one is naturally read as
"the port's core schema still registers the input type", so the question was asked directly: `SECTION=planeprobe` runs
`__type(name:)` for each of the three record-permission types against both planes of a booted port, and every one reads
`absent` on `plane=core` and `declared` on `plane=metadata` (`RecordTargetInput` as `INPUT_OBJECT` with members
`objectMetadataId recordId`). The port core is missing the same types the reference core is; the divergence is only in how
many of a query's problems each parser reports, which is why `PR-31`/`PR-33` are `OPEN` on the error set and
`PR-27`/`PR-29` are `OPEN-PLANE` - their metadata-plane twins agree, so nothing about enforcement is in question.

**The port's `/metadata` `recordPermissions` resolver is the real gap, and it has a frontend caller.** Ask the same
contract leg of both planes and the metadata half answers `{"data":{"recordPermissions":[]}}` (`http=200 bytes=33`) for
targets the reference answers one entry per target (`bytes=232`/`432`/`632`/`20032`), including a genuine seeded
object/record pair (`PR-24`: port rows=0 against the reference's rows=1). The port also does not reach the checks that
would refuse `over-limit-101` and `non-uuid-string` (`PR-12`, `PR-10`), even though both exist in the implementation:
`query/entry/graphql.rs:3999` carries `MAX_TARGETS = 100` at :4007, `Too many permission targets` at :4015 and the
`objectMetadataId must be a UUID` / `recordId must be a UUID` refusals at :4026/:4031 - and nothing calls it:
`grep -rnw record_permissions rust/crates/server/src` matches the definition at :3999, its two helpers at :4126/:4173 and
test bodies only, and `query/entry/rest.rs` has zero matches, because the metadata plane declares the root at
`metadata/api/selection.rs:6342` and answers it from a path that never reaches the permission engine.
The consumer side is what makes it more than a parity row: `front-app/src/record_merge.rs:234` sends this exact query to
`Endpoint::Metadata`, `:260` requires an array, and an empty one leaves `apply_record_permissions` (:282) falling through
to `RecordAccessPermissions::default()` - `can_update: None, can_delete: None` - while the merge gate at :208 demands
`can_update == Some(true) && can_delete == Some(true)`. So every record the port serves reads un-mergeable through that
path, whatever the actor's actual grants are.

**The port half also turned the nesting census into a scored gap.** `PR-96` is `OPEN`: the port *declares*
`objectRecordCounts` on `/metadata` and answers the empty list for a workspace holding 10 objects and 2 seeded records, while
the reference answers `objects=38 records=11` from the same root. The read-only proof therefore counts through a fallback
(`objects{edges{node{id}}}` plus a record list), so the two sides are no longer counted by the same root - the row says that
in its own claim text instead of leaving it in a note. Two cells in `nesting|readonly|*` and `nesting|resolve|*` were wrong
before this and are fixed: they were filled from the row's own `before`/`after` values, so `PR-35` published
`port objects=38 records=11` - a reference-side number standing in the port column while the port census read
`objects=10 records=2`. The columns now name the side and the before→after transition stays in the claim.

**Each branch is reproduced, not asserted.** The proof driver runs the wiring against scratch copies of this file:
(A) a `KS-2` flipped to `CLOSED` in the copy gives `KS_MOVEMENT closed_to_open=1`, `KS_REGRESSION KS-2`, `KS_LEG_RC=1`,
and the write puts the row back as `OPEN`; (B) deleting the whole-line `BEGIN` marker gives
`KS_BLOCK_UNMARKED=1 pairs=0/1 rows_not_written=30` with the copy byte-identical; (C) deleting the published `KS-31`
row gives `untracked_new=1` and `KS_BLOCK_WRITTEN=1 rows_before=29 rows_now=30`; (D) pointing `ROW_DIR` at a
nonexistent tier gives three `<FAM>_LEG_ABSENT` lines and `ROW_FAMILY_UNJUDGED=3`; (E) marking a live-resolved `PR-63`
row `OPEN` in the copy leaves that file byte-identical after an offline run with `PR_BLOCK_WRITE_DEFERRED=1` stamped
while `KS_BLOCK_UNCHANGED`/`MO_BLOCK_UNCHANGED` still fire - the deferral is PR-only. (F) the ceiling round trip, re-measured
twice: before the plane-scoped rule an offline `--ledger` run on a scratch copy read `PR_TALLY rows=94 CLOSED=45 OPEN=7
OPEN-PLANE=9 CEILING=33 live=0` with `closed_to_ceiling=31` and no `PR_BLOCK_WRITTEN` line (copy byte-identical) while the live
pass returned `CLOSED=76 CEILING=2`; after it, the same tree reads `CLOSED=37 OPEN=13 OPEN-PLANE=2 CEILING=42` offline with
`closed_to_ceiling=36` and `CLOSED=68 OPEN=13 OPEN-PLANE=2 CEILING=11` live with `closed_to_ceiling=5`. Both passes over the
same 94 keys stamp `rows_before=94 rows_now=94` and `tracked_absent=0`, so the row count is constant across a round trip that
moved 39 states - the constant-key property rather than a snapshot of one tree. The live pass also re-scored three rows the
looser rule had closed (`PR_REGRESSION PR-27/PR-31/PR-33`, `PR_LIVE_LEG_RC=1`, `ROW_FAMILY_LIVE_REGRESSION=1`), which is the
instrument disagreeing with its own published ledger and winning. (G) the grammar instrument's two assertions were each
flipped on a scratch copy of this file: `PR-30` rewritten to `| PR-30 | CLOSED by hand | extra-cell |` gives
`bad_state=1` naming `PR-30:CLOSED by hand` and `bad_cells=1` naming `PR-30:width=3(want 6 via mode in pr)`, while the
pristine file reads `regions=3 inside_rows=137 bad_state=0 bad_cells=0` (137 was that run's reading; growing the MO
region 13 → 17 moves it to 141, quoted below); (H) the offline writer guard, which exists
because this session actually did it: an offline pass run with `--json` naming the tracked `pr-rows.json` replaced the
published live reading (`git status` showed the file at CLOSED=37 CEILING=42 against the live 68/11, restored from the
commit). The same call now returns `PR_JSON_WRITE_REFUSED=1` with rc 2 and the file byte-identical (`cmp` on the hashes),
while `--json /tmp/.../scratch.json` from the same offline pass still writes (rc 0, 55128 bytes) - so the rule blocks the
tracked artifact, not previews. Two of the proofs needed fixing
before they proved anything: B first asserted on the pre-rename `BEGIN GENERATED` text, so it mutated nothing and its
"copy unchanged" line was vacuous (this file also quotes the marker form in prose, so the count has to be whole-line,
like `write_region` does), and the publish-gate test keyed the live-pass-absence check on `ROW_FAMILY_LIVE_REGRESSION`,
which the no-port early exit also prints - so a skipped pass read as a clean one; it now keys on `PR_LIVE_LEG_RC`.

**`rust/tools/check-ledger-grammar.py` measures what the published tally can actually see, and it is not everything.**
A row inside a machine-written region whose state cell is prose is counted as neither open nor closed, so the number in
the deferral note silently under-reports while the row still prints. The instrument asserts two properties per region -
the state cell is `OPEN|CLOSED|CEILING|OPEN-<UPPER>`, and the row's column count matches the table it sits in (a
`| --- |` header when the region has one, otherwise the width its own rows agree on, since `fold.sh` supplies the header
at splice time) - and it separates those from rows in the narrative tables, which it only counts. Measured on this tree
via the stamp in `measure-batch-ledger.sh`: this file reads `regions=3 inside_rows=141 bad_state=0 bad_cells=0`, and
`rust/UI_PARITY.md` reads `regions=9 inside_rows=45 bad_state=17 bad_cells=6 dups=4[CC-11 CC-12 CC-13 CC-18]` with
`outside rows=0`, i.e. every id-row in the published file sits inside a generated span and 17 of its 45 rows carry
`ORDER-DIVERGENT → see BM8 post-fold pass`, `SPLIT: tabindex leg **CLOSED**, focusable-count leg **OPEN …**`,
`CLOSED by BM8`, `REFAMED → EVIDENCE FOR CC-19..CC-23` in the state column, plus six rows whose cell count disagrees with
their own header (`CC-18`, `CC-24` read 4 cells against a 5-column header). `LEDGER_GRAMMAR_DETAIL` lists at most 24 ids,
so the counts are the assertion and the list is a sample. Those spans are `CC-*`/`FU-*` rows owned by
the front-ui and meta-converge lanes and the file belongs to the coordinator, so this lane files the count and does not
edit them; the stamp makes the count reappear on every batch instead of living only in this paragraph.
`rust/tools/batch/publish.sh` now splits that stamp by owner: the row-ledger line is a publish gate - a non-zero
`bad_state`, `bad_cells` or `dups` for `ledger-rows.md` means this batch wrote rows the tally cannot count and it
aborts - and the `rust/UI_PARITY.md` line is echoed as `LEDGER_GRAMMAR_PUBLISHED` and only warns, because a rule
this batch cannot satisfy by editing its own files would just starve the fleet. Proved on doctored logs, not on
reasoning: the real log passes with both lines printed; a copy with the ledger's `bad_cells=0` rewritten to `3`
exits 1 naming `bad_state=0 bad_cells=3 dups=0`; a copy with the stamps stripped prints both absence WARNs and
exits 0. The absence WARN is assigned to a variable rather than hung off `grep | tail | sed`, whose pipeline exits 0
even when nothing matched, so a `|| echo` fallback there would never fire.

---

## MO tier — generated scored rows

Produced by `motion/emit-motion-rows.py` from BOTH tracked front-ui capture pairs - the base pair
(`rust/parity/frontui/motion-2026-12-05/frontui-motion-{ref,port}-2026-12-05.json`) and the tooltip pair
(`rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-{ref,port}-2026-12-05.json`) - read-only: the captures
belong to the front-ui lane and are never rewritten here. Rows are paired by accessible label, the
same rule the existing `motion-diff.py` uses, and the script cross-checks its surface census against the
tracked `motion-parity-diff.md` (`MO_XCHECK`, which reads AGREES: ref 6, port 7, shared 6).

| id | state | divergence | reference | port | anchor |
| --- | --- | --- | --- | --- | --- |
<!-- BEGIN census-mo-rows -->
| MO-2 | OPEN-VIS | 7 label(s) differ only because the two sides matched DIFFERENT components on an accessible name, so this pair cannot decide their element kind: Company: ref s5e6ds0 visible vs port t-menu-item not visible; Created by: ref s5e6ds0 visible vs port t-menu-item not visible ... - the port's node is `visible: false` (a closed field picker) and the reference's is the visible record-table cell. This is not a pass: the animated-node sets of the two surfaces really do differ, and a capture that reaches the port's open menu would compare like with like | reference 23 labels (23 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-3 | OPEN | 7 animated label(s) the reference has and the port does not: Command Menu, M My Workspace Home Settings, Opened People, icon.s19ruk3m ... | reference 23 labels (23 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-4 | OPEN-VIS | 7 label(s) differ only because the two sides matched DIFFERENT components on an accessible name, so this pair cannot decide their element kind: Company: ref s5e6ds0 visible vs port t-menu-item not visible; Created by: ref s5e6ds0 visible vs port t-menu-item not visible ... - the port's node is `visible: false` (a closed field picker) and the reference's is the visible record-table cell. This is not a pass: the animated-node sets of the two surfaces really do differ, and a capture that reaches the port's open menu would compare like with like | reference 31 labels (31 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-5 | OPEN | 15 animated label(s) the reference has and the port does not: - Workspace Member, A Acme Corp Company, B Bob Diaz Emails Created by, B Bob Diaz Person ... | reference 31 labels (31 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-6 | OPEN-VIS | 7 label(s) differ only because the two sides matched DIFFERENT components on an accessible name, so this pair cannot decide their element kind: Company: ref s5e6ds0 visible vs port t-menu-item not visible; Created by: ref s5e6ds0 visible vs port t-menu-item not visible ... - the port's node is `visible: false` (a closed field picker) and the reference's is the visible record-table cell. This is not a pass: the animated-node sets of the two surfaces really do differ, and a capture that reaches the port's open menu would compare like with like | reference 25 labels (25 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-7 | OPEN | 9 animated label(s) the reference has and the port does not: Command Menu, Edit field, M My Workspace Home Settings, Opened People ... | reference 25 labels (25 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-8 | OPEN-VIS | 7 label(s) differ only because the two sides matched DIFFERENT components on an accessible name, so this pair cannot decide their element kind: Company: ref s5e6ds0 visible vs port t-menu-item not visible; Created by: ref s5e6ds0 visible vs port t-menu-item not visible ... - the port's node is `visible: false` (a closed field picker) and the reference's is the visible record-table cell. This is not a pass: the animated-node sets of the two surfaces really do differ, and a capture that reaches the port's open menu would compare like with like | reference 29 labels (29 nodes) | port 51 labels (55 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-9 | OPEN-COUNT | values equal, multiplicities differ on 11 label/prop pair(s): Options.transitionProperty: ref x1 vs port x2 | reference 29 labels (29 nodes) | port 51 labels (55 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-10 | OPEN | 13 animated label(s) the reference has and the port does not: A Acme Corp, Add New, Command Menu, Edit field ... | reference 29 labels (29 nodes) | port 51 labels (55 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-11 | CEILING | only the port capture produced this surface - the pair cannot decide - the other tracked pair does produce it on both sides, so the rows keyed under that pair decide this surface, not this CEILING | reference — | port present | unmeasured (ref mode=reference, port mode=nudge) |
| MO-12 | OPEN | 8 animated label(s) the reference has and the port does not: Community Documentation Logo, General Data model Layout Me, Logs, M My Workspace Home Settings ... | reference 12 labels (12 nodes) | port 19 labels (19 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-13 | CLOSED | 3 shared labels x 11 props equal and no animated-label loss; fingerprints unique within each side | reference 3 labels (3 nodes) | port 3 labels (3 nodes) | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json |
| MO-15 | OPEN-VIS | 7 label(s) differ only because the two sides matched DIFFERENT components on an accessible name, so this pair cannot decide their element kind: Company: ref s5e6ds0 visible vs port t-menu-item not visible; Created by: ref s5e6ds0 visible vs port t-menu-item not visible ... - the port's node is `visible: false` (a closed field picker) and the reference's is the visible record-table cell. This is not a pass: the animated-node sets of the two surfaces really do differ, and a capture that reaches the port's open menu would compare like with like | reference 23 labels (23 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-port-2026-12-05.json |
| MO-16 | OPEN | 7 animated label(s) the reference has and the port does not: Command Menu, M My Workspace Home Settings, Opened People, icon.s19ruk3m ... | reference 23 labels (23 nodes) | port 48 labels (51 nodes) | rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-port-2026-12-05.json |
| MO-17 | OPEN | 2 captures of this surface disagree: base [all:CLOSEDx3] vs tooltip [ref-only:OPENx2] - one of the two readings is capture noise, so neither retires the divergence on its own | reference 2 captures (base, tooltip) | port verdict profiles differ | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json vs rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-ref-2026-12-05.json |
| MO-18 | CLOSED | 4 surface(s) scored by both capture pairs carry identical verdict profiles (/objects/people, /objects/people:command-menu, /objects/people:row-hover, /objects/people:side-panel) - the divergence or parity reading is reproducible | reference 2 captures agree | port 2 captures agree | rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json + rust/parity/frontui/motion-2026-12-05-tooltip/tooltip-ref-2026-12-05.json |
| MO-14 | CEILING | token literals differ in format only (`.15` vs `0.15`) - same seconds, different source; the differ calls these cosmetic and they are not scored as parity | reference .15 / .3 / .075 | port 0.15 / 0.3 / 0.075 | crates/front-app/assets/drawer-tabs.css:213 |
<!-- END census-mo-rows -->
MO_PAIR pair=base ref_surfaces=6 port_surfaces=7 decidable=6 restatements_skipped=0 rows=12
MO_PAIR pair=tooltip ref_surfaces=6 port_surfaces=6 decidable=6 restatements_skipped=5 rows=2
MO_KINDSCAN readings=12 both_visible_kind_flips=0 hidden_port_labels=63 other_mismatch=0
MO_TALLY rows=17 CLOSED=2 OPEN=7 OPEN-TAG=0 OPEN-VIS=5 OPEN-COUNT=1 CEILING=2 pairs=2 unstable=1 surfaces_ref=6 surfaces_port=7 shared=6
MO_XCHECK tracked_table=AGREES tracked=('6', '7', '6')
MO_IDS new=0 persisted=False path=rust/parity/coverage-census-2026-12-05/motion/motion-row-ids.json

Two things this table says that the rendered `motion-parity-diff` block does not: (a) no shared label
differs in a prop VALUE on any surface - the divergences are element kind, multiplicity, and label loss, so
"motion is broken" is not the finding, "the port animates a different node set" is; and (b) the script
carries the existing differ's fingerprint guard, which the rendered table warns about in prose: the port's
four `/objects/people*` captures are byte-identical (`ref/row-hover/command-menu/tooltip` share one
fingerprint), so none of those four may be scored `CLOSED` while that holds - they must surface as
`CEILING`. Today no row reaches that branch because all four already have an `OPEN*` row, but a future
closure there has to pass the guard, not just report equal props.

**The second capture pair is scored without restating the first.** `restatements_skipped=5` is that rule: a
surface owns its rows from the first pair that can decide it, and a later pair contributes only the surfaces no
earlier pair could plus the cross-pair stability leg. It exists because of what the unfiltered version measured -
`MO_TALLY rows=25 CLOSED=1 OPEN=11 OPEN-TAG=9 OPEN-COUNT=2 CEILING=2`, i.e. 22 open-family rows against the base
pair's 10, with 11 of the 12 tooltip rows repeating a base row's divergence family (same surface, same counts,
re-captured 84 minutes later - reference side `2026-12-05T11:59:43Z` vs `2026-12-05T13:24:30Z`). Growing the open
count by restating evidence is the failure this ledger exists to
catch, so the row set answers "how many divergences are there", not "how many captures do we have".
What the tooltip pair actually adds, measured: `/objects/people:tooltip` is present on both sides there, so the
surface that `MO-11` could only call `CEILING` on the base pair now has two decided rows (`MO-15` 7 element-kind
changes on the shared labels, `MO-16` 7 animated labels the reference has and the port does not), and `MO-11`'s
note names the deciding pair instead of leaving a bare `CEILING` next to a scored row of the same surface.
`MO-17` is the stability finding: `welcome` reads `CLOSED` on the base pair and `OPEN` on the tooltip pair (2
reference-only animated labels), so the tier's `CLOSED` for that surface rests on a single reading -
neither capture retires the divergence alone, and only a third capture that agrees with one of them can. `MO-18`
is the reproducible half: `/objects/people`, `:command-menu`, `:row-hover` and `:side-panel` carry identical
verdict profiles across both captures, so their divergence readings are not capture noise.

---

## PR tier — generated scored rows

Produced by `permissions/emit-permission-rows.py` (offline by default) from the six tracked
`legs-record-permissions-*.txt` captures under `rust/parity/metadata-op-extra-2026-12-04/`, plus the two
tracked live `__schema` root captures under `rust/parity/core/verb-allowance-2026-12-05/`, and the four-side
reflection window `workflow/reflection-eligibility.json` (`permissions/capture-permission-reflection-eligibility.py`,
which is the only input to `PR-110`..`PR-116`). Ids come from the
tracked map `permissions/permission-row-ids.json`. `--live` adds the role-surface assertion against a booted
port and REFUSES to run while a canonical leg is live (`PR_LIVE=REFUSED`), because that mode needs
`nudge_ui_parity`.

**The batch leg no longer points at the published PR artifact.** `measure-batch-ledger.sh` used to hand every
family the same `--json "$ROW_DIR/$dir/<slug>-rows.json"`, so its offline PR pass wrote the tracked
`pr-rows.json` - the file that holds the LIVE reading - and the batch published offline states as if they were
live (measured: `CLOSED=37 CEILING=42` in the tracked file against the live `68/11`; restored from `f440c63f`,
then guarded in `b7f1c85c`). The emitter now refuses that write (`PR_JSON_WRITE_REFUSED=1`, rc 2), and the leg
was passing the tracked path anyway, so after the guard `ROW_FAMILY_UNJUDGED=1` on every run that had no booted
port: a batch could no longer judge PR at all. Fixed at the caller instead of weakening the guard - PR's offline
leg writes a `mktemp` copy and stamps `PR_JSON_TARGET=scratch published_artifact_present=1`, so it judges
(`PR_LEG_RC=0`, `closed_to_ceiling=31`, `tracked_absent=0`) while `pr-rows.json` is byte-identical across the run
(`md5` before = after, `66dbc3fe…`). Two more facts from the same change: the cleanup line that removed the
scratch copy also listed the shared `rows_json` variable, which for KS/MO is the tracked artifact, and that run
left `ks-rows.json` and `mo-rows.json` showing as `D` in `git status` - restored and re-measured, and the removal
is now PR-only; and the leg's stamp grep carried no `PAIR` term, so `MO_PAIR` - the line that says which capture
pairs contributed and how many restatements were skipped - never reached the batch log, and a pair that vanished
from disk would only have shown up as a shorter tier.

| id | state | divergence | reference | port | anchor |
| --- | --- | --- | --- | --- | --- |
<!-- BEGIN census-pr-rows -->
| PR-2 | OPEN | leg=at-limit-100: no port plane reproduces the reference - ref {'status': '200', 'rows': 100, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 100, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:14 |
| PR-3 | OPEN | leg=at-limit-100: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:21 |
| PR-4 | OPEN | leg=duplicate-target: no port plane reproduces the reference - ref {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:9 |
| PR-5 | OPEN | leg=duplicate-target: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:16 |
| PR-6 | CLOSED | leg=empty-entry: the port's METADATA plane reproduces the reference frame (400, rows=None, codes=['BAD_USER_INPUT'], same quoted wording) | reference {'status': '400', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '400', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 2, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:12 |
| PR-7 | OPEN-PLANE | leg=empty-entry: the port's CORE plane answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} where the reference answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} - the other plane agrees, so this is the stub-root plane split, not a behaviour gap | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:19 |
| PR-8 | OPEN | leg=interleaved-objects: no port plane reproduces the reference - ref {'status': '200', 'rows': 3, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 3, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:11 |
| PR-9 | OPEN | leg=interleaved-objects: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:18 |
| PR-10 | OPEN | leg=non-uuid-string: no port plane reproduces the reference - ref {'status': '400', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '400', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:15 |
| PR-11 | OPEN | leg=non-uuid-string: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:22 |
| PR-12 | OPEN | leg=over-limit-101: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 1, 'words': None, 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 1, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:13 |
| PR-13 | OPEN | leg=over-limit-101: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:20 |
| PR-14 | OPEN | leg=same-object-two-records: no port plane reproduces the reference - ref {'status': '200', 'rows': 2, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 2, 'codes': [], 'errors': 0, 'words': None, 'pkeys': ['canDelete', 'canRead', 'canSoftDelete', 'canUpdate']} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:10 |
| PR-15 | OPEN | leg=same-object-two-records: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt:17 |
| PR-16 | CLOSED | leg=dto-all-flags: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=none, same quoted wording) | reference {'status': '200', 'rows': None, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-leaf-selection.txt:10 |
| PR-17 | CLOSED | leg=dto-leaf-with-selection: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=none, same quoted wording) | reference {'status': '200', 'rows': None, 'codes': [], 'errors': 1, 'words': ['Boolean!', 'canRead'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': [], 'errors': 1, 'words': ['Boolean!', 'canRead'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-leaf-selection.txt:8 |
| PR-18 | CLOSED | leg=dto-typo-suggest: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=none, same quoted wording) | reference {'status': '200', 'rows': None, 'codes': [], 'errors': 1, 'words': ['RecordPermissionsDTO', 'canRead', 'canRed'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': [], 'errors': 1, 'words': ['RecordPermissionsDTO', 'canRead', 'canRed'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-leaf-selection.txt:12 |
| PR-19 | CLOSED | leg=uuid-leaf-with-selection: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=none, same quoted wording) | reference {'status': '200', 'rows': None, 'codes': [], 'errors': 2, 'words': ['RecordPermissionsDTO!', 'UUID!', 'objectMetadataId', 'permissions', 'permissions { ... }'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': [], 'errors': 2, 'words': ['RecordPermissionsDTO!', 'UUID!', 'objectMetadataId', 'permissions', 'permissions { ... }'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-leaf-selection.txt:6 |
| PR-20 | CLOSED | leg=rp-bogus-subfield: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=['GRAPHQL_VALIDATION_FAILED'], same quoted wording) | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['RecordPermissionsDTO', 'notAFlag'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['RecordPermissionsDTO', 'notAFlag'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:106 |
| PR-21 | CLOSED | leg=rp-empty-list-sub: the port's METADATA plane reproduces the reference frame (200, rows=0, codes=none, same quoted wording) | reference {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:105 |
| PR-22 | CLOSED | leg=rp-leaf-no-subfields: the port's METADATA plane reproduces the reference frame (200, rows=None, codes=['GRAPHQL_VALIDATION_FAILED'], same quoted wording) | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['RecordPermissionsDTO!', 'permissions', 'permissions { ... }'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['RecordPermissionsDTO!', 'permissions', 'permissions { ... }'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:104 |
| PR-23 | OPEN | leg=rp-real-pair-sub: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED', 'None,GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': ['Query', 'RecordTargetInput', 'recordPermissions'], 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['Query', 'recordPermissions'], 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED', 'None,GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': ['Query', 'RecordTargetInput', 'recordPermissions'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['Query', 'recordPermissions'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:110 |
| PR-24 | OPEN | leg=rp-real-pair-sub: no port plane reproduces the reference - ref {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | reference {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:108 |
| PR-25 | OPEN | leg=rp-unknown-pair-sub: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED', 'None,GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': ['Query', 'RecordTargetInput', 'recordPermissions'], 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['Query', 'recordPermissions'], 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED', 'None,GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': ['Query', 'RecordTargetInput', 'recordPermissions'], 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': ['Query', 'recordPermissions'], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:109 |
| PR-26 | OPEN | leg=rp-unknown-pair-sub: no port plane reproduces the reference - ref {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | reference {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': [], 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:107 |
| PR-27 | OPEN-PLANE | leg=empty: the port's CORE plane answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} where the reference answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} - the other plane agrees, so this is the stub-root plane split, not a behaviour gap | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:25 |
| PR-28 | CLOSED | leg=empty: the port's METADATA plane reproduces the reference frame (200, rows=0, codes=none, same quoted wording) | reference {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:21 |
| PR-29 | OPEN-PLANE | leg=null-entry: the port's CORE plane answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} where the reference answers {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} - the other plane agrees, so this is the stub-root plane split, not a behaviour gap | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:24 |
| PR-30 | CLOSED | leg=null-entry: the port's METADATA plane reproduces the reference frame (400, rows=None, codes=['BAD_USER_INPUT'], same quoted wording) | reference {'status': '400', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 1, 'words': None, 'pkeys': None} | port {'status': '400', 'rows': None, 'codes': ['BAD_USER_INPUT'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:20 |
| PR-31 | OPEN | leg=one-unknown: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:22 |
| PR-32 | OPEN | leg=one-unknown: no port plane reproduces the reference - ref {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 1, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:18 |
| PR-33 | OPEN | leg=two-unknown: no port plane reproduces the reference - ref {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} vs core {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 2, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': None, 'codes': ['GRAPHQL_VALIDATION_FAILED'], 'errors': 1, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:23 |
| PR-34 | OPEN | leg=two-unknown: no port plane reproduces the reference - ref {'status': '200', 'rows': 2, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} vs metadata {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | reference {'status': '200', 'rows': 2, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | port {'status': '200', 'rows': 0, 'codes': [], 'errors': 0, 'words': None, 'pkeys': None} | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-raw.txt:19 |
| PR-35 | CLOSED | the ref census is unchanged across the legs (objects=38 records=11 -> objects=38 records=11): the probes are read-only, which is what lets this file be re-run in a gate | reference objects=38 records=11 | port objects=0 records=0 | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:1 |
| PR-36 | CEILING | the port census reads objects=0 records=0 before and objects=0 records=0 after the legs, so the probe wrote nothing - but objects=0 means there was nothing to write either, so this is NOT evidence of write-safety on that side | reference objects=38 records=11 | port objects=0 records=0 | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:1 |
| PR-38 | CLOSED | RESOLVE_PORT resolved a genuine pair (record=6c32b320-2767-4105-9616-1cb67502542a), so that side's `rp-real-pair-sub` leg asks with real ids and its verdict scores nesting, not UUID coercion | reference 5ce57075-dffa-4c86-9703-1b6cf6c5fdf7 | port 6c32b320-2767-4105-9616-1cb67502542a | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:103 |
| PR-37 | CLOSED | RESOLVE_REF resolved a genuine pair (record=5ce57075-dffa-4c86-9703-1b6cf6c5fdf7), so that side's `rp-real-pair-sub` leg asks with real ids and its verdict scores nesting, not UUID coercion | reference 5ce57075-dffa-4c86-9703-1b6cf6c5fdf7 | port 6c32b320-2767-4105-9616-1cb67502542a | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-nesting.txt:93 |
| PR-96 | CLOSED | the port resolves `objectRecordCounts` itself now: 38 entries for 38 declared objects, one entry per object including the ones holding no rows, and the count is the whole table rather than the API-visible list - which is what the reference does (38 entries, 36 of them zero, 11 records, and companies counts=10 visible=2 where its counts exceed the visible rows). Both sides are counted by the same root, so the before/after census is a like-for-like read | reference objects=38 entries=38 records=11 zeroEntries=36 | port objects=38 entries=38 core=companies:0 people:1 | rust/crates/server/src/metadata/api/handlers.rs:144 |
| PR-39 | CLOSED | `createOneRole`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-40 | CLOSED | `deleteOneRole`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-41 | CLOSED | `updateOneRole`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-42 | CLOSED | `updateWorkspaceMemberRole`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-43 | CLOSED | `updateWorkspaceMemberSettings`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-44 | CLOSED | `upsertRowLevelPermissionRules`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-45 | CLOSED | `upsertObjectPermissions`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-46 | CLOSED | `upsertFieldPermissions`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-47 | CLOSED | `upsertPermissionFlags`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-48 | CLOSED | `assignRoleToAgent`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-49 | CLOSED | `assignRoleToApiKey`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-50 | CLOSED | `removeRoleFromAgent`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-51 | CLOSED | `approveApplicationIframeMediaPermissions`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-52 | CLOSED | `updateWorkspaceIframeMediaPermissions`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-53 | CLOSED | `completeWorkspaceMemberProfilePictureUpload`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-54 | CLOSED | `getRole`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-55 | CLOSED | `getRoles`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-56 | CLOSED | `getPermissionFlags`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-57 | CLOSED | `recordPermissions`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-58 | CLOSED | `agentChatChannelRoles`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-59 | CLOSED | `getApiKeyRoles`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-60 | CLOSED | `workspaceApplicationConnectedMemberCounts`: declared on the SAME plane (metadata) by both sides | reference declared on metadata | port declared on metadata | rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json (ref) + rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (port) |
| PR-97 | CLOSED | the reference declares predicates as a SIBLING list, not under the rule, and the port declares the same three lists with the same wrapper chains (`NON_NULL->LIST->NON_NULL->OBJECT:RowLevelPermission*`), with the same seven fields on `RowLevelPermissionRule`. PR-90's premise - that a null `rules[].predicates` is a missing field - is withdrawn: neither schema carries that field, so the shape is conformant and this leg is what keeps it that way | reference 3 result lists, rule type 7 fields, nested predicates=absent | port 3 result lists, rule type 7 fields, nested predicates=absent | rust/parity/coverage-census-2026-12-05/permissions/rls-schema-contract.json |
| PR-98 | OPEN | this root accepts an undeclared payload subfield: `rules{ notAFieldAtAll }` reaches execution and answers `Role not found`, while the reference answers `Cannot query field "notAFieldAtAll" on type "RowLevelPermissionRule".`. This is not a validator that checks nothing - the same unknown subfield under `__type` is refused by both sides (`ref: Cannot query field "notAFieldAtAll" on type "__Type".` / `port: Cannot query field "notAFieldAtAll" on type "__Type".`) and so is an unknown root, and the port refuses `notAFieldAtAll` under `getViews` - so the gap is per root, and it is not mutation specific: `getRoles`, `getPermissionFlags` and `webhooks` (queries) answer data for the same bogus field. The property that predicts it is ROOT_FIELDS membership, scored by the `payload-walk-coverage` leg below (PR-100): `unknown_root_rejection` is only the root-name guard, and a root with no (root, type) entry never gets a parent type to refuse against | reference http=200 Cannot query field "notAFieldAtAll" on type "RowLevelPermissionRule". | port http=200 Role not found (control: __type subfield refused on both) | rust/crates/server/src/metadata/api/selection.rs:4323 (`ROOT_FIELDS` - the entry `upsertRowLevelPermissionRules` lacks); rust/parity/coverage-census-2026-12-05/permissions/rls-schema-contract.json |
| PR-99 | CEILING | the reference refuses the list it declares: `Row level permission predicate feature is disabled` where the port answers `Role not found`. The gates differ but the difference is not scoreable as a divergence: the refusal is not workspace feature DATA - a read-only SELECT of the reference's core.featureFlag returns ? rows () and none names RLS or predicates, so the flag lives in the reference engine's code/env and cannot be read from a read-only reference. Until its state is known, `port serves predicates without the gate` and `port has the gate on` are the same observation | reference http=200 Row level permission predicate feature is disabled | port http=200 Role not found | rust/parity/coverage-census-2026-12-05/permissions/rls-schema-contract.json (`referenceFeatureFlagCensus`) |
| PR-100 | OPEN | the port's declared-field walk descends through `ROOT_FIELDS` (selection.rs:4323), and 64 roots the reference declares are not in it (55 of 299 mutations, 9 of 162 queries). `is_validated_root` (selection.rs:13844) also accepts ARG_SPECS names, but that only feeds the argument rules - with no (root, type) entry the walk has no parent type to refuse against, so an undeclared subfield reaches execution. Live witness from one window: the reference refuses the bogus subfield on 5/5 probes, the port on 1/5, and the one the port does refuse is getViews - the only probed root in ROOT_FIELDS, which is what makes this a coverage gap rather than a missing validator. The names are published in `permissions/unvalidated-roots.json` (regenerated by this leg); the first six are navigationMenuItem, validationRules, validationRulesReadingField, fields, getRole, accessGroupPropagationProgress | reference declares 162 query + 299 mutation roots; refuses 5/5 probes | port refuses 1/5 probes; 64 roots absent from ROOT_FIELDS | rust/crates/server/src/metadata/api/selection.rs:4323 (`ROOT_FIELDS`), :13844 (`is_validated_root`) |
| PR-101 | OPEN | a codegen that introspects through `__schema` sees an object type with NO fields: the port answers `fields: null` for all 272 OBJECT types (0 populated), where the reference populates 378/378 and names 2719 fields. This is not the registry - the same port answers `__type(name:"ObjectRecordCount"){fields{name}}` with both field names, and the same walk resolves `kind` and `name` for every type - it is the walk's own node map, which matches only `name` and `kind` and writes Null for anything else. Depth is not the cause either: `fields{name}`, `fields{name type{kind}}` and a four-level `ofType` chain all come back null, so no selection shape recovers them. The same node map drops `enumValues` with them: the port's metadata walk answers labels for 0/110 ENUM types (0 labels total) where the reference answers 112/112 (769). The port's CORE-plane walk is not affected - 125 labels over 23 enums, identical to the reference's core reading of 125 over 23 - so this is the metadata node map rather than introspection as a whole, and one fix site closes both projections. Captured 2026-12-06T04:52:39Z | reference objects=378/378 fields=2719 nullType=0 | port objects=0/272 fields=0 nullType=0 | rust/crates/server/src/metadata/api/selection.rs:13392 (the walk emits name/kind only; the per-type path at selection.rs:13337 does answer fields) |
| PR-102 | OPEN | closing PR-96 put a real resolver behind `objectRecordCounts`, but the type it returns is still declared by name only: the port names both fields and resolves `type: null` for both of them (port `objectNamePlural:null totalCount:null`) where the reference resolves `objectNamePlural:NON_NULL:None->SCALAR:String totalCount:NON_NULL:None->SCALAR:Int`. The object-type table carries `(name, [fieldNames], [inputNames])` with no per-field type, so a client that builds from `__type` gets two fields it cannot type. The same failure is measured on two unrelated types in the same window - `RowLevelPermissionPredicate.operand` and four of sixteen `WorkspaceMember` fields - so this is the table, not this root. The class includes the two enum leaves the rls legs answer through: RowLevelPermissionPredicate.operand:RowLevelPermissionPredicateOperand, RowLevelPermissionPredicateGroup.logicalOperator:RowLevelPermissionPredicateGroupLogicalOperator are ENUM-typed on the reference and type-null on the port, while `__type(name:)` on those same enums returns the full label set on both sides - the name is registered, the field's link to it is not | reference objectNamePlural:NON_NULL:None->SCALAR:String totalCount:NON_NULL:None->SCALAR:Int | port objectNamePlural:null totalCount:null | rust/crates/server/src/metadata/api/handlers.rs:144 -> the declared shape lives in the object-type table at rust/crates/server/src/metadata/api/selection.rs:2344 |
| PR-61 | CLOSED | legs-record-permissions-dto.txt: 4 reference shapes vs 4 port shapes - the port declares the same types, kinds and field types as the reference, declared in a different order on RecordPermissionsDTO/RecordPermissionsResult (same members, different introspection order - not scored as a gap); RecordPermissionsObjectDTO is absent on both sides | reference RecordPermissionsResult, RecordPermissionsDTO, RecordPermissionsObjectDTO, RecordTargetInput | port RecordPermissionsResult, RecordPermissionsDTO, RecordPermissionsObjectDTO, RecordTargetInput | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-dto.txt |
| PR-62 | CLOSED | legs-record-permissions-typerefs.txt: 3 reference shapes vs 3 port shapes - the port declares the same types, kinds and field types as the reference, declared in a different order on RecordPermissionsDTO/RecordPermissionsResult (same members, different introspection order - not scored as a gap) | reference RecordPermissionsResult, RecordPermissionsDTO, RecordTargetInput | port RecordPermissionsResult, RecordPermissionsDTO, RecordTargetInput | rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-typerefs.txt |
| PR-63 | CLOSED | reference declares mutation `createOneRole`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-64 | CLOSED | reference declares mutation `deleteOneRole`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-65 | CLOSED | reference declares mutation `updateOneRole`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-66 | CLOSED | reference declares mutation `updateWorkspaceMemberRole`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-67 | CLOSED | reference declares mutation `updateWorkspaceMemberSettings`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-68 | CLOSED | reference declares mutation `upsertRowLevelPermissionRules`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-69 | CLOSED | reference declares mutation `upsertObjectPermissions`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-70 | CLOSED | reference declares mutation `upsertFieldPermissions`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-71 | CLOSED | reference declares mutation `upsertPermissionFlags`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-72 | CLOSED | reference declares mutation `assignRoleToAgent`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-73 | CLOSED | reference declares mutation `assignRoleToApiKey`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-74 | CLOSED | reference declares mutation `removeRoleFromAgent`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-75 | CLOSED | reference declares mutation `approveApplicationIframeMediaPermissions`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-76 | CLOSED | reference declares mutation `updateWorkspaceIframeMediaPermissions`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-77 | CLOSED | reference declares mutation `completeWorkspaceMemberProfilePictureUpload`; port __schema serves it | reference declared | port declared | live __schema{mutationType{fields{name}}} |
| PR-78 | CLOSED | reference declares query `getRole`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-79 | CLOSED | reference declares query `getRoles`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-80 | CLOSED | reference declares query `getPermissionFlags`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-81 | CLOSED | reference declares query `recordPermissions`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-82 | CLOSED | reference declares query `agentChatChannelRoles`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-83 | CLOSED | reference declares query `getApiKeyRoles`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-84 | CLOSED | reference declares query `workspaceApplicationConnectedMemberCounts`; port __schema serves it | reference declared | port declared | live __schema{queryType{fields{name}}} |
| PR-86 | OPEN | REGRESSION: the port served records that its own object permission says are unreadable - the read-off no longer reaches the record path | reference unaskable without a permission write to twenty_ref (read-only) | port http=200 code=-, rows=3 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-87 | OPEN | REGRESSION: the marked rows and the served rows no longer agree, so the rule is not being compiled into the record query | reference unaskable without a permission write to twenty_ref (read-only) | port served=3 marked=2 live=3 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-88 | OPEN | REGRESSION: an unmatched row-level predicate no longer filters, so the engine is treating the rule as allow-all | reference unaskable without a permission write to twenty_ref (read-only) | port served=3 http=200 of live=3 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-89 | CLOSED | the leg undoes itself and proves it - this is what makes an enforcement leg safe to run inside a gate (v2 left the fixture without its Admin roleTarget) | reference unaskable without a permission write to twenty_ref (read-only) | port 1 live rows back to baseline 1, rule_rows=0, predicate_rows=0, denied_perm_rows=0, roleTarget=1->1 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-90 | CEILING | the row-level-permission behaviour leg did not answer this batch: the rule mutation never answered, so the echo was not observed (error=Cannot query field "predicates" on type "RowLevelPermissionRule".) | reference unaskable without a permission write to twenty_ref (read-only) | port not queried | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-91 | CLOSED | one canReadFieldValue=false row removes the field from the record list rather than denying the list: every sibling key and the row count survive, so the mask is applied per column at selection time | reference unaskable without a permission write to twenty_ref (read-only) | port 2 records served with jobTitle on 0 of them (baseline 1/1), keys/record 15 vs 16, label still on 2 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-92 | CLOSED | asking for the hidden field by name is refused and the refusal NAMES the field: the port folds unreadable into the same 400 as unknown, so a caller cannot tell a masked field from a misspelled one - the shape the ledger has no row for until now | reference unaskable without a permission write to twenty_ref (read-only) | port ?fields=id,jobTitle,position -> http=400 "'fields' parameter invalid. Unknown or unreadable fields on 'person': " while ?fields=id,position -> 200 (2 rows); before the flip the hidden selection answered 200 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-93 | CLOSED | canUpdateFieldValue=false is enforced per field on the write path, independently of the read flag: the hidden write is refused with the field named, a sibling write on the same record succeeds, and the read/write flags do not substitute for each other | reference unaskable without a permission write to twenty_ref (read-only) | port PATCH jobTitle -> 403 PERMISSION_DENIED "Entity performing the request does not have permission: no permission ", PATCH position on the same record -> 200; with read back ON and write OFF the field is served again (2/2) and PATCH still -> 403 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-94 | CLOSED | the object's label identifier field cannot be hidden from reads: the port turns a read-off on it into an update restriction (restrict.rs:67-71), measured as the label still served while the write to it is refused with the field named | reference unaskable without a permission write to twenty_ref (read-only) | port read-off on the label field name: still served on 2/2 records, ?fields=id,name -> 200, PATCH name -> 403 | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-95 | CLOSED | the field legs undo themselves: the mask is lifted through the mutation (the permission cache is version-keyed, so a bare row delete would leave the mask answering), the rows are removed, and the census proves the workspace is back to what it was | reference unaskable without a permission write to twenty_ref (read-only) | port 1 records back to the 1-row baseline with jobTitle on 1, fieldPermission rows for this role+object=0, roleTarget=1->1, swept at entry: 0 perm(s), 0 marker person(s) | rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py |
| PR-103 | OPEN | leg=vartype-nonsense plane=CORE: the reference emits 2 validation errors and the port 1. The message the port is missing is `Unknown type "DefinitelyNotAType123".` - a name the error-count rows could not carry, and the same omission on the CORE plane means it is the validator, not the stub root | reference ['Unknown type "DefinitelyNotAType123".', 'Variable "$x" is never used in operation "Q".'] | port ['Variable "$x" is never used in operation "Q".'] | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-104 | OPEN | leg=vartype-nonsense plane=METADATA: the reference emits 2 validation errors and the port 1. The message the port is missing is `Unknown type "DefinitelyNotAType123".` - a name the error-count rows could not carry, and the same omission on the METADATA plane means it is the validator, not the stub root | reference ['Unknown type "DefinitelyNotAType123".', 'Variable "$x" is never used in operation "Q".'] | port ['Variable "$x" is never used in operation "Q".'] | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-105 | OPEN | leg=vartype-metadata-input plane=CORE: the reference emits 2 validation errors and the port 1. The message the port is missing is `Unknown type "WorkspaceWhereInput".` - a name the error-count rows could not carry, and the same omission on the CORE plane means it is the validator, not the stub root | reference ['Unknown type "WorkspaceWhereInput".', 'Variable "$w" is never used in operation "Q".'] | port ['Variable "$w" is never used in operation "Q".'] | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-106 | OPEN | leg=vartype-metadata-input plane=METADATA: the reference emits 2 validation errors and the port 1. The message the port is missing is `Unknown type "WorkspaceWhereInput". Did you mean "WorkspaceNameAndId"?` - a name the error-count rows could not carry, and the same omission on the METADATA plane means it is the validator, not the stub root | reference ['Unknown type "WorkspaceWhereInput". Did you mean "WorkspaceNameAndId"?', 'Variable "$w" is never used in operation "Q".'] | port ['Variable "$w" is never used in operation "Q".'] | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-107 | OPEN | leg=vartype-in-root plane=CORE: the reference emits 2 validation errors and the port 1. The message the port is missing is `Unknown type "RecordTargetInput".` - a name the error-count rows could not carry, and the same omission on the CORE plane means it is the validator, not the stub root | reference ['Cannot query field "recordPermissions" on type "Query".', 'Unknown type "RecordTargetInput".'] | port ['Cannot query field "recordPermissions" on type "Query".'] | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-108 | CLOSED | plane=CORE: `__type(name:"RecordTargetInput")` is `null` on the reference and `null` on the port - neither plane declares it, so the port's silence cannot be explained by a leaked registration - there is no local type for the validator to have found | reference null | port null | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-109 | CLOSED | plane=METADATA: `__type(name:"RecordTargetInput")` is `present` on the reference and `present` on the port - both planes declare it here, so an `Unknown type` diagnostic on this plane can only come from a name absent on both - and the `vartype-nonsense`/`vartype-metadata-input` legs above use exactly such names and still get silence from the port | reference present | port present | rust/parity/metadata-op-extra-2026-12-04/legs-core-validation-breadth.txt |
| PR-110 | CLOSED | `PermissionFlagType` label sets compared per-type on the metadata plane in one window: reference 27 labels, port 27, the sets are equal. The same name's labels in the aggregate `__schema` walk are ref 27 / port 0 - the walk half is scored once, in `rls-schema/schema-walk-fields`, because both projections fail or hold at the same node map | reference core absent(0), metadata per-type(27) | port core absent(0), metadata per-type(27) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.PermissionFlagType.labels`); walk node map rust/crates/server/src/metadata/api/selection.rs:13392 |
| PR-111 | CLOSED | `RowLevelPermissionPredicateGroupLogicalOperator` label sets compared per-type on the metadata plane in one window: reference 2 labels, port 2, the sets are equal. The same name's labels in the aggregate `__schema` walk are ref 2 / port 0 - the walk half is scored once, in `rls-schema/schema-walk-fields`, because both projections fail or hold at the same node map | reference core absent(0), metadata per-type(2) | port core absent(0), metadata per-type(2) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.RowLevelPermissionPredicateGroupLogicalOperator.labels`); walk node map rust/crates/server/src/metadata/api/selection.rs:13392 |
| PR-112 | CLOSED | `RowLevelPermissionPredicateOperand` label sets compared per-type on the metadata plane in one window: reference 16 labels, port 16, the sets are equal. The same name's labels in the aggregate `__schema` walk are ref 16 / port 0 - the walk half is scored once, in `rls-schema/schema-walk-fields`, because both projections fail or hold at the same node map | reference core absent(0), metadata per-type(16) | port core absent(0), metadata per-type(16) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.RowLevelPermissionPredicateOperand.labels`); walk node map rust/crates/server/src/metadata/api/selection.rs:13392 |
| PR-113 | CLOSED | `WorkflowActionType` label sets compared per-type on the metadata plane in one window: reference 23 labels, port 23, the sets are equal. The same name's labels in the aggregate `__schema` walk are ref 23 / port 0 - the walk half is scored once, in `rls-schema/schema-walk-fields`, because both projections fail or hold at the same node map | reference core absent(0), metadata per-type(23) | port core absent(0), metadata per-type(23) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.WorkflowActionType.labels`); walk node map rust/crates/server/src/metadata/api/selection.rs:13392 |
| PR-114 | CLOSED | `WorkflowRunStatus` label sets compared per-type on the core plane in one window: reference 7 labels, port 7, the sets are equal. The same name's labels in the aggregate `__schema` walk are ref 0 / port 0 - the walk half is scored once, in `rls-schema/schema-walk-fields`, because both projections fail or hold at the same node map | reference core per-type(7), metadata absent(0) | port core per-type(7), metadata absent(0) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.WorkflowRunStatus.labels`); walk node map rust/crates/server/src/metadata/api/selection.rs:13392 |
| PR-115 | CEILING | `WorkflowStepStatus` answers `__type: null` with no errors on 4 of 4 sides (port/core, port/metadata, reference/core, reference/metadata) - so the label set is not public on either implementation, and parity of the VALUES is unscoreable through reflection on this window. That is the measured reason, not the earlier unprobed one; captured 2026-12-06T04:52:39Z | reference core absent(0), metadata absent(0) | port core absent(0), metadata absent(0) | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json (`named.WorkflowStepStatus`) |
| PR-116 | CLOSED | the field-name sets of the 5 rls types match on both sides (count ref/port, same window): ObjectRecordCount 2/2, RowLevelPermissionPredicate 14/14, RowLevelPermissionPredicateGroup 11/11, RowLevelPermissionRule 7/7, UpsertRowLevelPermissionRulesResult 3/3; no field name is side-only. `operand` and `logicalOperator` are ENUM-typed on both sides by NAME, so the label sets above and this leg together are what a client needs; the per-field TYPE still fails to resolve for 4 port fields (ObjectRecordCount.objectNamePlural, ObjectRecordCount.totalCount, RowLevelPermissionPredicate.operand, RowLevelPermissionPredicateGroup.logicalOperator), which is `rls-schema/type-field-resolve`, not a new row. Captured 2026-12-06T04:35:56Z | reference 5 types, names ObjectRecordCount 2/2, RowLevelPermissionPredicate 14/14, RowLevelPermissionPredicateGroup 11/11, RowLevelPermissionRule 7/7, UpsertRowLevelPermissionRulesResult 3/3 | port side-only names: none; unresolved field types 4 | rust/parity/coverage-census-2026-12-05/permissions/rls-schema-contract.json (`sides.*.types`) |
<!-- END census-pr-rows -->
PR_TALLY rows=61 CLOSED=36 OPEN=6 OPEN-PLANE=10 CEILING=9 leg_files=6 live=0
PR_IDS new=0 persisted=False path=rust/parity/coverage-census-2026-12-05/permissions/permission-row-ids.json

**What the PR family actually found, stated as a verdict rather than a count.** The reference's role and
row-level-permission ROOT SURFACE is fully declared by the port on the same plane - all 15 mutations and all
7 queries, `PR-39`..`PR-60`, all `CLOSED`, measured from two tracked `__schema` captures
(`ci-schema-roots.json` port / `ci-ref-census.json` reference) rather than a grep of `selection.rs`. What is
NOT closed is behaviour. `recordPermissions` resolves real rows on the port's CORE plane and returns an empty
list on its metadata plane (`OPEN-PLANE` x10), and six rows across four legs disagree with the reference on
every captured plane: `non-uuid-string` (`PR-10` metadata, `PR-11` core) and `rp-real-pair-sub` (`PR-23` core,
`PR-24` metadata), where the reference refuses at parse time (http 400 `GRAPHQL_VALIDATION_FAILED`) and the
port answers at execution time (http 200 with `BAD_USER_INPUT`), plus `rp-bogus-subfield` (`PR-20`) and
`rp-leaf-no-subfields` (`PR-22`), whose CORE plane was never captured - so for those two the question "does
the plane move fix it" is unmeasured, not answered. Nine rows are `CEILING`: four `leaf-selection` legs
(`PR-16`..`PR-19`) and the two `TYPE`-shape files (`PR-61`, `PR-62`) are reference-only captures, and three
context rows (`PR-36`..`PR-38`) say the leg cannot decide what it appears to - `RESOLVE_REF` and `RESOLVE_PORT`
never found a real record, so `rp-real-pair-sub` compared the literal string `unresolved`, and the port-side
census read `objects=0 records=0` before and after, which proves no write only because there was nothing to
write.

There is still NO row-level-rule behavioural leg: `upsertRowLevelPermissionRules` writes, so closing it
needs a seeded workspace, a record census before and after applying a rule, and a restore. That is the
`--live` mode's remaining job and it is not run here - a canonical leg held the gate for the whole pass.


## The FO family - `/metadata` field ORDER, scored offline from two fresh tracked halves

The tier existed as one narrative row (`CC-30`, "one mechanism, 10 names") whose count came from the twelve
types a single batch happened to register, and whose stated cause - "every field list is stored as a
`BTreeMap` or built with a `.sort()`" - is not what the tree does. `rust/parity/coverage-census-2026-12-05/
field-order/emit-field-order-rows.py` now scores it from `ref-field-order.json` + `port-field-order.json`
(both captured 2026-12-06T03:39:17Z, one window, one single-root `__type(name:)` per name on each side), and
`measure-batch-ledger.sh` refreshes the region below on every batch, so the numbers here cannot rot into prose.
<!-- BEGIN census-fo-rows -->
| FO-1 | CLOSED | 0 of 480 type/plane field lists come back in a different ORDER than the reference (0 of them are the port answering alphabetically), and the TYPE emission path carries 0 runtime sort(s) - so a type's order is the order the registry arrays are written in (the ROOT lists are separate: 1 runtime sort at `operation_kind:194`) | 480 shared names walked, [id, firstName, lastName, email, isEmailVerified, disabled, ...] | 480 of 480 names resolve on the port, [id, firstName, lastName, email, isEmailVerified, disabled, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 `type_fields_answer` emits `fields.to_vec()` (registry array order), 13 `.sort` sites elsewhere in the file |
| FO-2 | CLOSED | every OBJECT `fields` list that both planes resolve agrees with the reference, in members and in order (a member-set disagreement counts here too and is pinned individually by its own id below, so it is never reported as an order gap) | 255 OBJECT types resolvable on both sides | 0 of 255 differ by ORDER, 0 by MEMBERS | rust/crates/server/src/metadata/api/selection.rs:13631 `type_fields_answer` / :13698 `input_fields_answer` |
| FO-3 | OPEN | every INPUT_OBJECT `inputFields` list that both planes resolve agrees with the reference, in members and in order (a member-set disagreement counts here too and is pinned individually by its own id below, so it is never reported as an order gap) | 225 INPUT_OBJECT types resolvable on both sides | 0 of 225 differ by ORDER, 2 by MEMBERS | rust/crates/server/src/metadata/api/selection.rs:13631 `type_fields_answer` / :13698 `input_fields_answer` |
| FO-4 | CLOSED | `Mutation.fields` order - first differing index 309 of 309; members agree (309 of 309 shared, 309 served) so only the sort separates them - port list alphabetical=False, reference alphabetical=False | [addQueryToEventStream, removeQueryFromEventStream, createPageLayoutWidget, updatePageLayoutWidget, destroyPageLayoutWidget, createPageLayoutTab, ...] | [addQueryToEventStream, removeQueryFromEventStream, createPageLayoutWidget, updatePageLayoutWidget, destroyPageLayoutWidget, createPageLayoutTab, ...] | rust/crates/server/src/metadata/api/operation_kind.rs:194 `roots_of_kind` merges `ROOT_KINDS` + `service::STUB_ROOTS` then `served.sort_unstable` (1 runtime sort(s) in the function) |
| FO-5 | CLOSED | `Query.fields` order - first differing index 163 of 163; members agree (163 of 163 shared, 163 served) so only the sort separates them - port list alphabetical=False, reference alphabetical=False | [applicationSdkClientChecksums, isApplicationStopped, getPageLayoutWidgets, getPageLayoutWidget, getPageLayoutTabs, getPageLayoutTab, ...] | [applicationSdkClientChecksums, isApplicationStopped, getPageLayoutWidgets, getPageLayoutWidget, getPageLayoutTabs, getPageLayoutTab, ...] | rust/crates/server/src/metadata/api/operation_kind.rs:194 `roots_of_kind` merges `ROOT_KINDS` + `service::STUB_ROOTS` then `served.sort_unstable` (1 runtime sort(s) in the function) |
| FO-6 | CLOSED | `Workspace.fields` order - first differing index 63 of 63 | [id, displayName, logo, logoFileId, inviteHash, deletedAt, ...] | [id, displayName, logo, logoFileId, inviteHash, deletedAt, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 (object emission) / :13698 (input emission) |
| FO-7 | CLOSED | `View.fields` order - first differing index 37 of 37 | [id, universalIdentifier, applicationId, isSystemSideEffect, name, objectMetadataId, ...] | [id, universalIdentifier, applicationId, isSystemSideEffect, name, objectMetadataId, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 (object emission) / :13698 (input emission) |
| FO-8 | CLOSED | `Application.fields` order - first differing index 35 of 35 | [id, name, description, logoFileId, version, universalIdentifier, ...] | [id, name, description, logoFileId, version, universalIdentifier, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 (object emission) / :13698 (input emission) |
| FO-9 | CLOSED | `UpdateWorkspaceInput.inputFields` order - first differing index 33 of 33 | [subdomain, customDomain, displayName, logo, inviteHash, isPublicInviteLinkEnabled, ...] | [subdomain, customDomain, displayName, logo, inviteHash, isPublicInviteLinkEnabled, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 (object emission) / :13698 (input emission) |
| FO-10 | CLOSED | the remaining 0 divergent pairs, not individually pinned | 480 shared names walked | 0 divergent pairs in total | field-order/ref-field-order.json + port-field-order.json |
| FO-11 | CLOSED | `UserWorkspace.fields` was filed as the divergence that an authored-order fix alone would not clear; this window measures the lists order-equal (first differing index 13 of 13, members 13 shared of 13) - the second mechanism is gone, measured | [id, user, userId, locale, inboxNotificationLevel, isInboxNotificationPreviewEnabled, ...] | [id, user, userId, locale, inboxNotificationLevel, isInboxNotificationPreviewEnabled, ...] | rust/crates/server/src/metadata/api/selection.rs:13640 (object emission) / :13698 (input emission) |
| FO-12 | OPEN | `CreateViewInput.inputFields` differs by MEMBERS, not order (port +3 / -0) | ref_only=(none) (21 fields) | port_only=isPrivate isSystemSideEffect universalIdentifier (24 fields) | rust/crates/server/src/metadata/api/selection.rs:13698 `INPUT_TYPES` entry for `CreateViewInput` |
| FO-13 | OPEN | `UpdateViewInput.inputFields` differs by MEMBERS, not order (port +1 / -0) | ref_only=(none) (20 fields) | port_only=isPrivate (21 fields) | rust/crates/server/src/metadata/api/selection.rs:13698 `INPUT_TYPES` entry for `UpdateViewInput` |
| FO-14 | OPEN | the aggregate `__schema{types{fields}}` walk resolves nothing on the port, so this tier is only measurable as one `__type(name:)` round-trip per type | 378/730 types list fields, 225 list inputFields | 0/618 types list fields, 0 list inputFields | rust/crates/server/src/metadata/api/selection.rs:13520 `introspection_schema_answer` |
| FO-15 | CLOSED | instrument property: the two halves are contemporaneous, so a row here is a two-sided reading and not a port answer compared against last week's reference | capturedAt 2026-12-06T14:19:44Z | capturedAt 2026-12-06T14:19:47Z | field-order/README.md capture recipe |
| FO-16 | CLOSED | instrument property: `includeDeprecated` moves the same number of root fields on both planes, so the order comparison is not filtered on one side only | Mutation 299->309, Query 162->163, Subscription 5->5 | Mutation 299->309, Query 162->163, Subscription 5->5 | rust/crates/server/src/metadata/api/selection.rs:13664 `include_deprecated(selection)` |
| FO-17 | CLOSED | instrument property: both halves are newer than the last change inside the authored field lists (`366d3b73` via `git log -L`), so an order row here is a reading of this tree and not of a superseded one | halves captured 2026-12-06T14:19:44Z / 2026-12-06T14:19:47Z | authored order last changed 2026-12-06T12:25:29Z; projection objects 246/246 equal (0 still alphabetical), inputs 216/225 equal (0 still alphabetical) | rust/crates/server/src/metadata/api/selection.rs:35 `TYPE_REGISTRY` / :9226 `INPUT_TYPES` |
<!-- END census-fo-rows -->
FO_TALLY rows=17 CLOSED=13 OPEN=4 CEILING=0 pairs_divergent=0 pairs_walked=480 member_set_diffs=2 non_alphabetical=0 selection_sort_sites=13 field_path_sort_sites=0 root_path_sort_sites=1 roots_sort_at=rust/crates/server/src/metadata/api/operation_kind.rs:194
FO_XCHECK shared=480 ref_only=0 port_only=0 window_delta_s=3 aggregate_resolved_port=0 anchors_missing=(none)
FO_IDS map=created new=0 path=rust/parity/coverage-census-2026-12-05/field-order/fo-row-ids.json
FO_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0 tracked_rows=17 measured_rows=17
FO_RETIREMENT re_emitted=1 ids=FO-11 note=conditional ids the map still holds are re-emitted with a measured state instead of dropping out of the tally
FO_FRESHNESS authored_lists=486 const_spans=(35, 2764)+(9226, 11935) touch=366d3b73 touch_method=-L touch_utc=2026-12-06T12:25:29Z halves_utc=2026-12-06T14:19:44Z/2026-12-06T14:19:47Z halves_stale=0 object_equal=246/246 object_alpha_remaining=0 input_equal=216/225 input_alpha_remaining=0

**What the family says, as a verdict.** The order claim this family was filed for is CLOSED on the
`2026-12-06T14:19:44Z` halves: **0 of the 480 shared type/plane field lists** come back in a different order than
the reference (`FO_TALLY pairs_divergent=0 pairs_walked=480`, `FO_XCHECK shared=480 ref_only=0 port_only=0
window_delta_s=3`), and the source side agrees - `FO_FRESHNESS object_equal=246/246 input_equal=216/225
non_alphabetical=0` measured against the newest commit inside the authored const spans (`366d3b73`, 12:25:29Z),
with both halves captured 1h54m later. The earlier verdict on this page read "alphabetical on 293 of the 294
pairs, `pairs_divergent=294`"; that was true of the registry as it stood before the reorder, and `FO-1`/`FO-2`/
`FO-10`/`FO-11` now carry the current numbers instead. `type_fields_answer` still emits `fields.to_vec()`
(`selection.rs:13494`) and the emission path to `introspected_type_ref_answer` contains **0** `.sort` calls
(`field_path_sort_sites=0`), so the parity came from authoring, not from a sort being added: the file's sort sites
went 4 to 13 and every one of them is a suggestion path (`widget_configuration_typename:12057`,
`enum_suggestion:12517`, `did_you_mean:12559`, `union_fragment_suggestion:12810`) or the `member_names` test
helper (:17323-:17467) plus one test body (:19576). `FO-11` was the pair that an authored-order fix alone would
not have cleared - `UserWorkspace.fields` was neither the reference's order nor sorted on the port - and this
window measures it order-equal (first differing index 13 of 13, 13 of 13 members shared), so that second mechanism
is gone as measured, not as assumed. What is still OPEN is a different class: `FO-3` counts 2 of 225 INPUT_OBJECTs
whose **members** differ, pinned as `FO-12` (`CreateViewInput`: port adds `isPrivate`, `isSystemSideEffect`,
`universalIdentifier`) and `FO-13` (`UpdateViewInput`: port adds `isPrivate`), both closed only by editing the
`INPUT_TYPES` declarations at `selection.rs:13698` - a file this lane does not own, so it is routed, not edited.
`FO-14` is the aggregate `__schema{types{fields{name}}}` walk resolving nothing on the port while the reference
resolves it, which needs a decision on `introspection_schema_answer` (`selection.rs:13520`).

**Why the halves are new files rather than the tracked `cc-field-shapes-*` pair.** That pair is the right
artifact for the TYPE-chain work (CC-23/CC-27) and is untouched here, but its input-field lists do not
reproduce: both halves list 9 `RunAgentInput` input fields while a live `__type` on the reference and on the
port both answer 7 today - the same for `IndexFilter.isCustom`, `EnqueueJobsInput.payloads`,
`ListAppConnectionsInput.visibility`, `Create`/`UpdateNavigationMenuItemInput.folderId` and
`UpdateViewFieldGroupInputUpdates.deletedAt`. Compared against that stale half the port appears to be missing
seven input fields; measured fresh on both sides the member-set divergences are exactly the two `FO-12`/`FO-13`
rows, both port-EXTRA. The cause of the drift is unmeasured (the reference container was not restarted inside
that window), so it is recorded as a capture-integrity limit, not as a parity finding: the FO legs read only
the fresh halves, and `FO-15` fails the batch if the two halves ever stop being contemporaneous.

**How the family got its teeth.** Both CLOSED rows were flipped and re-measured, and the legs report the
movement rather than a green-by-default: `FO-15` with one half's `capturedAt` moved 10 minutes, and `FO-16`
with one root's `withDeprecated` count changed on one side only. See the flip block in
`field-order/README.md` for the exact edits and the rc each produced.

## The UI family — DOM/geometry parity, scored offline from the tracked `ui-tier` runs

This tier had no counted row at all: `rust/UI_PARITY.md` carries a 1483-line `GENERATED ui-parity-diff` block
that is a lane narrative (no state cell, no id), and `measure-batch-ledger.sh` named no UI family, so nothing
in the gate could go red when a capture got worse. `ui/emit-ui-rows.py` scores the three tracked runs under
`rust/parity/ui-tier/` offline — no browser, no port, no token — and the batch refreshes the region below on
every run. One naming reconciliation first: **`UI-1` is not in this region.** It is the coordinator's
tier-level claim ("the DOM tier is unscored", `ui-parity-diff` block) and the emitter seeds its counter above
it deliberately, so the instrument's ids and that claim never collide.
<!-- BEGIN census-ui-rows -->
| UI-2 | OPEN | 18 difference(s), 18 of them between like-for-like nodes: container.style.minWidth; container.text; headerActor.children[1].rect.bottom ... | reference 1667 nodes | port 658 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/objects-*.json |
| UI-21 | OPEN-SCOPE | the verdict above is bounded by 59 ignored path(s) across 11 selector name(s). Counted, not lumped: 33 are `class`/`id`/`for`, which are framework-generated per render, so comparing them byte-for-byte manufactures a divergence rather than measuring one; 4 are the document identity slots (title/url/bodyBackground/bodyFont) that carry the brand strings this port deliberately renames; 0 are the visible-text slots for the same reason; and 22 are REAL surface being skipped: style x11, innerHTML x11. Nothing in this pair compares that last group, so the verdict is a verdict on a subset. Closing this row means removing a class from `ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and handling whatever the two sides legitimately disagree on. The cheapest measured cost of un-ignoring one class: on `password`, dropping `attributes.type` from the ignore list adds exactly 1 path to the compared set (`password/focused`: reference 'password' vs port None), which is what the selector-pair row already reports as unresolved | reference 1667 nodes | port 658 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/objects-*.json |
| UI-4 | CEILING | the document-wide node census differs (1667 ref vs 658 port) and this route (/objects/people) has no measured head/body split: the tracked artifacts predate `bodyNodeCount` and probing this route means signing in on both origins, which writes auth rows on the read-only reference. Not a shell - 11 of 11 port selectors resolved and the body html is 55637 ref vs 54114 port characters - but the size of the real gap is unknown until a capture stamps the split | reference 1667 nodes | port 658 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/objects-*.json |
| UI-5 | OPEN | 6 difference(s), 3 of them between like-for-like nodes: email.attributes.value; email.style.border; password.attributes.value (and 3 under a selector that resolved to a different element per side - see the selector-pair row) | reference 1246 nodes | port 82 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/password-*.json |
| UI-22 | OPEN-SCOPE | the verdict above is bounded by 79 ignored path(s) across 11 selector name(s). Counted, not lumped: 27 are `class`/`id`/`for`, which are framework-generated per render, so comparing them byte-for-byte manufactures a divergence rather than measuring one; 4 are the document identity slots (title/url/bodyBackground/bodyFont) that carry the brand strings this port deliberately renames; 3 are the visible-text slots for the same reason; and 45 are REAL surface being skipped: aria-describedby x9, placeholder x9, style x9, type x9, innerHTML x9. Nothing in this pair compares that last group, so the verdict is a verdict on a subset. Closing this row means removing a class from `ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and handling whatever the two sides legitimately disagree on. The cheapest measured cost of un-ignoring one class: on `password`, dropping `attributes.type` from the ignore list adds exactly 1 path to the compared set (`password/focused`: reference 'password' vs port None), which is what the selector-pair row already reports as unresolved | reference 1246 nodes | port 82 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/password-*.json |
| UI-6 | CEILING | 1 selector name(s) resolved to different elements per side, so every path under them compares two nodes: focused: ref INPUT ph='Password' type='password' vs port INPUT ph='Email' type='' - these are not passes and not divergences; the scenario driver needs a side-agnostic selector before the geometry under this name can be scored | reference 1246 nodes | port 82 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/password-*.json |
| UI-7 | CEILING | 2 path(s) differ only in `attributes.value` (email.attributes.value; password.attributes.value) and the capture records the attribute slot only - rust/tools/ui-parity-harness.mjs:96-97 (node.attributes only, no node.value) - so an empty port attribute cannot separate 'the field never received the text' from 'the framework writes the property, not the attribute'. Not a divergence and not a pass until a property slot is captured | reference 1246 nodes | port 82 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/password-*.json |
| UI-8 | CLOSED | the document-wide census (1246 ref vs 82 port) is a head-node artifact, not a page gap: measured on /welcome the reference holds 1198 head nodes (1182 of them <link> preloads) against the port's 41, and only 36 body nodes against the port's 31 - 98.5% of the gap is outside the body. This scenario is not an unmounted capture either: all 9 of its port selectors resolved and its body html is 3826 ref vs 3084 port characters. The residual body delta is filed once, at the tier-level row, because it is a property of the route not of the scenario | reference 36 body / 1198 head of 1246 | port 31 body / 41 head of 82 | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/password-*.json |
| UI-9 | CEILING | the harness labels this scenario a restatement of `welcome`: the port side carries the same dom fingerprint (052ac4ed) as that scenario's port capture (052ac4ed), while the two reference halves do differ (4cee9a5e vs b914dd00) - so the 1 difference(s) here rest on a port DOM that was already measured | reference 1237 nodes | port 75 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/signin-*.json |
| UI-23 | OPEN-SCOPE | the verdict above is bounded by 31 ignored path(s) across 6 selector name(s). Counted, not lumped: 15 are `class`/`id`/`for`, which are framework-generated per render, so comparing them byte-for-byte manufactures a divergence rather than measuring one; 4 are the document identity slots (title/url/bodyBackground/bodyFont) that carry the brand strings this port deliberately renames; 2 are the visible-text slots for the same reason; and 10 are REAL surface being skipped: style x5, innerHTML x5. Nothing in this pair compares that last group, so the verdict is a verdict on a subset. Closing this row means removing a class from `ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and handling whatever the two sides legitimately disagree on. The cheapest measured cost of un-ignoring one class: on `password`, dropping `attributes.type` from the ignore list adds exactly 1 path to the compared set (`password/focused`: reference 'password' vs port None), which is what the selector-pair row already reports as unresolved | reference 1237 nodes | port 75 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/signin-*.json |
| UI-11 | CEILING | 1 path(s) differ only in `attributes.value` (input.attributes.value) and the capture records the attribute slot only - rust/tools/ui-parity-harness.mjs:96-97 (node.attributes only, no node.value) - so an empty port attribute cannot separate 'the field never received the text' from 'the framework writes the property, not the attribute'. Not a divergence and not a pass until a property slot is captured | reference 1237 nodes | port 75 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/signin-*.json |
| UI-12 | CLOSED | the document-wide census (1237 ref vs 75 port) is a head-node artifact, not a page gap: measured on /welcome the reference holds 1198 head nodes (1182 of them <link> preloads) against the port's 41, and only 36 body nodes against the port's 31 - 98.5% of the gap is outside the body. This scenario is not an unmounted capture either: all 5 of its port selectors resolved and its body html is 2597 ref vs 2417 port characters. The residual body delta is filed once, at the tier-level row, because it is a property of the route not of the scenario | reference 36 body / 1198 head of 1237 | port 31 body / 41 head of 75 | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/signin-*.json |
| UI-13 | CLOSED | 0 differences across 817 reference / 816 port exposed paths; the scenario is labelled `measured` and every one of the 11 shared selector names resolves to the same element kind and field on both sides | reference 1264 nodes | port 101 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/toast-*.json |
| UI-14 | OPEN-SCOPE | the verdict above is bounded by 81 ignored path(s) across 11 selector name(s). Counted, not lumped: 33 are `class`/`id`/`for`, which are framework-generated per render, so comparing them byte-for-byte manufactures a divergence rather than measuring one; 4 are the document identity slots (title/url/bodyBackground/bodyFont) that carry the brand strings this port deliberately renames; 0 are the visible-text slots for the same reason; and 44 are REAL surface being skipped: animationDuration x11, animationName x11, style x11, innerHTML x11. Nothing in this pair compares that last group, so the verdict is a verdict on a subset. Closing this row means removing a class from `ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and handling whatever the two sides legitimately disagree on. The animation slots are not lost at tier level - `rust/tools/test-animation-browser.mjs:149` and `capture-motion-tokens.mjs:79-89` read and assert animationName x11, animationDuration x11. The cheapest measured cost of un-ignoring one class: on `password`, dropping `attributes.type` from the ignore list adds exactly 1 path to the compared set (`password/focused`: reference 'password' vs port None), which is what the selector-pair row already reports as unresolved | reference 1264 nodes | port 101 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/toast-*.json |
| UI-15 | CLOSED | the document-wide census (1264 ref vs 101 port) is a head-node artifact, not a page gap: measured on /welcome the reference holds 1198 head nodes (1182 of them <link> preloads) against the port's 41, and only 36 body nodes against the port's 31 - 98.5% of the gap is outside the body. This scenario is not an unmounted capture either: all 11 of its port selectors resolved and its body html is 5454 ref vs 4851 port characters. The residual body delta is filed once, at the tier-level row, because it is a property of the route not of the scenario | reference 36 body / 1198 head of 1264 | port 31 body / 41 head of 101 | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/toast-*.json |
| UI-16 | CLOSED | 0 differences across 1154 reference / 1153 port exposed paths; the scenario is labelled `measured` and every one of the 16 shared selector names resolves to the same element kind and field on both sides | reference 1237 nodes | port 75 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/welcome-*.json |
| UI-20 | OPEN-SCOPE | the verdict above is bounded by 86 ignored path(s) across 16 selector name(s). Counted, not lumped: 48 are `class`/`id`/`for`, which are framework-generated per render, so comparing them byte-for-byte manufactures a divergence rather than measuring one; 4 are the document identity slots (title/url/bodyBackground/bodyFont) that carry the brand strings this port deliberately renames; 2 are the visible-text slots for the same reason; and 32 are REAL surface being skipped: style x16, innerHTML x16. Nothing in this pair compares that last group, so the verdict is a verdict on a subset. Closing this row means removing a class from `ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and handling whatever the two sides legitimately disagree on. The cheapest measured cost of un-ignoring one class: on `password`, dropping `attributes.type` from the ignore list adds exactly 1 path to the compared set (`password/focused`: reference 'password' vs port None), which is what the selector-pair row already reports as unresolved | reference 1237 nodes | port 75 nodes | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/welcome-*.json |
| UI-18 | CLOSED | the document-wide census (1237 ref vs 75 port) is a head-node artifact, not a page gap: measured on /welcome the reference holds 1198 head nodes (1182 of them <link> preloads) against the port's 41, and only 36 body nodes against the port's 31 - 98.5% of the gap is outside the body. This scenario is not an unmounted capture either: all 16 of its port selectors resolved and its body html is 2565 ref vs 2417 port characters. The residual body delta is filed once, at the tier-level row, because it is a property of the route not of the scenario | reference 36 body / 1198 head of 1237 | port 31 body / 41 head of 75 | rust/parity/ui-tier/2026-12-05-fdfffdad-ui/welcome-*.json |
| UI-19 | CLOSED | the two runs report 18 and 20 differences because they capture different PATH SETS, not different pages. Each diff artifact stamps the switches the harness was called with, and they differ: 2026-12-05-fdfffdad-ui runs (textLen=None svgChain=False settleMs=900) against 2026-12-05-fdfffdad-raw (textLen=True svgChain=False settleMs=900) - a `None` there means the run predates the stamp field, so its mode is unstated rather than switched off. The extra 2 path(s) are exactly the flag-gated slots - selectors.container.children[0].textLen, selectors.container.textLen - because the extractor emits a `textLen` key only when the flag is on (rust/tools/ui-parity-harness.mjs:95 and :105) and the flag is read from the environment, not the scenario table (rust/tools/ui-parity-scenarios.mjs:350-351), so re-capturing under one mode is an env change rather than a code change. Meanwhile the port half is byte-identical across both runs (dom fd9bf626) and all 18 paths the two runs have in common report the same reference and port values, 0 drift. So the capture IS deterministic on a fixed build - the count moved because the mode moved, and a gate keyed on the raw count would flap. This leg compares the shared set only, so a run that differs WITHIN one mode still reads OPEN-CAP here | reference 18 paths in 2026-12-05-fdfffdad-ui vs 20 in 2026-12-05-fdfffdad-raw | port dom fd9bf626 | rust/parity/ui-tier/2026-12-05-fdfffdad-ui vs 2026-12-05-fdfffdad-raw |
| UI-24 | OPEN-CAP | the half that is NOT reproducible is the reference, not the port: its body fingerprint is a14903aa in 2026-12-05-fdfffdad-ui and 3632d7a8 in 2026-12-05-fdfffdad-raw. Both halves carry the same node count (1667) and the same body html length (55637 characters), so the movement is a same-width value inside the body, not a structural change or a re-mount. The port half is stable (fd9bf626 in both runs), which is why every leg above keys on the port fingerprint and on path values: a leg keyed on reference dom equality would go red without either side changing its code. Reference-side churn is the host's, not this tier's to fix, but the tier must not silently depend on it (measured independently: rust/tools/ui-parity-harness.mjs stamps domHash per side, and the same shape appears in the live reload probe under node-scope-2026-12-06.json) | reference dom a14903aa vs 3632d7a8 | port dom fd9bf626 (both runs) | rust/parity/ui-tier/2026-12-05-fdfffdad-ui vs 2026-12-05-fdfffdad-raw |
| UI-25 | OPEN-DOM | what the four node-scope rows were really measuring is answered here, and the answer is not the port rendering a shell. Live two-sided probe of /welcome on 2026-12-06 (read-only page loads, no token, no mutation): the reference document holds 1237 nodes of which 1198 are in <head> - 1182 of those are <link> preloads - and 36 in <body>; the port holds 75 of which 41 are in <head> and 31 in <body>. So 98.5% of the document-wide gap lives outside the body, and the four CEILING rows retire as a metric scope error rather than as parity. What remains is a real and much smaller divergence the front-ui lane owns: the port body carries 5 fewer nodes than the reference, decomposed by tag as div -8 (24 ref vs 16 port); script +2 (0 ref vs 2 port); span +1 (5 ref vs 6 port). It stays OPEN-DOM because (a) the tracked artifacts predate `bodyNodeCount`, so the per-scenario body census has to be re-captured before any scenario row can be keyed on it, and (b) the DIV deficit is not yet attributed to a component. The instrument now carries the split: ui-parity-harness.mjs:57-64 stamps bodyNodeCount/headNodeCount and measure-ui-parity.sh writes them into surface-status.json | reference 36 body of 1237 doc nodes (1198 head) | port 31 body of 75 doc nodes (41 head), 32 body on the second port origin | rust/parity/coverage-census-2026-12-05/ui/node-scope-2026-12-06.json; rust/tools/ui-parity-harness.mjs:57-64 |
| UI-26 | OPEN-EVIDENCE | one of the four candidate causes for the non-determinism - a missing wait for the app to settle - is a live knob that has never been turned. `toast` declares `settleMs: 250` (rust/tools/ui-parity-scenarios.mjs:188) and it is inert: runScenario calls captureSurface with `settleMs: options.settleMs ?? 900` (:354) and the parseArgs block (:393-400) declares no `settleMs` option, so neither the scenario table nor the CLI can set it. Measured across the two tracked runs: 900 ms x12 - every capture in the family used the same applied settle. That reading is not the whole wait budget: the source also settles a fixed 1200 ms per surface before capturing (:335) and polls `scenario.ready` for up to 30 s when a scenario declares one (:337-340). Both waits are now NAMED constants (:13-14, the literals unchanged) and stamped into every capture as `appliedWaits.postNavigationSettleMs`, `appliedWaits.readyPollCeilingMs` and `appliedWaits.readyPollApplied` (:363-367) before saveCapture (:369), so an artifact states the wait that carried its own reading instead of a row quoting source. Measured: no run under rust/parity/ui-tier carries an `appliedWaits` stamp - the tracked 12 sides read 0/12; ready not-required x8, unstamped x8, ready x4. The state follows the artifact, not the source: it closes only when one run names both waits on all 10 sides of the family and stays open while any side predates the stamp, because a capture whose wait budget is unknown cannot support the verdicts taken from it. The 2026-12-05 captures also report the body/head census as `null` because they predate those fields. | reference toast declares settleMs 250; every artifact stamps settle 900; appliedWaits named on 0/12 tracked sides | port 12 side-stamps, 1 distinct settle value(s), 3 readiness outcome(s), 8 with no settle stamp, waits UNSTAMPED | rust/tools/measure-ui-parity.sh:410-416; rust/tools/ui-parity-scenarios.mjs:13-14,188,335,337-340,354,363-367,369,393-400 |
<!-- END census-ui-rows -->
UI_TALLY rows=22 CLOSED=7 OPEN=2 OPEN-SCOPE=5 OPEN-CAP=1 OPEN-DOM=1 OPEN-EVIDENCE=1 CEILING=5 scenarios=5 runs=2
UI_SCOPES primary=2026-12-05-fdfffdad-ui control=2026-12-05-fdfffdad-raw control_scenarios=1
UI_IDS new=3 persisted=True path=rust/parity/coverage-census-2026-12-05/ui/ui-row-ids.json
UI_MOVEMENT closed_to_open=0 open_to_closed=1 untracked_new=3 tracked_absent=0 closed_to_ceiling=0 tracked_rows=19 measured_rows=22

**Five of the twenty-two rows are CEILING, and the reason four of the previous nine stopped being ceilings is a
metric scope, not a fixed divergence.** The DOM tier still cannot decide most of what it records - three measured
reasons:

* **A scenario can be a restatement of another.** `surface-status.json` labels `signin` `duplicate_of:welcome`, and
  the two port halves carry the same dom fingerprint `052ac4ed` while the two reference halves genuinely differ
  (`4cee9a5e` vs `b914dd00`). So `signin`'s 1 difference (`UI-9`) rests on a port DOM that `welcome` already
  measured - scoring it OPEN would double-count one capture.
* **A selector name is not a selector match.** On `password`, `focused` resolves to the reference's password input
  (`type='password'`) and to the port's email input (no `type`) - so `UI-5`'s 6 differences contain 3 like-for-like
  ones, and the geometry under `focused` decides nothing (`UI-6`). Pairing is checked over *every* shared selector
  name, not only the ones that differ: a scenario reporting 0 differences while a name lands on two elements has a
  **vacuous** pass, which is why the CLOSED branch asserts the pairing rather than trusting `matched`.
* **The capture reads the ATTRIBUTE slot only.** `rust/tools/ui-parity-harness.mjs:96-97` maps `node.attributes`
  and never `node.value`, so an empty port `attributes.value` against a filled reference one cannot separate "the
  field never received the text" from "the framework writes the property, not the attribute" (`UI-7`, `UI-11`).
  That gap is filed as a CEILING with its anchor instead of being fixed here: adding a `value` read would
  invalidate every tracked capture half and collide with the lanes that own that harness.

**The node census was measuring `<head>`, and the answer is now split three ways.** The four rows that quoted
"1237 ref vs 75 port" were not a dead token and not an unmounted shell: every selector resolved on both sides in
all five scenarios (52 of 52) and the body html lands within 3-24% of the reference. A live two-sided probe of
/welcome on 2026-12-06 (`ui/node-scope-2026-12-06.json`, read-only page loads, no token, no mutation) shows the
reference document holds 1198 of its 1237 nodes inside `<head>` - 1182 of them `<link>` preloads - against the
port's 41 of 75, so 98.5% of that gap has nothing to do with the rendered page. `UI-8`, `UI-12`, `UI-15` and
`UI-18` therefore retire as CLOSED on the route the probe covered, `UI-4` (`/objects/people`) stays CEILING because
deciding it means signing in on both origins, which writes auth rows on the read-only reference. What is left is
real and belongs to the front-ui lane: the port body renders 31 nodes where the reference renders 36 - 5 fewer,
decomposed as div -8 (24 ref vs 16 port), span +1, script +2 - filed once at `UI-25` (`OPEN-DOM`) because it is a
property of the route, not of a scenario, and the DIV deficit has no component attributed to it yet. The instrument
now carries the split (`ui-parity-harness.mjs:57-64` emits `bodyNodeCount`/`headNodeCount`, and
`rust/tools/measure-ui-parity.sh` writes them into `surface-status.json`), and a scenario row keyed on those
stamps would read OPEN-DOM the moment an artifact carries them. That matters for one measured hazard: the same
reference, reloaded, reports a healthy-looking 1113 document-wide while its body holds **2 nodes and 103
characters** at 150 ms and 400 ms, mounting only by 700 ms. A document-wide count cannot see an unmounted capture;
a body count can.

**The capture IS deterministic on a fixed build - the count moved because the mode moved.** `UI-19` (`objects`)
went from OPEN-CAP to CLOSED on evidence rather than argument: both diff artifacts stamp the switches they were
captured with (`textLen=None` in `2026-12-05-fdfffdad-ui`, `textLen=True` in `-raw`), the extractor emits a
`textLen` key only when that flag is on (`ui-parity-harness.mjs:95` and `:105`), the flag is read from the
environment rather than the scenario table (`ui-parity-scenarios.mjs:350-351`) so re-capturing one way is an env
change and not a code change, the 2 extra paths are exactly
those slots, the port half is byte-identical across the runs (`fd9bf626`, 658 nodes, 54114 body characters in
both), and all 18 shared paths report identical reference and port values - 0 drift. The other three candidate
causes were ruled out from the instruments, not assumed: no reused profile (`ui-parity-cdp.mjs:84` mkdtemp's a
fresh `--user-data-dir` per session, `:287` deletes it), no stale bundle (same dom hash and same byte length), no
boot race (the port's body is flat from 150 ms to 2000 ms after a reload, and 10 fresh-load samples across two runs
collapse to one hash). Two things the probe DID turn up, filed rather than absorbed:
`UI-24` (`objects`, OPEN-CAP) is reference-side churn - the reference body fingerprint is `a14903aa` in one run and
`3632d7a8` in the other at the same 1667 nodes and the same 55637 body characters, so a leg keyed on reference dom
equality would flap with neither side changing code; every leg above therefore keys on the port fingerprint and on
path values. `UI-26` (OPEN-EVIDENCE) is a live knob nobody can turn: `toast` declares `settleMs: 250`
(`ui-parity-scenarios.mjs:183`) and `runScenario` hard-passes `options.settleMs ?? 900` (`:349`) with no
`settleMs` option in `parseArgs` (`:383-390`), so all 12 side-stamps across both tracked runs read 900 ms and the
declared value has never been applied. That 900 ms is not the whole wait and the row does not claim it is: an
unconditional 1200 ms settle runs per surface before capturing (`:330`) and a `scenario.ready` poll can wait 30 s
where a scenario declares one (`:332-335`). What the row holds open is the evidence gap - those waits were not in
the artifact, so no verdict could show which one carried the capture. Per the coordinator's ruling the gap is
closed by stamping rather than by changing behaviour: `measure-ui-parity.sh` now writes `settleMs` and `ready` per
side into `surface-status.json` (`:415-416`), proven offline by re-deriving that file from the tracked captures -
the keys come out with their real readings (`settleMs=900` x12, `ready` not-required x8 / unstamped x8 / ready x4)
and `bodyNodes`/`headNodes` come out `null`, which is the honest shape for captures taken before those fields
existed. The row stays `OPEN-EVIDENCE` until a capture produced by the stamped instrument shows the wait it
recorded, and the two scenario-file waits above still need their own additive ruling before they can be stamped.

**Five `OPEN-SCOPE` rows now say what is actually being skipped, and how much.** The ignore lists are not one
opaque number: of `objects`' 59 paths, 33 are `class`/`id`/`for` (framework tokens that differ every render, so
comparing them manufactures a divergence instead of measuring one), 4 are the document identity slots carrying the
brand strings this port renames, and 22 are real surface left un-asked (`style` x11, svg `innerHTML` x11).
Password: 27 noise, 3 brand-text, 45 real (aria-describedby, placeholder, style, type, innerHTML x9 each). Signin:
15 noise, 10 real. Toast: 33 noise, 44 real (animationName and animationDuration x11 each, style, innerHTML - the
animation slots are at least asserted by another tracked instrument,
`rust/tools/test-animation-browser.mjs:149` and `capture-motion-tokens.mjs:79-89`). Welcome: 48 noise, 32 real.
The cheapest measured cost of removing a class: dropping `attributes.type` on `password` adds exactly 1 path to the
compared set, and that path is the mispaired `focused` selector `UI-6` already reports - so un-ignoring is not free
and the row stays open until a side-agnostic selector exists.

*Why this leg covers all five scenarios:* the first version emitted it only for a scenario with
`differenceCount == 0`, and the flip caught it - adding one difference to `toast` made the row disappear
(`UI_ROW_NO_LONGER_EMITTED UI-14`), so the un-compared surface stopped being tracked at the exact moment the
scenario also had a real divergence. The condition is now "any non-empty ignore list".

**The two verdict rows are the honest ones.** `toast` (817 ref / 816 port exposed paths, 11 shared selector names,
zero mispaired) and `welcome` (1154 / 1153, 16 names) each report 0 differences with like-for-like pairing, and
both are cross-checked against a second tracked run. What would still change them: the ignore lists above.

**Every state above is flip-proven, never asserted.** `ui/flip-ui-legs.py` (new in this fold, tracked) copies
`rust/parity/ui-tier`, this directory and the two harness files into a temp root, breaks each leg, and asserts the
row follows: measured `UI_FLIP_SUITE checks=14 soft=0`, exit 0, nothing in the tracked tree mutated. What it breaks:
a shared-path value, the capture mode made identical, the port dom moved - each turns `UI-19` OPEN-CAP with the
sentence naming that exact cause; the /welcome probe deleted - `UI-18` falls back to CEILING and `UI-25` stops
being emitted (22 rows to 21, CLOSED 7 to 3); artifacts stamped with unequal `bodyNodeCount` - the leg reads
OPEN-DOM, equal counts read CLOSED; `surface-status.json` stamped so one side reads `ready=TIMEOUT` with a second
applied settle - the evidence row repeats those readings, which is what shows the stamp is consumed rather than
merely written; and the two harness pins - deleting the page-side census alone reddens the
capture-script pin (1 failing test), deleting the `captureSurface` pass-through reddens both (2), which is why the
propagation-only test was not enough. `ui/node-scope-2026-12-06.json` carries the same table under `flipSuite`.

**What this fold changes in shared tools, and what it deliberately does not.** Three files other lanes read are
touched, all additively and all under the coordinator's ruling: `rust/tools/ui-parity-harness.mjs` adds
`bodyNodeCount` and `headNodeCount` to the page-side fingerprint (`:57-64`) and copies both into
`capture.fingerprint`; `rust/tools/measure-ui-parity.sh` adds four keys per side to `surface-status.json` -
`bodyNodes`, `headNodes` (`:410-411`) then `settleMs`, `ready` (`:415-416`); and
`rust/tools/ui-parity-harness.test.mjs` adds one pin that runs the emitted capture script against a fake DOM. No
existing key changed name, meaning or value, so the front-ui and ui-parity consumers of `surface-status.json` and
the `*-reference.json` halves see the same fields plus these. A change to an EXISTING key's meaning is a ruling
request, not a local edit. `rust/tools/ui-parity-scenarios.mjs` was NOT edited: making the inert `settleMs`
reachable changes what every future capture samples, and `ATTR_IGNORES` at `:13` is the same class of decision -
both belong to whoever owns the scenario table, and a re-capture is a batch-level event, not a lane's side effect.
The one thing that still cannot be stamped from an approved file is the pair of waits that live in that scenario
file (the 1200 ms pre-settle at `:330`, the 30 s readiness ceiling at `:332-335`), so this lane asks for the same
additive ruling on it: two pass-through stamps, no timing change.

**How the family got its teeth.** `toast-diff.json` was flipped in the worktree (`matched`→false, `differenceCount`
0→1, one `selectors.toast.rect.width` row), the leg re-run with `ROW_FAMILIES_WRITE=0`, and it returned
`UI_LEG_RC=1` with `UI_REGRESSION UI-13: ledger CLOSED -> measured OPEN` - the CLOSED rows are held by the gate,
not by prose. The artifact was restored with `git checkout --` and the second clean run reads `UI_BLOCK_UNCHANGED=1`.

**Id grammar, stated rather than left to be rediscovered:** `UI-1` is not emitted here - it is the coordinator's
tier-level claim heading (`UI-1 | OPEN — the frontend tiers carry narrative, not state`), and the emitter seeds its
counter above it so the instrument's ids never collide with it. Ids `UI-3`, `UI-10` and `UI-17` are held by the
`objects|selector-pair`, `signin|selector-pair` and `welcome|selector-pair` keys, which the current captures do not
emit: the first version of `identity()` compared `attributes.id` too, and since the port renders no element ids
that flagged *every* selector. Dropping `id` removed those three rows and left `password`/`focused` as the only real
mispairing. The keys stay reserved so that if a future capture does produce them, they come back under their
original ids instead of reading as five closures plus five additions.

## PR family movement 2026-12-06 — the reference core plane is now captured

Eleven rows moved in one pass, all from making two capture scripts take the reading they were missing rather
than from any product change:

- `capture-record-permissions-contract.py` gained a fourth side (`ref-core`, the reference's `/graphql`) and
  env overrides for the origins and token files. Seven rows (`PR-3`, `PR-5`, `PR-7`, `PR-9`, `PR-11`,
  `PR-13`, `PR-15`) went CEILING → decided. The reading is genuine and it is not a clean parity: on the core
  plane the reference refuses with `Unknown type "RecordTargetInput"` and **two** validation errors, the port
  refuses with `Cannot query field "recordPermissions" on type "Query"` and **one**, so six score `OPEN` and
  `PR-7` scores `OPEN-PLANE` (its metadata plane agrees, so that leg is the stub-root plane split).
- `capture-record-permissions-nesting.py` gained the same reference core side, and its `resolve_objects` became
  count- and page-aware. The old resolver returned the first object of an un-paginated read, which on the
  reference is `timelineActivities` - a table with zero rows - so `rp-real-pair-sub` asked with the literal
  string `unresolved`. The real cause was never the token: `objects` ignores `first`/`after` and takes
  `paging: {first: N}` (bare read = 10 edges, `paging` = 38), record roots are served only on the reference's
  **core** plane (`/metadata` answers `Cannot query field "companies" on type "Query"`), and the candidates now
  come ordered by `objectRecordCounts`. Result: `PR-37` CEILING → **CLOSED** with a genuine pair on both sides
  (reference `companies`/`5ce57075-…`, port `people`/`6c32b320-…`), and `PR-23`/`PR-25` decided as `OPEN`.
  `CENSUS_REF_BEFORE` and `CENSUS_REF_AFTER` both read `objects=38 records=11`, which is the file's own proof
  that the reference was not written.
- One row went the other way and the pass says so: `PR-36` CLOSED → CEILING. Its pin needs a non-trivial port
  census, and this capture ran against the lane's `:3079` instance, whose `objectRecordCounts` answers an
  **empty list on `/metadata`** at the same moment the reference answers 38 objects / 11 records for the same
  query - while that workspace demonstrably has objects and records (`objects(paging:{first:200})` lists 38, and
  a real person record resolves on `/graphql`). That is a candidate divergence in its own right, not a stale
  fixture: it is scored as CEILING here because the census row's job is write-safety, and the port-side empty
  root needs its own leg before it can be an OPEN.


## PR-90 settled two-sided, and the divergence it uncovered (2026-12-06)

Capture: `permissions/capture-rls-schema-contract.py` → `permissions/rls-schema-contract.json`. Both halves in
one window on `/metadata` (reference `299` mutation fields, port `299`, alive-probed before any write to the
file), and the script stages to `.new` and refuses to replace the tracked artifact if either half is not
verifiable. Write-safety is the file's own, through THREE independent views per side - the counts root
(`objectRecordCounts`), the objects root (`objects(paging:{first:200})`), and the core plane's per-object
`totalCount` - and `censusBefore == censusAfter` across all three (reference `counts=38/11 objects=38
core=companies:2,people:1`, port `counts=0/0 objects=38 core=companies:0,people:1`). The counts root alone was not
enough: it answers `0` entries on the port whatever the workspace holds, so a before/after pair taken from it is a
tautology, not a read-only proof. Every leg is a query except three mutation frames that carry all-zero UUIDs and an
empty `rules` array.

- **PR-90's premise was wrong, and PR-97 is the row that says so.** No tracked artifact had ever asked whether
  the reference nests predicates under a rule, so PR-90 sat CEILING on "the port answers `rules[].predicates =
  null`". Measured: BOTH planes declare `UpsertRowLevelPermissionRulesResult` with three SIBLING lists (`rules`,
  `predicates`, `predicateGroups`), identical wrapper chains (`NON_NULL -> LIST -> NON_NULL -> OBJECT:…`), and
  `RowLevelPermissionRule` carries the SAME seven fields on both sides with no `predicates` entry. So the null is
  conformance, not a gap: `PR-97 CLOSED`.
- **The real divergence is one position higher.** The port does not schema-validate a mutation payload's
  subfields: `upsertRowLevelPermissionRules(input:$i){ rules{ notAFieldAtAll } }` reaches execution and answers
  `Role not found`, where the reference answers `Cannot query field "notAFieldAtAll" on type
  "RowLevelPermissionRule".` Two controls stop this from being read as "the port validates nothing": the same
  unknown subfield under `__type` is refused by BOTH sides with the same message, and an unknown root field is
  refused by both. So the gap is the payload position specifically, and the fix site is
  `rust/crates/server/src/metadata/api.rs:1100` (`unknown_root_rejection`, which is root-only):
  `PR-98 OPEN`.
- **`PR-99` is a deliberate CEILING.** The reference refuses the sibling list it declares — `Row level
  permission predicate feature is disabled` — while the port answers `Role not found`. That gate is not readable
  workspace DATA: a read-only SELECT of `twenty_ref` `core.featureFlag` returns six rows
  (`IS_ACCESS_GROUPS_ENABLED`, `IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED`, `IS_GETTING_STARTED_ENABLED`,
  `IS_INTERNAL_IMPORT_COLUMN_ENABLED`, `IS_MESSAGE_ATTACHMENT_ENABLED`, `IS_REST_METADATA_API_NEW_FORMAT_DIRECT`)
  and none names RLS or predicates, so the flag is in the reference engine's code/env. Until its state is known,
  "the port lacks the gate" and "the port has the gate on" are the same observation.
- **Not filed here, because the classes already have owners**: the aggregate `__schema{types{…}}` walk answering
  null for `fields`/`inputFields`/`enumValues` on the port (`0/620` vs `378/730`) is `FO-14`; the two introspection
  meta-ENUMs missing from the port's type list (`__DirectiveLocation`, `__TypeKind`) are inside `CC-23`'s
  ref-only bucket; the null field-type edges (`RowLevelPermissionPredicate.operand`,
  `RowLevelPermissionPredicateGroup.logicalOperator`) are `CC-27`'s `schema_type_specs()` family; and the port's
  refusal of a five-level nested `ofType` selection (`Too many nested fragment spreads.` on a query with no
  fragments, where the reference answers) is already the `deep-6` row of the error-transport family in
  `rust/parity/error-transport/parser-rows.md:61`. Re-measured here so nobody re-files them as new classes.
- **Instrument gotcha this batch hit**: in `rust/tools/measure-batch-ledger.sh`, the `LEDGER_GRAMMAR` check runs
  BEFORE `pr_live_pass` in the `ROW_FAMILIES_ONLY` branch, so a violation introduced by the splice this run
  writes does not appear in that run's stamp — it printed `bad_cells=0` on a region that still had the old
  malformed row, then `bad_cells=1` after the rewrite. Re-run `check-ledger-grammar.py` standalone after any
  block step, and keep pipe characters out of emitted note text (a backticked `family|key` reference splits a
  Markdown cell and the row silently gains a column).
- **Measured movement** (`pr-rows.json` diff + region diff, not prose): the PR region goes `94 -> 97` rows with
  **zero** state changes on the 94 shared ids; buckets `CLOSED 68 -> 69`, `OPEN 24 -> 25`, `CEILING 2 -> 3`.
  Whole ledger source `157 -> 160` region rows, grammar `regions=4 bad_state=0 bad_cells=0 dups=0`.

### PR-96's mechanism, and why "the port workspace is empty" was never an answer

`nesting|census-root|port` (PR-96) was filed OPEN as "the two sides are not counted by the same root", from
`legs-record-permissions-nesting.txt` - a log whose port line came from the empty root itself. So the row was
attackable: the port may simply have had no records. It has them, and the root is a code default:

- the reference emits one entry per declared object (`38` entries against `38` objects, name sets equal) and `36` of
  those entries carry `totalCount: 0` - an entry is NOT conditioned on rows existing.
- the port's own core plane reports records for the same workspace (`people:1`), while `/metadata
  objectRecordCounts` answers `[]` with no errors.
- `rust/crates/server/src/metadata/api/service.rs:13977` registers the name as a `StubRoot` with
  `return_type: "[ObjectRecordCount!]!"`, and `service.rs:15218` (`stub_root_value`) answers every list-typed stub
  root with `json!([])`; `metadata/api.rs:951` accepts the name as a root, so validation passes. A client cannot
  tell this from an empty workspace - it gets a clean `200` with `[]`.

So PR-96's fix site is a resolver, not a fixture, and its cells are now measured from the same two-sided window as
PR-97/98/99 (`censusRoot` block in `permissions/rls-schema-contract.json`). No new row: the key already existed, and
adding a second one would double-count one defect. State stays OPEN.

One consequence for whoever writes that resolver: the reference's number is not the API-visible row count. Its root
reports `companies=10` while `/graphql companies{totalCount}` answers `2`, so matching the visible list still
diverges. The capture records that as `referenceCountsExceedVisibleRows`; WHY they differ is now measured, against
the read-only reference's own table: `company` holds 10 rows and only 2 are undeleted, so the root counts the WHOLE
table, soft-deleted rows included, rather than applying a different visibility filter. The `person` entry is the
control on the same read - 1 row, undeleted, and its counts-root entry agrees with the core plane, which is why only
`companies` appears in `referenceCountsExceedVisibleRows`. That fixes the target value at `10`-shaped, not
`2`-shaped.

## PR-100: the payload gap is per-root coverage, not a missing validator (2026-12-06)

PR-98 was filed as "the port does not validate a mutation payload's subfields". Re-measured in the same window that
block was written, that claim is too narrow in one direction and too broad in another, and both corrections are
now in the row:

- **not mutation-specific.** The port answers data for `query{ getRoles{ notAFieldAtAll } }`,
  `getPermissionFlags{ notAFieldAtAll }` and `webhooks{ notAFieldAtAll }` - three plain reads - while the reference
  refuses each with the right parent type (`Role`, `PermissionFlag`, `Webhook`).
- **not "validates nothing".** The same bogus field under `getViews` IS refused by the port
  (`Cannot query field "notAFieldAtAll" on type "View".`), and `objects` refuses at depth 2 and 3
  (`ObjectEdge`, `Object`). So a validator exists and walks deep.

What separates them is one table. `is_validated_root` (selection.rs:13709) admits a name from `ROOT_FIELDS` **or**
`ARG_SPECS`, but `ARG_SPECS` only feeds the argument rules; the subfield refusal needs the (root, type) entry in
`ROOT_FIELDS` (selection.rs:4323) to have a parent type to refuse against. Counted offline against the tracked
reference introspection (`backend/cc-ref-schema-metadata.json`, 162 query + 299 mutation roots - the same counts the
live port answers): **55 mutation roots and 11 query roots have no `ROOT_FIELDS` entry**, and those are exactly the
roots the probes accept a bogus field on (`upsertRowLevelPermissionRules`, `getRoles`, `getPermissionFlags`,
`webhooks`), while the only probed root that is in the table (`getViews`) refuses it. The parse is guarded by
`ROOT_FIELDS_MIN_ENTRIES = 300`: if the table is renamed or re-shaped, the leg reads CEILING rather than "0
unvalidated roots", so a silent false-CLOSED is not reachable from a refactor.

`PR-100 OPEN` carries the class (count + the fix site), `PR-98 OPEN` stays the instance (the RLS root's frame pair,
with the `__type` control that keeps the reading honest). One defect, two cells: the instance is what a gate can
re-probe without a source parse, the class is what tells the implementer the work is 66 entries rather than one.

Not measured, and deliberately left out of the row: whether adding a `ROOT_FIELDS` entry is sufficient for each root
(the walk also needs the type's own children present in the registry), and whether any existing pin relies on the
lenient behaviour. Those belong to whoever implements it, and the leg's exit condition is the live probe refusing,
not the table growing.

Measured movement (region counts from the file, not the emitter's internal buckets): the PR region goes
`97 -> 98` rows with `untracked_new=1`, `OPEN 22 -> 23` while `CLOSED 69`, `OPEN-PLANE 3`, `CEILING 3` hold. Whole
census source `160 -> 161` region rows, standalone grammar `bad_state=0 bad_cells=0 dups=0 violations=0`. The
capture's `payloadWalk` block is what makes the leg re-runnable: 5 read-only probes per side, one mutation frame with
all-zero UUIDs, and the three-view census unchanged before/after (`reference counts=38/11 objects=38
core=companies:2,people:1`, `port counts=0/0 objects=38 core=companies:0,people:1`).

## PR-96 closed, and the two introspection rows it exposed (2026-12-06)

`nesting|census-root|port` (PR-96) went OPEN -> **CLOSED** on the live pass against the lane's own port
(`ROW_FAMILIES_LIVE_ORIGIN=http://127.0.0.1:3079`, `PR_LIVE answered=yes mutation_fields=299 query_fields=162`), and
in that pass it was the only row that moved: buckets `CLOSED 69 -> 70`, `OPEN 23 -> 22`, PR region `98 -> 98`,
`open_to_closed=1`, `closed_to_ceiling=0`, `ROW_FAMILY_LIVE_REGRESSION=0`.

The fix is a resolver, not a fixture, in three coordinated edits:

- `handlers.rs` - a real arm `"objectRecordCounts" if ctx.is_query => list_object_record_counts(ctx)`: load the
  workspace's declared objects, resolve each one's physical table the way the record layer does
  (`compute_object_target_table`, with the `DEPRECATED_TARGET_TABLE_NAME` fallback), count the whole table for the
  tables that exist, and emit `0` for a declared object whose table was never created.
- `service.rs` - the `StubRoot` entry is removed, so the root no longer reaches `stub_root_value`'s `json!([])`.
- `operation_kind.rs` - the name moves into `ROOT_KINDS` as a Query. `ROOT_TYPE_TEXTS` is untouched: the return type
  was already declared, which is exactly why the stub answer validated cleanly instead of erroring.

Measured from one window on both hosts (`censusRoot` in `permissions/rls-schema-contract.json`): reference `38`
entries / `38` declared objects / `11` records / `36` zero-count entries; port `38` entries / `38` objects. The port
census no longer falls back to the core plane, so the before/after read is like-for-like, and both sides still report
`noWrite=True`.

What the closure does NOT claim:

- **Permission scoping is unmeasured.** The reference counts rows its API list hides, which argues the root is
  unscoped, but that was never tested against a restricted role - deciding it needs a second token on the reference,
  which a read-only host cannot give.
- **Entry order still diverges**, and that is deliberately not this row's property: the reference emits declaration
  order (`messages` before `messageCampaigns`, the custom object `probes` first) while the port sorts by plural name.
  Order was the FO family's claim (`FO_TALLY pairs_divergent=294` on the pre-reorder halves); on the
  `2026-12-06T14:19:44Z` halves that family reads `pairs_divergent=0 pairs_walked=480` because it walks
  `fields`/`inputFields` of GraphQL types, which main authored in declaration order (`366d3b73`). This
  RLS `entries` array is not in that walk, so its order gap is owned by nobody yet - it is recorded here
  and not counted by any instrument.
- **`totalCount` magnitude differs (port 2, reference 11) because the two workspaces hold different rows** - data,
  not contract. The scored property is the entry set and the whole-table semantics.

The pin `object_record_counts_answer_one_entry_per_declared_object_counting_deleted_rows`
(`handlers.rs`, `#[cfg(test)] mod object_record_count_tests`) targets the canonical harness database, so it ran
standalone in an idle window: `1 passed; 0 failed; 2763 filtered out`, `DBTEST_RC=0`. It is not vacuous - flipping
only the `person` count to `WHERE "deletedAt" IS NULL` turned it red on the count assertion rather than on an SQL
error (`FLIP_RC=101`, `assertion left == right failed: the reference counts the row a list query hides, so a deletedAt
row belongs in the total`, `left: 0`, `right: 1`), and the restored tree went green again (`RESTORED_RC=0`, byte
identical to the pre-flip copy). The filter was scoped to one table because `accessGroupState` is the only workspace
table without a `deletedAt` column, and an error would not have been the same verdict.

## PR-101 and PR-102: answering the root made its type introspectable, and two projections are missing

A second live pass with the capture's new `typeIntrospection` block scored the two gaps the closure exposed: PR
region `98 -> 100`, `untracked_new=2`, `OPEN 22 -> 24`, `CLOSED 70` and `CEILING 3` holding, region grammar
`regions=4 inside_rows=161 -> 163 bad_state=0 bad_cells=0 dups=0 violations=0`.

- **PR-101 `rls-schema|schema-walk-fields` (OPEN)** - the port's `__schema{types{...}}` walk answers `fields: null`
  for all `272` of its OBJECT types (`0` populated), where the reference populates `378/378` and names `2719` fields.
  Depth is not the cause: `fields{name}`, `fields{name type{kind}}` and a four-level `ofType` chain each come back
  null, and the same walk resolves `kind`/`name` for every type, so it is the walk's own node map
  (`selection.rs:13392`) rather than the type registry - which `__type(name:"ObjectRecordCount")` proves live by
  naming both fields.
- **PR-102 `rls-schema|type-field-resolve` (OPEN)** - through `__type`, the port names `ObjectRecordCount`'s two
  fields but resolves `type: null` for both where the reference resolves `NON_NULL -> SCALAR:String` /
  `NON_NULL -> SCALAR:Int`. Same window, same failure on two unrelated types: `RowLevelPermissionPredicate` 1 of 14
  and `WorkspaceMember` 4 of 16. The object-type table declares `(name, [fieldNames], [inputNames])` - names with no
  types - so this is one shared table, not this root.

Neither is fixed here, and neither belongs to this lane to fix: the same table carries the CC-19..CC-22 cluster, which
names meta-converge as owner. What the rows add is the measured size and the anchor, so whoever picks them up starts
from `selection.rs:13392` and `selection.rs:2344` instead of a grep.

## The `recordPermissions` counts were a printer artifact, and what the corrected numbers say (2026-12-06)

`capture-record-permissions-contract.py:90` printed `body=...[:420]`, and `emit-permission-rows.py:117-119` derived a
leg's row count by counting `"objectMetadataId"` **inside that slice**. One reference frame is 20032 bytes long, so the
`at-limit-100` leg published `rows: 2` while the reference served **100** entries, and `interleaved-objects` published 2
where it serves 3. The cells were not wrong about the divergence (the port serves 0 either way), they were wrong about
its size, and size is what a fix has to match.

Fixed at the printer, not in the row text: the capture now stamps `rcount=<entries>` and `pkeys=<permission key set>`
from the parsed WHOLE frame, outside the slice, and `frame_sig` prefers that stamp. `agrees()` also compares `pkeys`, so
a port that serves 100 entries while dropping `canSoftDelete` can no longer close on status + rows + codes + errors
alone. Re-captured live in one window (minted reference token, lane port on :3079 against `nudge_ui_parity`, queries
only, random unresolvable ids), and the file now holds ONE window of 4 sides x 7 legs instead of three appended windows;
the previous content is `git show HEAD:rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-contract.txt`.

Measured under the corrected counter (`PR_TALLY rows=107 CLOSED=72 OPEN=29 OPEN-PLANE=3 CEILING=3`,
`PR_MOVEMENT untracked_new=7 closed_to_open=0 open_to_closed=0`, `ROW_FAMILY_LIVE_REGRESSION=0`):

| leg | reference `/metadata` | port `/metadata` | consequence for the row |
| --- | --- | --- | --- |
| `duplicate-target` | 1 entry for 2 identical targets | 0 | the reference de-duplicates through its `Set`; PR-4 unchanged, magnitude correct |
| `same-object-two-records` | 2 | 0 | unchanged |
| `interleaved-objects` | **3** (published 2) | 0 | PR-8 claim corrected, still OPEN |
| `at-limit-100` | **100** (published 2) | 0 | PR-2 claim corrected, still OPEN |
| `over-limit-101` | 1 `BAD_USER_INPUT`, `data:null` | 200 with `[]` | PR-12: the cap is not the port's |
| `non-uuid-string` | 400 `Invalid UUID: 'not-a-uuid'` | 200 with `[]` | the port accepts a value the reference refuses |

None of the eight assigned rows (`PR-2/4/8/10/12/14/24/26`) moved state, and none is closed here: they re-measure after
`PR-MERGE-GATE` lands.

## PR-103..PR-109: the core-plane error pair is a validator, not a leaked registration

`legs-record-permissions-contract.txt` showed the reference's core plane answering `recordPermissions` with TWO
`GRAPHQL_VALIDATION_FAILED` errors where the port answers one. "One instead of two" names no diagnostic, so
`capture-core-validation-breadth.py` (new, `legs-core-validation-breadth.txt`) asks each plane for the message SETS:

* reference core, 3/3 legs: `Unknown type "<T>".` + a second error. Port core, 0/3 legs: the type error never appears.
* the missing one is `Unknown type "RecordTargetInput".` at line 1 column 21 - the **variable definition**, while the
  error both sides DO share is the root-field one at column 45.
* `vartype-nonsense` (`DefinitelyNotAType123`) and `vartype-metadata-input` (`WorkspaceWhereInput`) reproduce the same
  omission, and so does the port's **METADATA** plane - so this is validation breadth on both of the port's planes, not
  something the stub root causes and not one stale registration.
* the control the alternative needed: `__type(name:"RecordTargetInput")` is `null` on BOTH core planes (PR-108 CLOSED)
  and `present` on both metadata planes (PR-109 CLOSED). Neither plane has a type the other could be silently honouring.

So PR-103..PR-107 are OPEN against `query/entry/graphql.rs`, and the record-permissions rows stay OPEN independently of
them: a resolver fix moves the frames, the validator breadth survives it.

## CC id reconciliation, measured rather than asserted

The coordinator sees `CC-4..CC-9` as OPEN in the published ledger while the front-ui lane closed them. Both are true of
different files: `fold.sh:89` splices my WHOLE `ledger-rows.md` into `GENERATED coverage-census-rows`, and the published
copy is the snapshot from before this lane applied front-ui's two-sided captures. Comparing the two with one script:

* my file: 35 CC ids, `DUPES_IN_MINE={}`; the published block: 29 CC ids with `CC-18` twice (`DUPES_IN_PUB={'CC-18': 2}`).
* 19 ids differ in state, 5 of them only because they are new rows here (`CC-10`, `CC-18a`, `CC-31`..`CC-34`).
* `CC-4/5/7/8/9` CLOSED and `CC-6` CEILING here, which is the front-ui result carried, not a competing claim.
* the region grammar here is already strict: `regions=4 inside_rows=170 bad_state=0 bad_cells=0 dups=0` against
  `regions=9 inside_rows=45 bad_state=17 dups=4` on the published file - the published block still holds the old
  prose-in-the-state-cell form (`CC-2: ORDER-DIVERGENT`, `CC-13: SPLIT`), which is why 17 of its rows are not counted.

Next fold replaces the region from this file, so the duplicate and the 17 uncounted states both go away without an edit
to `rust/UI_PARITY.md` from this lane.


## The label-set closure condition was never tested — instrumented, four sides, one window (2026-12-06)

Three rows of this tier name "enumerate the enum's labels and compare the sets" as what would close them, and each
then records CEILING. Nothing in the tree said whether the labels are enumerable at all: the assumption was that
`measure-batch-ledger.sh` gates `--live` behind a build and a seed, and the differ's per-enum `__type(name:)`
requests were never tracked. So the condition was inferred from the harness's shape, not measured.

`permissions/capture-permission-reflection-eligibility.py` measures it. Queries only, one window, four sides
(reference and port, each on `/metadata` and `/graphql`) and two projections per side — the aggregate walk
`__schema { types { kind name enumValues { name } } }` (what the batch measure sends) and the literal-name
`__type(name: "<Enum>") { enumValues { name } }` (what a codegen sends for one name). Artifact:
`workflow/reflection-eligibility.json` at `2026-12-06T04:52:39Z`.

* **Per-type: equal, every name that exists.** `PermissionFlagType` **27==27**, `RowLevelPermissionPredicateOperand`
  **16==16** (same 16 strings), `RowLevelPermissionPredicateGroupLogicalOperator` **2==2**, `WorkflowActionType`
  **23==23**, and on the core plane `WorkflowRunStatus`→`WorkflowRunStatusEnum` **7==7**. That is the closure
  condition met, so `emit-permission-rows.py` scores it instead of assuming it: `PR-110`..`PR-114` CLOSED.
* **The walk: the port's metadata walker answers zero labels.** reference metadata walk **112/112** enums carrying
  **769** labels; port metadata walk **0/110** carrying **0**. The port's *core* walk is fine — **23/23, 125 labels**,
  identical to the reference's core reading name-for-name and count-for-count — so this is the metadata node map at
  `selection.rs:13392`, not introspection as a whole. It is the same node map that drops `fields` for every OBJECT
  type, so the numbers were folded into `PR-101` (`rls-schema|schema-walk-fields`) rather than filed as a twin: one
  fix site moves one row.
* **`WorkflowStepStatus` is public on neither side.** It answers `__type: null` with no errors on all four sides,
  while the core-plane enum lists of the two implementations are identical name-for-name (23 enums, 125 labels).
  `PR-115` is CEILING with that as the stated reason, which is a different claim from the previous one — "we could
  not ask" — and it is why the run-status half closed and the step-status half did not.
* **The five rls types' field-NAME sets match.** `ObjectRecordCount` 2/2, `RowLevelPermissionPredicate` 14/14,
  `RowLevelPermissionPredicateGroup` 11/11, `RowLevelPermissionRule` 7/7, `UpsertRowLevelPermissionRulesResult` 3/3,
  no name side-only (`PR-116` CLOSED). What still fails is the per-field *type* on four port fields — including the
  two enum leaves `operand` and `logicalOperator`, whose enums resolve fine by name. That is `rls-schema|type-field-resolve`,
  and the row's note now names the leaves so the class size is visible without a second row.

Movement, from `bash rust/tools/measure-batch-ledger.sh` with `ROW_FAMILIES_ONLY=1` and
`ROW_FAMILIES_LIVE_ORIGIN=http://127.0.0.1:3079` (a lane-owned port; no `rust/target`, no `nudge_workspace_test`):
`PR_TALLY rows=114 CLOSED=78 OPEN=29 OPEN-PLANE=3 CEILING=4 live=1`, `PR_MOVEMENT untracked_new=7` with
`closed_to_open=0 open_to_closed=0 tracked_absent=0 closed_to_ceiling=0`, `ROW_FAMILY_LIVE_REGRESSION=0`. The
ledger source went 220→227 counted rows, PR `CLOSED` 72→78 and `CEILING` 4→5 (the +1 is the measured
step-status ceiling, not a lost reading). A second run reports `tracked_rows=114 measured_rows=114` with every term
zero, which is the idempotence the instrument is supposed to have.

Two traps this capture exists because of:

* **`Host` is not optional.** Asked without mirroring the token's `origin` into `Host`, the port answers
  `__schema { types: [] }` at http 200 with no errors. That is indistinguishable from "the walk is empty" unless the
  instrument refuses it, so a side with zero walked types is stamped `degradedSides` and the script exits non-zero
  rather than writing an artifact that would clear rows on a dead half.
* **A parse error can be my shell, not the server.** An ad-hoc probe reported `GRAPHQL_PARSE_FAILED` for
  `__type(name: $n)` on both planes; the tracked capture sends the same query and both sides answer. The earlier
  reading was the heredoc eating the quotes. The control leg is kept in the artifact (`variableForm`) so the next
  person gets the measurement instead of my conclusion.

## The MO tier's five element-kind rows compared two different components (2026-12-06)

`MO-2`, `MO-4`, `MO-6`, `MO-8` and `MO-15` all read `OPEN-TAG` with byte-identical divergence text: *"7 animated
node(s) change element kind: Company: ref div vs port button; Created by: ref div vs port button …"*. One note for
five surfaces is the first tell, and the raw nodes are the second. The reference node for `Company` is

```json
{"kind":"transition","selectorClass":"s5e6ds0","desc":"div#s5e6ds0#Company","visible":true}
```

and the port node the row was paired with is

```json
{"kind":"transition","selectorClass":"t-menu-item","desc":"button#t-menu-item#menuitem#Company","visible":false}
```

That is not the record-table cell rendered with a different tag. It is the field picker's menu item — visible
`false`, because the capture never opened it — matching the table cell only because the picker lists the field
names. `div` vs `button` was an artifact of comparing a cell to a closed menu, and every one of the tier's
`OPEN-TAG` rows was that artifact.

Recounted straight from the tracked captures, over the 12 surface readings the two pairs can decide
(`MO_PAIR base decidable=6`, `MO_PAIR tooltip decidable=6`): **0** labels are visible on both sides while built
from disjoint element kinds, and **63** are the mispairing — 7 on each of the 9 readings that touch a `/objects/…`
surface, 0 on `/settings`, `welcome` (twice) and the tooltip-only reading. So the tier carried no evidence of an
animated node changing kind at all.

`emit-motion-rows.py` now refuses the claim on its own inputs: a `|tag` row needs a `selectorClass` shared by at
least one node on each side, or both sides visible. Otherwise the label is filed `OPEN-VIS` — undecided by this
pairing, which is a fact about the capture and explicitly not a pass. `MO_KINDSCAN` is an independent recount
inside the same leg (`readings=12 both_visible_kind_flips=0 hidden_port_labels=63 other_mismatch=0`) so the
number does not merely restate the guard that produced the rows; `other_mismatch` is the bucket that would grow
if the two ever disagreed. Wired into the batch through the family grep in
[rust/tools/measure-batch-ledger.sh:202](file:///Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/coverage-census/rust/tools/measure-batch-ledger.sh#L202).

Measured on the rewrite run: `MO_TALLY rows=17 CLOSED=2 OPEN=7 OPEN-TAG=0 OPEN-VIS=5 OPEN-COUNT=1 CEILING=2`,
`MO_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0
tracked_rows=17 measured_rows=17`, `MO_IDS new=0`, `ROW_FAMILY_REGRESSION=0`, grammar
`regions=4 inside_rows=177 bad_state=0 bad_cells=0 dups=0`. Openness was preserved as `OPEN-VIS`, not cleared —
which was the point; five of those rows changed state cell and note only.

Two things this rewrite nearly got wrong, both worth recording:

* **Re-keying the rows would have faked movement.** The first run keyed the new rows `…|hidden-label`, so the id
  map minted five fresh numbers in the `MO` series (19 through 23) and retired `MO-2/4/6/8/15`: `MO_MOVEMENT untracked_new=5 tracked_absent=5` for
  five rows that never left the tier. A ledger id should track the claim, not the wording of the claim, so the
  `|tag` id is reused whenever that surface's whole kind claim was the false one, and `|hidden-label` only when a
  surface genuinely carries both a real flip and an undecided pairing. The corrected run reports `MO_IDS new=0`
  with every movement term zero.
* **The state cell is machine-read, so a new state is a schema change.** `OPEN-VIS` follows the `OPEN-<UPPER>`
  class the grammar checker accepts (`check-ledger-grammar.py` returns `bad_state=0`), and the emitter's
  `States:` list plus `MO_TALLY` were extended in the same commit — a state that prints rows but no tally term
  is a row that disappears from the batch count.

What remains open in this tier after the correction is the part the mispairing never touched: `MO-3`, `MO-5`,
`MO-7`, `MO-10`, `MO-12`, `MO-16` (animated labels the reference captures and the port does not), `MO-9`
(equal values, different multiplicities on 11 label/prop pairs), `MO-17` (the two pairs disagree on `welcome`),
and `MO-11` (CEILING, the tooltip pair has no reference half for that surface). Closing the five `OPEN-VIS` rows
needs a capture that opens the port's field picker so both sides contribute a record-table cell — that is a
capture-protocol change, not a product fix, and no row here claims the product is correct.

## The published census block disagrees with its own source — measured, id by id (2026-12-06)

`batch/fold.sh:89` splices **the whole of this file** into `rust/UI_PARITY.md`'s
`GENERATED coverage-census-rows` block, so any row the published copy holds that this file no longer produces is
a verdict the batch is publishing from a lag, not from the code. Scanned both artifacts by id and state cell
(`id` + first state token of the row, source = `ledger-rows.md`, published = the block only):

`SRCVS_PUB src_ids=246 pub_ids=41 stale=20 unpublished=205 derelict=0 published_multi=1`

The 20 stale ids split into two different problems, and only one of them is mine.

**Fourteen are prose in the state cell.** `CC-2`, `CC-12`, `CC-13`, `CC-14`, `CC-15`, `CC-19`, `CC-20`, `CC-21`,
`CC-22`, `CC-23`, `CC-26`, `CC-27`, `CC-29`, `CC-30` read e.g. `ORDER-DIVERGENT → see BM8 post-fold pass`,
`CLOSED — premise correction (stale bundle…`, `SPLIT: tabindex leg **CLOSED**, focusabl…`, `CLOSED by BM8`. Those
cells are not in the state grammar, so the census tally counts them as neither open nor closed — this is the
`bad_state=17` the grammar checker reports against `rust/UI_PARITY.md` and it is the reason the published open
count and the source open count are not the same number. This file already carries the normalized cells
(`OPEN-ORDER`, `CLOSED`, `OPEN-DOM`, `OPEN-EVIDENCE`), so the correction is a re-splice, not an edit: the next
fold moves all fourteen.

**Six are state-direction lags, and they under-report closures.** `CC-4`, `CC-5`, `CC-7`, `CC-9` publish `OPEN`
against source `CLOSED`; `CC-8` publishes `OPEN-EVIDENCE` against `CLOSED`; `CC-6` publishes `OPEN` against
`CEILING`. So the published census shows four closed rows as open (`CC-4`, `CC-5`, `CC-7`, `CC-9`), one closed row
as an evidence gap (`CC-8`), and one row as open that the source deliberately refuses to decide (`CC-6`).
`derelict=0`
says the reverse never happens: no published row is a verdict this file has retired, which is the direction that
would actually mislead (a stale `CLOSED` the source no longer supports).

**`unpublished=205` is not a defect and should not be read as one.** The published block was captured from an
earlier, smaller file (41 ids); the five generated regions (`census-ks-rows`, `census-mo-rows`,
`census-pr-rows`, `census-fo-rows`, `census-ui-rows`) plus the normalized CC prose rows all land in the block on
the next fold. `published_multi=1` is `CC-18`, which appears twice in the block because the published copy still
holds the pre-rename id: this file split that claim into `CC-18` (the delivery wire contract, :387) and
`CC-18a` (the superseded framing kept for its source anchors, :337), so the collision is already resolved at
source and only the splice lags. `dups=0` for this file confirms it.

**The collision a re-splice cannot fix is a cross-file one.** `CC-11`, `CC-12`, `CC-13` exist as row lines in
BOTH `GENERATED coverage-census-rows` (`rust/UI_PARITY.md:8901`, `:8902`, `:8903`) and `GENERATED front-ui-rows`
(`:9894`, `:9893`, `:9895`), and `fold.sh:89` splices those blocks from two different files
(this one, and `.worktrees/front-ui/rust/parity/frontui/2026-12-05-ledger-rows.md`), so no re-run reconciles them.
Measured at both sources, the two sets are the SAME claims in two shapes, not two verdicts:

- `CC-11` — census: `OPEN`, 5 cells, "narrowed to 2 nodes by the two-sided re-measure". front-ui: 4 cells with
  the divergence in the state slot ("port attaches `cell-drag` to 4 handles; reference lacks
  `…-gater-for-drag-scroll`") and "handles are **equal in population** (`columnDragDropClass 3 == 3`, …)" in the
  claim slot.
- `CC-12` — census: `CLOSED`, 5 cells, "premise correction (stale bundle + token/component conflation)".
  front-ui: 4 cells, state slot "port toast `z-index 2147483647` vs reference `10002`", claim slot "the toaster is
  **equal** — both compute `10002` (`style.css:158` sheet)".
- `CC-13` — census: `OPEN-DOM`, 5 cells, "re-measured with a reachability split; the direction in my own row was
  wrong". front-ui: 4 cells, state slot "port `121 focusable / 61 negative` vs reference `35 / 5`", claim slot
  "magnitudes refuted: `71 / 30 / 19(zero)` vs `52 / 3 / 44(zero)`".

(The comparison is deliberately a bullet list, not a markdown table: a `| CC-11 | …` line in this file is copied
verbatim into the published block by `fold.sh`, so a comparison table would itself create three published
duplicates — the exact offender this section reports.)

So two things follow, and neither is a product finding. (a) The published census **double-counts three surfaces**
while both blocks ship, which is why `check-ledger-grammar.py` reports `dups=4[CC-11 CC-12 CC-13 CC-18]` against
`rust/UI_PARITY.md` but `dups=0` against this file. (b) The front-ui copies put divergence text where the state
cell belongs, which is a `bad_cells`/`bad_state` offender, not a counted verdict — that lane already carries its
own re-measures under `FU-` ids (measured: 30 rows `FU-1`..`FU-28`, plus `FU-3b` and `FU-20b`, in that same file,
and this file cites `FU-17` and `FU-3b` by name in `CC-6`/`CC-8`), so the three `CC-` rows there are the residue
of the pre-`FU` numbering. Re-keying or dropping them is front-ui's edit in front-ui's file; it is recorded here
because the batch is what publishes the collision, and this lane does not write `rust/UI_PARITY.md`.

### The re-splice hypothesis, tested rather than asserted (2026-12-06, this pass)

"Fourteen move on the next fold" was a claim about a splice that had not run. It was checked by doing the splice
in memory - take the published `rust/UI_PARITY.md`, replace the `GENERATED coverage-census-rows` span (659 lines)
with this file's current 2548 lines, and re-count with the same rules `check-ledger-grammar.py` uses:

```
published UI_PARITY:      inside_generated_rows=49  bad_state=19  dup_ids=['CC-11','CC-12','CC-13','CC-18']
simulated re-splice:      inside_generated_rows=321 bad_state=5   dup_ids=['CC-11','CC-12','CC-13']
```

So the fold moves 14 of the 19 bad state cells and clears the `CC-18` collision, and it raises the block's counted
rows from 49 to 321. It does not touch the other five, and those five are not this file's: three are front-ui's
`CC-11`/`CC-12`/`CC-13` rows (above), and two belong to a block that has **no lane source at all**.

`CO-3` (`rust/UI_PARITY.md:10473`, state cell `WITHDRAWN`) and `CO-4` (`:10474`, `CLOSED (premise corrected)`) sit
inside `GENERATED coordinator-rows`, and `grep -rl '^| CO-' rust/parity/` finds no file in the repo that produces
them. `fold.sh` splices `coverage-census-rows` and `front-ui-rows` only, so that block was written straight into
`rust/UI_PARITY.md` - which means it survives every fold unchanged, and it is the one region where a stale verdict
cannot be cleared by re-measuring anything. Two edits fix it at the place it was authored: `WITHDRAWN` is not a
state in this grammar (the vocabulary is `OPEN`, `OPEN-<UPPER>`, `CLOSED`, `CEILING`), and `CO-4`'s parenthetical
belongs in the claim column with `CLOSED` alone in the state cell. Both are the coordinator's rows, so they are
reported here with line anchors rather than edited from this lane.

**One caution for whoever re-splices:** the simulation was run against this file on `19ce8bd0`, and the count
`inside_generated_rows=321` is what the published block will show afterwards. If a fold lands a source file whose
rows use ids this block already carries, the dup count moves with it - `dups` is computed across ALL generated
regions, so a lane minting a `CC-` id for a new claim creates a published duplicate even though both source files
are clean on their own.


## The DB family — the backend plane, scored offline from the tracked `backend/` captures

Everything below is computed from files already in the repo (`cc-*.txt`, `cc-*.json`, `union-census.json`,
`rust/baseline/workspace-schema-2.61.0.sql`) by
`rust/parity/coverage-census-2026-12-05/backend/emit-db-rows.py`, registered as the `DB:backend` family in
`rust/tools/measure-batch-ledger.sh`. No server, no database, no token is contacted: the plane already had
captures and no counted rows, so this turns an existing evidence set into movement.
<!-- BEGIN census-db-rows -->
| DB-1 | CLOSED | the two live planes expose an identical 41-tables set - compared by name, not by count (the instrumented half of CC-16, which stays OPEN on its baseline-dump reason: this row re-measures the set every batch, CC-16 cannot) | reference 41 tables | port 41 tables | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-ws-tables.txt |
| DB-2 | CLOSED | the two live planes expose an identical 880-columns set - compared by name, not by count | reference 880 columns | port 880 columns | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-ws-cols.txt |
| DB-3 | CLOSED | all 880 columns both planes declare agree on type, nullability and default (not just on name - the 880/880 totals alone would also hold if every type disagreed), and the whole-column-set membership agrees too | reference 880 column signatures | port 880 column signatures | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-sig.txt |
| DB-4 | OPEN | the core table sets differ: port-only databaseEvent, messageView, queueJob (+1 more); ref-only _typeorm_generated_columns_and_materialized_views, _typeorm_migrations - these are plane-level additions/absences, so the workspace parity rows above do not cover them. The shared set is 80 tables. the halves are a `pg_class` relkind r/p census, so a core VIEW is not a table here - and deferredWorkspaceMigrationAction is a view BOTH planes declare, which is why a filter that admits views reads one more shared name than this one does | reference 82 core tables | port 84 core tables | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-core-tables.txt |
| DB-5 | CLOSED | the 80 core tables shared by both planes carry identical column sets; the totals come from the tables only one side has, which is the core-table-set row above, not a column-level divergence | reference 1229 core columns | port 1280 core columns | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-core-cols.txt |
| DB-6 | CLOSED | the 1280 vs 1229 core-column totals are fully attributed: 60 columns sit under port-only tables, 9 under ref-only tables, and the shared tables contribute 1220 on both sides (1220 ref) - a total difference with no residue is not an unexplained drift | reference 1229 core columns | port 1280 core columns | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-core-cols.txt |
| DB-7 | CLOSED | all 110 shared enum names resolve to identical label lists in identical order; the only set difference is __DirectiveLocation, __TypeKind, which are GraphQL spec-meta pseudo-enums the reference's introspection lists and the port does not, not product enums | reference 110 shared enum names | port divergent 0 | rust/parity/coverage-census-2026-12-05/backend/cc-enum-divergences.json |
| DB-8 | OPEN | 200 of the 249 field-bearing shared OBJECT types (480 shared names total) have at least one field whose TYPE the port cannot resolve (160 types resolve NONE, 40 resolve some) - the port emits {"kind":"NON_NULL","name":null,"ofType":null} when a name is absent from `schema_type_specs()`, which is the single mechanism behind CC-19..CC-22 counted instead of exemplified; e.g. Agent (20 fields, 1 null), Application (35 fields, 1 null) | reference 480 shared /metadata names, 249 of them field-bearing | port 200 of 249 types with an unresolved field type | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-9 | OPEN-SCOPE | only 49 of 480 shared types are fully resolved on both sides, so the zero type-divergence readings below are statements about that subset - the census cannot currently compare field TYPES for the other 200 types at all | reference 480 shared /metadata names, 249 of them field-bearing | port 200 of 249 types with an unresolved field type | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-24 | OPEN-SCOPE | the whole tier compares 3737 names on both sides (2140 fields, 570 args, 1027 input fields); the port leaves 940 of them without a resolvable type (930 fields, 6 args, 4 input fields) while the reference half resolves 0, so the zero-type-divergence rows are statements about 2797 names, not 3737 - and the type-name gap row is likewise a name-set fact: nothing in these artifacts says whether any of those names is reachable from a query, so neither a source grep nor this leg can retire it | reference 3737 names compared, 0 unresolved | port 940 of 3737 names unresolved (25.2%) | rust/parity/coverage-census-2026-12-05/backend/cc-field-shapes-{port,ref}.json |
| DB-10 | OPEN | the port lists 6 GraphQL spec-meta OBJECTs in its `__schema.types` aggregate but `__type(name:)` returns null for every one of them (__Directive, __EnumValue, __Field (+3 more)) - an introspection client that walks by name gets nothing, which is a different failure from a missing type | reference 6 spec-meta types listed in the aggregate | port per-type __type() answers null | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-11 | OPEN | 13 argument(s) differ by NAME between the two planes - ref-only: Object.indexMetadatas(filter), Object.indexMetadatas(paging); port-only: Application.objects(filter), Application.objects(paging), ApplicationContent.fields(filter) (+8 more) | reference 2 argument(s) the port lacks | port 11 argument(s) only the port has | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-12 | OPEN | 4 input field(s) differ by NAME between the two planes - port-only: CreateViewInput.isPrivate, CreateViewInput.isSystemSideEffect, CreateViewInput.universalIdentifier (+1 more) (the same members FO-12/FO-13 name from `field-order/*-field-order.json`; kept as a second measurement of one divergence, not a second divergence - the two halves were captured on different days, so a row here can go CLOSED while FO still reads open) | reference 0 input field(s) the port lacks | port 4 input field(s) only the port has | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-13 | CLOSED | on every shared type both planes list the same field NAMES (0 missing, 0 extra) - so the field-shape divergence is resolution, not membership | reference 0 field name(s) the port lacks | port 0 port-only field name(s) | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-14 | CLOSED | where a field type IS resolved on both sides, 0 diverge and 0 input types diverge, across the 49 fully-resolved types - bounded by types/comparable-scope, so this is not tier-wide type parity | reference 0 field-type + 0 input-type divergence(s) | port 49 of 480 names comparable on type | rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json |
| DB-15 | OPEN | 49 mutation field(s) name a return type the port cannot resolve (createCommandMenuItem returns CommandMenuItem!, createManyNavigationMenuItems returns [NavigationMenuItem!]!, createManyViewFieldGroups returns [ViewFieldGroup!]! (+46 more)) - the declared wrapper is present, the element type is missing | reference 49 mutation return types | port resolves to NON_NULL(name=null) | rust/crates/server/src/metadata/api/selection.rs (census lines 14, 20, 106, 108) |
| DB-16 | OPEN | the port's `/metadata` parser rejects a document with more than one root field ("Operation "query" has more than one root field.") where the reference answers 6 named types from the same document (enqueueRes, evtLive, jobState (+3 more)) - so every multi-root backend leg has to be captured as one request per type on the port, which is why the port halves of this tier cost 480 round-trips and the reference halves 1 | reference answers 6 type(s) in one document | port refuses the document, returns no data | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-job.json |
| DB-17 | CLOSED | both halves of the field-shape and enum census carry the same timestamp, so every row above is a two-sided reading rather than a port answer compared against an older reference | reference captured 2026-12-05T17:55:50Z | port captured 2026-12-05T17:55:50Z | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-measured-at.json |
| DB-23 | CLOSED | the tracked halves are 0.9 days old, under the 14-day threshold, so the CLOSED rows in this family are a current reading; past the threshold this row goes OPEN-STALE on its own and the batch has to re-capture | reference reference half 2026-12-05T17:55:50Z | port port half 2026-12-05T17:55:50Z | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-measured-at.json |
| DB-18 | CLOSED | the tracked provenance files carry a `tokenFile` PATH on both sides (a .json-terminated path) and no token value - asserted as a row so a re-capture that starts writing the secret itself fails the batch instead of committing a credential | reference tokenFile is a path | port tokenFile is a path | rust/parity/coverage-census-2026-12-05/backend/cc-{port,ref}-measured-at.json |
| DB-19 | OPEN | 129 type names the reference declares and the port does not (first: AccessGroupPropagationProgress, AgentDailyRunCount, AgentMessagePart (+126 more)), against 2 port-only (Timestamp, Void) - this is the scalar-count claim CC-19..CC-22 exemplified, carried as one counted number so a fold can move it | reference 730 type names (live, 2026-12-06T01:44:21Z) | port 603 type names | rust/parity/coverage-census-2026-12-05/backend/ref-typenames-live-bm12.txt + port-typenames.txt |
| DB-20 | OPEN | the port's own type list contains 2 name(s) more than once (PageLayoutWidgetPosition, WidgetConfiguration) while the reference list is unique - a name declared twice resolves to whichever registration wins, so the aggregate and the per-type answer can disagree | reference list 730 / unique 730 | port list 620 / unique 618 | rust/parity/coverage-census-2026-12-05/backend/union-census.json |
| DB-21 | OPEN | the two tracked port type lists disagree: `union-census.json` records 620 and `port-typenames.txt` holds 603 - different captures of the same plane, so the missing-type count above is reported from the name list and the duplicate-name claim from the census that computed it | reference 730 ref names | port 620 vs 603 | rust/parity/coverage-census-2026-12-05/backend/union-census.json vs port-typenames.txt |
| DB-22 | CEILING | the tracked baseline dump declares 39 `CREATE TABLE` while both live planes serve 41 workspace tables - the dump is a fixture, not the contract, so a schema row scored against it (CC-16's original premise) measures a document that has drifted; closing this means regenerating the dump, not editing a row | reference 41 live workspace tables | port 39 CREATE TABLE in 2.61.0.sql | rust/baseline/workspace-schema-2.61.0.sql |
<!-- END census-db-rows -->
DB_TALLY rows=24 CLOSED=11 OPEN=10 OPEN-SCOPE=2 CEILING=1 shared_types=480 unresolved_types=200 ref_only_types=129
DB_XCHECK type_list_port=603 union_port=620 ws_rows=41 core_rows=84
DB_IDS new=0 persisted=False path=rust/parity/coverage-census-2026-12-05/backend/db-row-ids.json
DB_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0 tracked_rows=24 measured_rows=24

**One mechanism, 200 types.** `DB-8` is the row this family exists to count: of the 249 shared OBJECT types that
carry fields, 200 have at least one field whose TYPE the port cannot resolve (160 resolve none, 40 resolve some).
The raw capture is `{"kind":"NON_NULL","name":null,"ofType":null}` — the wrapper is there, the element name is not,
which is what the port's resolver does with a name missing from `schema_type_specs()`. CC-19 through CC-22 each
name one surface of that (Webhook, the five event payload types, EnqueueJob, the four permission types); here it is
one number that a fold can move. `DB-9` is its type-granular bound: only 49 of the 480 shared names are comparable
on type at all. `DB-24` is the same bound in names, recounted from the two shape halves rather than copied from the
bucket file — 3,737 names compared on both sides (2,140 fields, 570 args, 1,027 input fields), of which the port
leaves 940 without a resolvable type (930 fields, 6 args, 4 input fields) while the reference half leaves 0. So the
zero-divergence rows (`DB-13`, `DB-14`) are statements about 2,797 names, and the type-name gap row (`DB-19`) is a
name-set fact: nothing in these artifacts records whether a declared name is reachable from any query.

**What the schema plane does agree on.** The workspace plane is identical by name and by signature — 41 tables
(`DB-1`), 880 columns (`DB-2`), and all 880 agreeing on type/nullability/default (`DB-3`, which the totals alone
would not prove). The core plane agrees on every one of the 80 tables both sides have (`DB-5`) and the 1280-vs-1229
column totals are fully attributed with no residue (`DB-6`: 60 columns under port-only tables, 9 under reference-only).
All 110 shared enum names carry identical label lists in identical order (`DB-7`).

**Three disagreements with rows that already exist, kept rather than harmonised.**
- `DB-4` vs `CC-17`: the same four port-only core tables and the same two reference-only ones. `CC-17` once read
  **81** shared where this family measures **80**, and the row recorded that as one count being stale. It was
  neither count being stale — it was the relation class: `deferredWorkspaceMigrationAction` is a core **VIEW** on
  both planes, so a filter that admits views returns one more shared name than a table census does. Both rows now
  come from the same `pg_class` r/p halves, and `backend/cc-halves-stamp.json` names the view the filter excludes.
- `DB-12` vs `FO-12`/`FO-13`: the same four port-only input fields (`CreateViewInput.isPrivate`,
  `.isSystemSideEffect`, `.universalIdentifier`, `UpdateViewInput.isPrivate`) measured from a second capture taken
  on a different day. Deliberately a duplicate — one row can go CLOSED while the other still reads open, which is
  the capture drift itself, not two divergences.
- `DB-1` vs `CC-16`: `CC-16` is scored against the shipped baseline dump and stays OPEN on that document reason;
  `DB-1` re-measures the live pair every batch. `DB-22` is the gap between them stated as a row: the dump declares
  39 `CREATE TABLE`, both live planes serve 41.

**The rows go stale on purpose.** Every artifact here is a frozen capture, so a fold that changes the schema moves
none of them until `backend/` is re-captured. `DB-17` asks whether the two halves were contemporaneous, and `DB-23`
asks how old they are against a stated 14-day threshold — it was 0.5 days old when this family was written, so the
family reads honest today and reads `OPEN-STALE` on its own in two weeks rather than staying green on a stale
snapshot. `DB-18` is the credential guard: the provenance files must keep `tokenFile` a path, so a re-capture that
starts recording the token value itself fails the batch instead of committing a secret. That row's assertion is
checked on the field SHAPE (a `.json`-terminated path) and never on its value — printing what the field holds would
defeat the row's own purpose.

**Two claims the artifacts do not let me settle, kept visible as rows.** `DB-19` counts 129 reference-only type
names against 2 port-only, but `DB-21` records that the two tracked port lists disagree with each other (603 in
`port-typenames.txt` vs 620 in `union-census.json`), so the missing-name count is reported from the name list and the
duplicate-name claim (`DB-20`, two port names registered twice) from the census that computed it — not averaged. And
the scope limit (`DB-24`) is measured, not asserted: 3,737 names are compared across the 480 shared types, and the
artifact set carries no row- or query-level reachability data at all, so "the reference declares 129 types the port
does not" is a name-set fact. It is not evidence that any of them is reachable, which is exactly why a source grep
cannot retire `DB-19` either — a name may be reachable through a field the census never enumerated.

**How the legs got their teeth.** Two CLOSED rows were flipped and re-measured, with the region write suppressed
(`ROW_FAMILIES_WRITE=0`) so the regression judged without rewriting the published rows:
- `DB-1` with `workflowRun` removed from `cc-ref-ws-tables.txt` (41 → 40 rows): `DB_LEG_RC=1`,
  `DB_REGRESSION DB-1: ledger CLOSED -> measured OPEN`, `DB_MOVEMENT closed_to_open=1`,
  `DB_TALLY rows=24 CLOSED=10 OPEN=11 OPEN-SCOPE=2 CEILING=1`.
- `DB-7` with `cc-enum-divergences.json` `divergent` set `0 → 1` and one label appended to the `AuditType` entry:
  `DB_LEG_RC=1`, `DB_REGRESSION DB-7: ledger CLOSED -> measured OPEN`, `DB_MOVEMENT closed_to_open=1`,
  `DB_TALLY rows=24 CLOSED=10 OPEN=11 OPEN-SCOPE=2 CEILING=1`.

Both artifacts were restored with `git checkout --` (`git status` clean on both paths) and the re-run printed
`DB_BLOCK_UNCHANGED=1 rows=24` with `DB-1`/`DB-7` back to CLOSED, so the region on disk is the un-flipped measurement.

**Idempotence.** Two consecutive `ROW_FAMILIES_ONLY=1` runs of `rust/tools/measure-batch-ledger.sh` produced
`DB_BLOCK_WRITTEN=1 rows_before=22 rows_now=23` then `DB_BLOCK_UNCHANGED=1 rows=23`, with
`DB_IDS new=1 persisted=True` on the first and `new=0` on the second — the id map at
`backend/db-row-ids.json` is the only mutable state, and it is tracked so a re-capture cannot renumber the family.

## The WF family — the workflow/AI-schema tier, scored offline from the tracked `workflow/` captures

Sixteen tracked files sit under `workflow/` and `mcp-ai/`, and not one of them was counted: `report.md` narrates
"23==23 action types, 7==7 run statuses, 4 trigger kinds", and the CC rows citing those claims live outside every
marker region, so no batch ever re-measured them. `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py`,
registered as the `WF:workflow` family in `rust/tools/measure-batch-ledger.sh`, turns the same captures into rows.
No server, port, database or reference token is contacted — the reference token lives ~30 minutes and the halves are
days old, so re-measuring has to read files.
<!-- BEGIN census-wf-rows -->
| WF-1 | CLOSED | both halves resolve `WorkflowActionType` to the same 23 labels in the same order (first CODE, LOGIC_FUNCTION) - the census's central equality claim, re-read from the tracked files instead of the prose, so a fold that adds, drops or reorders a label moves it. Bounded to the metadata plane: the name is absent from the reference's core aggregate scan, so a core-plane comparison would read absent-equal rather than label-equal (port /metadata 1, reference /metadata 1, reference /graphql 0) | reference 23 labels, first CODE | port 23 labels, first CODE | rust/parity/coverage-census-2026-12-05/workflow/action-types/WorkflowActionType.{port,ref}.json |
| WF-2 | CLOSED | the run-status enum resolves to the same 7 labels in the same order on both sides (NOT_STARTED, RUNNING, COMPLETED, FAILED, ENQUEUED, STOPPING, STOPPED). Provenance matters here: the dir the census names for this claim, `rust/parity/coverage-census-2026-12-05/workflow/run-status/`, holds 0 tracked files, so the claim is carried by the core-plane captures in the anchor instead - a row anchored to an empty dir is unreproducible no matter how right its number is | reference core plane 7 labels | port core plane 7 labels | rust/parity/coverage-census-2026-12-05/mcp-ai/{port,ref}-core-roots.json + mcp-ai/ref-roots-full.json |
| WF-3 | CLOSED | the status enum is a CORE-plane contract on both sides and absent from the metadata plane on both sides (port /metadata 0, reference /metadata 0, reference /graphql 1) - so the equal label count above is not two-plane equality, and a metadata-plane status claim would be measuring a name neither server declares | reference present /graphql, absent /metadata | port absent from the 605-entry /metadata aggregate, present per-type on /graphql | rust/parity/coverage-census-2026-12-05/workflow/triggers/enumscan.*.json |
| WF-4 | CLOSED | the per-type probe `__type(name:"WorkflowTriggerType")` answers null on BOTH planes, so there is no trigger enum to diff - the reference has no such type either, which is why the census's "4 trigger kinds" cannot be a GraphQL label list and CC-2's trigger claim stays source-only | reference answers `__type: null` | port answers `__type: null` | rust/parity/coverage-census-2026-12-05/workflow/triggers/WorkflowTriggerType.{port,ref}.json |
| WF-5 | CEILING | no ENUM whose name contains "trigger" appears in any scanned aggregate - port /metadata 110 enums, reference /metadata 112, reference /graphql 23 - and the type name itself resolves to null on both planes, so the trigger-kind count is not derivable from introspection at all. Closing it needs the trigger-handling source read, which is the ceiling; a row asserting a number here would be quoting prose, not a capture | reference /metadata 112 + /graphql 23 enum kinds, 0 trigger-named | port /metadata 110 enum kinds, 0 trigger-named | rust/parity/coverage-census-2026-12-05/workflow/triggers/enumscan.*.json |
| WF-6 | OPEN | the same introspection document read from inside `__schema.types`: the port answers 110 ENUM kinds and 0 of them carry labels, while the reference answers 112 kinds with 112 populated. The `enumValues` key is present on every port entry and null on every one, so this is a resolver-depth gap on the AGGREGATE path only - the per-type probes above DO resolve labels - and it is why every enum claim in this census had to be captured per-type. Two independent port captures agree on it: `backend/cc-port-schema-metadata.json` holds 110 enums with 0 labelled lists, and its 605 type names are the identical set as this scan (yes). It is plane-specific too: the port's own core walk reports 23 enums with 23 carrying labels | reference aggregate 112 enums, 112 with labels, 769 labels total | port aggregate 110 enums, 0 with labels, 0 labels total (second capture 0/110) | rust/parity/coverage-census-2026-12-05/workflow/triggers/enumscan.{port.metadata,ref.metadata}.json + backend/cc-port-schema-metadata.json |
| WF-7 | CLOSED | the port's 110 metadata enum names against the reference's 112: reference-only __DirectiveLocation, __TypeKind, port-only -. Both extras are spec-meta pseudo-types, the same artifact the backend family names for its 110-vs-112 - two instruments, two tiers, one cause - and the countable form of "the port's metadata schema omits the introspection types" | reference metadata 112 enum names | port metadata 110 enum names | rust/parity/coverage-census-2026-12-05/workflow/triggers/enumscan.*.json + backend/union-census.json |
| WF-8 | OPEN | one plane, 8 tracked readings and two totals: the name list, this tier's aggregate scan and the backend capture all agree on 605 entries / 603 unique (their name sets are identical, 0 difference either way), while `union-census.json` records list 620 / unique 618 and the self-test walked 620. Duplicate names do not explain the 15-name gap - each side carries the same 2 doubles (PageLayoutWidgetPosition, WidgetConfiguration) - and no tracked file lists the 620 names, so the extras cannot be attributed offline. Every missing-type count in the ledger therefore has to name which total it came from; the backend family's 129 reference-only names is computed from the unique side of this pair | reference internally consistent: 730 in both `enumscan.ref.metadata` and `backend/ref-typenames-live-bm12.txt` | port 605 entries / 603 unique in three artifacts; 620 / 618 in two others | rust/parity/coverage-census-2026-12-05/workflow/triggers/enumscan.port.metadata.json vs backend/union-census.json, port-typenames.txt, reflection-eligibility.json |
| WF-9 | CLOSED | 6 named enum probes, run against both planes on both servers, agree on presence AND on the label set: PermissionFlagType 27/27, RowLevelPermissionPredicateGroupLogicalOperator 2/2, RowLevelPermissionPredicateOperand 16/16, WorkflowActionType 23/23, WorkflowRunStatus absent/absent, WorkflowStepStatus absent/absent. This is the only artifact in the tier where one query document was run against the live reference and the live port in the same pass, which is why its degraded-side stamps are read first (coreSidesEmpty=0, degradedSides=0, all four sides http 200, stamped 2026-12-06T04:52:39Z) | reference /graphql 23 + /metadata 112 enum kinds probed | port /metadata 605 + /graphql 670 types walked | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json |
| WF-10 | OPEN | `WorkflowStepStatus` answers a null `__type` on all four sides, so per-step status has no enum contract on either server - while the port renders step-status values as lowercase strings in its step output (the divergence the CC-10 row carries). The two facts belong together: the divergence is real and it cannot be expressed as an enum diff, because neither side declares the enum, so the fix is the type-edge decision rather than a label list | reference declares no step-status enum on either plane | port declares no step-status enum on either plane | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json |
| WF-11 | CLOSED | the variable-shape introspection leg answers alike on both metadata planes (port answered=True codes=-, reference answered=True codes=-) and on neither core plane - so the workflow variable contract is readable only through `/metadata` on both servers, which is what the port's multi-root rejection compounds: a single document cannot fetch a variable shape and anything else at once | reference /metadata answered=True | port /metadata answered=True | rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json |
| WF-12 | CLOSED | the four core-root families counted by substring on both sides: agent 21==21, skill 0==0, mcp 0==0, workflowRun 14==14. The reference lists are the `*_substring` keys and the port lists are the `port_core_*` keys, and that pairing is the point: the earlier false divergence in this family came from a prefix-vs-substring asymmetry. The port file also records why its first reading was empty - a combined `__schema`+`__type` document the port parser rejects - so a 0-count list there is a rejected query, not an absent feature | reference substring counts core_agent_roots=21, core_skill_roots=0, core_mcp_roots=0, core_workflowRun_roots_substring=14 | port port_core_* counts port_core_agent_roots=21, port_core_skill_roots=0, port_core_mcp_roots=0, port_core_workflowRun_roots=14 | rust/parity/coverage-census-2026-12-05/mcp-ai/{port,ref}-core-roots.json |
| WF-13 | OPEN-SCOPE | the metadata skill roots total 7 in `reach-deep` (skills, skill queries + createSkill, updateSkill (+3 more) mutations) and 7 in `reach-final`. Equal, but neither file carries a side or plane field, so this is an agreement between two unattributed probes rather than a named port/reference pair - bounded until a re-capture stamps which server each list came from | reference `reach-final` lists 7 names | port `reach-deep` totals q+m = 7 | rust/parity/coverage-census-2026-12-05/workflow/reach-deep.json + reach-final.json |
| WF-14 | CEILING | four tracked readings count agent-named roots four ways: reach-final metadata_agent_roots=8, ref-roots-full meta_agent_q=31, ref-roots-full meta_agent_m=146, reach-deep meta_agent q=6 m=6. None states its filter, and the spread (single digits against 31/146) is far too large to be a server difference - the larger lists are every metadata root, not the agent family. So the AI-root tier has no comparable denominator and a row claiming an agent-root count would be quoting whichever artifact was opened first | reference ref-roots-full: 31 query + 146 mutation names match the substring | port reach-deep/reach-final: 12 (q+m) and 8 names | rust/parity/coverage-census-2026-12-05/workflow/reach-deep.json + reach-final.json + mcp-ai/ref-roots-full.json |
| WF-15 | OPEN-SCOPE | every settings signal in the probe artifact reads negative: `core_settings_like_roots` 0 entries, `core_has_settings_query` false, `metadata_has_settings_query` false, `settings_section_type` null - so the `/settings/workflows` and `/settings/ai-templates` gaps are not a missing enum or root name in the schema, which is consistent with the reference falling back to another section. Bounded because the file names no side: it cannot say whether it probed the port or the reference, so it supports the shape of the gap, not its ownership | reference route fallback behaviour is what CC-14/CC-15 carry | port no settings-named root and no section type in the probe | rust/parity/coverage-census-2026-12-05/workflow/reach-final.json |
| WF-16 | CEILING | across 534 core + 461 reference roots the only dry/preview/simulate/test/execute-named roots are executeOneLogicFunction, getAiSystemPromptPreview, gettingStartedWorkflowPreviews, previewMessageCampaignAudience, previewMessageCampaignSend, sendMessageCampaignTest, and none renders a workflow step - this is the mechanism behind the tier's other ceilings, not one more instance of a missing registration. Until the port-side dry-run endpoint decision is taken, per-step Handlebars output, MCP_TOOL execution results and step-status values stay unaskable | reference 995 roots scanned, none per-step | port 6 preview-shaped roots named, none rendering a step | rust/parity/coverage-census-2026-12-05/workflow/no-dryrun-proof.json |
| WF-17 | CEILING | the Handlebars leg recorded verdict=NOT_MEASURED from source reading only: both sides resolve `{{...}}` templates (True) and the leg notes the action-type registry is measured equal 23/23 by introspection while per-step resolution is not observable. Its stated reason: "no dry-run endpoint on either side + reference read-only; action-type registry itself is MEASURED-EQUAL (23/23) via introspection, but per-step template resolution is not independently observable." - so the engines agree, the per-step output does not, and the difference is the dry-run ceiling above | reference source read only, no rendered step output | port verdict NOT_MEASURED | rust/parity/coverage-census-2026-12-05/workflow/handlebars/verdict.json |
| WF-18 | OPEN | 3 of the 6 capture dirs this tier's narrative cites hold ZERO tracked files at the HEAD tip: workflow/run-status, mcp-ai/ai-agent, mcp-ai/mcp-client. A claim anchored there cannot be re-measured offline, so the rows that need those readings point at the files that actually carry them (the run-status row is re-anchored to the core-plane root captures) and this row keeps the gap in the ledger instead of in a footnote | reference dirs cited by this tier: 6 | port tracked files per dir: mcp-ai/ai-agent=0, mcp-ai/mcp-client=0, workflow/action-types=2, workflow/handlebars=3, workflow/run-status=0, workflow/triggers=5 | rust/parity/coverage-census-2026-12-05/workflow + mcp-ai |
<!-- END census-wf-rows -->

**The new divergence this family found: 769 enum labels against 0.** `WF-6` is not one of the census's narrated
claims — it fell out of reading the same introspection document from *inside* `__schema.types`. The port's metadata
aggregate lists 110 ENUM kinds and answers `enumValues: null` for every one; the reference lists 112 and answers
769 labels. The key is present, so nothing errors — a client that walks the aggregate gets names with no values. Two
independent port captures agree (`backend/cc-port-schema-metadata.json` holds the identical 605-name set and the same
110/0), and the port's own **core** aggregate answers 23 enums with 23 label lists, so this is resolver depth on the
metadata plane only. It is also the mechanism behind the shape of this whole census: every enum number in the ledger
came from a per-type probe because the aggregate path cannot supply one. `DB-8` counts the same failure on the field
side (200 types whose field type renders as a `NON_NULL` wrapper with no element name); `WF-6` is its enum-side twin,
and a fold that fills the aggregate resolver moves `WF-6` to CLOSED without touching a row.

**One plane, two totals, and neither is wrong.** `WF-8` records eight tracked readings of the port `/metadata` type
count that resolve to two numbers: 605 entries / 603 unique (the name list, this tier's scan, and the backend capture,
whose name sets are identical to each other) and 620 / 618 (`union-census.json` and the self-test's walk). The same two
duplicate names (`PageLayoutWidgetPosition`, `WidgetConfiguration`) sit inside each pair, so dedup does not explain the
15-name gap, and no tracked file lists the 620 names — the extras are unattributable offline. That is why this row is
OPEN while the reference side of the same comparison is internally consistent at 730 in two artifacts. It also bounds
`DB-19`'s "129 reference-only names": that figure is computed from the unique side of this pair, and the ledger says so
in both families rather than averaging them.

**Where the tier's equality claims are plane-scoped.** `WF-1` (23==23 action types, same order) holds on `/metadata`;
`WF-2` (7==7 run statuses, same order) holds on `/graphql`; `WF-3` records that each name is *absent* from the other
plane on both servers, so neither claim generalises. `WF-4`/`WF-5` are the trigger question settled twice: the type
name answers a null `__type` on both planes, and no ENUM containing "trigger" exists in 110, 112 or 23 enum kinds — so
"4 trigger kinds" has no schema anchor and stays a source-derived claim. `WF-9` is the strongest two-sided artifact in
the tier: six named probes run against both planes on both servers in one pass, agreeing on presence and label set
(27/27, 2/2, 16/16, 23/23, and two names absent on all four sides), read under `coreSidesEmpty=0`/`degradedSides=0`.

**Four rows name a measurement problem, not a product gap.** `WF-13` and `WF-15` rest on files that carry no side or
plane field, so their agreement is bounded (`OPEN-SCOPE`) until a re-capture stamps which server each list came from;
`WF-14` finds four readings of "agent roots" (8, 12, 31, 146) with no filter named on any of them, which is a CEILING
rather than a divergence; `WF-18` counts the capture dirs that hold nothing at all — `workflow/run-status`,
`mcp-ai/ai-agent`, `mcp-ai/mcp-client` have 0 tracked files, so the run-status row is deliberately anchored to the
core-plane root captures instead of to the dir the prose cites.

**How the legs got their teeth.** Two CLOSED rows were flipped and judged with the region write suppressed
(`ROW_FAMILIES_WRITE=0`), so the regression was measured without rewriting the published rows:
- `WF-1`, by deleting `WAIT_FOR_EVENT` from `workflow/action-types/WorkflowActionType.ref.json` (23 → 22 labels):
  `WF_LEG_RC=1`, `WF_REGRESSION WF-1: ledger CLOSED -> measured OPEN`, `WF_MOVEMENT closed_to_open=1`,
  `WF_TALLY rows=18 CLOSED=7 OPEN=5 OPEN-SCOPE=2 CEILING=4 action_types=22`.
- `WF-9`, by dropping one label from `sides.reference.named.WorkflowActionType.labels` in
  `workflow/reflection-eligibility.json` (23 → 22): `WF_LEG_RC=1`,
  `WF_REGRESSION WF-9: ledger CLOSED -> measured OPEN`, `WF_MOVEMENT closed_to_open=1`, and the same
  `CLOSED=7 OPEN=5` tally — note `action_types=23` stayed correct there, which is the proof the two rows read
  different artifacts rather than one shared number.

Both files were restored with `git checkout --` (`git status --porcelain` on each path: 0 lines) and the following run
printed `WF_BLOCK_UNCHANGED=1 rows=18` with `WF-1`/`WF-9` back to CLOSED, so the region on disk is the un-flipped
measurement.

**Registration and idempotence.** The leg is the seventh spec in `rust/tools/measure-batch-ledger.sh`'s row-family
loop (`"WF:workflow:emit-workflow-rows.py"`), so `check-ledger-grammar.py` and `parity_row_contract.py` now carry the
`WF` prefix in the id class. Two consecutive `ROW_FAMILIES_ONLY=1` runs produced `WF_BLOCK_WRITTEN=1 rows_before=0
rows_now=18` then `WF_BLOCK_UNCHANGED=1 rows=18`, and the ledger's grammar stamp moved from `regions=6|inside_rows=220`
to `regions=7|inside_rows=238` with `bad_state=0 bad_cells=0 dups=0`. The only mutable state is
`workflow/workflow-row-ids.json`, which is tracked so a re-capture cannot renumber the family.

## The AI family — the MCP/AI tier, scored offline from the tracked `mcp-ai/` captures

Twelve tracked files describe the MCP surface and none of them was counted.
`rust/parity/coverage-census-2026-12-05/mcp-ai/emit-ai-rows.py`, registered as the `AI:mcp-ai` family in
`rust/tools/measure-batch-ledger.sh`, turns them into rows. No live request is made: the parity workspace's MCP
feature flag is off, an agent run would write to the read-only reference, and the reference token lives ~30 minutes —
so what can be scored offline is type presence, field shape and error frames.
<!-- BEGIN census-ai-rows -->
| AI-1 | CLOSED | 13 MCP/AI type names probed per-type on both servers: reference declares 13, port declares 13; missing on port none, missing on reference none. The `McpServerTool` probe resolves on BOTH servers (4 fields each: name, description, inputSchema, annotations vs name, description, inputSchema, annotations), so the census premise that the port has no McpServerTool to render a tool list from is disproved against the merged tree - what remains unprovable from here is the tool LIST itself, which needs an enabled feature flag | reference 13 of 13 types declared | port 13 of 13 types declared | rust/parity/coverage-census-2026-12-05/mcp-ai/type-presence.json + mcp-ai/McpServerTool.{port,ref}.json |
| AI-2 | CLOSED | the 13 fields of `McpServer` agree by name on both halves (applicationId, connectionProviderId, createdAt, id (+9 more)) - compared as a set and they also agree in order (see the order row), so the two readings are the same list. This is the membership half of the MCP surface: the port knows the fields exist | reference 13 field names | port 13 field names | rust/parity/coverage-census-2026-12-05/mcp-ai/McpServer-shape.{port,ref}.json |
| AI-3 | OPEN | on the same 13 fields the port's per-type answer carries a type for 1 of them and the reference for 13 of 13 - and the port's shape for the unresolved ones (id, name, label (+9 more)) is not the wrapper-without-element form the backend family counts (`{"kind":"NON_NULL","name":null,"ofType":null}`) but a bare `"type": null`, which is strictly less information: a client cannot even see nullability. So the MCP type's fields are declared and unresolvable at once, and `DB-8`'s count does not include this shape - the two null renderings have to be counted separately | reference 13 of 13 fields carry a type object | port 1 of 13 fields carry a type object (12 bare `type: null`: id, name, label (+9 more)) | rust/parity/coverage-census-2026-12-05/mcp-ai/McpServer-shape.{port,ref}.json |
| AI-4 | CLOSED | identical names in identical order: the port half is not in alphabetical order where the reference half is declaration order - the reference starts id, name, label against the port's id, name, label. the two halves now agree on order too, so the per-type path follows whatever the aggregate fix does | reference declaration order, first id, name, label | port not in alphabetical order, first id, name, label | rust/parity/coverage-census-2026-12-05/mcp-ai/McpServer-shape.{port,ref}.json |
| AI-5 | CLOSED | the same `mcpServers` query on the metadata plane is now refused identically on both servers: code `FORBIDDEN` / `FORBIDDEN`, feature flag IS_MCP_SERVERS_ENABLED vs IS_MCP_SERVERS_ENABLED, and both answer data=null / null. The port no longer serves a root the reference has switched off, so the direction-reversed divergence the census filed is closed against the merged tree. What it does NOT settle: with the flag off on both sides there is still no reading of a populated list, so nothing here says the two servers agree on what the rows contain | reference refused, code FORBIDDEN, flag IS_MCP_SERVERS_ENABLED | port refused, code FORBIDDEN, flag IS_MCP_SERVERS_ENABLED | rust/parity/coverage-census-2026-12-05/mcp-ai/mcpServers-query.{port,ref}.json |
| AI-6 | CLOSED | an intentionally malformed `runAgent` document yields 2 validation errors on the port and 2 on the reference, and the message SETS are identical (all GRAPHQL_VALIDATION_FAILED), covering the same required-field and unknown-field complaints - so the input contract the port validates against is the reference's, not an approximation. Probed with a payload that is invalid by construction, which is how a mutation leg is asked without writing a row to the read-only reference | reference 2 errors, GRAPHQL_VALIDATION_FAILED | port 2 errors, GRAPHQL_VALIDATION_FAILED | rust/parity/coverage-census-2026-12-05/mcp-ai/runAgent.{port,ref}.json |
| AI-7 | CLOSED | the error FRAMES: the port attaches `locations` to 2 of 2 errors, the reference to 2 of 2 - both halves position every error, so the frame shapes match as well as the messages. No breadth gap on this reading: the claim is about the frame shape, not only the message set. Extension keys match on both sides (code) | reference 2 of 2 errors carry locations | port 2 of 2 errors carry locations | rust/parity/coverage-census-2026-12-05/mcp-ai/runAgent.{port,ref}.json |
| AI-8 | CLOSED | the core plane declares 0 mcp-named roots on the port and 0 on the reference, so the whole MCP surface is a metadata-plane feature on both servers - which is what makes the metadata counts the only possible denominator. The metadata plane lists mcpServer, mcpServers queries + createMcpServer, deleteMcpServer (+2 more) mutations on the port (6 roots) against mcpServer, mcpServers + createMcpServer, deleteMcpServer (+2 more) on the reference (6). The older `workflow/reach-deep.json` capture recorded 2 + 4 for the port, which the fresh probe reproduces | reference core plane 0 mcp roots, metadata 6 | port core plane 0 mcp roots, metadata 6 | rust/parity/coverage-census-2026-12-05/mcp-ai/{port,ref}-core-roots.json + mcp-ai/mcp-metadata-roots.{port,ref}.json |
| AI-9 | CLOSED | the metadata-plane mcp root list is now captured on BOTH sides, so the port-only denominator the census filed is gone: 6 roots on the port (createMcpServer, deleteMcpServer, mcpServer, mcpServers (+2 more)) against 6 on the reference (createMcpServer, deleteMcpServer, mcpServer, mcpServers (+2 more)), and the two sets are identical - the flag gate above blocks a populated list, not the root name, which is what makes this comparable at all | reference metadata mcp roots 6 (createMcpServer, deleteMcpServer, mcpServer (+3 more)) | port metadata mcp roots 6 (createMcpServer, deleteMcpServer, mcpServer (+3 more)) | rust/parity/coverage-census-2026-12-05/mcp-ai/mcp-metadata-roots.{port,ref}.json |
| AI-10 | CLOSED | the two port files now differ (c3e5342551c9 vs a49ecaee577c): McpServer.port.json carries 13 fields from a wider selection (plus `isDeprecated` and `inputFields`), McpServer-shape.port.json carries 13 - so the field rows above read one capture, not the same response filed twice | reference one file of this name: `McpServer-shape.ref.json` | port two files, 13 and 13 fields, distinct bytes | rust/parity/coverage-census-2026-12-05/mcp-ai/McpServer.port.json + McpServer-shape.port.json |
| AI-11 | CEILING | the capture dirs this tier's behavioural claims cite hold ai-agent=0, mcp-client=0 tracked files, so there is no stored evidence of an agent run or an MCP client handshake anywhere in the tree - everything the AI tier can score is introspection (type presence, field shape, error frames). That is a real ceiling rather than a gap to fill quietly: closing it needs a live agent run, which writes to the read-only reference, plus the feature flag above to be enabled | reference no run captured (mcp-ai/ai-agent, mcp-ai/mcp-client) | port no run captured (mcp-ai/ai-agent, mcp-ai/mcp-client) | rust/parity/coverage-census-2026-12-05/mcp-ai |
<!-- END census-ai-rows -->

**What the tier says after the `2026-12-06T13:53:44Z` window.** All 13 probed MCP/AI type names resolve on both
servers, `McpServerTool` included (4 fields each, same names, same order), so the registration premise this family
was written against — that the port has no tool type to render a list from — is disproved against the merged tree.
What survives is the resolution half: of `McpServer`'s 13 declared fields the port carries a type object for **1**,
the reference for **13**, and the port's unresolved fields come back as a bare `"type": null` rather than the
wrapper-without-element shape `DB-8` counts. So `AI-2` (names agree) and `AI-3` (types resolve 1/13) are both true of
the same capture, and the family keeps them as two rows on purpose. `AI-3` is the tier's only open row.

**The per-type order question closed.** This section used to record that the reference's `McpServer` fields began
`id, name, label` while the port's began `applicationId, connectionProviderId, createdAt`, and that no order
instrument looked at the per-type `__type(name:)` path. In this window the two halves return identical names in
identical order, so `AI-4` closed and the per-type path is no longer a separate open item from the aggregate path the
`FO` tier scores. That is a reading of the branch the capture ran on (`d59ff449`, port binary built `13:38:35Z`), not
of `origin/main` — a fold that changes `selection.rs` again has to re-run it.

**The direction-reversed row closed too.** `AI-5` was the one place in the tier where the port looked ahead of
itself: the same `mcpServers` document answered `data.mcpServers: []` on the port and `FORBIDDEN` on the reference.
Both planes now refuse with the same code and the same flag named in the message, so the guard is symmetric. The
bound that paragraph carried is still the real limit on the whole family: with the flag off on both sides there is no
reading of a *populated* MCP list anywhere in the tree, so nothing here can claim the servers agree on contents, only
on shape.

**The two-sided mutation leg got narrower and cleaner.** `runAgent` is probed with a document that is invalid by
construction (an unknown input field plus an unknown message field), which is how a mutation leg is asked without
writing a row to the read-only reference — the instrument refuses to send the document at all unless each plane's own
introspection declares those fields unknown, and it aborts if a plane would accept it. On this window both servers
return exactly 2 `GRAPHQL_VALIDATION_FAILED` errors with identical message sets (`AI-6`) and both attach `locations`
to 2 of 2 (`AI-7`), so the frame gap the earlier capture reported — 5 errors, the reference positioning all of them
and the port only two — is not reproducible against these halves.

**Two rows are about the instrument, not the product, and both moved.** `AI-9` was a CEILING because the metadata MCP
root list existed only for the port; the capture now asks both planes, and both declare the same 6 roots, so it is a
scored row. `AI-10` used to report `McpServer.port.json` and `McpServer-shape.port.json` as byte-identical — one
response stored twice, which is how a re-capture could refresh one name and still print a two-sided number. They are
distinct files with distinct bytes on this window, and the field rows above read the wider selection. `AI-11` remains
the behavioural ceiling it was: `mcp-ai/ai-agent` and `mcp-ai/mcp-client` hold no captured run, so everything in this
family is introspection.

**How the legs got their teeth.** Two CLOSED rows were flipped, one at a time, and judged with the region write
suppressed (`ROW_FAMILIES_ONLY=1 ROW_FAMILIES_WRITE=0` — no build, no port, no database), so the regression was
measured without rewriting the rows. Replayed 2026-12-06 14:3xZ against the merged tree, because the original
record was written on a `CLOSED=3` baseline and the artifacts have since moved era:
- baseline before any edit: `AI_LEG_RC=0`, `AI_TALLY rows=11 CLOSED=9 OPEN=1 OPEN-SCOPE=0 CEILING=1
  probed_types=13 port_missing=0 fields=13/13 resolved_port=1 resolved_ref=13`, every `AI_MOVEMENT` counter 0.
- `AI-2`, by dropping the last field (`updatedAt`) from `data.__type.fields` in `mcp-ai/McpServer-shape.ref.json`
  (13 → 12 names): `AI_LEG_RC=1`, `AI_REGRESSION AI-2: ledger CLOSED -> measured OPEN` AND
  `AI_REGRESSION AI-4: ledger CLOSED -> measured OPEN`, `AI_MOVEMENT closed_to_open=2`,
  `AI_TALLY ... CLOSED=7 OPEN=3 fields=13/12 resolved_ref=12`.
- `AI-6`, in a separate pass, by dropping one error from the `errors` list in `mcp-ai/runAgent.ref.json`
  (2 → 1 — the artifact holds 2 codes today, the 5 cited below is the pre-re-measurement capture):
  `AI_REGRESSION AI-6: ledger CLOSED -> measured OPEN` AND `AI_REGRESSION AI-7: ...`, again `closed_to_open=2`,
  `CLOSED=7 OPEN=3`, `AI_LEG_RC=1`.

One edit in one file moves TWO rows in each case: the type-coverage row and the field/order row of the same pair
read the same reference half. The earlier claim here — "two rows went CLOSED→OPEN from two edits in two different
files, so no row leans on a shared constant" — was a reading of a pass whose first flip had not landed, so it said
nothing either way; what the two passes above do establish is that each half is load-bearing for exactly two rows,
which is a coupling to know about before editing a capture, not a weakness in the legs.

Both files were restored with `git checkout --` (direct reads after restore: 13 fields, 2 errors), and the
following run printed `AI_LEG_RC=0` with `CLOSED=9` and all movement counters at 0, so the region on disk is the
un-flipped measurement. That pass also surfaced a staleness in the tracked artifact itself: `mcp-ai/ai-rows.json`
on the tip recorded `duplicateHalf.equal=true` while re-running the leg on the same artifacts gives `false`
(`AI_XCHECK dup_sha_equal=0`, matching the stamp block above). The two port halves now differ only in that
`McpServer.port.json` asks for `isDeprecated` and `McpServer-shape.port.json` does not — flattened key-by-key the
shared paths have 0 value differences and both field lists are the same 13 names in the same order — so the flag
records a query-shape difference between two captures of one type, not a divergence. The refreshed `ai-rows.json`
is committed with this section so the published artifact is reproducible from the tree it ships in.

**Registration and idempotence.** The leg is the eighth spec in `rust/tools/measure-batch-ledger.sh`'s row-family
loop (`"AI:mcp-ai:emit-ai-rows.py"`), so a batch run gets it without an extra command, and
`AI` was added to the id class in `rust/tools/check-ledger-grammar.py`. Ids come from the tracked
`mcp-ai/ai-row-ids.json`, seeded from 0 because no `AI-*` claim existed anywhere before this section — the sequence is
`AI-1`…`AI-11` with no holes. Two consecutive `ROW_FAMILIES_ONLY=1` runs printed `AI_BLOCK_WRITTEN=1 rows_now=11`
then `AI_BLOCK_UNCHANGED=1 rows=11`, with `AI_MOVEMENT tracked_rows=11 measured_rows=11` and all five movement
counters at 0, and the ledger grammar reports `regions=8|inside_rows=249|bad_state=0|bad_cells=0|dups=0` on this file.

## The AB family — the two-sided DOM scenarios and the route inventories, scored offline

Thirteen tracked files under `app-behavior/` and four under `frontend-pages/` are the only place the census holds
rendered-DOM evidence from both servers, and none of it was counted.
`rust/parity/coverage-census-2026-12-05/app-behavior/emit-ab-rows.py`, registered as the `AB:app-behavior` family in
`rust/tools/measure-batch-ledger.sh`, turns them into rows without touching a browser.
<!-- BEGIN census-ab-rows -->
| AB-1 | OPEN-SCOPE | six two-sided DOM scenarios, each a `port.json` and a `ref.json` captured on the same page state. Shared key names per pair: command-menu=3/9, create-record=0/4, drag=4/4, focus-cursor=4/4, side-panel=0/6, toast=8/12. 2 of 6 pairs share NO key name at all (create-record, side-panel), so the two halves of those scenarios are not the same measurement - they are two different questions asked of two servers. Any parity claim about them has to be re-captured with a shared selector list, not argued | reference 39 key names across the 6 halves | port 31 key names across the 6 halves | rust/parity/coverage-census-2026-12-05/app-behavior/*/{port,ref}.json |
| AB-2 | CLOSED | not one element carries an HTML5 `draggable` attribute on either server (draggableCount 0 vs 0), and both `draggableSample` lists are empty. So the column-drag affordance is not implemented as native DnD on either side - the parity question is about the handle elements and their pointer listeners, which is a source-side claim this tier cannot reach | reference draggableCount 0 | port draggableCount 0 | rust/parity/coverage-census-2026-12-05/app-behavior/drag/{port,ref}.json |
| AB-3 | OPEN | the handle census differs: port 14 against reference 5. The stored sample covers 6 of 14 on the port and 5 of 5 on the reference, so class attribution is sample-scoped on the port side: the port's sampled handles are t-menu-separator=5, cell-drag=1, header-cell=1, record-table-colum=1 while the reference's are _separator_wvat8_43=1, header-cell=1, record-index-container-gater-for-drag-se=1, record-table-column-drag-and=1. Read with CC-11, which scores the `cell-drag` attach site in source; this row records only what the DOM actually contained at capture time | reference handleCount 5, sample 5 | port handleCount 14, sample 6 | rust/parity/coverage-census-2026-12-05/app-behavior/drag/{port,ref}.json |
| AB-4 | OPEN | the reachable-element census on the people table: port 121 focusable / 61 with a negative tabindex, reference 35 / 5. This is the number CC-13 is quoted as, read straight from the tracked capture instead of relayed, and it reproduces exactly. Neither half records WHICH elements those are, so the row cannot separate dead DOM from real extra tab stops - that split needs a `[hidden],[inert]` and checkVisibility pass this capture does not have | reference focusable 35, negative tabindex 5 | port focusable 121, negative tabindex 61 | rust/parity/coverage-census-2026-12-05/app-behavior/focus-cursor/{port,ref}.json |
| AB-5 | OPEN-SCOPE | the two halves probed different element sets: port `out` keys ['button', 'input', 'row'], reference ['button', 'input']. The port sampled a `row` (cursor "auto", tabindex "0") and the reference has no such entry, so one of the two servers was asked a question the other was not. Only 2 of 3 sampled elements are comparable | reference sampled 2 elements: button, input | port sampled 3 elements: button, input, row | rust/parity/coverage-census-2026-12-05/app-behavior/focus-cursor/{port,ref}.json |
| AB-6 | OPEN-SCOPE | the same computed property on the same element kind reads "none 2.78571px" on the port and "none 2.78572px" on the reference - a difference in the sixth significant digit of a px value, which is DPR rounding inside the browser's own serialisation, not a product gap. Filed as a row because it is the shape of a false divergence: a pin that byte-compares a computed-style string from two servers will go red on the last digit forever | reference button outline "none 2.78572px" | port button outline "none 2.78571px" | rust/parity/coverage-census-2026-12-05/app-behavior/focus-cursor/{port,ref}.json |
| AB-7 | CLOSED | the notification container is the same element on both servers: 7 of 7 identity cells agree - present=true, role="region", aria="Notifications", pos="fixed", right=0, bottom=0, children=0. So the toast SURFACE matches and the only thing that differs is where it sits in the stacking order (next row) | reference 7 of 7 identity cells, role="region" | port 7 of 7 identity cells, role="region" | rust/parity/coverage-census-2026-12-05/app-behavior/toast/{port,ref}.json |
| AB-8 | OPEN | the port's toast sits at `z-index 2147483647`, the reference at 10002. 2147483647 is the largest value a signed 32-bit integer holds, which is a hard-coded maximum rather than a scale step; the reference uses an ordinary token position. This is CC-12's measurement, taken from the DOM capture rather than the stylesheet | reference z 10002 | port z 2147483647 | rust/parity/coverage-census-2026-12-05/app-behavior/toast/{port,ref}.json |
| AB-9 | OPEN-SCOPE | the reference half records cls, flexDir, h, w and the port half does not, so the toast's size and layout mode are one-sided: the reference box is w=0 h=0 flexDir="column" and the port captured neither. The 8 shared cells cannot say the two containers occupy the same area | reference 12 keys including cls, flexDir, h, w | port 8 keys, none of cls, flexDir, h, w | rust/parity/coverage-census-2026-12-05/app-behavior/toast/{port,ref}.json |
| AB-10 | OPEN | of the 3 keys the two halves share, listboxAria differ: listboxAria is "Commands and records" on the port and null on the reference. Beyond that the counters are not the same measurement - the port reports `optionCount`=18 and a `listboxRole`="listbox", the reference reports `optionRoleCount`=0 and a boolean `hasListbox`=false, so a naive diff on the shared names compares a label against a null while the interesting pair has different names on each side | reference listboxAria null, optionRoleCount 0, hasListbox false | port listboxAria "Commands and records", optionCount 18, listboxRole "listbox" | rust/parity/coverage-census-2026-12-05/app-behavior/command-menu/{port,ref}.json |
| AB-11 | CEILING | neither half was captured with an open panel: the box height is "0px" on both, and the widths are "0.928571px" (port) against "499.994px" (reference) - the port's panel box is 1 px wide where the reference's is 538.453125. So the option-count comparison above is between a collapsed port panel still holding 18 options in the DOM and a collapsed reference holding 0. Nothing in this pair can decide menu parity | reference cmStyle.h "0px", cmRect.width 538.453125 | port panelPos.h "0px", panelRect.width 1 | rust/parity/coverage-census-2026-12-05/app-behavior/command-menu/{port,ref}.json |
| AB-12 | CEILING | the scenario has two reference files and they disagree about the same moment: `ref.json` reports hasListbox=false and 0 options, while `ref-tree.json` walks a tree whose root testid is "command-menu" (1 node carrying it) with 5 clickable elements. The capture set also records, in `create-record/ref.json`, that the reference menu "could not trigger via synthetic keydown (menu did not open)". So the reference half of this scenario is an un-triggered menu plus a DOM tree from a different attempt - the pair has no single reference reading to compare against | reference hasListbox false against a tree with testid command-menu and 5 clickables | port a single half, 18 options, dataState="open" | rust/parity/coverage-census-2026-12-05/app-behavior/command-menu/ref.json + ref-tree.json + create-record/ref.json |
| AB-13 | OPEN-SCOPE | the port half is a DOM census (nodes=1008, 8 panels, 2 inputs, 10 buttons) and the reference half is a verdict object (hasAddNewButton, note, openDialogs, toolbarButtons). There is no shared key, so the pair cannot be diffed cell by cell - what can be read is that the port renders 8 `record-create-*` nodes including a `role=dialog` popup measured at 1x0 px, while the reference reports openDialogs=0 and hasAddNewButton=false and its own note says the create path is an inline empty row or the command menu | reference 4 keys, openDialogs=0 | port 4 keys, nodes=1008 | rust/parity/coverage-census-2026-12-05/app-behavior/create-record/{port,ref}.json |
| AB-14 | CEILING | the reference half loaded the record and rendered nothing of it: url="http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/object/p... and title="Bob Diaz - Person" resolved, but fieldRows=0, panels=[] and h1=null against 1237 DOM nodes. A cold deep-link to a record on the reference leaves the body empty at the settle time this capture used, so every side-panel cell on the reference side is an absence of evidence, not a reading of zero fields. This is the reason the record-surface question stayed open rather than closing as a divergence | reference fieldRows 0, panels [], h1 null, nodes 1237 | port fieldRows 7, asideCount 86, backdrop true | rust/parity/coverage-census-2026-12-05/app-behavior/side-panel/{port,ref}.json |
| AB-15 | OPEN-SCOPE | the port half names nine parts of its own panel (asideCount=86, backdrop=true, close=true, dialogRecordDetails=true, expand=true, fieldRows=7, options=true, resizer=true, shell=true) and the reference half names none of them - the reference capture has no per-part keys at all. So 7 field rows, 86 aside elements and a true backdrop are port-only facts. Reading them as parity would mean reading the absence of a reference key as agreement | reference no part-level keys | port 9 part-level counts, sample 12 nodes | rust/parity/coverage-census-2026-12-05/app-behavior/side-panel/port.json |
| AB-16 | OPEN-SCOPE | the port inventory holds 23 routes and the reference inventory 6; 3 of them appear on both sides (/agents, /chat, /workflows). So 20 port routes have no reference half stored, and the route tier can only score the intersection - every other cell in a per-route table would be comparing a capture against nothing | reference 6 routes, 3 shared | port 23 routes, 3 shared | rust/parity/coverage-census-2026-12-05/frontend-pages/{port-routes,ref-workspace}.json |
| AB-17 | OPEN-SCOPE | on the reference, the captured heading is not a page title: it is empty on 4 of 6 workspace routes and reads 'User' on all 3 settings routes captured - the same string for different pages. A heading-parity leg built on this file would compare a route's name against a chrome element's label, which is why no heading row is claimed for the route tier | reference h values across routes: '' x4, 'User' x2 | port h values are per-page: ["", "AI", "Agents", "Bob Diaz", "Community", "Companies"] | rust/parity/coverage-census-2026-12-05/frontend-pages/{ref-workspace,ref-settings}.json |
| AB-18 | OPEN | 2 groups of distinct port routes return an identical (heading, node count, listish) triple, the largest being 5 routes all rendering 'Profile' with 386 nodes: /settings, /settings/profile, /settings/data-model, /settings/apps, /settings/communication. Those are different URLs resolving to one document, which is what a client-side fallback looks like in this data - and it means the stale slugs in this file (/settings/data-model, /settings/apps, /settings/communication) are evidence about the router's fallback, not about the pages they name | reference nothing comparable - no route groups are recorded here | port 2 collapsed groups covering 7 routes | rust/parity/coverage-census-2026-12-05/frontend-pages/port-routes.json |
| AB-19 | OPEN | the two routes where both halves carry a real DOM (not a fallback) differ by a factor: /settings/applications 351 vs 1521 (x4.3); /settings/objects 469 vs 1649 (x3.5). The reference renders 3-4x more nodes on the settings pages, which runs opposite to the focus-cursor pair above where the port had 121 focusables against the reference's 35 on the people table. So no single claim about which server has the larger DOM is supportable from this tier - it flips by surface | reference nodes: 1521, 1649 | port nodes: 351, 469 | rust/parity/coverage-census-2026-12-05/frontend-pages/{port-settings-fix,ref-settings}.json |
| AB-20 | CEILING | the reference entry keyed `/inbox` records url="/chat" with 1227 nodes, inside the same band as its `/chat` entry (1290). The probe asked for one route and captured the page the client navigated to, and the port inventory has no `/inbox` row to compare against. The published claim that the inbox surface is measured-equal cannot be re-derived from this file | reference rt /inbox, url "/chat", nodes 1227 | port no /inbox entry in the port inventory | rust/parity/coverage-census-2026-12-05/frontend-pages/ref-workspace.json |
| AB-21 | OPEN | one tier, 3 storage shapes across its files (port-routes: object per route with keys h, listish, nf, nodes, rt; ref-workspace: object per route wrapping h, nf, nodes, url; settings pair: "path => json" strings). The instrument has to parse all of them to produce a route table, and a fourth format added by the next capture would not fail loudly - it would just contribute no rows to the counts above. This is the reason the family keeps its own id map instead of reusing the route names as ids | reference ref-workspace: wrapped records, ref-settings: string records | port port-routes: flat records, port-settings-fix: string records | rust/parity/coverage-census-2026-12-05/frontend-pages |
<!-- END census-ab-rows -->

**Why only two of twenty-one rows close.** The honest reading of the DOM tier is that its evidence is thin, not that
the port diverges a dozen times. Eight rows are `OPEN-SCOPE` and four are `CEILING` because the captures are
confounded: 2 of the 6 scenarios (`create-record`, `side-panel`) share **no key name at all** between their halves, so
those pairs are two different questions asked of two servers rather than one question answered twice. The rows that
close are the two that could be stated as a shared measurement — no element carries an HTML5 `draggable` attribute on
either server (`AB-2`, 0==0, so the column-drag affordance is not native DnD anywhere in this pair) and the
notification container is the same element in the same anchor (`AB-7`, 7 of 7 identity cells agree, so only the
stacking order is in question).

**The three real divergences, with their limits named.** `AB-3` records handleCount 14 against 5, and says plainly
that the port's sample covers 6 of its 14 while the reference's covers all 5 — the port's sampled handles are
`t-menu-separator=5` at 0×0 px, so this count cannot yet be read as extra drag targets. `AB-4` is the number CC-13 is
quoted as, read out of the tracked capture instead of relayed from a lane note: 121 focusable / 61 negative against
35 / 5, reproduced exactly — and neither half stores *which* elements, so dead DOM and real extra tab stops stay
undifferentiated. `AB-8` is CC-12's z-index, 2147483647 against 10002, taken from the DOM rather than the stylesheet:
the port pins the signed-32-bit maximum where the reference uses an ordinary token step.

**`AB-6` exists to stop a future false divergence.** The same computed property on the same element kind reads
`none 2.78571px` on the port and `none 2.78572px` on the reference — the sixth significant digit of a px value, which
is the browser's own rounding, not a product gap. Any pin that byte-compares a computed-style string across two
servers will go red on the last digit forever, so the pair is scored as a scope row instead of an equality row.

**Three rows are capture artifacts, and they are the reason this tier cannot decide its own headline.** `AB-11`: both
command-menu halves have a 0px box height (widths 0.928571px against 499.994px), so the option comparison above is
between two collapsed panels. `AB-12`: the scenario has *two* reference files that disagree about the same moment —
`ref.json` says `hasListbox:false` with 0 options while `ref-tree.json` walks a tree rooted at `testid=command-menu`
with 5 clickable elements — and the capture set's own note says the reference menu "could not trigger via synthetic
keydown". `AB-14`: the reference side-panel resolved `title` and `url` for a real record and stored `fieldRows:0,
panels:[], h1:null` against 1237 nodes, which is an empty body at the settle time used, not a reading of zero fields.

**The route plane says the earlier route claims were not two-sided.** `AB-16`: the port inventory has 23 routes and
the reference has 6, sharing only `/agents`, `/chat`, `/workflows` — 20 port routes have no reference half stored.
`AB-17`: the reference's captured heading is empty on 4 of 6 workspace routes and the same string (`'User'`) on all 3
settings routes, so it is a chrome element rather than a page title and no heading-parity leg can be built from these
files. `AB-18`: 5 distinct port settings routes (`/settings`, `/settings/profile`, `/settings/data-model`,
`/settings/apps`, `/settings/communication`) return an identical (heading, nodes, listish) triple — the stale-slug
rows in that file are evidence about the router's fallback, not about the pages they name. `AB-19` then measures the
two routes that are genuinely comparable: 469 against 1649 and 351 against 1521 nodes, the reference 3.5-4.3x larger,
which runs opposite to `AB-4` — so "which server has the bigger DOM" is not a supportable claim at all; it flips by
surface. `AB-20` is the sharpest of them: the reference entry keyed `/inbox` records `url:"/chat"`, so the probe
captured the page the client navigated to, and the published "inbox measured-equal" reading cannot be re-derived from
this artifact.

**How the legs got their teeth.** Both CLOSED rows were flipped and judged with the region write suppressed
(`ROW_FAMILIES_WRITE=0`):
- `AB-2`, by setting `draggableCount` to 3 in `app-behavior/drag/port.json`: `AB_LEG_RC=1`,
  `AB_REGRESSION AB-2: ledger CLOSED -> measured OPEN`.
- `AB-7`, by changing `role` to `status` in `app-behavior/toast/ref.json`:
  `AB_REGRESSION AB-7: ledger CLOSED -> measured OPEN`, and `AB_XCHECK identity_bad=1` — the identity counter moved
  with the toast edit only, so the two rows read different files.
The same pass printed `AB_MOVEMENT closed_to_open=2` and `AB_TALLY rows=21 CLOSED=0 OPEN=9`, exactly the two rows this
family claims as equal. Both artifacts were restored with `git checkout --` (`restored_draggableCount=0
restored_toast_role=region`, `git status --porcelain` on both paths: 0 lines) and the following run printed
`AB_BLOCK_UNCHANGED=1 rows=21` with `CLOSED=2 identity_bad=0`.

**Registration and idempotence.** The leg is the ninth spec in `rust/tools/measure-batch-ledger.sh`'s row-family loop
(`"AB:app-behavior:emit-ab-rows.py"`), and `AB` is ordered **before** the bare `A` in
`rust/tools/check-ledger-grammar.py`'s id class, so the API plane's one-letter prefix cannot shadow it. Ids come from
the tracked `app-behavior/ab-row-ids.json`, seeded from 0: `AB-1`…`AB-21`, no holes. Two consecutive
`ROW_FAMILIES_ONLY=1` runs printed `AB_BLOCK_WRITTEN=1 rows_before=0 rows_now=21` then
`AB_BLOCK_UNCHANGED=1 rows=21`, with `ROW_FAMILY_LEGS=9 REGRESSION=0 UNJUDGED=0` and this file at
`regions=9|inside_rows=270|bad_state=0|bad_cells=0|dups=0`.
