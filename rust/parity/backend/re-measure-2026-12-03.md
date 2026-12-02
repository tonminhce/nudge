# Full-surface re-measure on `da1faacb` — 2026-12-03

Instrument: `rust/tools/api-surface-diff.py`, unchanged between the 412-row baseline commit
`dad61f14` and this base, so the two captures are comparable row-for-row.

| item | value |
|---|---|
| branch / base | `feature/re-measure` @ `da1faacb` (= `origin/main` at capture time) |
| port binary | `/tmp/nudge-target-re-measure/debug/nudge-server`, md5 `7079307cd1e8c30ae6e7ef206d9b6fa3` |
| port instance | `NUDGE_PORT=3021`/`3022`, `SKIP_MIGRATIONS=true`, `NUDGE_FRONTEND_DIST` = the main worktree's `rust/crates/front-app/dist` |
| reference | `http://127.0.0.1:3001`, read-only |
| fixture workspace | `225e7928-607e-438c-b6c2-950a7b675206` → schema `workspace_2190d9uoeg8tjf8kgv258ik1y` |
| baseline artifact | `api-surface-diff-2026-12-03-enumorder.json` (412 rows / 136 groups) |
| this capture | `api-surface-diff-2026-12-03-re-measure.json` (163 rows / 66 groups) |

## Invocation that produced the artifacts

```sh
git -C /Users/tonminh-mac/Documents/GitHub/nudge worktree add .worktrees/re-measure \
    -b feature/re-measure da1faacb
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/re-measure/rust
export CARGO_TARGET_DIR=/tmp/nudge-target-re-measure
cargo build -p nudge-server -j 2                     # -> /tmp/nudge-target-re-measure/debug/nudge-server

# the differ, through its wrapper (never hand-pass PORT_ORIGIN)
NUDGE_BIN=/tmp/nudge-target-re-measure/debug/nudge-server \
OUT_DIR="$PWD/parity/backend" RUN_LABEL=2026-12-03-re-measure \
    bash "$PWD/tools/differ-fidelity-run.sh"          # run 4, the canonical artifact

OUT_DIR="$PWD/parity/backend" RUN_LABEL=2026-12-03-re-measure-2 \
    bash "$PWD/tools/differ-fidelity-run.sh"          # run 2, the determinism twin

# #162 CORS evidence (read-only GET + OPTIONS against both instances)
python3 tools/capture-rest-cors-headers.py

# #160 fixture evidence (SELECT-only)
python3 tools/capture-parity-db-fixture.py nudge_ui_parity \
    parity/backend/parity-db-fixture-2026-12-03.json

# REST re-classification: GET with a live token, two port instances (no build needed)
python3 tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/re-measure-ref-token.json
python3 tools/mint-port-token.py http://localhost:3000 /tmp/re-measure-port-token.json
PORT_BINARY=":3000 pid 83099 …" python3 tools/capture-rest-auth-probe.py \
    parity/backend/api-surface-diff-2026-12-03-re-measure.json \
    /tmp/re-measure-ref-token.json /tmp/re-measure-port-token.json \
    parity/backend/rest-auth-probe-3000-prebatchE-2026-12-03.json
# then the same against a main-line instance booted on :3051 -> rest-auth-probe-mainline-2026-12-03.json
```

Wrapper stdout for each leg is committed alongside:
`re-measure-2026-12-03-differ-run1.log`, `-run2.log`, `-run4-canonical.log`,
`-run3-main-worktree-binary.log` (the mis-attributed run, kept as evidence — see
"the REST leg tracks the served artifact, not the branch").

## Totals

| measure | baseline `dad61f14` | this base `da1faacb` | delta |
|---|---|---|---|
| ledger rows | 412 | 163 | −249 |
| groups | 136 | 66 | −70 |
| rows no longer present (case-identity) | — | 249 | |
| rows retained | — | 163 | |
| rows appearing only here | — | **0** | no new divergence on any leg |

## Per-kind

| kind | baseline | re-measure | delta |
|---|---|---|---|
| arg-order | 124 | 0 | −124 |
| dto-field-missing | 153 | 50 | −103 |
| dto-field-extra | 4 | 0 | −4 |
| error-code | 3 | 0 | −3 |
| error-extensionKeys | 4 | 0 | −4 |
| error-hasData | 3 | 0 | −3 |
| error-http | 1 | 0 | −1 |
| error-httpExtension | 1 | 0 | −1 |
| error-message | 6 | 2 | −4 |
| error-subCode | 1 | 0 | −1 |
| error-userFriendlyMessage | 1 | 0 | −1 |
| route-missing | 47 | 47 | 0 |
| route-extra | 38 | 38 | 0 |
| dto-field-type (enum-flattened-to-string) | 15 | 15 | 0 |
| op-extra | 6 | 6 | 0 |
| union-unvalidated | 2 | 2 | 0 |
| union-absent | 1 | 1 | 0 |
| enum-value-missing | 1 | 1 | 0 |
| introspection | 1 | 1 | 0 |

