## API surface divergence (measured 2026-12-02, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **5854** (5762 API divergences, 92 data-derived), collapsed into **281 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-02.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | DTO fields | DTO types |
| --- | --- | --- | --- | --- |
| `/metadata` | 127/477 (26.6%) | 79/133 (59.4%) | 1073/1073 (100.0%) | 60/60 (100.0%) |
| core `/graphql` | 372/534 (69.7%) | 374/1077 (34.7%) | 7394/12101 (61.1%) | 372/372 (100.0%) |

REST surface: 59 non-templated routes parsed from the pinned upstream controllers, 39 routes the port registers, 91 paths probed with GET on both sides. Templated upstream paths (`:id`, `*`) are skipped: a GET probe would have to invent identifiers.

Error battery: 40 cases executed across both planes, 10 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (3 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:317` | 2970 |  |
| core/dto | dto-field-missing | connection-aggregate-family | reference declares Int (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:366` | 895 |  |
| core/Mutation | arg-missing | argument-arg-missing | declared [ShareWithInput!] (3 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:398` | 296 |  |
| core/Query | arg-missing | argument-arg-missing | declared AgentChatThreadFilterInput! (50 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:395` | 296 |  |
| metadata/Mutation | op-missing | root-op-missing | reference declares activateSkill: Skill! (50 distinct) | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 216 |  |
| metadata/Query | op-missing | root-op-missing | reference declares agentChatChannelRoles: [AgentChatChannelR | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 113 |  |
| core/Mutation | arg-missing | argument-arg-missing | declared AgentChatThreadCreateInput! (50 distinct) | not accepted | `rust/crates/server/src/query/entry/schema.rs:437` | 111 |  |
| core/Mutation | op-missing | root-op-missing | reference declares Probe (20 distinct) | not served | `rust/crates/server/src/query/entry/schema.rs:228` | 83 |  |
| core/dto | dto-field-missing | object-fk-id-scalar | reference declares ID (2 distinct) | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:266` | 78 |  |
| core/Mutation | op-missing | root-op-missing | reference declares [AgentChatThreadParticipant!] (19 distinc | not served | `rust/crates/server/src/query/entry/schema.rs:228` | 76 | data-derived |
| core/Query | arg-type | argument-arg-type | [AgentChatThreadParticipantOrderByWithGroupByInput] (37 dist | [AgentChatThreadParticipantOrderByWithGroupByInput!] (37 dis | `rust/crates/server/src/metadata/api/selection.rs:1392` | 37 |  |
| core/Query | arg-type | argument-arg-type | [AgentChatThreadParticipantOrderByInput] (37 distinct) | [AgentChatThreadParticipantOrderByInput!] (37 distinct) | `rust/crates/server/src/query/entry/graphql.rs:1272` | 37 |  |
| core/dto | dto-field-type | field-type-diff | UUID! | ID! | `rust/crates/server/src/query/entry/schema.rs:296` | 37 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on AgentTurnGroupByConnection (2 distinct) | declared by the port | `rust/crates/server/src/query/entry/schema.rs:228` | 32 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Actor! | String | `rust/crates/server/src/metadata/names.rs:784` | 29 |  |
| rest | route-missing | rest-route-missing | http 200 on the reference (upstream controller) (17 distinct | no .route() registers this path (probed http 404 on the port | `rust/crates/server/src/routes/mod.rs:24` | 29 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Position! | Float | `rust/crates/server/src/metadata/api/collections.rs:1134` | 28 |  |
| core/dto | dto-field-type | field-type-diff | TSVector | String | `rust/crates/server/src/metadata/api/service.rs:5113` | 28 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Actor! | String | `rust/crates/server/src/query/entry/schema.rs:463` | 28 |  |
| core/dto | dto-field-missing | connection-other-field | reference declares Int | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:317` | 22 |  |
| metadata/Mutation | op-missing | root-op-missing | reference declares assignAgentChatThread: Boolean! (13 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 13 | data-derived |
| core/dto | dto-field-type | relation-emitted-as-list | TimelineActivityConnection | [TimelineActivityConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6728` | 10 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateCommandMenuItemInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:224` | 10 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared CreateRoleInput! (8 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:237` | 10 |  |
| core/dto | dto-field-type | relation-emitted-as-list | AttachmentConnection | [AttachmentConnection!] | `rust/crates/server/src/query/entry/graphql.rs:5705` | 8 |  |
| core/dto | dto-field-extra | dto-field-extra | no such field on TimelineActivity (7 distinct) | declared by the port | `rust/crates/server/src/metadata/api/service.rs:3745` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Company | String | `rust/crates/server/src/standard_objects/definitions.rs:1288` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Opportunity | String | `rust/crates/server/src/standard_objects/definitions.rs:1310` | 7 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Person | String | `rust/crates/server/src/query/repository/table_shape.rs:482` | 7 |  |
| core/error | error-message | error-message | Cannot query field "findManyPeople" on type "Query". (4 dist | Token has expired. (5 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 6 |  |
| core/dto | dto-field-missing | object-field | reference declares Probe | absent from the port type | `rust/crates/server/src/query/entry/schema.rs:228` | 5 |  |
| core/error | error-extensionKeys | error-extensionKeys | ["code"] (3 distinct) | ["code", "subCode", "userFriendlyMessage"] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 5 |  |
| core/error | error-subCode | error-subCode | null (2 distinct) | UNAUTHENTICATED (3 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 5 |  |
| core/error | error-userFriendlyMessage | error-userFriendlyMessage | null (2 distinct) | You must be authenticated to perform this action. (3 distinc | `rust/crates/server/src/metadata/api/menus.rs:310` | 5 |  |
| metadata/Subscription | op-missing | root-op-missing | reference declares eventLogsLive: [EventLogRecord!] (5 disti | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 5 |  |
| core/dto | dto-field-type | relation-emitted-as-list | AgentMessageConnection (2 distinct) | [AgentMessageConnection!] (2 distinct) | `rust/crates/server/src/query/entry/graphql.rs:4767` | 4 |  |
| core/dto | dto-field-type | enum-flattened-to-string | WorkflowRunStatusEnum! (4 distinct) | String | `rust/crates/server/src/metadata/api/selection.rs:1212` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | CalendarEventTargetConnection | [CalendarEventTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:4503` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageThreadTargetConnection | [MessageThreadTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6618` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | NoteTargetConnection | [NoteTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6640` | 4 |  |
| core/dto | dto-field-type | relation-emitted-as-list | TaskTargetConnection | [TaskTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6706` | 4 |  |
| core/dto | dto-field-type | field-type-diff | UUID | ID! | `rust/crates/server/src/metadata/api/menus.rs:123` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | AgentChatThreadTargetConnection | [AgentChatThreadTargetConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:6552` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | CalendarEventParticipantConnection | [CalendarEventParticipantConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:4481` | 3 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageParticipantConnection | [MessageParticipantConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:7456` | 3 |  |
| metadata/Query | op-missing | root-op-missing | reference declares callRecordingIdForCalendarEvent: UUID (3  | no counterpart served on /metadata | `rust/crates/server/src/metadata/api/handlers.rs:253` | 3 | data-derived |
| metadata/error | error-extensionKeys | error-extensionKeys | [] (3 distinct) | ["code", "subCode", "userFriendlyMessage"] (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 3 |  |
| metadata/error | error-hasData | error-hasData | true (2 distinct) | false (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 3 |  |
| metadata/error | error-message | error-message |  (3 distinct) | Token has expired. (2 distinct) | `rust/crates/server/src/metadata/api/errors.rs:116` | 3 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Dashboard | String | `rust/crates/server/src/standard_objects/definitions.rs:3362` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Note | String | `rust/crates/server/src/standard_objects/definitions.rs:3274` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Task | String | `rust/crates/server/src/standard_objects/definitions.rs:3252` | 2 |  |
| core/dto | dto-field-type | field-type-diff | UUID | ID! | `rust/crates/server/src/standard_objects/definitions.rs:8057` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | Links | String | `rust/crates/server/src/metadata/names.rs:768` | 2 |  |
| core/dto | dto-field-type | relation-emitted-as-list | MessageChannelMessageAssociationConnection | [MessageChannelMessageAssociationConnection!] | `rust/crates/server/src/standard_objects/definitions.rs:7434` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | FullName (2 distinct) | String | `rust/crates/server/src/metadata/api/chart_data.rs:701` | 2 |  |
| core/dto | dto-field-type | rich-type-flattened-to-scalar | RichText | String | `rust/crates/server/src/metadata/names.rs:780` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared String! | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:158` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewFieldGroupInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:188` | 2 |  |
| metadata/Mutation | arg-missing | argument-arg-missing | declared DeleteViewFilterInput! (2 distinct) | not accepted by the port | `rust/crates/server/src/metadata/api/handlers.rs:167` | 2 |  |
| (remaining groups) | mixed | mixed | 233 further single-row divergences listed per row in the artifact | | | 233 | |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (29 rows): `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no upstream controller, registered at `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.
- **unvalidated unions** (3 rows): `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and `WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with an empty member list, and `CommandMenuItemPayload` is absent from `rust/crates/server/src` entirely. Live probes confirm the effect: under `getPageLayoutWidget { position { ... on Nope { x } } }` the reference rejects the unknown type condition while the port reports a field error against the union itself, i.e. it never resolves a member type.

