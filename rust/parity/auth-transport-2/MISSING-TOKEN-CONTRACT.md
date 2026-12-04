# Missing-credential contract — measured, both sides (lane feature/auth-transport-2)

Captured 2026-12-04 against the live reference `http://127.0.0.1:3001` (read-only: every leg below is
either a rejected request or a read) and against this worktree's server on `127.0.0.1:3074`.

Artifacts: `capture-unauth-contract-2026-12-04.json` (15 legs, reference vs port),
`capture-guarded-shapes-2026-12-04.json` (9 planes, reference vs port), `probe-metadata-legs.py`,
`probe-mix-leg.py`, `probe-mix-port.py`.

## 1. What the reference actually answers for a missing credential

| plane | reference answer | port answer before this change |
| --- | --- | --- |
| `GET /rest/people`, `GET /rest/objects` | `403` `{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}` | identical |
| `POST /metadata` (valid doc, no token) | `200` `errors[0].message="Missing authentication token"`, `extensions.code="UNAUTHENTICATED"`, `extensions.subCode="UNAUTHENTICATED"`, `userFriendlyMessage` as a bare string, `data:null` | identical |
| `POST /graphql` (no token) | `200` `errors[0].message="Authentication required"`, `extensions.code="UNAUTHENTICATED"`, `subCode="UNAUTHENTICATED"`, `userFriendlyMessage` as `{id:"z+7x/s",message:…}` | identical |
| `GET/POST /auth/*` (any of them) | `404` `{"message":"Cannot GET /auth/me","error":"Not Found","statusCode":404}` | `403` carrier body |

Upstream says the same thing as the running reference:
`twenty-v2.61.0/packages/twenty-server/test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts`
asserts `403` + `FORBIDDEN_EXCEPTION` + `"Missing authentication token"` for **no token** (line 10-14),
`401` + `UNAUTHENTICATED` + `"Token invalid."` for an invalid or malformed token (line 23-27, 36-40), and
`401` + `UNAUTHENTICATED` + `"Token has expired."` for an expired token (line 49-53). The guard that
throws it is `engine/guards/utils/get-request-or-throw-when-unauthenticated.util.ts:34`.

So the two claims in the brief split: **"missing token is 401" is wrong** — the reference answers 403 on
the plane where it has a REST route, and upstream pins that number. **"invalid token is 401" is right**
and the port already does it (`auth/tokens.rs:243`, `auth/jwt_service.rs:146/155/211`).

## 2. What was changed, and why it is not a global flip

`AuthError::missing_authentication_token()` is one carrier with exactly two production call sites
(`auth/middleware.rs:461`, `auth/workspace_lifecycle.rs:1491`) and it feeds three planes. Three
downstream writers branch on it:

- `metadata/api.rs:83` turns the carrier into the reference's bare-string `userFriendlyMessage` shape;
- `query/entry/graphql.rs:399-401` turns it into the reference's `"Authentication required"` message;
- `query/entry/rest.rs` writes it raw as `403`.

Flipping the carrier to `401`/`UNAUTHENTICATED` would therefore break all three at once: the
`/metadata` error would gain a `{id,…}` `userFriendlyMessage` object, the `/graphql` error message would
become `"Missing authentication token"` instead of `"Authentication required"`, and `GET /rest/people`
would answer 401 where the live reference answers 403. Two pins outside this lane's ownership assert the
current behaviour (`query/entry/rest.rs:2661`, `metadata/api.rs:1263`, `query/entry/graphql.rs:7079`).

The change is scoped to the surface the lane owns instead:

- `auth/error.rs` gains `AUTH_SURFACE_PREFIX` and `AuthError::missing_credential(path)`. A path under
  `/auth/` answers `401` `{"statusCode":401,"messages":["Missing authentication token"],"error":"UNAUTHENTICATED"}`
  — the reference's own code and message for this condition, taken from its `/metadata` answer, carried
  over the REST transport the reference does not have. Every other path keeps the `403` carrier.
- `auth/middleware.rs:461` calls `missing_credential(parts.uri.path())`.
- `auth/workspace_lifecycle.rs:1491` (the credential-less leg of `POST /auth/stop-impersonation`, whose
  helper is only reachable from `/auth/**` handlers) answers the `401` leg directly.

