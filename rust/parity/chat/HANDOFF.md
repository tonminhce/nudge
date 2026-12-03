# Chat-surface handoff — `/chat/*rest` (2026-12-03)

Branch `feature/chat-surface`, worktree `.worktrees/chat-surface`.
Base `f5b737f2` (owner-salvaged reference captures). Lane commits: `ff1a09b5`
(surface + measured DOM), `955f78f0` (uuid-class splat split), `535e9aef`
(ring / send-disc / hairline residuals), `3ece2b27` (line-anchored mask pins).
`git merge-tree --write-tree main feature/chat-surface` → rc 0 (clean).
Merge-base with main `9d3e430f` is `e7f18a6f`; nothing in
`metadata/api/**`, `query/entry/**`, `workflow/**`, `consumers.rs`,
`rust/UI_PARITY.md` or `rust/FEATURE-PARITY.md` was touched.

## What landed

- `rust/crates/front-app/src/app.rs` — `/chat/*rest` bound to `ChatPage`; the
  `StubPage` chat arm (and its import) are gone. `/inbox/*rest` →
  `InboxRedirect` → `/chat`.
- `rust/crates/front-app/src/pages/chat.rs` (~753 lines + 14 tests) — header
  band (title, side-panel slot, parked actions portal, avatar strip, tier
  pill), new-thread view (assistant avatar, greeting, prompt buttons, banner
  slot), thread view (record shell, no composer), composer (tiptap slot, ring
  progress, send/tier buttons), uuid-class splat split (`is_thread_id`), and
  the stylesheet pin test.
- `rust/crates/front-app/src/layout.rs` — `is_bare_view_path` covers `/chat`;
  the global header band is dropped on bare view paths (pinned test
  `bare_view_paths_drop_the_global_header_band`, 11 layout tests).
- `rust/crates/front-app/assets/chat.css` — the measured chat stylesheet
  (hash `chat-bc5be130a53e0938.css` in the committed dist).

## How to re-run

```
# unit gate (from rust/, CARGO_TARGET_DIR=/tmp/nudge-target-chat -j 2)
bash rust/parity/chat/gate-chat.sh

# non-vacuity legs A–L (needs a clean tree for chat.rs/app.rs/chat.css)
bash rust/parity/chat/flip-chat.sh

# two-sided capture against a lane-owned server (never the shared :3000)
NUDGE_WORKTREE=$PWD THEME=light NUDGE_PORT=3059 PORT_TOKEN_FILE_TMP=/tmp/chat-port-token.json \
  bash rust/parity/chat/port-run.sh /tmp/chat-port-light
# then compare against the committed reference captures
NUDGE_WORKTREE=$PWD bash rust/parity/chat/compare-all.sh /tmp/chat-port-light /tmp/chat-port-dark /tmp/chat-cmp
python3 rust/parity/chat/crop-diff.py light /tmp/chat-port-light/_chat-light.png
```

## Gate + non-vacuity (rc markers; full trail in `port/markers.txt`)

- `FMT_RC=0`, `CLIPPY_RC=0` (0 warnings), `CHAT_RC=0` — `running 14 tests`,
  14 passed / 0 failed (filter `-- chat`), `LAYOUT_RC=0` — `running 11 tests`,
  11 passed / 0 failed (filter `-- layout::tests`), `GATE_ALL_RC=0`.
- `bash rust/parity/chat/flip-chat.sh` round 2: `FLIP_A_RC` … `FLIP_K_RC=101`
  (11 legs, each printing `running 14 tests` — the chat tests really run),
  `GREEN_RC=0` restored (`running 14 tests`, 14 passed / 0 failed),
  `FLIP_SCRIPT_RC=0`. Round 1 found leg G green against a substring pin that
  the `-webkit-mask-size` twin satisfied; the pins were re-anchored
  (`chat.rs:722-724`, commit `3ece2b27`) and leg G is red in round 2.

## Per-root wire table (instrument output: `port/roots-table.md`, generator `roots-table.py`)

Raw request+response bodies saved: `reference/ops-roots-full.json`,
`port/light/ops-port-light.json`, `port/dark/ops-port-dark.json`.

