# API-surface ledger re-baseline on the batch K tree — measurement only

Lane: `feature/re-measure-batchK` (worktree `.worktrees/re-measure-batchK`, base `7a32c708`).
Measured 2026-12-03 08:20 local (`measuredAt` in the artifact). No Rust source, comment, or test
change; `rust/UI_PARITY.md` untouched (`git status` clean for that path).

Artifacts:

- `rust/parity/backend/api-surface-diff-2026-12-03-batchK.json` — every row, coverage, REST leg, registries.
- `rust/parity/backend/api-surface-diff-2026-12-03-batchK-ledger.md` — the 50 group entries.
- `rust/parity/backend/api-surface-diff-2026-12-03-batchK-confirm.{json,-ledger.md}` — determinism leg.
- `rust/parity/backend/HANDOFF-UI-PARITY-BLOCK.md` — the regenerated generated-block for the delegator.

## 1. Headline

| | baseline `da1faacb` (163/66) | this run `7a32c708` |
| --- | --- | --- |
| rows | 163 | **88** |
| api divergences | 163 | 50 |
| measurement gaps | 0 | 38 |
| data-derived rows | 0 | 0 |
| groups | 66 | **50** |

`/metadata` plane: ops 477/477, arguments 569/569, argument order 92/92, DTO fields 3777/3777,
DTO types 356/356 — all 100%, all unchanged from the baseline.
core `/graphql` plane: ops 534/534, arguments 1296/1296, argument order 268/268, DTO types 534/534
unchanged; **DTO fields moved 15176/15226 (99.7%) → 15226/15226 (100%)**.
Enum declarations: `metadata` 110/110 same values same order, 0 rows (1 deprecated reference value,
0 rows); `core` 21/21, 0 rows.
Error battery: **42 cases executed, 2 differ → 0 differ**. Write guard unchanged: people totalCount
1→1 on the reference and 1→1 on the port, so the battery persisted nothing.
Root counts unchanged: port core Query 119 / Mutation 421 against reference Query 116 / Mutation 418;
port `/metadata` registries identical to the baseline (ROOT_FIELDS 477, TYPE_REGISTRY 246,
INPUT_TYPES 225, ENUM_VALUES 110, ARG_DEFAULTS 10, dispatchArms 126).

## 2. Reading 163 → 88 honestly (three different windows)

The single number mixes product work, instrument work, and one environment change. Split it:

| window | commits | instrument | row movement |
| --- | --- | --- | --- |
| `da1faacb → b6e0d2bf` (batches E–H) | 71 | 4 differ commits (`c49c71d8`, `660c4715`, `e55ea80d`, `e538f6e5`) | 163 → 99 |
| `b6e0d2bf → 7a32c708` (batches I–K, includes batch K) | 60 | byte-identical | 99 → 88 |
| batch K alone `53e6cf00 → 7a32c708` | 31 | byte-identical | no net movement (§4) |

So **the 75-row drop is not batch K's**: every product-side closure in it was already present in the
batch H artifact (99 rows), and batch K changed the measured surface by nothing except the 11 rows in
§3, which are an environment effect, and the 2 rows in §5, which are instrument effects.

## 3. Same-instrument control (99 → 88)

`b6e0d2bf`'s `api-surface-diff.py` is the same file `7a32c708` carries
(`git log b6e0d2bf..7a32c708 -- tools/api-surface-diff.py` is empty), so a second leg with that tool
against the batch K server isolates the product from the instrument:

- closed 11, added 0, shared 88.
- shared rows with measured text movement: **0** (port-side 0, reference-side 0).
- shared rows with `portFileLine` drift only: 7 (`selection.rs` 6, `graphql.rs` 1) — pure line drift,
  which is also why groups fall 61 → 50 while 11 real rows close.
- the 11 closed rows are all the expired-token error-envelope cases:
  `core/error` × {message, code, subCode, extensionKeys, userFriendlyMessage} and
  `metadata/error` × {message, code, subCode, extensionKeys, userFriendlyMessage, hasData}.

