## API surface divergence (measured 2026-12-03-args, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **452** (378 API divergences, 74 data-derived), collapsed into **189 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-03-args.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | DTO fields | DTO types |
| --- | --- | --- | --- | --- |
| `/metadata` | 472/477 (99.0%) | 560/560 (100.0%) | 3756/3756 (100.0%) | 351/351 (100.0%) |
| core `/graphql` | 520/534 (97.4%) | 1262/1262 (100.0%) | 13903/14949 (93.0%) | 520/520 (100.0%) |

REST surface: 59 non-templated routes parsed from the pinned upstream controllers, 39 routes the port registers, 91 paths probed with GET on both sides. Templated upstream paths (`:id`, `*`) are skipped: a GET probe would have to invent identifiers.

Error battery: 40 cases executed across both planes, 8 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID! (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 73 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on MessageThreadTargetConnection (14 distinct) | declared by the port | `rust/crates/server/src/query/entry/schema.rs:254` | 70 |  |
| rest | route-missing | rest-route-missing | http 200 on the reference (upstream controller) (17 distinct | no .route() registers this path (probed http 404 on the port | `rust/crates/server/src/routes/mod.rs:24` | 29 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:464` | 25 | data-derived |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:369` | 25 | data-derived |
| core/Mutation | op-missing | root-op-missing | reference declares Probe (2 distinct) | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 11 | data-derived |
| core/dto | dto-field-extra | dto-field-extra | no such field on AgentChatThreadTarget (7 distinct) | declared by the port | `rust/crates/server/src/metadata/api/selection.rs:5958` | 7 |  |
| core/dto | dto-field-missing | object-field | reference declares Probe | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:254` | 5 | data-derived |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 5 | data-derived |
| core/error | error-message | error-message | Missing required argument: "id" (UUID) (4 distinct) | id is required (4 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 5 |  |
| core/dto | dto-field-type | enum-flattened-to-string | TaskStatusEnum (4 distinct) | String | `rust/crates/server/src/metadata/api/selection.rs:1212` | 4 |  |
| core/error | error-extensionKeys | error-extensionKeys | [] (2 distinct) | ["code", "subCode", "userFriendlyMessage"] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 4 |  |
| core/error | error-subCode | error-subCode | null (2 distinct) | UNKNOWN_COLUMN (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 4 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | null (2 distinct) | An error occurred. (2 distinct) | `rust/crates/server/src/metadata/api/menus.rs:310` | 4 |  |
| metadata/Subscription | op-missing | root-op-missing | reference declares eventLogsLive: [EventLogRecord!] (3 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:255` | 3 |  |
| metadata/error | error-code | error-code | BAD_USER_INPUT (2 distinct) | null | `rust/crates/server/src/metadata/api/errors.rs:9` | 2 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | ["code", "http", "userFriendlyMessage"] (2 distinct) | [] | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| metadata/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| metadata/error | error-message | error-message | Variable "$n" of non-null type "Int!" must not be null. (2 d |  | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3515` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/metadata/api/selection.rs:4260` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/metadata/api/selection.rs:4289` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:250` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/metadata/api/selection.rs:4205` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| core/Query | op-missing | root-op-missing | reference declares Probe | not served | `rust/crates/server/src/metadata/api/handlers.rs:5401` | 1 | data-derived |
| core/Query | op-missing | root-op-missing | reference declares ProbeConnection | not served | `rust/crates/server/src/metadata/api/handlers.rs:5402` | 1 | data-derived |
| core/Query | op-missing | root-op-missing | reference declares [ProbeGroupByConnection!] | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 1 | data-derived |
| core/dto | dto-field-type | enum-flattened-to-string | CalendarEventParticipantResponseStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:4825` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | OpportunityStageEnum! | String | `rust/crates/server/src/metadata/api/service.rs:5560` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageParticipantRoleEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:25` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageChannelMessageAssociationDirectionEnum! | String | `rust/crates/server/src/metadata/api/selection.rs:871` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AgentChatThreadConversationTypeEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:131` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | BlocklistScopeEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:443` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AttachmentFileCategoryEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:3120` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberDateFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2056` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberNumberFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2058` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberTimeFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2057` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CallRecordingRecordingRequestStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:5432` | 1 |  |
| core/error | error-code | error-code | null | BAD_USER_INPUT | `rust/crates/server/src/metadata/api/errors.rs:11` | 1 |  |
| core/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 1 |  |
| core/error | error-message | error-message |  | Column "bogusZzz" does not exist on "person" | `rust/crates/server/src/metadata/api/selection.rs:13283` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers addQueryToEventStream under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5322` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createCommandMenuItem under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7450` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createManyNavigationMenuItems under Mutati | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7479` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createManyViewFieldGroups under Mutation o | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7706` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createManyViewFields under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5331` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createManyViewGroups under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7652` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createNavigationMenuItem under Mutation on | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7470` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createOneField under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5340` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createOneIndex under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5349` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createOneObject under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5358` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createOneRole under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7511` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createPageLayout under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5223` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createPageLayoutTab under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5232` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createPageLayoutWidget under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5241` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createValidationRule under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5367` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createView under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5376` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createViewField under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:5380` | 1 |  |
| metadata/Mutation | op-placement | root-op-placement | reference answers createViewFieldGroup under Mutation only | port also answers it under Query | `rust/crates/server/src/metadata/api/selection.rs:7697` | 1 |  |
| (remaining groups) | mixed | mixed | 129 further single-row divergences listed per row in the artifact | | | 129 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (29 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

