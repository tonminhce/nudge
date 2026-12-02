## API surface divergence (measured 2026-12-03-argorder-final, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **205** (192 API divergences, 13 data-derived), collapsed into **78 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-03-argorder-final.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | argument order | DTO fields | DTO types |
| --- | --- | --- | --- | --- | --- |
| `/metadata` | 477/477 (100.0%) | 569/569 (100.0%) | 92/92 (100.0%) | 3777/3777 (100.0%) | 356/356 (100.0%) |
| core `/graphql` | 534/534 (100.0%) | 1296/1296 (100.0%) | 268/268 (100.0%) | 15166/15226 (99.6%) | 534/534 (100.0%) |

`arguments` is the per-argument shape match (name, type, required) and `argument order` is the per-root declaration-order match over root fields declaring two or more arguments — the two are counted separately on purpose, since a port can declare the reference's argument set in a different order and score 100% on the first while a client rendering `__Type.fields.args` sees a different list. Order rows are emitted as `arg-order` with the root, the plane and the index where the two lists first diverge: `metadata` 92/92 roots match, 0 rows emitted, `core` 268/268 roots match, 0 rows emitted. The reference leg is introspected with `includeDeprecated: true` on fields and arguments, so a deprecated reference root stays in scope here; `rust/tools/measure-metadata-arg-order.py` asks for the default non-deprecated view and reports a smaller denominator for the same comparison.

Introspection meta fields (`__`-prefixed names) are excluded from every numerator and denominator on both sides, so no side gains a phantom root or DTO field. This run dropped 8 name(s) on the reference `/metadata` leg, 8 on reference core, 0 on port core and 0 from the port's `/metadata` source registries. Root fields counted before the exclusion: reference `/metadata` 477 (after: 477), reference core 534 (after: 534), port core 554 (after: 554); the port's `/metadata` ops come from its source registries, 477 before and 477 after.

Enum declarations: `metadata` 109/110 compared enums identical (1 row(s)), `core` 21/21 compared enums identical (0 row(s)). Each reference `ENUM` type's value list is compared with the port's, so a value the port omits, adds, or merely re-orders now becomes a row (`enum-value-missing`, `enum-value-extra`, `enum-value-order`) instead of staying invisible, and a reference enum the port does not declare at all is `enum-absent`. On the `/metadata` leg the port's list is its `ENUM_VALUES` registry, which is the only evidence that plane offers because it serves no introspection.

REST surface: 93 routes parsed from the pinned upstream controllers (31 of them take a path parameter), 86 routes the port registers (0 templated), 63 literal paths probed with GET on both sides. Axum `{param}` and Nest `:param` spellings are compared as the same segment, so 8 templated pairs count as parity without a probe; a GET probe on a templated path would have to invent identifiers, so those rows are declaration-only. Upstream `*` wildcard mounts are not named paths and stay out of both legs.

