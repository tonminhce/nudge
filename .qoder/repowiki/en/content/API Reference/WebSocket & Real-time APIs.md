# WebSocket & Real-time APIs

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [main.rs](file://rust/crates/server/src/main.rs)
- [auth/middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [auth/routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [events.rs](file://rust/crates/server/src/events.rs)
- [events/registry.rs](file://rust/crates/server/src/events/registry.rs)
- [events/constants.rs](file://rust/crates/server/src/events/constants.rs)
- [events/gate.rs](file://rust/crates/server/src/events/gate.rs)
- [events/payload.rs](file://rust/crates/server/src/events/payload.rs)
- [events/record.rs](file://rust/crates/server/src/events/record.rs)
- [metadata/api.rs](file://rust/crates/server/src/metadata/api.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [sse.rs](file://rust/crates/front-core/src/sse.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Conclusion](#conclusion)

## Introduction
This document describes Nudge’s real-time communication interfaces. The implementation uses Server-Sent Events over a long-lived HTTP/SSE connection and does not use WebSockets for live updates. Clients authenticate the connection using Bearer tokens or session cookies, open an SSE subscription to the metadata endpoint, register query subscriptions to monitor specific workspaces, objects, filters, or records, receive record changes, metadata updates, and queue job events, and maintain heartbeat-driven liveness while managing lifecycle and reconnection.

The project is a Rust-based CRM server with Postgres and optional Redis backends, exposing GraphQL and REST surfaces, including live record streaming through an `onEventSubscription` field implemented as SSE.

**Section sources**
- [README.md:11-119](file://README.md#L11-L119)
- [main.rs:25-78](file://rust/crates/server/src/main.rs#L25-L78)

## Project Structure
Real-time event handling is primarily organized under the server’s `events` module, with authentication handled by the auth layer, the SSE subscription exposed via the metadata API, and browser-side integration provided by the front-end core client.

```mermaid
graph TB
  Browser["Browser or server-side client"] --> MetadataAPI["Metadata API<br/>GraphQL SSE subscriber"]
  Browser --> RecordAPIs["Other API endpoints"]
  MetadataAPI --> Registry["EventStreamRegistry"]
  MetadataAPI --> Payload["Event payload builders"]
  Registry --> Constants["Stream constants"]
  Registry --> Gate["Broadcast gate and ACL"]
  Mutations["Record mutation paths"] --> Registry
  Registry --> Payload
  AuthMW["Auth middleware"] --> MetadataAPI
  Client["Front-core client"] -->|Bearer or session cookie| Browser
```

**Diagram sources**
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:132-416](file://rust/crates/server/src/events/registry.rs#L132-L416)
- [events/payload.rs:79-176](file://rust/crates/server/src/events/payload.rs#L79-L176)
- [events/constants.rs:1-23](file://rust/crates/server/src/events/constants.rs#L1-L23)
- [events/gate.rs:18-76](file://rust/crates/server/src/events/gate.rs#L18-L76)
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)
- [client.rs:147-192](file://rust/crates/front-core/src/client.rs#L147-L192)
- [sse.rs:264-375](file://rust/crates/front-core/src/sse.rs#L264-L375)

**Section sources**
- [events.rs:1-13](file://rust/crates/server/src/events.rs#L1-L13)
- [main.rs:25-78](file://rust/crates/server/src/main.rs#L25-L78)

## Core Components
- **Authentication context:** Extracted from either a validated Bearer token or a server-side session cookie. It carries user identifiers, workspace scope, application identity, and provider information.
- **Event stream registry:** A server-side state machine that stores registered SSE streams, validates principal identity, matches mutations against registered queries, broadcasts payloads, enforces TTL, and sends periodic heartbeats.
- **SSE subscription endpoint:** Exposed through the metadata GraphQL endpoint. It subscribes to `onEventSubscription`, streams an initial ready frame, then forwards batched record, metadata, and queue job events.
- **Payload builders:** Convert internal domain events into JSON frames suitable for SSE consumption.
- **Record change gate:** Controls which metadata broadcast events are allowed based on entity name, required permission flags, and recipient scoping.
- **Client SSE integration:** A Rust library used both by the WASM browser client and test logic that opens an SSE request, decodes SSE frames, dispatches typed events, and registers/unregisters record-change subscriptions.

**Section sources**
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)
- [events/registry.rs:132-416](file://rust/crates/server/src/events/registry.rs#L132-L416)
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/payload.rs:79-176](file://rust/crates/server/src/events/payload.rs#L79-L176)
- [events/gate.rs:18-110](file://rust/crates/server/src/events/gate.rs#L18-L110)
- [sse.rs:53-130](file://rust/crates/front-core/src/sse.rs#L53-L130)

## Architecture Overview
Nudge’s live update path is a pipeline rather than a single connection protocol:

1. The browser or server-side client authenticates using standard mechanisms and obtains a bearer token or establishes a session cookie.
2. The client posts a GraphQL mutation asking the server to add a query subscription for a specific event stream.
3. The client opens an SSE connection to the metadata endpoint with the `onEventSubscription` field and a supplied `eventStreamId`.
4. The server returns an initial ready event followed by batched SSE events.
5. Record mutations trigger filtering against registered query signatures.
6. Metadata mutations go through a gate that selects recipients based on permissions and workspace scoping.
7. Queue jobs emit progress and completion events scoped to their target user-workspace.
8. The client cancels its subscription, removes queries, and reconnects on failure.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant GraphQl as "GraphQL Mutation Layer"
    participant MetaApi as "Metadata API / SSE Handler"
    participant Registry as "EventStreamRegistry"
    participant Publisher as "Mutation Publishers"
    participant Decoder as "Client SSE Decoder"

    Client->>GraphQl: "addQueryToEventStream"
    GraphQl-->>Client: "true"
    Client->>MetaApi: "POST GraphQL SSE with OnEventSubscription"
    MetaApi->>Registry: "open(workspace_id, event_stream_id)"
    MetaApi-->>Client: "Ready event"
    Publisher->>Registry: "publish_record(...) or publish_metadata(...)"
    Registry-->>MetaApi: "payload for matching streams"
    MetaApi-->>Client: "SSE data frames"
    Client->>Decoder: "decode_frames() / consume_event_frames()"
    Decoder-->>Client: "Typed SseEvent items"
```

**Diagram sources**
- [sse.rs:264-375](file://rust/crates/front-core/src/sse.rs#L264-L375)
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:175-416](file://rust/crates/server/src/events/registry.rs#L175-L416)
- [events/payload.rs:133-176](file://rust/crates/server/src/events/payload.rs#L133-L176)

**Section sources**
- [sse.rs:53-130](file://rust/crates/front-core/src/sse.rs#L53-L130)
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:132-416](file://rust/crates/server/src/events/registry.rs#L132-L416)

## Detailed Component Analysis

### Authentication and Session Propagation
Authentication is extracted from the `Authorization: Bearer <token>` header or from a session cookie. Different JWT token types are supported: access tokens tied to a workspace, workspace-agnostic tokens, API-key tokens, and playground tokens. Session tokens themselves must not be passed in the Authorization header; they are accepted only as cookies. Access-token parsing includes user identity, workspace identity, per-user workspace membership, agent/application identity, and impersonation flags.

This matters for real-time connections because the same authentication system supplies the principal that the event stream registry uses to validate ownership and filter gated metadata events.

```mermaid
flowchart TD
  Start(["HTTP request"]) --> Header["Check Authorization header"]
  Header --> HasBearer{"Bearer present?"}
  HasBearer -->|Yes| RejectSession["Reject if bearer starts with session prefix"]
  HasBearer -->|Yes| VerifyJwt["Validate JWT"]
  HasBearer -->|No| CheckCookie["Extract session cookie"]
  RejectSession --> ErrorResp["Unauthenticated response"]
  VerifyJwt --> ApiKey{"Is API key type?"}
  ApiKey -->|Yes| ValidateApiKey["Validate API key for workspace"]
  ApiKey -->|No| BuildContext["Build AuthContext"]
  CheckCookie --> ResolveSession["Resolve session and parse JWT"]
  ResolveSession --> BuildContext
  BuildContext --> End(["Context available"])
  ValidateApiKey --> End
  CheckCookie --> CookiePresent{"Session cookie present?"}
  CookiePresent -->|No| MissingHeader["Missing authorization header"]
  CookiePresent -->|Yes| ResolveSession
  MissingHeader --> ErrorResp
```

**Diagram sources**
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)

**Section sources**
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)
- [auth/routes.rs:17-31](file://rust/crates/server/src/auth/routes.rs#L17-L31)

### SSE Subscription Endpoint
The metadata GraphQL subscription handler implements `onEventSubscription` as an SSE stream. The handler requires `eventStreamId`, requires a valid workspace-scoped authenticated context, creates or reuses a registered stream, yields an initial empty but ready frame, and then loops between receiving broadcast payloads and sending keepalive frames at intervals configured by the registry.

If an `eventStreamId` is missing, the server responds with a validation error. If a conflicting stream already exists, it responds with a conflict error. Cleanup removes the stream when the handler drops.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant MetaHandler as "Metadata SSE Handler"
    participant Registry as "EventStreamRegistry"

    Client->>MetaHandler: "Subscribe with eventStreamId"
    MetaHandler->>Registry: "open(workspace_id, event_stream_id)"
    alt Stream already exists
        Registry-->>MetaHandler: "None"
        MetaHandler-->>Client: "CONFLICT: Event stream already exists"
    else New stream
        Registry-->>MetaHandler: "Receiver"
        MetaHandler-->>Client: "Initial ready SSE frame"
        loop Async loop
            Registry-->>MetaHandler: "Record/metadata/job payload"
            MetaHandler-->>Client: "SSE data frame"
            MetaHandler->>Registry: "heartbeat(...) every interval"
            Registry-->>MetaHandler: "Empty payload or None"
        end
        MetaHandler->>Registry: "remove(workspace, event_stream_id) on drop"
    end
```

**Diagram sources**
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:175-216](file://rust/crates/server/src/events/registry.rs#L175-L216)

**Section sources**
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)

### Event Stream Registry and Principal Validation
The registry maintains one stream per `(workspace_id, event_stream_id)` pair. Each stream records:
- A `StreamPrincipal` derived from `AuthContext`.
- Query subscriptions mapping query IDs to `RecordOperationSignature` filters.
- A sender channel delivering payloads.
- An expiration time based on the configured stream TTL.

Principal validation enforces strict ownership:
- A stream can only be operated on by another principal authorized under the same workspace, API key, or user identity.
- For non-API-key, non-application principals, gating requires both user-scoping and workspace ID equality.
- Application-level and API-key identities are handled differently for scoped delivery.

```mermaid
classDiagram
    class StreamPrincipal {
        +Option~Uuid~ user_workspace_id
        +Option~Uuid~ api_key_id
        +Option~Uuid~ user_id
        +Option~Uuid~ application_id
        +from_auth(auth)
        +is_scoped_to_its_user() bool
        +is_authorized_for(incoming) bool
    }

    class RegisteredStream {
        +principal: StreamPrincipal
        +queries: HashMap<String, RecordOperationSignature>
        +sender: mpsc_unbounded_sender
        +expires_at: u64
    }

    class EventStreamRegistry {
        +streams: HashMap<(workspace_id,event_stream_id), RegisteredStream>
        +clock: EventStreamClock
        +open(...)
        +remove(...)
        +add_query(...)
        +remove_query(...)
        +heartbeat(...)
        +publish_record(...)
        +publish_metadata(...)
        +publish_queue_job(...)
        +ttl_refresh_is_due(...)
    }

    EventStreamRegistry --> RegisteredStream : "stores"
    RegisteredStream --> StreamPrincipal : "uses"
```

**Diagram sources**
- [events/registry.rs:92-142](file://rust/crates/server/src/events/registry.rs#L92-L142)
- [events/registry.rs:132-416](file://rust/crates/server/src/events/registry.rs#L132-L416)
- [events/constants.rs:1-23](file://rust/crates/server/src/events/constants.rs#L1-L23)

**Section sources**
- [events/registry.rs:92-416](file://rust/crates/server/src/events/registry.rs#L92-L416)
- [events/constants.rs:1-23](file://rust/crates/server/src/events/constants.rs#L1-L23)

### Record Change Subscriptions
Clients subscribe to record changes by registering query operations against an event stream. A record operation signature includes:
- Object name singular.
- Filter, ordering, limit, and cursor filter variables.
- Optional field selection.

The registry validates these signatures and uses them to match incoming mutations. Matching logic considers:
- Action type: created, restored, updated, deleted, destroyed.
- Before and after values for update-like actions.
- Whether deletion-related actions should ignore deleted snapshots during filtering.
- Cursor direction when paging queries participate.

When a mutation reaches matching streams, the registry attaches the matched `queryIds` so the client can associate incoming events with relevant queries.

```mermaid
flowchart TD
  Mutation["Record mutation occurs"] --> Lookup["Locate matching registered streams"]
  Lookup --> FilterCheck{"Matches object name?"}
  FilterCheck -->|No| Drop["Drop event for this stream"]
  FilterCheck -->|Yes| MatchAction["Match action type"]
  MatchAction --> Updated{"Action is 'updated'?"}
  Updated -->|Yes| Compare["Compare before/after snapshot values"]
  Updated -->|No| ApplyFilter["Apply record filter"]
  Compare --> Result{"Snapshot matches filter?"}
  ApplyFilter --> Result
  Result -->|Yes| Match["Add queryId"]
  Result -->|No| Drop
  Match --> BuildPayload["Build record_event_payload(eventStreamId, queryIds, actor)"]
  Send["Send payload to stream sender"]
  BuildPayload --> Send
```

**Diagram sources**
- [events/registry.rs:298-366](file://rust/crates/server/src/events/registry.rs#L298-L366)
- [events/record.rs:157-238](file://rust/crates/server/src/events/record.rs#L157-L238)
- [events/payload.rs:133-147](file://rust/crates/server/src/events/payload.rs#L133-L147)

**Section sources**
- [events/record.rs:157-238](file://rust/crates/server/src/events/record.rs#L157-L238)
- [events/registry.rs:298-366](file://rust/crates/server/src/events/registry.rs#L298-L366)
- [events/payload.rs:133-147](file://rust/crates/server/src/events/payload.rs#L133-L147)

### Metadata Events and Gated Broadcasts
Metadata broadcasts include object schema changes, view definitions, workflow definitions, and related structures. Not all metadata entities are safe to broadcast unconditionally; some, like workflows and workflow versions, require explicit permission flags.

Gated broadcast resolution performs three main steps:
1. Normalize raw metadata events into a `BroadcastEvent`.
2. Resolve recipient user/workspace pairs based on parent relationships such as view children or workflow scopes.
3. Pick a minimal set of broadcast properties where required.

Events are delivered only if the recipient may reach them according to stream scoping and permission flags.

```mermaid
flowchart TD
  Batch["Metadata event batch"] --> Resolve["Resolve broadcast events"]
  Resolve --> Recipients["Resolve recipient user/workspace IDs"]
  Recipients --> GateCheck{"Required permission flag and ownership check"}
  GateCheck -->|Denied| Skip["Skip event"]
  GateCheck -->|Allowed| PickProps["Pick minimal properties if gated"]
  PickProps --> Deliver["Deliver payload to authorized streams"]
```

**Diagram sources**
- [events/gate.rs:56-110](file://rust/crates/server/src/events/gate.rs#L56-L110)
- [events/gate.rs:111-170](file://rust/crates/server/src/events/gate.rs#L111-L170)
- [events/constants.rs:5-23](file://rust/crates/server/src/events/constants.rs#L5-L23)

**Section sources**
- [events/gate.rs:18-170](file://rust/crates/server/src/events/gate.rs#L18-L170)
- [events/constants.rs:5-23](file://rust/crates/server/src/events/constants.rs#L5-L23)
- [events/payload.rs:85-118](file://rust/crates/server/src/events/payload.rs#L85-L118)

### Queue Job Events
Queue job progress and completion events use a dedicated JSON representation with state values mapped from upstream driver states. They support statuses such as completed, failed, active, waiting, delayed, prioritized, and waiting-children. Progress percentages are clamped to the range 0–100.

Delivery is user-workspace aware: if a job is associated with a particular user-workspace, only streams with a matching principal receive the event.

**Section sources**
- [events/payload.rs:12-84](file://rust/crates/server/src/events/payload.rs#L12-L84)
- [events/registry.rs:401-416](file://rust/crates/server/src/events/registry.rs#L401-L416)

### Client-Side SSE Integration
The browser client connects to `/metadata`, sends a GraphQL request with the `OnEventSubscription` query, attaches an `Accept: text/event-stream` header, and reads a stream body. Frames are split by double newlines, decoded into typed events, and dispatched through a callback.

The client exposes helpers for:
- Registering a query subscription.
- Removing a query subscription.
- Cancelling an event stream using an abort handle and browser `AbortController`.

For server-side usage, the client provides a plain HTTP GraphQL request implementation using `reqwest` for non-WASM environments and `gloo_net` for WASM. Both implementations support bearer tokens and session cookies.

```mermaid
sequenceDiagram
    participant App as "Application UI"
    participant SseClient as "Front-core SSE client"
    participant Server as "Server metadata SSE"
    participant Decoder as "Frame decoder"

    App->>SseClient: "subscribe_event_stream(base_url, token, event_stream_id)"
    SseClient->>Server: "POST /metadata with OnEventSubscription"
    Server-->>SseClient: "SSE frames"
    loop Frame processing
        SseClient->>Decoder: "consume_event_frames(buffer)"
        Decoder-->>SseClient: "Vec<SseEvent>"
        SseClient-->>App: "Callback(event)"
    end
    App->>Server: "Optional: addQueryToEventStream"
    App->>Server: "Optional: removeQueryFromEventStream"
    App->>SseClient: "cancellation.cancel()"
```

**Diagram sources**
- [sse.rs:264-513](file://rust/crates/front-core/src/sse.rs#L264-L513)
- [client.rs:179-233](file://rust/crates/front-core/src/client.rs#L179-L233)

**Section sources**
- [sse.rs:201-375](file://rust/crates/front-core/src/sse.rs#L201-L375)
- [sse.rs:376-513](file://rust/crates/front-core/src/sse.rs#L376-L513)
- [client.rs:179-233](file://rust/crates/front-core/src/client.rs#L179-L233)

## Dependency Analysis
The real-time subsystem has clear responsibilities and bounded dependencies:

- The authentication layer is independent and feeds into both normal endpoints and stream registration/validation.
- The metadata API depends on the event registry to create, heartbeat, clean up, and deliver events.
- The registry depends on the clock abstraction, constant configuration, record filters, actors, gate logic, and payload builders.
- Payload builders depend only on event model data.
- The client library depends on the GraphQL client abstraction, authentication options, and platform-specific networking.

```mermaid
graph LR
  Auth["Auth middleware"] --> MetaApi["Metadata API"]
  MetaApi --> Registry["EventStreamRegistry"]
  Registry --> Clock["EventStreamClock"]
  Registry --> Constants["Constants"]
  Registry --> Gate["Gate"]
  Registry --> Payload["Payload builders"]
  Registry --> RecordFilters["RecordOperationSignature"]
  Client["Front-core client"] --> MetaApi
  Client --> Transport["reqwest / gloo_net"]
```

**Diagram sources**
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:175-416](file://rust/crates/server/src/events/registry.rs#L175-L416)
- [events/record.rs:1-12](file://rust/crates/server/src/events/record.rs#L1-L12)
- [client.rs:179-233](file://rust/crates/front-core/src/client.rs#L179-L233)

**Section sources**
- [events.rs:1-13](file://rust/crates/server/src/events.rs#L1-L13)
- [events/registry.rs:132-416](file://rust/crates/server/src/events/registry.rs#L132-L416)

## Performance Considerations
- **TTL-based cleanup:** Streams expire after a configurable period without refresh. Heartbeat calls periodically refresh TTL based on a fifth-of-TTL window, reducing locking overhead while keeping long-lived connections alive.
- **Keepalive interval:** Defined as a constant and applied uniformly across all streams, minimizing per-frame scheduling complexity.
- **Batched SSE events:** Multiple object record events, metadata events, and queue job events are sent together in one payload to reduce network overhead.
- **Filtered delivery:** Record mutations only send payloads to streams whose registered queries match, avoiding unnecessary broadcasting to unrelated clients.
- **Property minimization for gated entities:** Some metadata broadcasts only include required fields, reducing message size.
- **Asynchronous tokio runtime:** The server runs on Tokio, handles async I/O, and uses channels for stream distribution.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Connection Failures
| Symptom | Likely cause | Recommended action |
|---|---|---|
| Missing `eventStreamId` error during subscription | Subscription request omitted or emptied the stream identifier | Include a valid `eventStreamId` in the GraphQL subscription variables or argument. |
| Conflict error returned immediately | Another stream with the same ID already exists | Generate a unique `eventStreamId`, close the previous connection, and retry. |
| Unauthorized or forbidden metadata events | The stream principal lacks workspace or permission scope | Ensure the same workspace-scoped identity opened the stream and holds required permissions. |
| No events received for a mutation | No registered query matched the mutation | Add an `addQueryToEventStream` mutation with a matching `operationSignature`. |
| Stream disconnects after idle time | TTL expired without heartbeat refresh or client cancellation | Maintain the subscription, handle heartbeat responses, and reconnect on transport failure. |
| Bearer token rejected as session token | Session token was placed in the Authorization header | Use bearer tokens only for direct API calls; let session cookies carry session identities. |

### Error Recovery and Reconnection Strategy
Recommended behavior for both browser and server-side integrations:

1. **Detect transport failures:** Treat network errors, non-200 initial responses, broken SSE input, and dropped subscriptions as failures.
2. **Back off reconnect attempts:** Use exponential backoff with jitter instead of rapid retries.
3. **Use fresh `eventStreamId`:** Do not reuse stream identifiers across separate connection lifetimes unless explicitly intended.
4. **Re-register queries:** After reconnecting, call `addQueryToEventStream` for each active subscription.
5. **Cancel old resources:** Abort previous cancellation handles and controllers to prevent background tasks from lingering.
6. **Handle empty frames and pings:** Ignore empty `SseEvent::Ping` values and do not treat them as application updates.
7. **Preserve query order and identifiers:** Map returned `queryIds` back to local subscriptions so UI state remains consistent.
8. **Distinguish read-only readiness from updates:** A payload containing only `eventStreamId` signals readiness, whereas populated arrays signal actual data.

```mermaid
flowchart TD
  Init["Connect to SSE"] --> Handshake["Receive ready or first data event"]
  Handshake --> Healthy{"Connected and receiving?"}
  Healthy -->|Yes| Process["Dispatch events"]
  Process --> Monitor["Monitor heartbeat and activity"]
  Monitor --> Active{"Still alive?"}
  Active -->|Yes| Process
  Active -->|No| Backoff["Compute exponential backoff"]
  Backoff --> Reconnect["Generate new eventStreamId"]
  Reconnect --> Reregister["Register active queries"]
  Reregister --> Init
  Healthy -->|No| Cancel["Cancel previous connection"]
  Cancel --> Backoff
```

**Diagram sources**
- [events/registry.rs:271-308](file://rust/crates/server/src/events/registry.rs#L271-L308)
- [sse.rs:264-513](file://rust/crates/front-core/src/sse.rs#L264-L513)

**Section sources**
- [metadata/api.rs:322-407](file://rust/crates/server/src/metadata/api.rs#L322-L407)
- [events/registry.rs:271-308](file://rust/crates/server/src/events/registry.rs#L271-L308)
- [sse.rs:264-513](file://rust/crates/front-core/src/sse.rs#L264-L513)

## Security Considerations

### Authentication Propagation
- Real-time connections accept Bearer tokens and session cookies through the same authentication middleware.
- Session tokens must be sent as cookies, not as Authorization headers.
- Token validation supports access, playground, workspace-agnostic, and API-key token types.
- API keys are additionally validated against workspace association after parsing.

### Stream Authorization
- Streams are keyed by workspace plus stream identifier.
- Registration, mutation addition, removal, and lifetime control require an authorized principal matching the original owner.
- Applications and API keys cannot masquerade as arbitrary users; they are validated through stricter identity checks.

### Message Authorization
- Workflows and workflow-version metadata updates are gated by a permission flag.
- Broadcast events compute whether they may reach a stream based on ownership and permission ACLs.
- Property extraction limits sensitive metadata exposure when required.

### Network Security
- Because SSE is over HTTP, deployment should use TLS for production connections.
- Cross-origin concerns apply to browser clients: credentials mode varies depending on whether bearer tokens or session cookies are used.
- Rate limiting, request sizing, worker limits, and replay protections should be enforced at the reverse proxy or gateway layer when scaling beyond a single process.

**Section sources**
- [auth/middleware.rs:24-148](file://rust/crates/server/src/auth/middleware.rs#L24-L148)
- [events/registry.rs:92-142](file://rust/crates/server/src/events/registry.rs#L92-L142)
- [events/gate.rs:56-110](file://rust/crates/server/src/events/gate.rs#L56-L110)
- [constants.rs:5-23](file://rust/crates/server/src/events/constants.rs#L5-L23)
- [client.rs:179-233](file://rust/crates/front-core/src/client.rs#L179-L233)

## Conclusion
Nudge’s real-time system is centered on SSE-backed event streams rather than WebSockets. Clients authenticate normally, register targeted record-subscription queries, and receive filtered, batched, and optionally gated updates. The registry enforces workspace isolation, principal identity, TTL lifecycle management, and heartbeat-driven liveness. For integration, clients should manage unique stream identifiers, reconnect reliably, protect credentials, respect query matching semantics, and treat empty ready and heartbeat frames as connectivity signals rather than business events.

[No sources needed since this section summarizes without analyzing specific files]