No front-end behaviour moves: the only `/auth/**` paths the WASM client calls are
`/auth/check-user`, `/auth/sign-up`, `/auth/email-password-reset-link`
(`rust/crates/front-app/src/auth.rs:360/372/400`) and the four onboarding paths
(`rust/crates/front-app/src/pages/onboarding.rs:75-78`); all of them are public handlers that never
reach the credential guard, so none of them changes status.

## 3. Flip-proven pins (`auth::error::tests`, `rust/crates/server/src/auth/error.rs`)

| pin | what it refuses |
| --- | --- |
| `a_credential_less_request_answers_the_reference_forbidden_leg` | the bare carrier losing `403`/`FORBIDDEN_EXCEPTION` |
| `a_credential_less_auth_surface_request_answers_the_unauthenticated_leg` | `/auth/**` sliding back to `403` |
| `a_credential_less_data_plane_request_keeps_the_reference_forbidden_leg` | `/rest/**` being dragged into the `401` rename |
| `only_the_auth_surface_renames_the_missing_credential_carrier` | the prefix rule leaking to `/metadata`, `/graphql`, `/rest/*` |
| `an_invalid_token_leg_answers_the_reference_unauthenticated_leg` | the invalid-token leg losing its key |
| `an_expired_token_leg_keeps_its_own_message_key` | the expired leg collapsing into the invalid message |
| `the_missing_token_leg_is_the_only_forbidden_credential_answer` | the detector matching a non-carrier error |

Flip legs and raw rc: `FLIP-PROOF.md`, section "Flip proof — the missing-credential contract", which
carries the panic text for `FLIP1` (surface rename removed, `RC=101`, 2 pins red) and `FLIP2` (carrier
flipped globally, `RC=101`, 4 `auth::error` pins plus the three pins in files this lane may not edit and
the middleware pin all red), then `GREEN RC=0` after restore.

## 4. `rust/tools/auth-e2e.sh` — counts and the remaining legs

| run | checks | failures |
| --- | --- | --- |
| baseline as briefed (`nudge_ui_parity`, `BASE=:3000`-style default port) | 332 | 50 |
| development `NODE_ENV` | 351 | 37 |
| + `AUTH_COOKIE_ALLOWED_ORIGINS` for the suite's hard-coded `http://127.0.0.1:3000` origins | 363 | 27 |
| + isolated `nudge_auth_e2e` database, `SERVER_URL` matching the boot | 371 | 12 |
| **this lane's tip, `nudge_ci_sim2` fresh DB, both `localhost:3000` and `127.0.0.1:3000` allowed, port canary `GET /auth/me → 401`** | **379** | **4** |

The last row is the authoritative after-count: `rust/parity/auth-transport-2/auth-e2e-after-2026-12-04.log`
(`379 checks, 4 failures`, driver stamped in `clean-run-2026-12-04.log` with `FREE_PORT=3085`,
`CANARY_me_without_token=401`, `PLANE_RC=0`). The check count rises from 371 to 379 because fixing the
origin allow-list lets the workspace-lifecycle cookie block run to completion instead of bailing, so 8
more legs execute; the 8 credential legs this lane changed all read `PASS … HTTP 401`
(`me without token`, `me with cookie without opt-in`, `tokens: invitations need auth`,
`tokens: invitations list needs auth`, `workspace creation needs auth`, `impersonation start needs auth`,
`stop impersonation needs auth`, `api key creation needs auth`).

The 4 remaining are the harness-side legs below, unchanged from before this lane's code change.

The 50 → 12 reduction came from the run configuration, not from product code: `NODE_ENV` defaults to
Production (`config.rs:71-74`), the suite posts `origin: http://127.0.0.1:3000` from
`auth-e2e.sh:217-257` so a server on another port fails its own CSRF check
(`session.rs:545-552`, see §4b), and reusing the seeded parity DB makes the workspace-creation legs
answer 422. The 12 → 4 step is the product change: `AuthError::missing_credential`.

Live proof of the split, taken from the same server the last row ran against
(`rust/parity/auth-transport-2/plane-shapes-after-2026-12-04.txt`): the eight credential-less `/auth/**`
legs answer `401 {"statusCode":401,"messages":["Missing authentication token"],"error":"UNAUTHENTICATED"}`,
`/rest/people` and `/rest/objects` still answer the reference's
`403 … "FORBIDDEN_EXCEPTION"`, `POST /metadata` still answers `200` with
`extensions.code=UNAUTHENTICATED` and the bare-string `userFriendlyMessage`, and `POST /graphql` still
answers `200` with `"Authentication required"` and the `{id:"z+7x/s"}` object. Four planes, four shapes,
one carrier.

