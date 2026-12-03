## API surface divergence (measured 2026-12-03-batchH-seeded, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **99** (61 API divergences, 0 data-derived), collapsed into **61 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-03-batchH-seeded.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | argument order | DTO fields | DTO types |
| --- | --- | --- | --- | --- | --- |
| `/metadata` | 477/477 (100.0%) | 569/569 (100.0%) | 92/92 (100.0%) | 3777/3777 (100.0%) | 356/356 (100.0%) |
| core `/graphql` | 534/534 (100.0%) | 1296/1296 (100.0%) | 268/268 (100.0%) | 15226/15226 (100.0%) | 534/534 (100.0%) |

`arguments` is the per-argument shape match (name, type, required) and `argument order` is the per-root declaration-order match over root fields declaring two or more arguments — the two are counted separately on purpose, since a port can declare the reference's argument set in a different order and score 100% on the first while a client rendering `__Type.fields.args` sees a different list. Order rows are emitted as `arg-order` with the root, the plane and the index where the two lists first diverge: `metadata` 92/92 roots match, 0 rows emitted, `core` 268/268 roots match, 0 rows emitted. The reference leg is introspected with `includeDeprecated: true` on fields and arguments, so a deprecated reference root stays in scope here; `rust/tools/measure-metadata-arg-order.py` asks for the default non-deprecated view and reports a smaller denominator for the same comparison.

Introspection meta fields (`__`-prefixed names) are excluded from every numerator and denominator on both sides, so no side gains a phantom root or DTO field. This run dropped 8 name(s) on the reference `/metadata` leg, 8 on reference core, 0 on port core and 0 from the port's `/metadata` source registries. Root fields counted before the exclusion: reference `/metadata` 477 (after: 477), reference core 534 (after: 534), port core 540 (after: 540); the port's `/metadata` ops come from its source registries, 477 before and 477 after.

Enum declarations: `metadata` 110/110 compared enums identical (0 row(s)), `core` 21/21 compared enums identical (0 row(s)). Each reference `ENUM` type's value list is compared with the port's, so a value the port omits, adds, or merely re-orders now becomes a row (`enum-value-missing`, `enum-value-extra`, `enum-value-order`) instead of staying invisible, and a reference enum the port does not declare at all is `enum-absent`. On the `/metadata` leg the port's list is its `ENUM_VALUES` registry, which is the only evidence that plane offers because it serves no introspection.
Enum deprecation: each reference `ENUM` value is also introspected for `isDeprecated`/`deprecationReason`, and a deprecated value is its own row pair (`enum-value-deprecated`, `enum-value-deprecation-reason`) rather than being folded into the name-set diff - so an `enum-value-missing` on a value the reference hides from the default (non-deprecated) view no longer reads as a live-value gap on its own. `metadata` plane: 1 deprecated reference value(s), 0 row(s), `core` plane: 0 deprecated reference value(s), 0 row(s). Both planes now supply a port half: the `/metadata` leg reads `ENUM_VALUE_DEPRECATIONS` (`&[(&str, &str, &str)]`, rust/crates/server/src/metadata/api/selection.rs:7796) as a source declaration because the plane serves no introspection, and the core leg introspects the running port; a value both sides mark deprecated with the same reason is parity and emits nothing, so the rows that survive name a divergence (port omits it / declares it live / different reason). Residual: that registry has no production caller - `enum_values_view`/`enum_value_projection` are reached only from the `selection.rs` tests, and the `/metadata` responder still projects `enum_values_of`, so nothing about deprecation is served on the wire yet.

REST surface: 93 routes parsed from the pinned upstream controllers (31 of them take a path parameter), 94 routes the port registers (0 templated), 56 literal paths probed with GET on both sides. Axum `{param}` and Nest `:param` spellings are compared as the same segment, so 10 templated pairs count as parity without a probe; a GET probe on a templated path would have to invent identifiers, so those rows are declaration-only. Upstream `*` wildcard mounts are not named paths and stay out of both legs.

