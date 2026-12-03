# batch K re-baseline, round 2 — same tree, the `c761c1e2` instrument (#213)

Measured 2026-12-03 ~09:05 +07 on session `bc08ad23`. This is the re-measure the round-1 report asked
for in its open item 4: the batch K tree re-measured with the round-2 differ so the REST-side reading
carries neither the credential-less leg nor the single-decorator route read.

## 1. Provenance

| item | value |
| --- | --- |
| tree measured | `7a32c708` (batch K = the gated tip, `origin/main` at the gate) |
| instrument | `rust/tools/api-surface-diff.py` at `c761c1e2` (+ the `4706b6e6` runner), branch line `4706b6e6` |
| Rust in tree vs base | `git diff --name-only 7a32c708..4706b6e6 -- rust/crates` → **0 files**, so the round-2 tool ran against batch K code and batch K's gate verdict covers it |
| these numbers are NOT batch L | `main` has since advanced to `f92afcb3` (batch L merges land Rust: `git diff --name-only 7a32c708..main -- rust/crates` = 30 files), so 76/49 is the batch K reading only and needs a fresh run after the batch L gate |
| port instance | `http://127.0.0.1:3010`, my own, started and stopped by the runner; `:3000` (pid 21317) and `:3001` untouched |
| artifacts | `api-surface-diff-2026-12-03-batchK-round2.json` / `-ledger.md` / `-ui-parity-block.md` |
| run | `NUDGE_BIN=… NUDGE_PORT=3010 RUN_LABEL=2026-12-03-batchK-round2 sh /tmp/rem2-run.sh` → `RUNNER_RC=0` |

## 2. Headline, three readings of the same product

| reading | tool | rows | groups | apiDivergences | gap-classified rest paths |
| --- | --- | --- | --- | --- | --- |
| `da1faacb` baseline | pre-round-2 | 163 | 66 | 163 | — |
| batch K round 1 | pre-round-2 | 88 | 50 | 50 | 38 |
| batch K round 2 | `c761c1e2` | 76 | 49 | 76 | 0 |
| **batch K round 3** | **`56da1ffe` (§13)** | **73** | **46** | **73** | **0** |

Round 2 moved the row count down by 12 and the group count by 1 while moving `apiDivergences` **up** by
26 — because the class that was previously "unmeasurable" is now measured. The total is not comparable to
163/66 as a trend; the per-kind table is.

## 3. By kind: what moved, and on which side of the measurement

| surface / kind | baseline | round 1 | round 2 | attribution |
| --- | --- | --- | --- | --- |
| rest / route-missing | 47 | 39 | **15** | instrument: credentialed + method-aware probe (§4) |
| rest / route-extra | 38 | 39 | **37** | instrument: plural verb decorators + `format!` dispatcher (§5) |
| rest-framing / framing | 0 | 0 | **14** | instrument: new leg, no product change (§6) |
| core/Mutation+Query / op-extra | 6 | 6 | 6 | unchanged |
| metadata/dto / union-unvalidated | 2 | 2 | 2 | unchanged (§7.2) |
| metadata/dto / union-absent | 1 | 1 | 1 | unchanged — row survives on instrument blindness (§7.2) |
| port/metadata / introspection | 1 | 1 | 1 | unchanged — design difference |
| core+metadata / error | 2 | 0 | 0 | unchanged since round 1, and still **not** a parity reading (§7.1) |

Row identity `case + surface + kind`: round 1 → round 2 closed 38, added 26, and **0** shared rows moved
because of a port change. 40 shared rows had their **reference-side** evidence text re-attributed, from
`http 404 [authenticated] for GET on the reference, no upstream controller declares it` to
`reference cannot route <path> for any method the port registers` — the round-2 leg probes every method
instead of only GET, so the wording became a claim the probe can actually support.
`portFileLine` drift round 1 → round 2: **0** rows (the 7 lines that drifted in round 1 were batch K code).

Both `union-*` families in the table above are the `c761c1e2` reading; §13 shows them at 0 with the
`56da1ffe` instrument, so no union row should be carried into the batch K verdict.

## 4. `route-missing` 39 → 15 (24 fewer rows, all instrument-side)