**Those 11 closures are not batch K progress — the battery case stopped testing what it names.** A
control probe on the same mint (`mint_expired_token`, `tools/api-surface-diff.py:2282`, keyed
`sha256(APP_SECRET + workspaceId + "ACCESS")` with `sub`/`userId` set to the *workspace* id) answers
identically on all three servers today:

```
core /graphql  port 3010 (batch K) : "Token invalid." UNAUTHENTICATED
core /graphql  port 3000 (pre-K)   : "Token invalid." UNAUTHENTICATED
core /graphql  reference 3001      : "Token invalid." UNAUTHENTICATED
/metadata      port 3010 (batch K) : "Token invalid." UNAUTHENTICATED
/metadata      port 3000 (pre-K)   : "Token invalid." UNAUTHENTICATED
/metadata      reference 3001      : "Token invalid." UNAUTHENTICATED
```

Three mint variants (`sub=user` keyed on workspaceId, userId, userWorkspaceId) all produce the same
`Token invalid.` envelope. The batch H artifact recorded the port at `"Token has expired."` and the
reference at `""` (`metadata`) / `Cannot query field "findManyPeople" on type "Query".` (`core`) — i.e.
in that capture the mint reached the expiry branch on the port and a different branch on the reference.
After the parity DB rebuild (workspace `225e7928-607e-438c-b6c2-950a7b675206`) the mint fails signature
validation on both sides, so the case compares two identical *invalid-token* envelopes and reports
parity. The port binary did not move (`:3000` and `:3010` agree); the fixture did. Hand to
`project-differ-fidelity-lane`: the expired-token case needs a mint that the port actually accepts as
expired (the claim shape is `sub`/`userId` = user id plus `userWorkspaceId`, per a real
`/auth/tokens` accessToken) or the expiry branch of the error contract is unmeasured.

## 4. Per-family movement, baseline → batch K