Error battery: 42 cases executed across both planes, 7 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| rest | route-missing | rest-route-missing | http 200 on the reference (src/engine/core-modules/applicati | no .route() registers this path (probed http 200 (the SPA sh | `rust/crates/server/src/routes/mod.rs:29` | 47 | custom hostname provisioning is a tracked todo cluster |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:377` | 30 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:472` | 30 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Recordprobe! (3 distinct) | `rust/crates/server/src/query/entry/schema.rs:254` | 11 | data-derived |
| core/dto | dto-field-type | enum-flattened-to-string | CallRecordingStatusEnum! (4 distinct) | String | `rust/crates/server/src/metadata/api/events.rs:509` | 4 |  |
| metadata/error | error-code | error-code | GRAPHQL_VALIDATION_FAILED (3 distinct) | null (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:9` | 3 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | ["code"] (3 distinct) | [] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:136` | 3 |  |
| metadata/error | error-hasData | error-hasData | false (2 distinct) | true (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:136` | 3 |  |
| metadata/error | error-message | error-message | Token invalid. (3 distinct) | Token has expired. (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:136` | 3 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Recordprobe! (2 distinct) | `rust/crates/server/src/query/entry/schema.rs:254` | 2 | data-derived |
| core/error | error-message | error-message | Token invalid. (2 distinct) | Token has expired. (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:136` | 2 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/metadata/api/selection.rs:4260` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/metadata/api/selection.rs:4289` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3551` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:250` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/metadata/api/selection.rs:4205` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordprobeGroupByConnection!]! | `rust/crates/server/src/query/entry/schema.rs:254` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageParticipantRoleEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:25` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | BlocklistScopeEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:443` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberDateFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2057` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberTimeFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2058` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberNumberFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2059` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageChannelMessageAssociationDirectionEnum! | String | `rust/crates/server/src/metadata/api/selection.rs:871` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | OpportunityStageEnum! | String | `rust/crates/server/src/metadata/api/service.rs:5560` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AgentChatThreadConversationTypeEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:131` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AttachmentFileCategoryEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:3120` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CalendarEventParticipantResponseStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:4825` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CallRecordingRecordingRequestStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:5432` | 1 |  |
| core/error | error-extensionKeys | error-extensionKeys | ["code"] | ["code", "subCode"] | `rust/crates/server/src/metadata/api/errors.rs:136` | 1 |  |
| core/error | error-subCode | error-subCode | null | CORE_WORKSPACE_MIX | `rust/crates/server/src/metadata/api/errors.rs:136` | 1 |  |
| metadata/dto | union-absent | union-absent | reference declares UNION with possibleTypes PathCommandMenuI | no TYPE_REGISTRY entry, so a selection under the union canno | `rust/crates/server/src/metadata/api/selection.rs:34` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes PageLayoutWidget | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:695` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes AggregateChartCo | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:882` | 1 | the union types whose selections are still unvalidated |
| metadata/enum | enum-value-missing | enum-value-missing | GRID,VERTICAL_LIST,CANVAS | omits CANVAS | `rust/crates/server/src/metadata/api/selection.rs:7807` | 1 |  |
| metadata/error | error-http | error-http | 400 | 200 | `rust/crates/server/src/metadata/api/selection.rs:12514` | 1 |  |
| metadata/error | error-httpExtension | error-httpExtension | {"status": 400} | null | `rust/crates/server/src/query/entry/graphql.rs:183` | 1 |  |
| metadata/error | error-message | error-message |  | Operation "query" has more than one root field. | `rust/crates/server/src/metadata/api/collections.rs:912` | 1 |  |
| metadata/error | error-userFriendlyMessage | error-userFriendlyMessage | An error occurred. | null | `rust/crates/server/src/metadata/api/errors.rs:60` | 1 |  |
| port/metadata | introspection | introspection | __schema + __type available to an authenticated caller | __schema and __type rejected as unknown root fields | `rust/crates/server/src/metadata/api/selection.rs:12239` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /rest (get) | `rust/crates/server/src/api_rate_limit/middleware.rs:244` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/verify-email (post) | `rust/crates/server/src/auth/account_tokens.rs:58` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/resend-email-verification-token (post) | `rust/crates/server/src/auth/account_tokens.rs:59` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/email-password-reset-link (post) | `rust/crates/server/src/auth/account_tokens.rs:63` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/validate-password-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:67` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/update-password-via-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:71` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-invitations (get,post) | `rust/crates/server/src/auth/account_tokens.rs:75` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-invitations/resend (post) | `rust/crates/server/src/auth/account_tokens.rs:79` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-invitations/delete (post) | `rust/crates/server/src/auth/account_tokens.rs:83` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-invitations/accept (post) | `rust/crates/server/src/auth/account_tokens.rs:87` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-invite-hash-valid (post) | `rust/crates/server/src/auth/account_tokens.rs:91` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/workspace-from-invite-hash (post) | `rust/crates/server/src/auth/account_tokens.rs:95` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/check-user (post) | `rust/crates/server/src/auth/routes.rs:21` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/sign-up (post) | `rust/crates/server/src/auth/routes.rs:22` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/login-token (post) | `rust/crates/server/src/auth/routes.rs:23` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/tokens (post) | `rust/crates/server/src/auth/routes.rs:24` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/token (post) | `rust/crates/server/src/auth/routes.rs:25` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/sign-out (post) | `rust/crates/server/src/auth/routes.rs:26` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:27` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 for GET on the reference, no upstream controller de | port registers /auth/roles (get) | `rust/crates/server/src/auth/routes.rs:28` | 1 |  |
| (remaining groups) | mixed | mixed | 18 further single-row divergences listed per row in the artifact | | | 18 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (38 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.
- **`__typename` counted as a root field** (6 rows): on `/metadata` the reference validates `query{ __typename objects(paging:{first:1}){…} }` and answers data while the port answers `Operation "query" has more than one root field.` — `rust/crates/server/src/metadata/api/graphql.rs:196` counts the meta field as a root field, where graphql-js excludes it from the count (4 rows). On core `/graphql` both sides reject the same document with the same message, so only the envelope differs (2 rows: `subCode`, `extensionKeys`).