The round-2 leg reports `referenceOnlyCount: 46` one-sided reference paths and emits only **15** rows; the
other 31 are answered by the port once the request is credentialed and per-method, so they are agreement
rather than divergence. Of the 15 rows, 8 are the same upstream path under the reference's own templated
spelling (`/rest/ai-front-components/drafts/:draftId` → `/rest/ai-front-components/drafts/{}`), and 7 are
paths the round-1 reference scan dropped and round 2 recovers from alias/wildcard mounts: `/file`,
`/rest/open-api/core`, `/rest/open-api/metadata`, and the deeper templated variants
`/rest/front-component-shared-dependencies/{}/{}`, `/rest/front-components/{}/{}`,
`/rest/sdk-client/metadata/{}`, `/rest/sdk-client/{}/{}/{}`.

The rows now carry live answers, which is what makes them actionable:
13 answer `http 400 via record-catch-all` (the port's `/rest` nest swallows a path the reference gives a
controller — `open-api`, `sdk-client`, `front-components`, `ai/generate-text`), `/file` answers
`http 404 via cannot-route` (no route at all), and `/application-registration-claim/github/callback`
answers `http 200 via spa-shell` (the app shell serves an API callback).

## 5. `route-extra` 39 → 37

Both predicted clears landed: `- extra-route:/webhooks/cloudflare` (the reference declares it once its
two-path verb decorator is read in full: `refDeclared` **93 → 101**) and `- extra-route:/{*path}` (the
catch-all is harvested and kept instead of being listed as a route). One `/`-root row is new in the
opposite direction: the reference mounts its engine at bare `/`, and the port now pairs that mount against
its own fallback, so the row is a mount-shape pairing, not a controller. `portDeclared` stayed 94 and
`probed` went **56 → 84** exactly as the round-2 notes predicted; `portTemplated` 0 → 11 is the
`format!`-built dispatcher paths resolving, and `restMetadataAnchor` is now recorded as
`rust/crates/server/src/rest_metadata/mod.rs:54`.

## 6. `framing` 0 → 14 (new family, and new information)

The leg ran **51** credentialed Origin-bearing comparisons over 17 paths × GET/POST/OPTIONS, 14 diverged
(axes: header 10, status 6, content-type 3, auth-refusal 1). Causes, all anchored
`rust/crates/server/src/routes/mod.rs:32`:

| cause | rows | what the capture shows |
| --- | --- | --- |
| different header name sets | 4 | the three OPTIONS preflights (`/auth/apps/authorize`, `/healthz`, `/oauth/introspect`) where the port sends `allow` and the reference does not, plus `GET /graphql` where the reference sends `allow` and the port does not |
| reference emits an `etag` | 3 | `GET /.well-known/api-catalog` (also 1513 vs 1745 body bytes), `GET` + `POST /emailing/unsubscribe` |
| axum answers a registered path with an unmatched method | 3 | `POST /auth/apps/authorize`, `POST /healthz`, `GET /oauth/introspect`: port 405 with `allow` and no body, reference 404 JSON with an etag |
| the reference's caller guard answers before routing | 2 | `POST /app/billing/charge` 403 both sides but 69 vs 96 body bytes; `POST /rest/ai/generate-text` port 400 vs reference 403 |
| the empty-JSON-body leg | 2 | `POST /graphql` and `POST /metadata`: port 200, reference 400 |

CORS itself is clean and the leg proves it: 3 names on GET, 5 on OPTIONS, identical sets and 0 value
divergences on both sides — so these 14 rows are framing, not CORS.

The leg is self-checking against the hand capture: it re-derives content-length == body bytes on 34/34
reference and 34/34 port bodyful responses, finds no `transfer-encoding` on either side, and scores
`auth-framing-probe-2026-12-03-envelope-tip.json` at exact 4 / invariants 2. Header **order** is not
compared — the two stacks interleave and that is not fixable from this side, which is why order stays
narrative rather than a row.

## 7. What round 2 did not fix

**7.1 The error battery is still not an expiry-path reading.** `casesExecuted: 42`,
`casesWithAnyDifference: 0`, write guard 1→1 both sides. The mint (`tools/api-surface-diff.py:2824`) still
signs `sha256(secret + workspaceId + "ACCESS")` with `sub = workspaceId`, so all three servers answer
`Token invalid.` and the expiry branch never runs; round 2 adds a `continue` when the reference mint fails
(`:2982`) but the mint succeeds, so the case runs on the shared signature-failure text. The 11 rows credited
to the environment in round 1 stay closed-as-unmeasured, not closed-as-parity. This is task **#219**.

