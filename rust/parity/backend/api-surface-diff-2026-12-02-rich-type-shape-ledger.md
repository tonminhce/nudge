## API surface divergence (measured 2026-12-02-rich-type-shape, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **803** (787 API divergences, 16 data-derived), collapsed into **166 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-02-rich-type-shape.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | DTO fields | DTO types |
| --- | --- | --- | --- | --- |
| `/metadata` | 128/477 (26.8%) | 79/133 (59.4%) | 1136/1136 (100.0%) | 61/61 (100.0%) |
| core `/graphql` | 520/534 (97.4%) | 1262/1262 (100.0%) | 13903/14949 (93.0%) | 520/520 (100.0%) |

REST surface: 59 non-templated routes parsed from the pinned upstream controllers, 39 routes the port registers, 91 paths probed with GET on both sides. Templated upstream paths (`:id`, `*`) are skipped: a GET probe would have to invent identifiers.

Error battery: 40 cases executed across both planes, 8 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| metadata/Mutation | op-missing | root-op-missing | reference declares activateSkill: Skill! (50 distinct) | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:254` | 216 |  |
| metadata/Query | op-missing | root-op-missing | reference declares agentChatChannelRoles: [AgentChatChannelR | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:254` | 112 |  |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 78 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on AgentChatThreadTargetConnection (14 distinc | declared by the port | `rust/crates/server/src/query/entry/schema.rs:254` | 70 |  |
| rest | route-missing | rest-route-missing | http 200 on the reference (upstream controller) (17 distinct | no .route() registers this path (probed http 404 on the port | `rust/crates/server/src/routes/mod.rs:24` | 29 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:369` | 25 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:464` | 25 |  |
| metadata/Mutation | op-missing | root-op-missing | reference declares assignAgentChatThread: Boolean! (13 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:254` | 13 | data-derived |
| core/Mutation | op-missing | root-op-missing | reference declares Probe (2 distinct) | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 11 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateCommandMenuItemInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:224` | 10 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateRoleInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:237` | 10 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on TaskTarget (7 distinct) | declared by the port | `rust/crates/server/src/metadata/api/service.rs:3745` | 7 |  |
| core/dto | dto-field-missing | object-field | reference declares Probe | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:254` | 5 |  |
| core/error | error-message | error-message | Missing required argument: "id" (UUID) (4 distinct) | id is required (4 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 5 |  |
| metadata/Subscription | op-missing | root-op-missing | reference declares eventLogsLive: [EventLogRecord!] (5 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:254` | 5 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageCampaignStatusEnum! (4 distinct) | String | `rust/crates/server/src/metadata/api/selection.rs:1212` | 4 |  |
| core/error | error-extensionKeys | error-extensionKeys | [] (2 distinct) | ["code", "subCode", "userFriendlyMessage"] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 4 |  |
| core/error | error-subCode | error-subCode | null (2 distinct) | UNKNOWN_COLUMN (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 4 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | null (2 distinct) | An error occurred. (2 distinct) | `rust/crates/server/src/metadata/api/menus.rs:310` | 4 |  |
| metadata/Query | op-missing | root-op-missing | reference declares callRecordingIdForCalendarEvent: UUID (3  | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:254` | 3 | data-derived |
| metadata/Mutation | arg-missing | argument-arg-missing | declared String! | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:158` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewFieldGroupInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:188` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewFilterInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:167` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared String! | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:172` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewGroupInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:180` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewSortInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:192` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared String! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:171` | 2 |  |
| metadata/Mutation | op-extra | root-op-extra | no reference counterpart | port serves validationRules:  (2 distinct) | `rust/crates/server/src/metadata/api/handlers.rs:134` | 2 |  |
| metadata/Query | arg-default | argument-arg-default | defaultValue={} (2 distinct) | no default declared | `rust/crates/server/src/metadata/api/selection.rs:2866` | 2 |  |
| metadata/Query | arg-missing | argument-arg-missing | declared UUID! | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:224` | 2 |  |
| metadata/Query | arg-missing | argument-arg-missing | declared FieldFilter! default={} (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:141` | 2 |  |
| metadata/Query | arg-missing | argument-arg-missing | declared UUID! | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:134` | 2 |  |
| metadata/Query | arg-required | argument-arg-required | required=True | required=False | `rust/crates/server/src/metadata/api/selection.rs:2866` | 2 |  |
| metadata/error | error-code | error-code | BAD_USER_INPUT (2 distinct) | null | `rust/crates/server/src/metadata/api/errors.rs:9` | 2 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | ["code", "http", "userFriendlyMessage"] (2 distinct) | [] | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| metadata/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| metadata/error | error-message | error-message | Variable "$n" of non-null type "Int!" must not be null. (2 d |  | `rust/crates/server/src/metadata/api/errors.rs:116` | 2 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3515` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/query/entry/graphql.rs:3511` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/query/entry/graphql.rs:3491` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:250` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/query/entry/graphql.rs:3488` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| core/Query | op-missing | root-op-missing | reference declares Probe | not served | `rust/crates/server/src/metadata/api/handlers.rs:5260` | 1 |  |
| core/Query | op-missing | root-op-missing | reference declares ProbeConnection | not served | `rust/crates/server/src/metadata/api/handlers.rs:5261` | 1 |  |
| core/Query | op-missing | root-op-missing | reference declares [ProbeGroupByConnection!] | not served | `rust/crates/server/src/query/entry/schema.rs:254` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | OpportunityStageEnum! | String | `rust/crates/server/src/metadata/api/service.rs:5560` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CallRecordingRecordingRequestStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:5432` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageParticipantRoleEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:25` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | MessageChannelMessageAssociationDirectionEnum! | String | `rust/crates/server/src/metadata/api/selection.rs:871` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberDateFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2027` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberNumberFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2029` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkspaceMemberTimeFormatEnum! | String | `rust/crates/server/src/metadata/api/handlers.rs:2028` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AttachmentFileCategoryEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:3120` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | AgentChatThreadConversationTypeEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:131` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | CalendarEventParticipantResponseStatusEnum! | String | `rust/crates/server/src/standard_objects/definitions.rs:4825` | 1 |  |
| core/dto | dto-field-type | enum-flattened-to-string | BlocklistScopeEnum! | String | `rust/crates/server/src/metadata/api/collections.rs:443` | 1 |  |
| core/error | error-code | error-code | null | BAD_USER_INPUT | `rust/crates/server/src/metadata/api/errors.rs:11` | 1 |  |
| core/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 1 |  |
| core/error | error-message | error-message |  | Column "bogusZzz" does not exist on "person" | `rust/crates/server/src/metadata/api/selection.rs:5846` | 1 |  |
| (remaining groups) | mixed | mixed | 106 further single-row divergences listed per row in the artifact | | | 106 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (29 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