## Per-family (`surface/kind/family`)

| family | baseline | re-measure | delta |
|---|---|---|---|
| core/dto/connection-aggregate-family | 142 | 50 | −92 |
| rest/rest-route-missing | 47 | 47 | 0 |
| core/Mutation/argument-order | 76 | 0 | −76 |
| rest/rest-route-extra | 38 | 38 | 0 |
| metadata/Mutation/argument-order | 36 | 0 | −36 |
| core/dto/enum-flattened-to-string | 15 | 15 | 0 |
| core/dto/object-field | 11 | 0 | −11 |
| metadata/Query/argument-order | 10 | 0 | −10 |
| core/Mutation/root-op-extra | 3 | 3 | 0 |
| core/Query/root-op-extra | 3 | 3 | 0 |
| metadata/error/error-message | 4 | 1 | −3 |
| metadata/dto/union-unvalidated | 2 | 2 | 0 |
| core/dto/dto-field-extra | 4 | 0 | −4 |
| metadata/error/error-hasData | 3 | 0 | −3 |
| metadata/error/error-extensionKeys | 3 | 0 | −3 |
| metadata/error/error-code | 3 | 0 | −3 |
| core/error/error-message | 2 | 1 | −1 |
| metadata/Subscription/argument-order | 2 | 0 | −2 |
| port/metadata/introspection | 1 | 1 | 0 |
| metadata/dto/union-absent | 1 | 1 | 0 |
| metadata/enum/enum-value-missing | 1 | 1 | 0 |
| metadata/error/error-http / -httpExtension / -userFriendlyMessage | 1 each | 0 | −3 total |
| core/error/error-extensionKeys / -subCode | 1 each | 0 | −2 total |

## Coverage legs

| leg | baseline | re-measure |
|---|---|---|
| `/metadata` ops | 477/477 (100%) | 477/477 (100%) |
| `/metadata` arguments | 569/569 (100%) | 569/569 (100%) |
| `/metadata` argument order | 44/92 (47.8%) | 92/92 (100%) |
| `/metadata` DTO fields / types | 3777/3777 · 356/356 | 3777/3777 · 356/356 |
| core ops | 534/534 (100%) | 534/534 (100%) |
| core arguments | 1296/1296 (100%) | 1296/1296 (100%) |
| core argument order | 192/268 (71.6%) | 268/268 (100%) |
| core DTO fields | 14952/15226 (98.2%) | 15176/15226 (99.7%) |
| core DTO types | 534/534 (100%) | 534/534 (100%) |
| enum values metadata / core | 109/110 · 21/21 | 109/110 · 21/21 |
| error battery differing cases | 7 of 42 | 2 of 42 |
| REST legs probed | 63 of 86 port / 93 reference | 63 of 86 / 93 |

## The three families the batch claimed to close

**1. Argument declaration order (baseline 124 rows) — moved as expected.**
Measured 0 rows on both planes: `metadata.argOrder` 44/92 → 92/92, `core.argOrder`
192/268 → 268/268, `orderRowsEmitted` 48 + 76 → 0 + 0. `argumentsShapeTotal` stayed
569/1296 on both runs, so the legs are comparing the same populations, not a shrunken one.
This is the largest and the cleanest of the three.

**2. Custom-object reserved-field DTO cluster (baseline: the 8-name family) — moved, but the
attribution is shared with the fixture.**
`core/dto/object-field` 11 → 0 and `core/dto/dto-field-extra` 4 → 0. Case-identity says the
`Probe.<field>` rows and the 4 extra-field rows are gone. Two facts qualify that:
- The whole `connection-aggregate-family` drop (142 → 50) is case-identical to
  `ProbeConnection` 46 + `ProbeGroupByConnection` 46 + `Probe` 11 = 103 rows, i.e. 103 of the
  249 rows that disappeared are one fixture object's DTO surface.