**7.2 The two GraphQL blind spots survived the `c761c1e2` instrument** — the union half of this is now
superseded by §13. `grep -c CORE_ROOT_FIELDS rust/tools/api-surface-diff.py` →
**0** at `c761c1e2`, so the core plane still comes from live introspection only and `coreWorkflows`
(`query/entry/graphql.rs:3576`, arm at `:3614`) stays unmeasured — task **#218**. The union leg at that
revision parsed `TYPE_REGISTRY` only (`UNION_REGISTRY` does not appear in the file), `UNION_PROBE_ROOTS`
(`:937`) listed two roots, and the generated prose at `:1410` said `CommandMenuItemPayload` "is absent from
`rust/crates/server/src` entirely" while `UNVALIDATED_UNIONS` (`:936`) listed it and it is declared at
`metadata/api/selection.rs:2621` — task **#217**, closed on main by `56da1ffe` four minutes after this
capture and re-measured in §13. The same file still nests enum coverage at `coverage.enumValues.<surface>`
rather than `coverage.<surface>.enumValues`.

**7.3 A row is a routing answer, not a behaviour answer.** `route-missing` now proves the reference declares
a controller and the port has none behind the `/rest` catch-all; it does not prove the response shape either
side would produce. That needs a writable reference for the write legs.

## 8. Coverage, unchanged from round 1

`/metadata`: ops 477/477, args 569/569, argOrder 92/92, dtoFields 3777/3777, dtoTypes 356/356.
core `/graphql`: ops 534/534, args 1296/1296, argOrder 268/268, dtoFields 15226/15226, dtoTypes 534/534.
Enums: metadata 110/110 compared (1 deprecated reference value, port supplies no deprecation), core 21/21,
0 rows. `one-sided user objects: reference=[] port=[]`. Round 2 changed no GraphQL leg — the 100% figures
mean declaration shape agreement at query time, not resolver behaviour.

## 9. Reproducibility legs for this run

- `--determinism-check` on the round-2 artifact: **9 permutations of 76 rows produced byte-identical ledger
  text and group json** (run 2026-12-03 ~09:08, after the run).
- `--differ-fidelity-selftest` → `FRAMING_RC=0`; `--route-selftest` → `ROUTE_RC=0`, both from this worktree
  with the default `OUT_DIR` (overriding `OUT_DIR=/tmp` fails the framing selftest: it resolves the committed
  live capture relative to the artifact dir).
- The runner reported `UI_PARITY ledger synced:
  parity/backend/api-surface-diff-2026-12-03-batchK-round2-ui-parity-block.md` — `rust/UI_PARITY.md` and
  `rust/FEATURE-PARITY.md` were not written (main's published block is still the round-1 88-row block).

## 10. Deviations recorded

1. **The capture used a binary built outside this worktree.** Three `cargo build -j 2` attempts into
   `CARGO_TARGET_DIR=/tmp/nudge-target-re-measure` were SIGTERM'd by the wave park (last log
   `BUILD_RC=143`, 09:03:58), and that target dir is now deleted with the swept worktree. The port instance
   was `rust/target/debug/nudge-server` from the main worktree (08:06, md5
   `9b6dfb3781273ca61147d5a002984190`) — built after the last batch K Rust merges (08:02–08:03), against a
   tree whose `rust/crates` diff versus `7a32c708` is empty. Behavioural confirmation: the instance served
   `/metadata`, `/healthz`, `PUT /cache/flush` 204 and the batch K auth error text.
2. **The pushed line is not the rebased local line.** The worktree was swept at 09:07 while the round-2
   artifacts were being committed, so `feature/re-measure-batchK` was rebased onto `4706b6e6` locally
   (`371a96cb`) while `origin/feature/re-measure-batchK` still points at the pre-rebase `7e5d7819`. A
   fast-forward push to that name is impossible without rewriting published commits, and force-push is
   forbidden, so this line is pushed under a new ref (`feature/re-measure-batchK-r2`). Do not merge the old
   remote tip — its content is already in main via `a7e1f1b4` / `0ce10066`.
3. No re-gate was owed and none was run: the tree's Rust is the gated batch K code.

## 11. What the handoff changes

`api-surface-diff-2026-12-03-batchK-round2-ui-parity-block.md` (49 groups) is the block to apply once round 2
is accepted as the reading of batch K; it replaces the round-1 block now published in `rust/UI_PARITY.md`
(`<!-- BEGIN GENERATED api-surface-diff -->`, measured `2026-12-03-batchK`, 88 rows / 50 groups). Two claims in
the round-1 block are corrected by this run: the 38 catch-all REST paths are no longer "unmeasurable"
(13 remain, all with a live 400/404/200 answer), and `/webhooks/cloudflare` + `/{*path}` were never port
extras. The 14 framing rows are new ledger content and belong to the response-envelope work, not to the REST
route work — `#181` and the header-order narrative already cover part of that ground.