| root | reference answer | port (light) answer | port (dark) answer | bodies identical? |
| --- | --- | --- | --- | --- |
| `GetAiChatUsage` | `errors[Entity performing the request does not have permission code=FORBIDDEN subCode=PERMISSION_DENIED]` | `errors[Operation "GetAiChatUsage" has more than one root field. code=GRAPHQL_VALIDATION_FAILED]` | same as light | no |
| `GetAgentChatOpenThreadsSummary` | `errors[Entity performing the request does not have permission code=FORBIDDEN subCode=PERMISSION_DENIED]` | `data{agentChatOpenThreadsSummary:{9 null counters, __typename}}` | same as light | no |
| `ChatThreadProbe` | `errors[Entity performing the request does not have permission code=FORBIDDEN subCode=PERMISSION_DENIED]` | `errors[Thread not found code=NOT_FOUND subCode=THREAD_NOT_FOUND]` | same as light | no |
| `FindManyAgentChatThreadsProbe` | `errors[Cannot query field "agentChatThreads" on type "Query". Did you mean "agentChatChannels" or "chatThread"? code=GRAPHQL_VALIDATION_FAILED]` | same, minus the "Did you mean" | same as light | no |
| `ChatMessagesProbe` | `errors[Entity performing the request does not have permission code=FORBIDDEN subCode=PERMISSION_DENIED]` | `data{chatMessages:[]}` | same as light | no |
| `AgentChatThreadProbe` | `errors[Cannot query field "agentChatThread" on type "Query". Did you mean "chatThread" or "agentChatChannels"? code=GRAPHQL_VALIDATION_FAILED]` | same, minus the "Did you mean" | same as light | no |
| `AgentChatChannelsProbe` | `errors[Cannot query field "edges" on type "AgentChatChannel". code=GRAPHQL_VALIDATION_FAILED]` | byte-identical | byte-identical | no (schema text identical; byte-compare sees different capture wrappers) |
| `AgentChatChannelsFlat` | `errors[Entity performing the request does not have permission code=FORBIDDEN subCode=PERMISSION_DENIED]` | `data{agentChatChannels:[]}` | same as light | no |

Verdicts: 6g is the only row where both planes answer the same thing. 6a is a
validation-order difference (the port's single-root-field rule
`metadata/api/graphql.rs:384` fires before the AI plane; the reference gates
first). 6b/6c/6e/6h are the entitlement CEILING: the reference refuses with
`PERMISSION_DENIED` while the port resolves the root (stub responder
`service.rs:11666/:11671/:11786`, thread lookup via `handlers.rs:253`) — the
port's `PERMISSION_DENIED` machinery exists (`ai/errors.rs:78-79`) but these
roots are not gated behind it. 6d/6f are wording only (missing "Did you mean"
suggestions and the `"Query"` type name in the port fallback `ai/mod.rs:33-35`).

## Two-sided UI measurements (final round, bundle `chat-bc5be130a53e0938.css`)

- DOM (`port/cmp/cmp-*.json`): 134 = 134 nodes on `/chat` (light + dark),
  32 = 32 on `/chat/<uuid>`; every delta is shell/portal geometry — drawer
  `width 1220px vs 1219px` (3 wrapper divs) and the parked
  `chat-actions-portal` x `[1428] vs [1440]` (thread pairs). No text, aria,
  icon-set or attr deltas inside the surface.
- Pixel (`port/cmp/*-pixel.png`): `/chat` light 15,234 (ratio 0.002939), dark
  21,872 (0.004219); thread light 15,090 (0.002911), dark 21,739 (0.004193).
- Crop deltas (`crop-diff.py`): `send-disc` 0/0, `header` 0/0, `greeting` 0/0;
  `avatar-band` 122/119 (reference mid-blink, `animationName=_defaultIdle_15z29_1`,
  `animationDuration=5.19s`), `tier-pill` 38/38 (bar width 3.1875px vs 3.2px),
  `composer-left` 13/12, `prompts` 8/22. Inside-main totals 181 light / 192 dark;
  outside-main 788,468 light / 45,547 dark (drawer width + drawer bg `#F9F9F9`
  vs `#FCFCFC` — pre-existing shell residual).
- `/inbox` and `/chat/not-a-uuid` land on the same surface on both sides
  (`cmp-inbox-light.json`, `cmp-chat-badsplat-light.json`).

## Residuals handed off (all recorded as rows in `LEDGER-ROWS.md` §7)

1. Inbox redirect pushes instead of replacing history (`utility.rs:95` vs
   upstream `pages/inbox/InboxPage.tsx:229-231` `<Navigate … replace />`).
2. Avatar idle-blink animation: keyframe text must come from the reference
   bundle CSS (`_defaultIdle_15z29_1`, 5.19s), not a DOM re-capture.
3. Wire CEILING rows 6a/6b/6c/6e/6h + wording rows 6d/6f (`ai/mod.rs:33-35`).
4. Drawer band: 1px width + `#F9F9F9` vs `#FCFCFC` (shell owner).
5. Parked portal 12px x offset (thread pairs only).
6. Favorites hrefs are workspace-data (`/objects/probes?viewId=…`) on the
   reference vs the port's static fixture hrefs — fixture divergence.
7. Differ blind spots: `class`/`href` ignored, `stroke`/`transform`/`mask*`/
   `animation*` not stored — future CSS regressions on those properties are
   invisible to the differ (covered here by pins + probes).
8. Shell node-count drift (ref 239 light / 217 dark vs port 288) — counted,
   not compared; outside this lane's scope.