- The port's `probe` object was created on 2026-12-03 03:27:05 with the 5 relation fields at
  03:28:26–03:28:27 (`parity-db-fixture-2026-12-03.json`), which is *after* batch D landed. So
  those rows are re-issued against a fixture that the merged `6c4d98c7` naming code itself
  produced. The measurement shows the running code and the stored rows agree; it does not show
  that an object created before `6c4d98c7` was repaired, because no such object exists in the
  fixture. Re-seating the fixture on an older object is the only way to tell those apart.
- The inverse names the batch was supposed to produce are there: `probe.attachments →
  attachment.targetProbe`, `noteTargets → noteTarget.targetProbe`, `taskTargets →
  taskTarget.targetProbe`, `timelineActivities → timelineActivity.targetProbe`,
  `agentChatThreadTargets → agentChatThreadTarget.targetProbe` (all `MORPH_RELATION`, read from
  `core."fieldMetadata"`). So the 103 rows that disappeared are not a metadata-shape illusion —
  the field rows exist on both sides.

**3. Error contract (baseline 20 rows) — moved as expected, 2 rows remain.**
Error rows 20 → 2; battery cases with any difference 7 → 2. By field: code 3→0,
extensionKeys 4→0, hasData 3→0, http 1→0, httpExtension 1→0, subCode 1→0,
userFriendlyMessage 1→0, message 6→2. The 2 survivors are the same wording on both planes:
`expired-token:metadata/message` and `expired-token:core/message`, reference
`Token invalid.` vs port `Token has expired.`
(`crates/server/src/metadata/api/errors.rs`, the expired-token message). The battery's write
guard reports `portBefore/portAfter/referenceBefore/referenceAfter = 1/1/1/1` on both runs, so
the probes stayed read-only against the reference.

## Families that did not move (the finding, not explained away)

- **REST routes: 85 rows (47 route-missing + 38 route-extra), byte-identical to the baseline.**
  Batch D's discovery-residuals merge (`09494855`) did not change this leg's row set at all,
  even though it touched route registration. `rest.portDeclared` is still 86 against the
  reference's 93, `probed` still 63, `portTemplated` still 0 against `referenceTemplated` 31.
  **This leg is not measuring what its label says** — re-probed with a live token it resolves to
  11 non-matching rows on the current main build, see "REST leg re-classified with a live token".
- **`connection-aggregate-family` 50 rows**: the same generator that produced 92 of the rows no
  longer present still omits `countEmptyTargetProbe` / `countNotEmptyTargetProbe` /
  `countUniqueValuesTargetProbe` / `percentageEmptyTargetProbe` / `percentageNotEmptyTargetProbe`
  on the 5 inverse connections (`Attachment`, `NoteTarget`, `TaskTarget`, `TimelineActivity`,
  `AgentChatThreadTarget`, each × Connection + GroupByConnection). The aggregate arm is
  `crates/server/src/query/entry/schema.rs:1225-1236` (`group_by_aggregate_output_fields`,
  `CoreRelationFieldKind::RelationColumn | MorphHead` → `continue`), consumed at `:377`, `:406`
  and `:475` for the SDL.
  What this measurement rules out: the metadata rows exist — `attachment.targetProbe` and its four
  siblings are `MORPH_RELATION`, `MANY_TO_ONE`, `isActive=true`, `relationTargetObjectMetadataId`
  set, `morphId=NULL`, and `is_morph_relation_head`
  (`crates/server/src/query/repository/table_shape.rs:78-81`) only calls a field a head when
  `morphId == universalIdentifier`, so these classify as `MorphChild`. No row claims the scalar
  field itself is missing: 0 of the 50 are non-connection names, so the port declares
  `Attachment.targetProbe` and simply gives no aggregates over it. That contradicts the arm being
  the cause, so the cause is upstream of it — the field list handed to
  `group_by_aggregate_output_fields` at those three call sites.
  One measured asymmetry to start from: the siblings that *do* get aggregates
  (`attachment.targetPerson`, `attachment.targetCompany`) carry `isSystemSideEffect=true`, while
  `targetProbe` carries `false`. `connection-aggregates` merge `66d0384a` is already an ancestor
  of this base, so the family survived that lane.
- **`enum-flattened-to-string` 15 rows** and **`op-extra` 6 rows** are untouched.
- **Unions 3 (2 union-unvalidated + 1 union-absent), enum-value-missing 1, introspection 1** are
  untouched.

## REST leg re-classified with a live token (follow-up probe, same day)

`tools/capture-rest-auth-probe.py` re-issues **GET with an `Authorization: Bearer` header** for
each of the 85 REST rows against the read-only reference and two port instances, substitutes a nil
UUID for the `:param` segments the differ leaves unprobed, and records the credential-less pair
too. Two instances, because the classification depends on which build is answering:

| instance | identity | provenance |
|---|---|---|
| `:3000` | pid 83099, started **2026-12-03 01:51:59**, mapped image 96,229,392 bytes | a **pre-`fdc0e5c4`** process; the file it was started from is now 107,444,640 bytes (md5 `4feb32e0…` → `76219b91…`, mtime 04:01:45). This lane did not start it and did not stop it |
| `:3051` | pid 64284, booted by this lane from `rust/target/debug/nudge-server` md5 `76219b919ee504f5cfe2be5743d0d632`, main HEAD `5352a360`, `SKIP_MIGRATIONS=true`, same `NUDGE_FRONTEND_DIST` | carries `fdc0e5c4` (rest_metadata plane) and `c68567f5` (rest clusters) |

Artifacts: `rest-auth-probe-3000-prebatchE-2026-12-03.json` (`:3000`) and `rest-auth-probe-mainline-2026-12-03.json`
(`:3051`). Controls `/rest/people`, `/rest/companies` answer 200 with `data,pageInfo,totalCount` on
both sides and both instances; `/rest/probes` answers 200 on `:3051` and 400 on the `:3000` process.

| classification | `:3000` pre-`fdc0e5c4` | `:3051` main line |
|---|---|---|
| `identical-body` | 1 | **34** |
| `port-method-gated` (ref 404 `Cannot GET …`, port 405) | 33 | 33 |
| `same-status-same-shape-different-content` | 2 | **7** |
| `port-serves-a-get-the-reference-does-not` | 4 | 4 |
| `reference-serves-an-alias-the-port-parses-as-an-object-name` | 32 | **4** |
| `port-answers-spa-shell` | 7 | **1** |
| `port-answers-different-html` | 2 | 0 |
| `same-status-different-shape` | 2 | 0 |
| `differs` | 1 | 1 |
| `instrument-artifact-not-a-registered-route` | 1 | 1 |

23 rows moved from alias-gap to byte-identical and 5 to same-shape, 6 spa-shell rows moved to
byte-identical, 2 different-html and 2 different-shape moved to byte-identical: that is the
`fdc0e5c4` + `c68567f5` effect, and it is why the "REST did not move" line above is a property of
the `da1faacb` artifact and the credential-less leg, not of the current branch.

**Eleven rows are not matches on the main line**, measured with bodies:

| path | reference | port (`:3051`) | reading |
|---|---|---|---|
| `/rest/sdk-client/metadata` | 200, a JS module body | 400 `object 'sdk-client' not found. eg: companies` | alias unimplemented; message emitted at `crates/server/src/rest_metadata/mod.rs:191`, the router is nested at `crates/server/src/routes/mod.rs:48,54` |
| `/rest/sdk-client/{applicationId}/{moduleName}` | 404 `Application "…" not found in workspace "…"` | 400 `object 'sdk-client' not found` | ditto |
| `/rest/front-components/{id}` | 404 | 400 `object 'front-components' not found` | ditto |
| `/rest/front-component-shared-dependencies/{applicationId}` | 404 | 400 `object 'front-component-shared-dependencies' not found` | ditto |
| `/rest/ai-front-components/drafts/{id}` | **403** | 400 | status pair differs, unexplained |
| `/application-registration-claim/github/callback` | 404 on `Cannot GET /settings/developers?error=…` (the reference redirects to a frontend error route) | 200 SPA shell | #163's fallback still swallows this one path |
| `/rest` (a `route-extra` row) | 404 `Cannot GET /rest` | 200 SPA shell | the path was harvested from `crates/server/src/api_rate_limit/middleware.rs:244`, not from a mount — a false `portDeclared` member |
| `/auth/me`, `/auth/roles`, `/auth/workspace-invitations`, `/auth/otp/backup-codes/status` | 404 | 200 with payloads (`authContext,permissions,user,workspace` / `roles` / `invitations` / `remainingBackupCodeCount`) | port-only GET surface |
| 33 further `/auth/*` `route-extra` rows | 404 `Cannot GET …` | **405** | the port registers them for other methods; upstream has no REST auth surface at all, so they are port-only names rather than method mismatches |

Corrections to the classification handed into this lane (measurement over the prior read):