## 12. Merge caveat for this branch (`feature/re-measure-batchK-r2`)

The branch line sits on `4706b6e6`, which predates the batch L merges, so
`git diff --stat main..feature/re-measure-batchK-r2` reports **280 files / −2,274,952 lines**. That is the
missing batch L content, not a deletion request — the same shape as the `feature/shell-cluster` caveat in
`rust/parity/RESUME-2026-12-03.md`. The real contribution is against the merge base:
`git diff --stat $(git merge-base main feature/re-measure-batchK-r2)..feature/re-measure-batchK-r2` =
**5 files, +3239, all under `rust/parity/backend/`, zero `rust/crates`** (`a7e1f1b4` is the merge base, and
the round-1 commits `0ce10066` / `a7e1f1b4` are already in main, so a normal 3-way merge moves only the
round-2 artifacts). `origin/feature/re-measure-batchK` still points at the pre-rebase `7e5d7819`; its content
is in main and it does not need merging.

## 13. Round 3 on the same tree, four minutes later (`56da1ffe`) — use these numbers

`56da1ffe` landed on main at 09:09:39 (+162/−30, `rust/tools/api-surface-diff.py` only), four minutes after
the round-2 capture. The batch K tree was re-measured with it the same way: same 08:06 binary (md5
`9b6dfb3781273ca61147d5a002984190`), same `:3010` runner-owned instance, `RUNNER_RC=0`, both in-runner
selftests green, and `rust/UI_PARITY.md` untouched (`UI_PARITY ledger synced:
parity/backend/api-surface-diff-2026-12-03-batchK-round3-ui-parity-block.md`). Artifacts:
`api-surface-diff-2026-12-03-batchK-round3.json` / `-ledger.md` / `-ui-parity-block.md`.

**73 rows / 46 groups / 76 → 73 API divergences / 0 gap-classified REST paths.** Determinism: 9 permutations
of 73 rows produced byte-identical ledger text and group json.

| surface / kind | round 2 | round 3 | why |
| --- | --- | --- | --- |
| metadata/dto / union-unvalidated | 2 | **0** | the leg reads `UNION_REGISTRY` before `TYPE_REGISTRY` (`rust/tools/api-surface-diff.py:650`) — a union's `TYPE_REGISTRY` tuple carries an empty member list by construction |
| metadata/dto / union-absent | 1 | **0** | `UNION_PROBE_ROOTS` gained `CommandMenuItemPayload` (`:979-986`, root `commandMenuItems`, member `PathCommandMenuItemPayload`) |
| rest / route-extra, route-missing, framing, core op-extra, metadata introspection | 37 / 15 / 14 / 6 / 1 | 37 / 15 / 14 / 6 / 1 | identical, and 0 shared rows changed text |

`rest` scalars are unchanged (`probed` 84, `referenceDeclared` 101, `portDeclared` 94, `pairedCount` 55,
`portOnlyCount` 38, `referenceOnlyCount` 46) and the framing leg is the same 51 comparisons with 14 divergent
and 37 clean, so `56da1ffe` moved only the union reading on this tree. **Task #217 is therefore closed, and
the three union rows round 1 and round 2 carried were instrument blindness against
`rust/crates/server/src/metadata/api/selection.rs:2621`, not product gaps.** #218 and #219 stay open and were
re-checked against main's copy rather than my base: `CORE_ROOT_FIELDS` still has 0 hits in the tool, and
`mint_expired_token` (`:2934`) still signs `sub = workspaceId` with
`key = sha256(secret + workspaceId + "ACCESS")`, so the battery's 42/0 still never reaches the expiry branch.

The round-3 ledger also states the limits worth carrying into the batch K verdict: **19** reference paths
already live under the reference's own wildcard mounts, so a `route-missing` row means "the port's handler
refused the probe", not "the route is unreachable"; **0** paths were inconclusive zero-body answers; the 30
`/rest/metadata/*` paths the server builds with `format!` are resolved from
`rust/crates/server/src/rest_metadata/mod.rs:54` and confirmed by live probe.

One caveat on reproduction: main's `rust/crates/server/src` is **10 files over batch K** (the whole `skill/**`
module plus `lib.rs`), so a batch L reading must run with `REPO_ROOT` on the batch L tree and a batch L
binary. This run took only the tool file (`git checkout main -- rust/tools/api-surface-diff.py
rust/tools/differ-fidelity-run.sh`, left uncommitted so the branch stays artifacts-only) and kept `REPO_ROOT`
on batch K — which is why 73/46 is the batch K number and not a batch L one.