| surface | kind | family | rows | groups | batch K's share |
| --- | --- | --- | --- | --- | --- |
| core/dto | dto-field-missing | connection-aggregate-family | 50 → 0 | 2 → 0 | none — closed by `499faf56` (batch E–H window) |
| core/dto | dto-field-type | enum-flattened-to-string | 15 → 0 | 12 → 0 | none — closed by `1e6e7997`, merged `2d8ba65c` |
| rest | route-missing | rest-route-missing | 47 → 39 | 1 → 1 | none — 8 paths registered by `1ab2f3b4` |
| metadata/enum | enum-value-missing | enum-value-missing | 1 → 0 | 1 → 0 | none — closed by `aef7717a` (#179 CANVAS order) |
| core/error | error-message | error-message | 1 → 0 | 1 → 0 | environment (§3) |
| metadata/error | error-message | error-message | 1 → 0 | 1 → 0 | environment (§3) |
| rest | route-extra | rest-route-extra | 38 → 39 | 38 → 39 | instrument (§5) |
| core/Query | op-extra | root-op-extra | 3 → 3 | 3 → 3 | unchanged |
| core/Mutation | op-extra | root-op-extra | 3 → 3 | 3 → 3 | unchanged |
| metadata/dto | union-unvalidated | union-unvalidated | 2 → 2 | 2 → 2 | unchanged |
| metadata/dto | union-absent | union-absent | 1 → 1 | 1 → 1 | unchanged, but see §6.2 |
| port/metadata | introspection | introspection | 1 → 1 | 1 → 1 | unchanged, intended |

The 8 REST paths that left `route-missing`: `/apps/connections/get`, `/apps/connections/list`,
`/cloudflare/custom-hostname-webhooks`, `/emailing/c/:token`, `/emailing/o/:token`,
`/emailing/unsubscribe`, `/emailing/unsubscribe/all`, `/emailing/unsubscribe/preferences` — declared in
`rust/crates/server/src/routes/rest_clusters/mod.rs:30-46`, merged into the router at
`rust/crates/server/src/routes/mod.rs:12` and `:76`.

The 50 `core/dto dto-field-missing` rows were all `*Connection.countEmptyTargetProbe` /
`countNotEmptyTargetProbe` / `countUniqueValuesTargetProbe` / `percentageEmptyTargetProbe` on the
aggregate families (`schema.rs`), and the 15 `dto-field-type` rows were Select fields the port declared
as `String` where the reference declares the enum output type
(`CallRecording.status`, `MessageParticipant.role`, `Blocklist.scope`, `WorkspaceMember.dateFormat` /
`timeFormat` / `numberFormat`, `MessageChannelMessageAssociation.direction`, `Opportunity.stage`, …).

## 5. The 2 new rows are both instrument-side

- `rest route-extra / extra-route:/webhooks/cloudflare`
  (`rust/crates/server/src/routes/rest_clusters/mod.rs:49`) — a **false extra**. Upstream declares it
  through a plural NestJS decorator that this tool version misses; the differ-fidelity lane's round 2
  (`c761c1e2`, `refDeclared` 93 → 101) fixes it. That commit is **not an ancestor of `7a32c708`**, so the
  row is present in my measurement only.
- `rest route-extra / extra-route:/{*path}`
  (`rust/crates/server/src/query/entry/rest.rs:77`) — the SPA/REST catch-all mount harvested as a
  declared route by the route collector (`api-surface-diff.py:2794-2805` keeps `/{*path}`). Not a
  divergence: no literal client path is named.
- The counterpart `extra-route:/rest` (a bare mount) present in the baseline disappeared for the same
  reason: the round-1 collector change (`e55ea80d`) plus the authenticated wildcard-aware leg
  (`e538f6e5`).

No GraphQL operation, DTO field, argument, enum value, union, or error-envelope row is new in this run.

## 6. Unmeasurable, not divergent

These are instrument blind spots or reference-side limits. They are **not** gaps in the port and must
not be booked as such.

### 6.1 `coreWorkflows` — batch K's root family is invisible to the differ

`coreWorkflows` is a hand-dispatched core root: `CORE_ROOT_FIELDS` at
`rust/crates/server/src/query/entry/graphql.rs:3576` and the dispatch arm at `:3614`. The port's
introspected `Query` (119 fields, `/tmp/rem-port-query-fields.json`) does **not** contain it, and it is
absent from the reference's core `Query` (116) and `/metadata` `Query` (162) too. The differ builds the
port's core surface from live introspection — `fetch_live_surface("port/core", …)` at
`api-surface-diff.py:1562` — so it cannot see a root that the port answers without declaring.
Behaviour was proven two-sided instead: authenticated, `coreWorkflows` resolves on the batch K build
(`:3010`) and is rejected on the pre-batch-K build (`:3000`). **Under-report: ≥1
`core/Query op-extra` row.** Until the differ reads `CORE_ROOT_FIELDS`/the dispatch arms, no batch K
work on this family can register as movement.

### 6.2 `union:CommandMenuItemPayload` — declared where the differ does not look

Batch K added the union members to `UNION_REGISTRY`
(`rust/crates/server/src/metadata/api/selection.rs:2621`, via `7f4ad531`). The union leg resolves
members only through `port_meta["typeRegistry"]`, which is built from the `TYPE_REGISTRY` static
(`api-surface-diff.py:498`), and its live probe set `UNION_PROBE_ROOTS`
(`api-surface-diff.py:820-823`) covers `PageLayoutWidgetPosition` and `WidgetConfiguration` only. The
`union-absent` row therefore stayed open at 1 → 1 with the same text ("no TYPE_REGISTRY entry") even
though the registry entry now exists. **This row is stale-measured, not still-open-in-the-same-sense.**
It needs either the union leg to read `UNION_REGISTRY` or a `CommandMenuItemPayload` probe root.

### 6.3 The 38 `route-missing` rows are labelled measurement gaps

All 38 carry `note = "measurement gap: the port nests a catch-all router under /rest …"`; the tool
counts them in `totals.measurementGaps`, not `apiDivergences`, because the port's `/rest/{*path}` mount
means a 200 from the port does not prove a typed route. They include the AI REST surface
(`/rest/ai/generate-text`, `/rest/ai-front-components/drafts/:draftId[/previous]`) and the webhook CRUD
(`/rest/webhooks[/:id]`, `/rest/metadata/webhooks[/:id]`). Exactly **one** `route-missing` row is a real
divergence: `missing-route:/application-registration-claim/github/callback`
(`rust/crates/server/src/routes/mod.rs:32`).

### 6.4 Other standing limits, unchanged this run

- The reference's AI roots are entitlement-gated (3 of 48 resolve on the parity workspace), so AI
  behaviour cannot be captured two-sided; only the port-declared shape is measurable. `oneSidedUserObjects`
  is `[]` on both sides, so no user-object rows exist either way.
- The port serves no `/metadata` introspection — the 1 `port/metadata introspection` row is the intended
  design difference, recorded once, not a defect queue item.
- Enum values live in the top-level `coverage.enumValues`, not in `totals`, so a totals-only read misses
  the enum legs.
- `collect_port_routes` (`api-surface-diff.py:2331-2358`) counts `#[cfg(test)]` routers as declared
  routes; this run's REST summary reports `testRegionRoutesExcluded: 60`, so the exclusion is active, and
  `probed` is 56 literal paths out of 94 port-declared / 93 reference-declared.

## 7. Determinism

Second leg (`RUN_LABEL=2026-12-03-batchK-confirm`, fresh tokens, same tree): rows JSON byte-identical to
the first leg after popping `measuredAt`, ledger text identical apart from the run label, same 88 rows /
50 groups / 42-0 battery. `rows` order and group representatives are stable.

## 8. Commands, with results

```sh
git -C /Users/tonminh-mac/Documents/GitHub/nudge worktree add \
    .worktrees/re-measure-batchK -b feature/re-measure-batchK 7a32c708      # HEAD 7a32c708, clean

cp -Rc /Users/tonminh-mac/Documents/GitHub/nudge/rust/target /tmp/nudge-target-re-measure   # CLONE_RC=0, 124G

cd .worktrees/re-measure-batchK/rust
CARGO_TARGET_DIR=/tmp/nudge-target-re-measure cargo build -j 2 -p nudge-server --bins
#   08:16:35 → 08:19:20, "Finished dev profile in 2m 45s", BUILD_RC=0
#   binary 109432368 bytes, md5 differs from main's → compiled from this worktree

# env pre-flight: postgres 5444 (nudge_ui_parity, workspace read from
#   select "id" from core.workspace order by "createdAt" limit 1 → 225e7928-607e-438c-b6c2-950a7b675206),
#   redis 6379 + 6380 up, /usr/sbin/lsof -iTCP:3000-3012 -sTCP:LISTEN → 3000 pid 21317, 3001 docker, 3010 free

NODE_PORT=3010 SERVER_URL=http://127.0.0.1:3010 FRONTEND_URL=http://localhost:3010 \
NUDGE_FRONTEND_DIST=/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist \
SKIP_MIGRATIONS=true /tmp/nudge-target-re-measure/debug/nudge-server   # healthz=200, pid in /tmp/rem-server.pid

python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-creds.json
python3 rust/tools/mint-port-token.py http://localhost:3010 /tmp/nudge-token-batchk.json

REPO_ROOT=$WORKTREE PORT_ORIGIN=http://127.0.0.1:3010 \
PORT_TOKEN_FILE=/tmp/nudge-token-batchk.json RUN_DATE=2026-12-03-batchK \
UI_PARITY_MD=/tmp/UI_PARITY-batchK.md python3 rust/tools/api-surface-diff.py
#   rows=88 apiDivergences=50 dataDerived=0 gaps=38, DIFFER_RC=0, 14 s
#   artifact + 50-group ledger written; "UI_PARITY ledger synced" pointed at /tmp, NOT rust/UI_PARITY.md
```

The `UI_PARITY_MD` redirect is deliberate: `sync_ui_parity` runs unconditionally
(`api-surface-diff.py:1260`, `:2128`), so without it the run would rewrite the generated block inside
`rust/UI_PARITY.md`.

Nothing shared was disturbed: `:3000` (pid 21317) kept serving, the reference container `twenty-ref`
received only introspection, GET/POST reads and rejected-by-construction payloads, and no write landed
anywhere (`writeGuard` 1→1 both sides). The lane server was stopped after each leg.

## 9. Open items this run hands back (no code changed here)

1. **`coreWorkflows` is unmeasured** — teach the differ's port core leg to read `CORE_ROOT_FIELDS` and
   the dispatch arms, or add an explicit hand-dispatched-root leg (§6.1). Until then the coreWorkflows
   family cannot show movement in the ledger.
2. **The union leg reads only `TYPE_REGISTRY`** — it should also read `UNION_REGISTRY`
   (`selection.rs:2621`) and probe `CommandMenuItemPayload`, otherwise `union-absent` stays a stale row
   (§6.2).
3. **The expired-token battery case no longer reaches the expiry branch** — re-derive the mint from a
   real `/auth/tokens` claim shape; the 11 rows closed in §3 must be re-opened and re-measured before
   anyone reads "error battery 42/0" as expiry-path parity (§3).
4. `/webhooks/cloudflare` (false extra) and `/{*path}` (catch-all harvest) resolve with the round-2
   differ tooling once `c761c1e2` reaches `main` — re-measure after that merge; the two rows are expected
   to disappear without any product change.
5. Published `rust/UI_PARITY.md` still carries the batch H `batchH-seeded` block (99 rows / 61 groups +
   38 gaps) while the ledger's last quoted verdict was 163/66 — the block and the narrative are out of
   step; the replacement is in `HANDOFF-UI-PARITY-BLOCK.md`.
6. Real divergences still open after this run: 1 GitHub application-registration callback route,
   6 port-only core roots (`FileWithSignedUrl`, `FileUploadTarget`, `Boolean!`, `Workspace!`,
   `[RecordPermissionsResult!]!`, `SearchResultConnection!`), 3 unions with no validated members,
   39 port-only REST routes (3 of them `/auth/impersonate*`), and the `/metadata` introspection design
   difference.

## 10. Round 2 supersedes the REST-side numbers above (measured 2026-12-03 ~09:05)

Re-run on the same batch K tree with the `c761c1e2` instrument: **76 rows / 49 groups, 76 API
divergences, 0 gap-classified REST paths** — see
`rust/parity/backend/api-surface-diff-2026-12-03-batchK-round2.md` for the by-kind decomposition.
Outcome of the items in §9: item 4 landed exactly as predicted (`refDeclared` 93 → 101, `probed` 56 → 84,
`/webhooks/cloudflare` and `/{*path}` cleared); the 38 catch-all paths reclassified as unmeasurable in §6.3
are now measured — 13 stay as `route-missing` rows with live 400/404/200 answers, the rest agree; the new
`framing` family contributes 14 rows. Items 1–3 stand unchanged: the round-2 file still has no
`CORE_ROOT_FIELDS` read (task **#218**), still parses only `TYPE_REGISTRY` for unions (**#217**), and its
expired-token mint still never reaches the expiry branch (**#219**), so §3's caution holds. Item 5 is now
two blocks behind: main publishes the round-1 block, and
`api-surface-diff-2026-12-03-batchK-round2-ui-parity-block.md` is the replacement.