1. *"Where both sides answer 403 that is identity, not a gap."* Not as stated. The differ's REST
   leg is **credential-less** — `run_rest_surface(add, ref_meta_url, ref_creds)` at
   `rust/tools/api-surface-diff.py:2210` receives neither token — so every 403/403 pair is two
   auth gates answering before any routing. Authenticated, the 17 rows that read `403/403` in the
   ledger split into identical bodies, same-shape-different-content, and 4 real alias gaps. The
   conclusion "not a gap" was right for some of them on the main line and wrong for the reason.
2. *"The differ fails to name a wildcard mount."* Stronger: it drops the path on purpose —
   `rust/tools/api-surface-diff.py:2347-2348` is `if "*" in path: continue`. The port's mount is
   `Router::new().route("/{*path}", any(rest_endpoint))`
   (`da1faacb:crates/server/src/query/entry/rest.rs:78`), so it can never enter `portDeclared`,
   and every reference `/rest/...` path is reported `route-missing` with "no .route() registers
   this path". Measured count of that cluster: **38 route-missing + 1 route-extra = 39 rows**, not
   29. Zero of the 38 answer 404 on the port: the catch-all is reached and the REST engine replies
   in its own vocabulary (`BadRequestException`, `statusCode`, `messages`), which is also why
   `/rest/dashboards/{id}/duplicate` matches upstream byte-for-byte.
3. *The SPA-shell cluster is confirmed and now largely closed.* On `da1faacb` and on the `:3000`
   process, 6–7 rows are the fallback answering `index.html` where the reference 404s a method-gated
   route (`/apps/connections/get|list`, `/cloudflare/custom-hostname-webhooks`,
   `/emailing/unsubscribe`, `/unsubscribe/all`, `/unsubscribe/preferences`). On the main-line build
   the same paths answer with the reference's own `Cannot GET …` body → identical, and
   `/emailing/o/{token}` now returns the same `GIF89a` pixel the reference does. So #161 (`1ab2f3b4`
   via `c68567f5`) and #163 both moved this leg on `be3c3e7b`+, which the `da1faacb` capture cannot
   see.
4. *New attribution trap, beyond the md5 lesson.* The **process**, not the file, answers. Rebuilding
   `rust/target/debug/nudge-server` leaves a live server running the old image; the only way to tell
   is process start time against the mapped image size (`lsof -p <pid>` txt entry). `/rest/probes`
   illustrates the residual ambiguity: 200 on `:3051`, 400 on the 01:51 `:3000` process — an older
   binary and a metadata cache warmed before the `probe` object existed at 03:27 are not separable
   without restarting that instance, which this lane will not do to a server it does not own.

## Determinism — and the one thing that is not stable

Runs 2 and 4 (same binary, same instance config) produced **the same 163 row tuples**:
`(kind, surface, case, reference, port)` sets are equal, and the totals agree
(163/66, per-kind counts identical). Run 1, before the canonical re-issue, matched them too.

Run 3 was launched without `NUDGE_BIN`, so the wrapper used its default
`/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server` — the main
worktree's artifact (md5 `4feb32e061c122c78f4421484b533f6a`, mtime 2026-12-03 03:40:23, 8
seconds before that worktree's `39369f5e`), **not** a `da1faacb` build. Its totals were still
163/66, but 6 REST rows differ in the `port` column only:

| case | runs 2/4 (own binary, `da1faacb`) | run 3 (main worktree binary, batch-E-era) |
|---|---|---|
| `missing-route:/apps/connections/get` | http 200 (the SPA shell) | http 404 |
| `missing-route:/apps/connections/list` | http 200 (the SPA shell) | http 404 |
| `missing-route:/cloudflare/custom-hostname-webhooks` | http 200 (the SPA shell) | http 404 |
| `missing-route:/emailing/unsubscribe` | http 200 (the SPA shell) | http 400 (the SPA shell) |
| `missing-route:/emailing/unsubscribe/all` | http 200 (the SPA shell) | http 404 |
| `missing-route:/emailing/unsubscribe/preferences` | http 200 (the SPA shell) | http 404 |

Those six paths are exactly the cluster `1ab2f3b4` registers
(`crates/server/src/routes/rest_clusters/{emailing,cloudflare,application_connections}.rs`,
merged as `c68567f5`, in `origin/main` at `be3c3e7b` but not in this base). So the flip has a
cause, and it points forward: on the current tip these `route-missing` rows stop being
"swallowed by the SPA fallback" and become "answered by a handler", which is row #161 moving and
row #163 changing shape at the same time.

