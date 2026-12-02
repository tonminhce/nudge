## API surface divergence (measured 2026-12-03-opkind, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **310** (236 API divergences, 74 data-derived), collapsed into **79 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-03-opkind.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | DTO fields | DTO types |
| --- | --- | --- | --- | --- |
| `/metadata` | 477/477 (100.0%) | 569/569 (100.0%) | 3777/3777 (100.0%) | 356/356 (100.0%) |
| core `/graphql` | 520/534 (97.4%) | 1262/1262 (100.0%) | 13903/14949 (93.0%) | 520/520 (100.0%) |

REST surface: 59 non-templated routes parsed from the pinned upstream controllers, 39 routes the port registers, 91 paths probed with GET on both sides. Templated upstream paths (`:id`, `*`) are skipped: a GET probe would have to invent identifiers.

Error battery: 40 cases executed across both planes, 4 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 73 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on TaskTargetGroupByConnection (14 distinct) | declared by the port | `rust/crates/server/src/query/entry/schema.rs:254` | 70 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:464` | 25 | data-derived |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:369` | 25 | data-derived |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /app/billing/charge () (12 distinct) | `rust/crates/server/src/routes/mod.rs:24` | 12 |  |
| core/Mutation | op-missing | root-op-missing | reference declares Probe (2 distinct) | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 11 | data-derived |
| core/dto | dto-field-extra | dto-field-extra | no such field on TaskTarget (7 distinct) | declared by the port | `rust/crates/server/src/metadata/api/selection.rs:5958` | 7 |  |
| core/dto | dto-field-missing | object-field | reference declares Probe | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:254` | 5 | data-derived |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 5 | data-derived |
| core/dto | dto-field-type | enum-flattened-to-string | TaskStatusEnum (4 distinct) | String | `rust/crates/server/src/metadata/api/selection.rs:1212` | 4 |  |
| metadata/error | error-code | error-code | BAD_USER_INPUT (2 distinct) | null | `rust/crates/server/src/metadata/api/errors.rs:9` | 2 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | ["code", "http", "userFriendlyMessage"] (2 distinct) | [] | `rust/crates/server/src/metadata/api/errors.rs:136` | 2 |  |
| metadata/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:136` | 2 |  |
| metadata/error | error-message | error-message | Variable "$n" of non-null type "Int!" must not be null. (2 d |  | `rust/crates/server/src/metadata/api/errors.rs:136` | 2 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3533` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/metadata/api/selection.rs:4260` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/metadata/api/selection.rs:4289` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:250` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/metadata/api/selection.rs:4205` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| core/Query | op-missing | root-op-missing | reference declares Probe | not served | `rust/crates/server/src/metadata/api/handlers.rs:5401` | 1 | data-derived |
| core/Query | op-missing | root-op-missing | reference declares ProbeConnection | not served | `rust/crates/server/src/metadata/api/handlers.rs:5402` | 1 | data-derived |
| core/Query | op-missing | root-op-missing | reference declares [ProbeGroupByConnection!] | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 1 | data-derived |
| core/dto | dto-field-type | enum-flattened-to-string | MessageParticipantRoleEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:25` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AttachmentFileCategoryEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:3120` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CalendarEventParticipantResponseStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:4825` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | BlocklistScopeEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:443` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberDateFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2056` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberNumberFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2058` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberTimeFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2057` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CallRecordingRecordingRequestStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:5432` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | OpportunityStageEnum! | String | `rust/crates/server/src/metadata/api/service.rs:5560` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageChannelMessageAssociationDirectionEnum! | String | `rust/crates/server/src/metadata/api/selection.rs:871` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AgentChatThreadConversationTypeEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:131` | 1 |  |
| core/error | error-code | error-code | null | BAD_USER_INPUT | `rust/crates/server/src/metadata/api/errors.rs:11` | 1 |  |
| core/error | error-extensionKeys | error-extensionKeys | [] | ["code", "subCode", "userFriendlyMessage"] | `rust/crates/server/src/metadata/api/errors.rs:136` | 1 |  |
| core/error | error-message | error-message |  | Column "bogusZzz" does not exist on "person" | `rust/crates/server/src/metadata/api/selection.rs:13283` | 1 |  |
| core/error | error-message | error-message | Cannot query field "findManyPeople" on type "Query". | Variable "$undeclaredN" is not defined. | `rust/crates/server/src/metadata/api/errors.rs:136` | 1 |  |
| core/error | error-subCode | error-subCode | null | UNKNOWN_COLUMN | `rust/crates/server/src/metadata/api/errors.rs:136` | 1 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | null | An error occurred. | `rust/crates/server/src/metadata/api/errors.rs:60` | 1 |  |
| metadata/dto | union-absent | union-absent | reference declares UNION with possibleTypes PathCommandMenuI | no TYPE_REGISTRY entry, so a selection under the union canno | `rust/crates/server/src/metadata/api/selection.rs:34` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes PageLayoutWidget | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:695` | 1 | the union types whose selections are still unvalidated |
| metadata/dto | union-unvalidated | union-unvalidated | reference declares UNION with possibleTypes AggregateChartCo | TYPE_REGISTRY declares no members at all, so a selection und | `rust/crates/server/src/metadata/api/selection.rs:882` | 1 | the union types whose selections are still unvalidated |
| metadata/error | error-http | error-http | 400 | 200 | `rust/crates/server/src/metadata/api/selection.rs:12514` | 1 |  |
| metadata/error | error-httpExtension | error-httpExtension | {"status": 400} | null | `rust/crates/server/src/query/entry/graphql.rs:183` | 1 |  |
| metadata/error | error-userFriendlyMessage | error-userFriendlyMessage | An error occurred. | null | `rust/crates/server/src/metadata/api/errors.rs:60` | 1 |  |
| port/metadata | introspection | introspection | __schema + __type available to an authenticated caller | __schema and __type rejected as unknown root fields | `rust/crates/server/src/metadata/api/selection.rs:12239` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /apps/connections/list () | `rust/crates/server/src/standard_objects/definitions.rs:8079` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/api-keys (post) | `rust/crates/server/src/auth/routes.rs:29` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/api-keys/revoke (post) | `rust/crates/server/src/auth/routes.rs:31` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/api-keys/token (post) | `rust/crates/server/src/auth/routes.rs:30` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/check-user (post) | `rust/crates/server/src/auth/routes.rs:21` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/impersonate (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1577` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/impersonation/tokens (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1578` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/login-token (post) | `rust/crates/server/src/auth/routes.rs:23` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:27` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/otp/backup-codes (post) | `rust/crates/server/src/auth/two_factor.rs:1954` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/otp/backup-codes/status (get) | `rust/crates/server/src/auth/two_factor.rs:1955` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/otp/method/delete (post) | `rust/crates/server/src/auth/two_factor.rs:1956` | 1 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /auth/otp/provision (post) | `rust/crates/server/src/auth/two_factor.rs:1949` | 1 |  |
| (remaining groups) | mixed | mixed | 19 further single-row divergences listed per row in the artifact | | | 19 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (43 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

