## API surface divergence (measured 2026-12-02, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **5883** (5791 API divergences, 92 data-derived), collapsed into **299 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-02.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | DTO fields | DTO types |
| --- | --- | --- | --- | --- |
| `/metadata` | 127/477 (26.6%) | 79/133 (59.4%) | 1073/1073 (100.0%) | 60/60 (100.0%) |
| core `/graphql` | 372/534 (69.7%) | 374/1077 (34.7%) | 7394/12101 (61.1%) | 372/372 (100.0%) |

REST surface: 59 non-templated routes parsed from the pinned upstream controllers, 39 routes the port registers, 91 paths probed with GET on both sides. Templated upstream paths (`:id`, `*`) are skipped: a GET probe would have to invent identifiers.

Error battery: 40 cases executed across both planes, 23 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (3 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 2970 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:358` | 895 |  |
| core/Mutation | arg-missing | argument-arg-missing | declared [ShareWithInput!] (3 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:388` | 296 |  |
| core/Query | arg-missing | argument-arg-missing | declared AgentChatThreadFilterInput! (50 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:385` | 296 |  |
| metadata/Mutation | op-missing | root-op-missing | reference declares activateSkill: Skill! (50 distinct) | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 216 |  |
| metadata/Query | op-missing | root-op-missing | reference declares agentChatChannelRoles: [AgentChatChannelR | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 113 |  |
| core/Mutation | arg-missing | argument-arg-missing | declared AgentChatThreadCreateInput! (50 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:427` | 111 |  |
| core/Mutation | op-missing | root-op-missing | reference declares Probe (20 distinct) | not served | `rust/crates/server/src/query/entry/schema.rs:228` | 83 |  |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID! (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:266` | 78 |  |
| core/Mutation | op-missing | root-op-missing | reference declares [AgentChatThreadParticipant!] (19 distinc | not served | `rust/crates/server/src/query/entry/schema.rs:228` | 76 | data-derived |
| core/Query | arg-type | argument-arg-type | [AgentChatThreadParticipantOrderByWithGroupByInput] (37 dist | [AgentChatThreadParticipantOrderByWithGroupByInput!] (37 dis | `rust/crates/server/src/query/entry/graphql.rs:1074` | 37 |  |
| core/Query | arg-type | argument-arg-type | [AgentChatThreadParticipantOrderByInput] (37 distinct) | [AgentChatThreadParticipantOrderByInput!] (37 distinct) | `rust/crates/server/src/query/entry/graphql.rs:1217` | 37 |  |
| core/dto | dto-field-type | field-type-diff | UUID! | ID! | `rust/crates/server/src/query/entry/schema.rs:296` | 37 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on AgentTurnGroupByConnection (2 distinct) | declared by the port | `rust/crates/server/src/query/entry/schema.rs:228` | 32 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Actor! | String | `rust/crates/server/src/metadata/names.rs:784` | 29 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Position! | Float | `rust/crates/server/src/metadata/api/collections.rs:1134` | 28 |  |
| core/dto | dto-field-type | field-type-diff | TSVector | String | `rust/crates/server/src/metadata/api/service.rs:5109` | 28 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Actor! | String | `rust/crates/server/src/query/entry/schema.rs:468` | 28 |  |
| core/dto | dto-field-missing | connection-other-field | reference declares Int | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:318` | 22 |  |
| metadata/Mutation | op-missing | root-op-missing | reference declares assignAgentChatThread: Boolean! (13 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 13 | data-derived |
| core/error | error-message | error-message | Token invalid. (6 distinct) | Invalid token (7 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 12 |  |
| rest | route-extra | rest-route-extra | http 404 on the reference, no upstream controller | port registers /app/billing/charge () (12 distinct) | `rust/crates/server/src/routes/mod.rs:24` | 12 |  |
| core/dto | dto-field-type | relation-emitted-as-list | TimelineActivityConnection | [TimelineActivityConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6728` | 10 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateCommandMenuItemInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:224` | 10 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateRoleInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:237` | 10 |  |
| core/error | error-code | error-code | GRAPHQL_VALIDATION_FAILED (2 distinct) | BAD_USER_INPUT | `rust/crates/server/src/metadata/api/errors.rs:11` | 9 |  |
| core/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 9 |  |
| core/dto | dto-field-type | relation-emitted-as-list | AttachmentConnection | [AttachmentConnection!] | `rust/crates/server/src/query/entry/graphql.rs:5627` | 8 |  |
| metadata/error | error-message | error-message | Token invalid. (7 distinct) | Invalid token (4 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 8 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on CalendarEventTarget (7 distinct) | declared by the port | `rust/crates/server/src/metadata/api/service.rs:3741` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Company | String | `rust/crates/server/src/standard_objects/definitions.rs:1288` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Opportunity | String | `rust/crates/server/src/standard_objects/definitions.rs:1310` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Person | String | `rust/crates/server/src/query/repository/table_shape.rs:482` | 7 |  |
| core/dto | dto-field-missing | object-field | reference declares Probe | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:228` | 5 |  |
| core/error | error-subCode | error-subCode | UNAUTHENTICATED (3 distinct) | INVALID_JWT_TOKEN_TYPE (3 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 5 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | You must be authenticated to perform this action. (3 distinc | An error occurred. (2 distinct) | `rust/crates/server/src/metadata/api/menus.rs:310` | 5 |  |
| metadata/Subscription | op-missing | root-op-missing | reference declares eventLogsLive: [EventLogRecord!] (5 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 5 |  |
| core/dto | dto-field-type | relation-emitted-as-list | CalendarEventTargetConnection | [CalendarEventTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:4503` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageThreadTargetConnection | [MessageThreadTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6618` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | NoteTargetConnection | [NoteTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6640` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | TaskTargetConnection | [TaskTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6706` | 4 |  |
| core/dto | dto-field-type | enum-flattened-to-string | TaskStatusEnum (4 distinct) | String | `rust/crates/server/src/metadata/api/selection.rs:1225` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageConnection (2 distinct) | [MessageConnection!] (2 distinct) | `rust/crates/server/src/query/entry/graphql.rs:4688` | 4 |  |
| core/error | error-extensionKeys | error-extensionKeys | [] (2 distinct) | ["code", "subCode", "userFriendlyMessage"] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageParticipantConnection | [MessageParticipantConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:7456` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | AgentChatThreadTargetConnection | [AgentChatThreadTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6552` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | CalendarEventParticipantConnection | [CalendarEventParticipantConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:4481` | 3 |  |
| core/dto | dto-field-type | field-type-diff | UUID | ID! | `rust/crates/server/src/metadata/api/menus.rs:123` | 3 |  |
| metadata/Query | op-missing | root-op-missing | reference declares callRecordingIdForCalendarEvent: UUID (3  | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 3 | data-derived |
| metadata/error | error-code | error-code | BAD_USER_INPUT (2 distinct) | null | `rust/crates/server/src/metadata/api/errors.rs:9` | 3 |  |
| metadata/error | error-extensionKeys | error-extensionKeys | ["code", "http", "userFriendlyMessage"] (2 distinct) | [] | `rust/crates/server/src/metadata/api/errors.rs:116` | 3 |  |
| metadata/error | error-hasData | error-hasData | false | true | `rust/crates/server/src/metadata/api/errors.rs:116` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageChannelMessageAssociationConnection | [MessageChannelMessageAssociationConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:7434` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Links | String | `rust/crates/server/src/metadata/names.rs:768` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | FullName (2 distinct) | String | `rust/crates/server/src/metadata/api/chart_data.rs:701` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | RichText | String | `rust/crates/server/src/metadata/names.rs:780` | 2 |  |
| core/dto | dto-field-type | field-type-diff | UUID | ID! | `rust/crates/server/src/standard_objects/definitions.rs:8057` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Dashboard | String | `rust/crates/server/src/standard_objects/definitions.rs:3362` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Note | String | `rust/crates/server/src/standard_objects/definitions.rs:3274` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Task | String | `rust/crates/server/src/standard_objects/definitions.rs:3252` | 2 |  |
| (remaining groups) | mixed | mixed | 254 further single-row divergences listed per row in the artifact | | | 254 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (8 rows): `calendarStartDay`, `colorScheme`, `dateFormat`, `numberFormat`, `openRecordIn`, `timeFormat`, `timeZone`, `uiScale` are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `rust/crates/server/src/metadata/api/handlers.rs:1979-1988`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (6 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers BAD_USER_INPUT where the reference answers GRAPHQL_VALIDATION_FAILED, and returns a payload where the reference returns none.
- **port-only REST routes** (43 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