Read together with #163 (`routes/mod.rs` `not_found_fallback`), the general point stands: whether
an unmatched extension-less `GET` answers the SPA shell or a 404 is a property of the **running
artifact**, so a REST row's `port` column is only as trustworthy as the binary attribution. Any
REST verdict needs the binary's md5 recorded next to it.
`api-surface-diff-2026-12-03-main-worktree-binary.json` is kept so that claim is checkable, and
it is *not* the `da1faacb` capture.

## Instrument blind spots (what these numbers cannot see)

1. **Arguments are compared as a set.** `argumentsShapeMatched` 569/569 and 1296/1296 mean the
   same thing in both runs; only the separate `argOrder` leg sees declaration order. A future
   order regression shows up as 1 row per root, never in the args percentage.
2. **Ledger examples rotate.** Each group prints up to 50 examples in an unordered set, so a
   group's `example` line is illustrative only; counts come from `count`, and the row-level
   comparison above uses the JSON `rows`, not the ledger markdown.
3. **`portFileLine` is a name lookup, not the serving path.** It indexes the first quoted token
   the collector could match, so a DTO-type row's file:line can name a file that never emitted
   it. Assign owners by grepping the emission vocabulary.
4. **The REST leg is GET-only and dist-sensitive.** It never sends `OPTIONS`, so the whole CORS
   preflight surface in #162 is invisible to it; and as run 3 shows, the answer for an unmatched
   path depends on the artifact and `NUDGE_FRONTEND_DIST` of the instance being probed.
5. **Route parsing is regex over `.route(`.** `rest.unparsedRouteCalls` reports
   `routes/provider_webhooks.rs` with 18 call sites and 17 parsed — one registered path is
   missing from `portDeclared` (86) on both runs. Treat the 38 route-extra rows as a lower bound.
6. **The Probe rows are fixture-dependent.** The differ reads whatever custom objects the probed
   workspace has. Remove the `probe` object and 103 rows disappear without any code change; the
   510 `searchFieldMetadata` rows and 26 linked objects in `parity-db-fixture-2026-12-03.json`
   are what pin the fixture state for this capture.
7. **Introspection of `/metadata` is registry-derived.** `ops 477/477` compares the reference's
   introspection against the port's Rust registries; a registry that lies about a route the
   server does serve (or vice versa) is not caught by that leg — only the core `/graphql` types
   (629 port vs 664 reference, 8 excluded on each side) are introspected live.
8. **The REST leg sends no credentials.** `api-surface-diff.py:2210` receives neither token, so a
   403 on either side is the auth gate, never evidence about the route. Its 85 rows re-classify
   under a live token (see the re-classification section): 17 of them read `ref=403 / port=403` in
   the ledger and none of them survive that pairing authenticated.
9. **Paths containing `*` are dropped before the router map is built** (`api-surface-diff.py:2347-2348`),
   so the port's `/rest` catch-all is structurally invisible: `portDeclared` 86 and the 38
   `route-missing` `/rest/*` rows are both consequences of that one line.

## #162, measured by hand because the ledger cannot see it

`tools/capture-rest-cors-headers.py` (read-only, `GET` + `OPTIONS` with
`Origin: http://localhost:3000`) against the reference on :3001 and a second port instance on
:3023 → `rest-cors-headers-2026-12-03.json`. 10 legs, **10 differ**:

| leg | reference | port |
|---|---|---|
| `GET /client-config`, `/.well-known/api-catalog` | `access-control-allow-origin`, `-allow-credentials`, `-allow-methods` + `vary: Origin` | `vary: Origin` only |
| `GET /healthz`, `/graphql`, `/metadata` | the three `access-control-*` headers + `vary: Origin` | `vary: accept-encoding` only — no `vary: Origin` either |
| `OPTIONS /client-config`, `/.well-known/api-catalog` | 204 + the `access-control-*` set | **404** |
| `OPTIONS /healthz`, `/graphql`, `/metadata` | 204 + `access-control-allow-methods: GET,HEAD,PUT,PATCH,POST,DELETE` | **405**, no CORS headers at all |

So the divergence is not "three headers are missing on a 200": the reference answers preflight and
the port refuses it. A browser on a non-loopback origin cannot reach any of these endpoints.
`referenceHeaderNames` / `portHeaderNames` in the artifact carry the full header name sets.

## Files in this capture set (`rust/parity/backend/`)