Of the 12 in the previous row, eight were the `/auth/**` credential legs this note is about (the ninth
credential leg is `rest: unauthenticated list`, which is `/rest/**` and matches the reference). Those
four-plus-one split as: the eight `/auth/**` legs now read 401 and pass; `rest: unauthenticated list`
and the three legs below stay red because the expectations disagree with the live reference, not with
each other.

1. `rest: unauthenticated list` (`rust/tools/e2e/rest.inc.sh:44`) expects `401`. The reference answers
   `403 FORBIDDEN_EXCEPTION` with the body above on the very same path, and upstream pins `403`. Left as
   is: the port matches the reference, the expectation does not.
2. `  UNAUTHENTICATED code` (`rust/tools/e2e/metadata-api.inc.sh:13`) and `  returns person`
   (`metadata-api.inc.sh:18`) both run an `MD_BODY` that selects `totalCount` on `ObjectConnection`.
   Reference **and** port reject that document identically with
   `GRAPHQL_VALIDATION_FAILED: Cannot query field "totalCount" on type "ObjectConnection"` — validation
   runs before the credential guard, so no `UNAUTHENTICATED` code can ever appear and `edges` is empty.
   The two legs are unsatisfiable as written on either system.
3. `  mix subCode` (`rust/tools/e2e/graphql.inc.sh:57`) expects `"subCode":"CORE_WORKSPACE_MIX"`.
   That string appears nowhere in `twenty-v2.61.0` (repo-wide grep: 0 hits). Captured answers for
   `{ people { totalCount } currentUser { id } }`: reference `200`
   `{"message":"This query cannot be executed as a single request. Please split it into separate queries.","extensions":{"code":"BAD_USER_INPUT"}}`;
   port byte-identical. The port already matches; the subCode is invented.

No expectation in the suite was edited, widened, or deleted.

## 4b. The origin allow-list is a second, independent cause (two-sided capture)

The suite posts two different hard-coded origins: `WL_ORIGIN="http://localhost:3000"`
(`rust/tools/e2e/workspace-lifecycle.inc.sh:3`) and `IMP_ORIGIN="http://127.0.0.1:3000"`
(`rust/tools/e2e/impersonation-success.inc.sh:6`). `allowed_credentialed_origins`
(`rust/crates/server/src/auth/session.rs:544`) builds the set from `SERVER_URL`, `FRONTEND_URL` and
`AUTH_COOKIE_ALLOWED_ORIGINS`, so a server booted on another port with only its own origin listed
rejects the cookie flow. Measured on two boots of the same binary and the same request
(`origin: http://localhost:3000`, `rust/parity/auth-transport-2/origin-probe-2026-12-04.log`):

```
:3079  AUTH_COOKIE_ALLOWED_ORIGINS=http://127.0.0.1:3000,http://127.0.0.1:3079,http://localhost:3079
       POST /auth/sign-up -> 403 {"statusCode":403,"messages":["Request origin is not allowed to receive a session cookie"],"error":"FORBIDDEN_EXCEPTION"}
:3080  … ,http://localhost:3000,…
       POST /auth/sign-up -> 201 {"user":{"id":…},"workspace":{"id":…},"accessToken":"…","refreshToken":"…"}
```

That single config line is worth 10 checks: without `http://localhost:3000` the whole workspace-lifecycle
cookie block cascades red (`wl cookie sign up` 403 → session 0 → workspace 401 → exchange 422 → cookie
legs). With it, those 10 legs are green. CI already supplies the origin implicitly by booting with
`SERVER_URL=http://localhost:3000` (`.github/workflows/ci.yml:159` and `:171`), which is why the job's
failure count differs from a run against a server on an arbitrary port.

One measurement trap found while doing this: `impersonation-success.inc.sh:32-35` selects the admin as
`SELECT email FROM core."user" WHERE "canImpersonate" IS TRUE ORDER BY "createdAt" ASC LIMIT 1` and then
logs in with the suite's `$PASSWORD`. Any sign-up made against that database *before* the run therefore
hijacks the block and the legs answer 401 — that is what a probe sign-up did to one intermediate run, not
a product regression. The clean run uses a database nothing else has written to.

## 5. Verification re-run after merging the published main (2026-12-04)

The suite, the pins, `cargo fmt` and `cargo clippy` were re-run after `git merge origin/main` so the
numbers above belong to a tip that already carries the published block.