Error battery: 42 cases executed across both planes, 2 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| rest | route-missing | rest-route-missing | http 200 [authenticated] on the reference (src/engine/core-m | no .route() registers this path (probed http 200 (the SPA sh | `rust/crates/server/src/routes/mod.rs:32` | 39 | the AI generate-text surface is a tracked todo cluster |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/metadata/api/selection.rs:4260` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/metadata/api/selection.rs:4289` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3578` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:250` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/metadata/api/selection.rs:4205` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| core/error | error-code | error-code | GRAPHQL_VALIDATION_FAILED | UNAUTHENTICATED | `rust/crates/server/src/metadata/api/errors.rs:16` | 1 |  |
| core/error | error-extensionKeys | error-extensionKeys | ["code"] | ["code", "subCode", "userFriendlyMessage"] | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| core/error | error-message | error-message | Cannot query field "findManyPeople" on type "Query". | Token has expired. | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| core/error | error-subCode | error-subCode | null | UNAUTHENTICATED | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | null | You must be authenticated to perform this action. | `rust/crates/server/src/metadata/api/errors.rs:67` | 1 |  |
| metadata/dto | union-absent | union-absent | reference declares UNION with possibleTypes PathCommandMenuI | no TYPE_REGISTRY entry, so a selection under the union canno | `rust/crates/server/src/metadata/api/selection.rs:34` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes PageLayoutWidget | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:695` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes AggregateChartCo | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:882` | 1 | the union types whose selections are still unvalidated |
| metadata/error | error-code | error-code | null | UNAUTHENTICATED | `rust/crates/server/src/metadata/api/errors.rs:16` | 1 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | [] | ["code", "subCode", "userFriendlyMessage"] | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| metadata/error | error-hasData | error-hasData | true | false | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| metadata/error | error-message | error-message |  | Token has expired. | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| metadata/error | error-subCode | error-subCode | null | UNAUTHENTICATED | `rust/crates/server/src/metadata/api/errors.rs:151` | 1 |  |
| metadata/error | error-userFriendlyMessage | error-userFriendlyMessage | null | You must be authenticated to perform this action. | `rust/crates/server/src/metadata/api/errors.rs:67` | 1 |  |
| port/metadata | introspection | introspection | __schema + __type available to an authenticated caller | __schema and __type rejected as unknown root fields | `rust/crates/server/src/metadata/api/selection.rs:12276` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/verify-email (post) | `rust/crates/server/src/auth/account_tokens.rs:58` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/resend-email-verification-token (post) | `rust/crates/server/src/auth/account_tokens.rs:59` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/email-password-reset-link (post) | `rust/crates/server/src/auth/account_tokens.rs:63` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/validate-password-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:67` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/update-password-via-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:71` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-invitations (get,post) | `rust/crates/server/src/auth/account_tokens.rs:75` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-invitations/resend (post) | `rust/crates/server/src/auth/account_tokens.rs:79` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-invitations/delete (post) | `rust/crates/server/src/auth/account_tokens.rs:83` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-invitations/accept (post) | `rust/crates/server/src/auth/account_tokens.rs:87` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-invite-hash-valid (post) | `rust/crates/server/src/auth/account_tokens.rs:91` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace-from-invite-hash (post) | `rust/crates/server/src/auth/account_tokens.rs:95` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/check-user (post) | `rust/crates/server/src/auth/routes.rs:21` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/sign-up (post) | `rust/crates/server/src/auth/routes.rs:22` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/login-token (post) | `rust/crates/server/src/auth/routes.rs:23` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/tokens (post) | `rust/crates/server/src/auth/routes.rs:24` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/token (post) | `rust/crates/server/src/auth/routes.rs:25` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/sign-out (post) | `rust/crates/server/src/auth/routes.rs:26` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:27` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/roles (get) | `rust/crates/server/src/auth/routes.rs:28` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/api-keys (post) | `rust/crates/server/src/auth/routes.rs:29` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/api-keys/token (post) | `rust/crates/server/src/auth/routes.rs:30` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/api-keys/revoke (post) | `rust/crates/server/src/auth/routes.rs:31` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/sso/exchange-token (post) | `rust/crates/server/src/auth/sso.rs:135` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/provision (post) | `rust/crates/server/src/auth/two_factor.rs:1845` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/provision-user (post) | `rust/crates/server/src/auth/two_factor.rs:1846` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/verify (post) | `rust/crates/server/src/auth/two_factor.rs:1847` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/tokens (post) | `rust/crates/server/src/auth/two_factor.rs:1848` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/recovery/tokens (post) | `rust/crates/server/src/auth/two_factor.rs:1849` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/backup-codes (post) | `rust/crates/server/src/auth/two_factor.rs:1850` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/backup-codes/status (get) | `rust/crates/server/src/auth/two_factor.rs:1851` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/method/delete (post) | `rust/crates/server/src/auth/two_factor.rs:1852` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/otp/recovery/generate (post) | `rust/crates/server/src/auth/two_factor.rs:1853` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1575` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/workspace/activate (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1576` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/impersonate (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1577` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/impersonation/tokens (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1578` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | http 404 [authenticated] for GET on the reference, no upstre | port registers /auth/stop-impersonation (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1579` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | no upstream controller declares this path (templated, never  | port registers /{*path} (delete,get,head,options,patch,post, | `rust/crates/server/src/query/entry/rest.rs:77` | 1 |  |
| (remaining groups) | mixed | mixed | 1 further single-row divergences listed per row in the artifact | | | 1 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (39 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