| file | what it is |
|---|---|
| `api-surface-diff-2026-12-03-re-measure.json` / `-ledger.md` | the `da1faacb` capture (run 4, canonical) |
| `api-surface-diff-2026-12-03-re-measure-2.json` / `-ledger.md` | the determinism twin (run 2) |
| `api-surface-diff-2026-12-03-main-worktree-binary.json` / `-ledger.md` | run 3, the batch-E-era main-worktree binary — kept for the 6-row REST contrast only |
| `re-measure-2026-12-03-differ-run1.log`, `-run2.log`, `-run4-canonical.log`, `-run3-main-worktree-binary.log` | wrapper stdout per run, including the coverage lines quoted above |
| `rest-cors-headers-2026-12-03.json` + `tools/capture-rest-cors-headers.py` | #162 preflight/headers evidence |
| `rest-auth-probe-3000-prebatchE-2026-12-03.json` / `rest-auth-probe-mainline-2026-12-03.json` + `tools/capture-rest-auth-probe.py` | the 85 REST rows re-probed with a live token, against the pre-`fdc0e5c4` `:3000` process and a main-line `:3051` instance |
| `parity-db-fixture-2026-12-03.json` + `tools/capture-parity-db-fixture.py` | #160 evidence: 14 probe fields, 510 `searchFieldMetadata` rows over 26 objects with `probe` absent, and `workspace_2190d9uoeg8tjf8kgv258ik1y._probe` generating `to_tsvector('simple'::regconfig, NULL::text)` |
| `re-measure-2026-12-03.md` | this document |

## Owed after this capture

- **`feature/re-measure` must not be merged or cherry-picked as a whole commit.** Its
  `81cf1aef` carries `rust/UI_PARITY.md` as a 413-byte copy of the generated ledger header plus one
  table row, against main's 7,965-line hand-written ledger. `sync_ui_parity`
  (`rust/tools/api-surface-diff.py:1810-1827`) is marker-aware and only rewrites the region between
  `<!-- BEGIN GENERATED api-surface-diff -->` and its `END` pair (main: `UI_PARITY.md:6309` and
  `:6405`), so the collapse is not the differ's doing — this branch overwrote the file another way.
  Land it path by path (`rust/parity/backend/…`, `rust/tools/…`, the added rows of
  `rust/FEATURE-PARITY.md`) and leave `rust/UI_PARITY.md` at main's version.

- `origin/main` is **`be3c3e7b`**, 18 commits past this base: batch E (`fdc0e5c4` rest-metadata
  plane, `36658a07` + `39369f5e` error-contract round 3, `c68567f5` rest clusters, `c9f8712f`
  clippy fix, `d49e2009`/`cb6b6c0d` arg-order reference data). Its stamp reports the canonical
  harness at 2632 passed / 0 failed and lists rows #160/#162/#163/#164/#166 as still open, which
  agrees with what this measurement sees on `da1faacb`.
- Nothing in batch E re-ran `api-surface-diff.py` (its stamp touches `FEATURE-PARITY.md` only),
  so the 163/66 above is the newest full-surface number anywhere on the branch — and it is a
  `da1faacb` number. A capture on `be3c3e7b` is owed, with `NUDGE_BIN` pointed at a build of that
  tip, before any figure here is cited as current. Expect the REST leg to move first: `1ab2f3b4`
  registers paths that this base answers with the SPA shell, and `fdc0e5c4` mounts a `/rest`
  metadata plane the 38 route-extra rows have never been re-counted against.
- The reference's `/metadata` leg of this capture reflects the instance as configured on
  :3001 today; if `NUDGE_FRONTEND_DIST`/feature flags on that container change, the REST rows
  change with it and the baseline shifts under the ledger.
- #162 needs the differ extended, not just re-run: the REST leg issues `GET` only, so a CORS
  layer landing would not move a single row in this ledger. `tools/capture-rest-cors-headers.py`
  is the stand-in until someone adds an `OPTIONS` leg to `api-surface-diff.py`.
- The REST leg's wildcard blind spot is a two-line change: stop dropping paths containing `*`
  (`api-surface-diff.py:2347-2348`) so the catch-all mount enters `portDeclared`, and pass the
  tokens the run already loads at `:1225-1226` into `run_rest_surface`. Until then the 85 REST rows
  are not a route-gap count. `tools/capture-rest-auth-probe.py` is the stand-in — it needs no build,
  only a live port instance whose **process start time and mapped image size** (not just the file
  md5) are recorded next to the artifact.