| leg | tip | result | raw log |
| --- | --- | --- | --- |
| `cargo test -p nudge-server --lib auth::` | `a002bb75` | `RC=0`, `187 passed; 0 failed; 2427 filtered out` | `/tmp/merged-tip.log` |
| the three neighbour pins (`rest.rs`, `graphql.rs`, `metadata/api.rs` credential legs) + `auth::middleware` | `a002bb75` | `PIN_REST/CORE/META RC=0`, `PIN_SUITES RC=0` (21 passed) | `/tmp/merged-tip.log` |
| `cargo fmt --all --check`, `cargo test auth::`, `cargo clippy --workspace --all-targets -- -D warnings` | `15a3a4bf` | `FMT_RC=0`, `PINS_AUTH_RC=0` (187 passed / 0 failed), `CLIPPY_RC=0` | `/tmp/final-clip.log`, `/tmp/fc-clippy.log` |
| `auth-e2e.sh`, fresh DB `nudge_ci_sim4`, bind-tested `FREE_PORT=3090`, canary `GET /auth/me -> 401` | `15a3a4bf` | `379 checks, 4 failures` - the same four legs as section 4 | `/tmp/final-suite.log`, `/tmp/e2e-final.log` |

Two things that would otherwise be misread as verdicts:

1. The first clippy leg on `a002bb75` reported `CLIPPY_RC=101`. Its whole log was one line:
   `error: could not find 'Cargo.toml' in .../.worktrees/auth-transport` - the script had `cd`'d to the
   worktree root for the suite leg and the cargo root is `.../rust`, so clippy never ran. Re-invoked from
   the cargo root it is `CLIPPY_RC=0`. A cargo log with no `Checking` line means the leg did not execute;
   its rc is a script event, not a result.
2. `origin/main` moved twice while this section was being written (`5022c0f6`, then `2ff75f42`). Both
   advances carry zero `.rs` changes relative to the base already in this branch
   (`git diff --stat 43ef3131..origin/main -- '*.rs'` empty, and `git diff --stat 15a3a4bf..HEAD -- '*.rs'`
   empty), so the table above measures the pushed tip rather than a claim transferred by argument. The
   lane branch now has `origin/main` as an ancestor, and the `.rs` surface this lane contributes is 3
   files, +133/-2 (`auth/error.rs`, `auth/middleware.rs`, `auth/workspace_lifecycle.rs`).

## 6. The root half of item (d), re-checked against the published tip

`METADATA-ROOT-HANDOFF.md` classified the seven roots from a `const STUB_ROOTS` parse. Re-running that
classification by name against `origin/main` `2ff75f42` (not this branch) gives the same verdict, and it
is the reason the front-end retarget did not happen here:

| root | dispatch mention in `metadata/api/handlers.rs` | in `STUB_ROOTS` | real answer? |
| --- | --- | --- | --- |
| `checkUserExists` | 1 (`CHECK_USER_EXISTS_FIELD` at `:1373`) | no | yes, but the malformed-address leg diverges |
| `signIn` | 3 | no | yes (the front-end already uses it, `front-app/src/auth.rs:414`) |
| `getAuthTokensFromLoginToken` | 3 (`GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD` at `:1372`) | yes | yes - the name sits in both lists, so the stub entry is stale |
| `signUp` | 1 (bare name in a list at `:1395`) | yes | no |
| `emailPasswordResetLink` | 1 (`:1384`) | yes | no |
| `verifyEmailAndGetLoginToken` | 1 (`:1399`) | yes | no |
| `validatePasswordResetToken` | 1 (`:1398`) | yes | no |
| `updatePasswordViaResetToken` | 1 (`:1397`) | yes | no |
| `resendEmailVerificationToken` | 0 | yes | no |

Six of the seven REST auth paths the front-end still calls (`auth.rs:360`, `:372`, `:400` and
`onboarding.rs:75-78`) have no `/metadata` root to retarget onto, and the seventh
(`/auth/check-user` -> `checkUserExists`) needs its malformed-address fix inside `metadata/api/**`,
which the brief assigns to meta-converge and forbids here. The two credential-minting calls the brief
points at as the pattern are already GraphQL (`auth.rs:414` `signIn`, `:434`
`getAuthTokensFromLoginToken`), so they are not part of that seven. That is the pinned-divergence outcome
the brief asked for instead of a silent closure: the REST routes stay, each with the caller `file:line`
recorded in section 2 and in the handoff table.