- What the 100% figures in the coverage table do and do not say, so none of them reads as fuller
  than it is. `ops 477/477` and `arguments 569/569` on `/metadata` are registry-name sets compared
  to the reference's introspection — they exclude declaration order (a separate 92/92 leg),
  default values, deprecation, and whether a named op is actually reachable at runtime. The same
  100% on the core plane covers 534 ops and 1296 arguments by name only, over the 629 port types
  against the reference's 664, with 8 meta types excluded per side. `DTO fields 3777/3777` and
  `356/356` types are field-name and type-name matching on the metadata plane; the core equivalent
  is 15176/15226 (99.7%), and the 50 missing names are the aggregate columns above, not a random
  tail. `enum values 109/110` and the 2-of-42 error battery cover only the cases the probes send —
  the battery's 42 cases are a fixed set of malformed requests, not the whole error surface. The
  REST leg's 63-of-86/probed number excludes the 23 unprobed port paths and every method other
  than `GET`. No leg at all covers: request/response payload semantics, pagination behaviour,
  permission and filter evaluation, subscriptions over the wire, CORS preflight (#162), or REST
  template-parameter handling beyond the paths the parser could read.

## What the 249 vanished rows are, row by row (attribution pass, no compiler)

Reproducer: `python3 rust/tools/ledger-row-delta.py <baseline.json> <new.json>` over
`api-surface-diff-2026-12-03-enumorder.json` (412 rows / 136 groups) and
`api-surface-diff-2026-12-03-re-measure-2.json` (163 rows / 66 groups). Row identity is
`surface|kind|case`, so counting is stable even though the printed ledger examples rotate.

| rows | family | cause the evidence supports |
| --- | --- | --- |
| 124 | `arg-order` (core 76, `/metadata` 48 = 36 Mutation + 10 Query + 2 Subscription) | closed by the declaration-order merge `2639418e`; `/metadata` 44/92 → 92/92 and core 192/268 → 268/268 with `referenceDeclared` pinned at 92 and 268 in both runs |
| 103 | `core/dto dto-field-missing` on the reference's custom object: `ProbeConnection` 46 + `ProbeGroupByConnection` 46 + `Probe` 11 | the port's `probe` object was provisioned 2026-12-03 03:27:05, i.e. after `6c4d98c7` (03:15:23) seeded the reserved system fields, so the compared object already carries the reference's field set |
| 4 | `core/dto dto-field-extra` on `Probe.agentchatthreadtargets`, `.notetargets`, `.tasktargets`, `.timelineactivities` | the all-lowercase relation names the port used to expose; same merge `6c4d98c7` |
| 18 | `error-*` (metadata 15, core 3) | the error-contract merges `2779c372`/`36658a07`; battery byField goes code 3→0, extensionKeys 4→0, hasData 3→0, http 1→0, httpExtension 1→0, subCode 1→0, userFriendlyMessage 1→0, message 6→2 |

Not a reference-side disappearance. Every reference denominator is identical between the two runs —
`/metadata` ops 477, core ops 534, args 569 and 1296, core dtoFields 15226, dtoTypes 534, argOrder
roots 92 and 268 — so no row left the ledger because the reference stopped declaring it. The only
coverage leaves that moved are `portMatches`/`pct`/`mismatched`, which is port-side.

The `id` seed (`ccad256d`, 03:52:56) has no row to close in this ledger. The baseline's 15 `Probe`
rows are `createdAt/createdBy/deletedAt/updatedAt/updatedBy/position/searchVector` plus the five
relation connections — there is no `Probe.id` row in any capture. A read-only query of the port's
fixture DB (`core.objectMetadata` id `4e50a3e9-1f4c-4c9e-9962-0551279caa0c`) shows 14 field rows, of
which the nine provisioned at 03:27:05.212751+07 are `name, id (UUID), createdAt, updatedAt,
deletedAt, createdBy, updatedBy, position, searchVector` — the object already carries `id` although
it predates the merge that added it to `reserved_system_fields()`
(`rust/crates/server/src/metadata/api/service.rs`, 7 → 8 entries). Consequence: the seed's effect is
**unmeasured**, not measured as zero — a capture taken against this fixture cannot show it because the
only custom object in the fixture was created before the merge and already has the field. It becomes
visible only by creating a new object through `createOneObject` on a post-`ccad256d` build.

The lane's own numbers line up with that reading rather than with the seed story:
`api-surface-diff-2026-12-03-obj-field-id.json` (the post-seed capture) has the same 163 rows and the
same 66 groups as this pre-seed capture, row-for-row on `surface|kind|case`. Its "420 → 163" delta is
measured against `api-surface-diff-2026-12-03-obj-field.json` (420 rows / 196 groups), a different
base, so the two numbers are not comparable to this file's 412-row baseline.
