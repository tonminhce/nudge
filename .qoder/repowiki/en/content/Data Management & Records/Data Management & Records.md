# Data Management & Records

<cite>
**Referenced Files in This Document **
- [README.md](file://README.md)
- [standard_objects.rs](file://rust/crates/server/src/standard_objects.rs)
- [definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [permissions.rs](file://rust/crates/server/src/standard_objects/permissions.rs)
- [mod.rs](file://rust/crates/server/src/file/mod.rs)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [validation.rs](file://rust/crates/server/src/file/validation.rs)
- [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
- [search.rs](file://rust/crates/server/src/query/runner/search.rs)
- [front-core_search.rs](file://rust/crates/front-core/src/search.rs)
- [webhook_mod.rs](file://rust/crates/server/src/webhook/mod.rs)
- [webhook_service.rs](file://rust/crates/server/src/webhook/service.rs)
- [webhook_sender.rs](file://rust/crates/server/src/webhook/sender.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure for Data Management](#project-structure-for-data-management)
3. [Core Objects and Relationship Model](#core-objects-and-relationship-model)
4. [Record Lifecycle: Creation, Modification, and Deletion](#record-lifecycle-creation-modification-and-deletion)
5. [Activities and Timeline System](#activities-and-timeline-system)
6. [File Storage Integration](#file-storage-integration)
7. [Webhooks and External Integrations](#webhooks-and-external-integrations)
8. [Search, Filtering, and Saved Queries](#search-filtering-and-saved-queries)
9. [Import, Export, Transformation, and Backup Strategy](#import-export-transformation-and-backup-strategy)
10. [Dependency Analysis](#dependency-analysis)
11. [Performance Considerations](#performance-considerations)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)

## Introduction
This document explains how Nudge manages data and records. It covers the pre-configured standard objects, record operations and validation rules, activities and timeline tracking, file storage backends, webhook integration, search capabilities, and the current implementation state of import, export, transformation, and backup features.

Nudge is a Rust-based CRM whose server compiles into a single binary running on Postgres and Redis. The repository tracks ongoing waves; many data-layer components referenced here exist as implementation work that forms part of those planned waves.

**Section sources**
- [README.md:13-112](file://README.md#L13-L112)
- [README.md:154-186](file://README.md#L154-L186)

## Project Structure for Data Management
The data-management surface is split across several Rust crates and modules:

| Area | Primary location | Responsibility |
|---|---|---|
| Standard objects | `rust/crates/server/src/standard_objects.rs`, `definitions.rs` | Declares People, Companies, Deals, Activities, and other built-in entities and their fields |
| Permissions | `rust/crates/server/src/standard_objects/permissions.rs` | Defines permission-related schema objects such as access groups and record shares |
| Query execution | `rust/crates/server/src/query/runner/*.rs` | Executes searches, creates, updates, and deletes records against Postgres |
| Search | `rust/crates/server/src/query/runner/search.rs`, `workspace_migrations/tsvector.rs` | Indexes full-text search vectors and queries them |
| Files | `rust/crates/server/src/file/*` | Stores and serves files through local disk or S3 drivers |
| Webhooks | `rust/crates/server/src/webhook/*` | Matches record events to external webhook subscriptions and delivers signed payloads |
| Front-end core | `rust/crates/front-core/src/search.rs` | Describes the client-side search result shape |

```mermaid
graph TB
    Client["Client (Browser, Desktop, or API Consumer)"]
    Server["Nudge Server (Rust)"]
    GraphQL["GraphQL / REST Entry Points"]
    Runner["Query Runner"]
    Meta["Metadata Engine"]
    Files["File Layer"]
    Webhooks["Webhook Dispatcher"]
    Database["Postgres"]
    Storage["Local Filesystem or S3"]
    Redis["Redis"]

    Client --> Server
    Server --> GraphQL
    GraphQL --> Runner
    Runner --> Meta
    Meta --> Database
    Runner --> Database
    GraphQL --> Files
    Runner --> Webhooks
    Webhooks --> Redis
    Webhooks --> Storage
    Files --> Storage
```

**Diagram sources**
- [README.md:147-173](file://README.md#L147-L173)
- [webhook_service.rs:16-46](file://rust/crates/server/src/webhook/service.rs#L16-L46)
- [storage.rs:27-63](file://rust/crates/server/src/file/storage.rs#L27-L63)

**Section sources**
- [README.md:135-173](file://README.md#L135-L173)

## Core Objects and Relationship Model
Nudge ships pre-configured standard objects used by its CRM model. The standard-object layer defines object metadata, fields, indexes, labels, duplicates criteria, and search fields. Key built-in entities include:

- **Person**: individual contacts, with name, emails, phone numbers, job titles, and relation fields linking to companies and opportunities.
- **Company**: organizational accounts with domain, address, and owner information.
- **Deal**: commercial opportunities typically linked to both person and company.
- **Note**: free-form text interactions associated with records.
- **Task**: assigned action items with due date and assignment.
- **Timeline Activity**: the underlying activity model aggregating interactions.
- **Attachment**: file references tied to target records.

The standard-object registration logic declares these names, their pluralized index view names, search field rankings, duplicate criteria JSON, column plans, and label-image identifier fields. For example, the system registers search weightings across fields like name, domain, link URLs, addresses, owner fields, timestamps, and composite values.

```mermaid
classDiagram
    class Person {
        +uuid id
        +string firstName
        +string lastName
        +json emailComposite
        +json phoneComposite
        +uuid companyId
        +bool isActive
    }
    class Company {
        +uuid id
        +string name
        +string domainName
        +json addressComposite
        +uuid accountOwnerId
    }
    class Deal {
        +uuid id
        +string name
        +uuid companyId
        +uuid personId
        +enum status
    }
    class Note {
        +uuid id
        +string body
        +uuid targetPersonId
        +uuid targetCompanyId
        +uuid targetOpportunityId
        +uuid targetTaskId
        +uuid createdById
    }
    class Task {
        +uuid id
        +string title
        +uuid assigneeId
        +uuid dueDate
        +uuid targetPersonId
        +uuid targetCompanyId
    }
    class TimelineActivity {
        +uuid id
        +string type
        +json payload
        +uuid sourceRecordId
    }
    class Attachment {
        +uuid id
        +string fileName
        +string mimeType
        +uuid attachedToRecordId
        +uuid createdById
    }

    Person "1" -- "*" Note : "can own"
    Company "1" -- "*" Note : "can own"
    Deal "1" -- "*" Note : "can own"
    Task "1" -- "*" Note : "can own"
    Person "1" -- "0..1" Deal : "linked opportunity"
    Company "1" -- "1..*" Deal : "account owner or target"
    Note "0..*" -- "0..*" Attachment : "contains files"
```

**Diagram sources**
- [standard_objects.rs:240-305](file://rust/crates/server/src/standard_objects.rs#L240-L305)
- [standard_objects.rs:1587-1605](file://rust/crates/server/src/standard_objects.rs#L1587-L1605)

### Standard Field Metadata
Each standard object exposes a structured set of field definitions. A field definition captures:

| Attribute | Meaning |
|---|---|
| Universal identifier | Stable reference across migrations and applications |
| Name | Column-level identifier |
| Label | Human-readable singular/plural label |
| Field type | Scalar or composite type such as UUID, TEXT, SELECT, DATE, EMAIL, PHONE, LINK, CURRENCY, ADDRESS |
| Is nullable | Whether the database column allows nulls |
| Is system | Built-in field managed by the application |
| Is UI editable | Whether clients can edit it directly |
| Default value | Optional JSON default |
| Options | Enum-like options for SELECT fields |
| Settings and overrides | Application-controlled configuration |
| Relation target | When the field references another object or object-field pair |

Standard indexes track unique constraints, partial indexes, ordering, and composite subfields. Standard search fields declare which text columns contribute to PostgreSQL `tsvector` search.

**Section sources**
- [definitions.rs:1-120](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L120)
- [standard_objects.rs:920-1000](file://rust/crates/server/src/standard_objects.rs#L920-L1000)

### Relationship Constraints
Relationships among People, Companies, and Deals are expressed through foreign-key-like relations inside the metadata model rather than hard-coded business code paths. Relationships enable:

- A note, task, or attachment to point at a person, company, deal, or other timeline-capable record.
- A deal referencing both company and person targets.
- Audit and ownership fields tracking who created or owns a record.

These relationships are enforced by the metadata engine when generating workspace schemas and are used by the query runner during CRUD operations and visibility checks.

**Section sources**
- [definitions.rs:110-190](file://rust/crates/server/src/standard_objects/definitions.rs#L110-L190)
- [standard_objects.rs:240-305](file://rust/crates/server/src/standard_objects.rs#L240-L305)

## Record Lifecycle: Creation, Modification, and Deletion
Record operations flow through the query runner layer. The runner coordinates permissions, row-level security, filters, ordering, grouping, mutations, nested writes, and duplicate detection.

### Operations

| Operation | Runner entry point | Main responsibilities |
|---|---|---|
| Create | `create.rs` | Validates input, applies defaults, enforces uniqueness, runs validators, inserts rows, generates search vectors |
| Update / Merge | `merge.rs`, `mutation.rs` | Validates modifications, applies field-level constraints, updates audit timestamps |
| Delete | Part of mutation pipeline | Applies soft deletes where used, cascades metadata changes |
| Find one | `find_one.rs` | Reads a single record with projections and permissions |
| Find many | `find_many.rs` | Paginates, filters, orders, and aggregates results |
| Positional move | `position.rs` | Reorders records in kanban-like views |

### Validation Rules and Business Constraints
Validation is layered:

1. **Input validation**: Scalars, composites, dates, networks, and record shapes are checked before touching the database.
2. **Field-level constraints**: Nullable, required, max length, pattern, enum options, currency ranges, and similar rules come from the metadata field configuration.
3. **Object-level validators**: Composite values such as email or address lists are validated according to composite rules.
4. **Uniqueness and duplicates**: Standard objects define duplicate criteria in JSON; duplication helpers detect matches before creation or merge.
5. **Permissions**: Access groups, roles, row-level security, and record-share settings restrict read/write/delete behavior.
6. **Audit and lifecycle**: System fields update created-at, updated-at, deleted-at, creator, owner, and related timestamps.

```mermaid
flowchart TD
    Start(["Create or Modify Request"]) --> ValidateInput["Validate Input Shape"]
    ValidateInput --> InputValid{"Input Valid?"}
    InputValid -->|No| RejectInput["Return Validation Error"]
    InputValid -->|Yes| CheckPermissions["Check Object and Row Permissions"]
    CheckPermissions --> PermissionsAllowed{"Access Allowed?"}
    PermissionsAllowed -->|No| DenyAccess["Return Permission Error"]
    PermissionsAllowed -->|Yes| ApplyDefaults["Apply Defaults and Computed Fields"]
    ApplyDefaults --> RunValidators["Run Field and Object Validators"]
    RunValidators --> DuplicatesCheck["Detect Duplicate Criteria"]
    DuplicatesCheck --> DuplicatesFound{"Duplicate Found?"}
    DuplicatesFound -->|Yes| HandleDuplicates["Reject or Merge According to Configuration"]
    DuplicatesFound -->|No| WriteDatabase["Insert or Update Rows"]
    WriteDatabase --> BuildSearchVector["Update tsvector Search Columns"]
    BuildSearchVector --> EmitEvents["Emit Events and Trigger Webhooks"]
    EmitEvents --> ReturnResult(["Return Updated Record"])
```

**Diagram sources**
- [create.rs](file://rust/crates/server/src/query/runner/create.rs)
- [merge.rs](file://rust/crates/server/src/query/runner/merge.rs)
- [duplicates.rs](file://rust/crates/server/src/query/runner/duplicates.rs)
- [search.rs:20-60](file://rust/crates/server/src/query/runner/search.rs#L20-L60)

**Section sources**
- [duplicates.rs](file://rust/crates/server/src/query/runner/duplicates.rs)
- [permissions.rs:20-246](file://rust/crates/server/src/standard_objects/permissions.rs#L20-L246)

## Activities and Timeline System
Activities provide the interaction history attached to records. The standard object catalog includes:

- **Note**: Free-form notes bound to specific records.
- **Task**: Assignable tasks with due dates.
- **TimelineActivity**: General activity container supporting different activity types.
- **Attachment**: File attachments associated with a target record.

The standard index view for notes and tasks lists fields such as body, title, due date, creator, timestamps, and association links back to people, companies, deals, or other tasks. These are searchable and appear in filtered list and kanban views.

```mermaid
graph LR
    Record["Business Record<br/>Person / Company / Deal"]
    Activity["TimelineActivity"]
    Note["Note"]
    Task["Task"]
    Attachment["Attachment"]

    Record --> Activity
    Activity --> Note
    Activity --> Task
    Note --> Attachment
    Task --> Attachment
```

**Diagram sources**
- [standard_objects.rs:245-305](file://rust/crates/server/src/standard_objects.rs#L245-L305)
- [standard_objects.rs:1587-1605](file://rust/crates/server/src/standard_objects.rs#L1587-L1605)

### Notes
- Notes carry body text, association IDs, and system fields such as author and timestamps.
- They appear in record timelines and may be subject to search if their text columns contribute to `tsvector`.

### Tasks
- Tasks support assignment, due dates, and relation fields to targets.
- They integrate into pipelines such as kanban workflows, though detailed business rules depend on metadata configuration rather than hardcoded domain logic.

### Attachments
- Attachments connect to a record’s target via foreign-link-style identifiers in the standard object definition.
- Files themselves are stored separately under the file subsystem; attachments point to uploaded files.

**Section sources**
- [standard_objects.rs:240-305](file://rust/crates/server/src/standard_objects.rs#L240-L305)
- [standard_objects.rs:1587-1605](file://rust/crates/server/src/standard_objects.rs#L1587-L1605)

## File Storage Integration
Nudge separates file metadata in the database from the actual bytes, which live in a backend storage layer.

### Supported Backends

| Backend | Driver | Characteristics |
|---|---|---|
| Local filesystem | `LocalDriver` | Writes to an application-scoped directory configured by the server |
| S3-compatible storage | `S3Driver` | Uses AWS SDK-compatible S3 protocol |
| Hybrid presentation | `ValidatedDriver` and `FileStorage` | Normalizes path validation and exposes write/read/metadata/rename/delete/pre-signed APIs |

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Upload Router"
    participant Validation as "Path & Extension Validation"
    participant Storage as "FileStorage / Driver"
    participant DB as "Postgres"
    participant S3 as "S3-Compatible Storage"

    Client->>Router: PUT /file-upload/{id}
    Router->>Validation: Resolve resource path, folder, extension
    Validation-->>Router: Safe path and allowed MIME/extension
    Router->>Storage: Start upload session
    alt S3 supported with presigned URLs
        Storage-->>Client: Presigned upload URL
        Client->>S3: Direct upload using presigned URL
        Client->>Storage: Finalize upload
    else Local direct upload
        Storage->>Storage: Stream chunked content to local writer
        Storage-->>Client: Upload progress or completion
    end
    Storage->>DB: Persist file metadata and link to record
    Client-->>Client: Download via signed URL or redirect
```

**Diagram sources**
- [upload.rs:180-195](file://rust/crates/server/src/file/upload.rs#L180-L195)
- [upload.rs:595-650](file://rust/crates/server/src/file/upload.rs#L595-L650)
- [storage.rs:61-120](file://rust/crates/server/src/file/storage.rs#L61-L120)

### Upload Workflow

1. **Route entry**: `/file-upload/{id}` handles chunked uploads.
2. **Location resolution**: The request identifies workspace, application, folder, and resource path.
3. **Validation**: Path safety, segment rules, filename presence, and extension allowlists apply.
4. **Backend selection**: Local storage uses a configured path; S3 storage can return presigned URLs.
5. **Security**: SVG upload contents are sanitized with an allowed element whitelist.
6. **Completion**: After successful storage, file metadata is persisted and made downloadable through signed URLs.

### Security Restrictions

| Restriction | Location | Behavior |
|---|---|---|
| Path safety | `validation.rs` | Rejects empty paths, null bytes, backslashes, absolute paths, parent traversal, unsafe segments |
| Segment safety | `validation.rs` | Limits segment length, rejects trailing slashes or empty segments, allows only alphanumeric, dots, dashes, underscores |
| Extension allowlist | `validation.rs` | Enforces per-folder allowed extensions; filenames must have extensions |
| SVG sanitization | `sanitizer.rs` | Requires UTF-8 XML, disallows DOCTYPE, requires `svg` root, whitelists safe elements and attributes |
| Signed downloads | `mod.rs` | Returns temporary JWT-based URLs scoped to workspace and file ID |
| SSRF protection | `sender.rs` | Blocks webhook targets resolving to private or internal IP addresses |

**Section sources**
- [mod.rs:140-335](file://rust/crates/server/src/file/mod.rs#L140-L335)
- [storage.rs:27-215](file://rust/crates/server/src/file/storage.rs#L27-L215)
- [upload.rs:180-220](file://rust/crates/server/src/file/upload.rs#L180-L220)
- [validation.rs:11-218](file://rust/crates/server/src/file/validation.rs#L11-L218)
- [sanitizer.rs:14-210](file://rust/crates/server/src/file/sanitizer.rs#L14-L210)

## Webhooks and External Integrations
The webhook subsystem converts internal record and metadata events into outbound HTTP requests. Its responsibilities include subscription loading, event matching, batching, queueing, rate limiting, signing, delivery, and response logging.

### Components

| Component | Role |
|---|---|
| `service.rs` | Loads webhooks per workspace, builds request batches, dispatches workers |
| `matching.rs` | Matches event names to registered webhook subscriptions |
| `queue.rs` | Stores jobs in Redis and schedules retries |
| `rate_limit.rs` | Prevents excessive webhook calls per workspace |
| `sender.rs` | Performs HTTP POST with timeout, redirects, signing, and SSRF protection |
| `signature.rs` | Generates HMAC signatures, timestamps, nonces, and delivery IDs |
| `payload.rs` | Shapes event payloads sent to subscribers |

```mermaid
sequenceDiagram
    participant EventSource as "Record Mutation"
    participant Registry as "Event Registry"
    participant Service as "WebhookDispatcher"
    participant Matcher as "Matching Layer"
    participant Queue as "Redis Queue"
    participant Worker as "Delivery Worker"
    participant Sender as "HTTP Sender"
    participant Target as "External Endpoint"

    EventSource->>Registry: Emit record or metadata event
    Registry->>Service: Batch event for workspace
    Service->>Matcher: Find subscriptions by operation and workspace
    Matcher-->>Service: Matching webhook subscriptions
    Service->>Queue: Enqueue transformed webhook jobs
    Worker->>Queue: Claim next job
    Worker->>Sender: Call webhook with signed headers
    Sender->>Target: HTTP POST with HMAC signature
    Target-->>Sender: HTTP status and body
    Sender-->>Worker: Delivery outcome
    Worker->>Queue: Update attempt count and retry schedule
```

**Diagram sources**
- [webhook_service.rs:16-46](file://rust/crates/server/src/webhook/service.rs#L16-L46)
- [webhook_service.rs:155-220](file://rust/crates/server/src/webhook/service.rs#L155-L220)
- [webhook_sender.rs:60-160](file://rust/crates/server/src/webhook/sender.rs#L60-L160)

### Security
- Webhook deliveries are POST requests with `application/json`.
- If a secret is configured, the sender adds timestamp, nonce, and HMAC signature headers.
- Redirects are limited, timeouts are applied, and private/internal IPs are blocked by inspecting network errors for SSRF conditions.

**Section sources**
- [webhook_mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [webhook_service.rs:46-220](file://rust/crates/server/src/webhook/service.rs#L46-L220)
- [webhook_sender.rs:10-120](file://rust/crates/server/src/webhook/sender.rs#L10-L120)

## Search, Filtering, and Saved Queries
Nudge’s search is powered by PostgreSQL full-text search using `tsvector` columns generated by workspace migrations.

### Full-Text Search
- Workspace migration utilities build concatenated expressions for searchable text, including unaccent transformations.
- The standard object layer marks searchable objects and defines ranked search fields.
- The search runner constructs queries across multiple active, searchable objects and returns ranked results with cursors for pagination.

### Search Features
- Ranked results use TS rank and rank-candidate scoring.
- Clients can limit included or excluded object types.
- Search results include record ID, object name, localized label, image URL, and ranking scores.
- Front-end search results use a connection-like structure with edges, cursors, and page info.

### Filtering and Ordering
Filtering and ordering are handled by the broader query layer. The search runner integrates with cursor pagination, filter compilation, RLS row access filtering, and permission validation. Saved queries and advanced filters are part of the product feature set described by documentation, but their concrete runtime surface is expected to compose with this query framework rather than replace it.

```mermaid
flowchart TD
    Start(["User Query"]) --> Normalize["Normalize Search Terms"]
    Normalize --> SelectObjects["Select Active Searchable Objects"]
    SelectObjects --> BuildQuery["Build TSVector Query Against Postgres"]
    BuildQuery --> ApplyFilters["Apply Additional Filters and Permissions"]
    ApplyFilters --> RankResults["Rank Results by ts_rank_cd and ts_rank"]
    RankResults --> Cursor["Encode Cursor for Pagination"]
    Cursor --> Return(["Return Search Page"])
```

**Diagram sources**
- [search.rs:17-60](file://rust/crates/server/src/query/runner/search.rs#L17-L60)
- [search.rs:60-120](file://rust/crates/server/src/query/runner/search.rs#L60-L120)
- [tsvector.rs:90-115](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L90-L115)

### Search Schema References
Front-end and back-end agree on search result properties such as record ID, object name, label, optional image URL, and ranking fields. The front-end caps search results by a constant maximum.

**Section sources**
- [search.rs:17-120](file://rust/crates/server/src/query/runner/search.rs#L17-L120)
- [front-core_search.rs:1-100](file://rust/crates/front-core/src/search.rs#L1-L100)
- [tsvector.rs:90-115](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L90-L115)
- [definitions.rs:120-190](file://rust/crates/server/src/standard_objects/definitions.rs#L120-L190)

## Import, Export, Transformation, and Backup Strategy
According to the project’s own roadmap and description, CSV import/export and data tools are advertised as product capabilities within the overall Nudge feature set. However, the current codebase documents these areas under a later development wave, meaning their concrete implementation surface is not fully realized in the scanned files.

| Feature | Current repository evidence | Status interpretation |
|---|---|---|
| CSV import/export | Top-level README describes CSV import and export | Advertised feature; full implementation may be incomplete relative to the scanned layers |
| Data transformation | No dedicated transformation engine found in the scanned directories | Not exposed as a separate module in the analyzed areas |
| Backup strategy | Documentation emphasizes owning Postgres schema and dump capability indirectly through self-hosting | Recommended approach is to back up the Postgres database used by Nudge |

### Practical Backup Guidance
Since Nudge stores its records in Postgres and keeps core metadata separately:

1. **Postgres backup**: Use your Postgres provider’s recommended tooling to back up each workspace database. Because the architecture uses per-workspace schemas and shared core tables, back up both the core schema and all workspace-specific schemas.
2. **File storage backup**: Back up the configured local storage directory or S3 bucket containing uploaded files.
3. **Consistency**: Coordinate backups so that record metadata, file metadata, and the actual files remain consistent in time.
4. **Restore plan**: Restore Postgres first, then verify that file metadata references resolve correctly to the restored storage backend.

```mermaid
flowchart TD
    Plan["Backup Plan"] --> Pg["Back Up Postgres<br/>Core + All Workspaces"]
    Plan --> Files["Back Up File Storage<br/>Local Directory or S3"]
    Plan --> Verify["Verify Consistency<br/>IDs, Paths, Applications"]
    Pg --> Restore["Restore Database"]
    Files --> RestoreFiles["Restore Files or Configure Same Bucket"]
    RestoreFiles --> Verify
    Restore --> Verify
    Verify --> Ready["Operational Nudge Instance"]
```

[No sources needed since this section provides general guidance derived from project status statements]

**Section sources**
- [README.md:28-93](file://README.md#L28-L93)
- [README.md:164-186](file://README.md#L164-L186)

## Dependency Analysis
The most important runtime dependencies are:

- **Postgres**: Holds metadata, record data, file metadata, webhook subscriptions, permissions, and search indices.
- **Redis**: Stores webhook jobs and supports delivery scheduling.
- **Axum/Tokio/Serde/SQLX**: Network handling, async runtime, serialization, and database driver.
- **Reqwest**: Outbound webhook transport.
- **Local filesystem or S3 driver**: Actual file bytes.
- **Front-end core client library**: Calls GraphQL endpoints for search and other data operations.

```mermaid
graph LR
    Postgres["Postgres"]
    Redis["Redis"]
    LocalFS["Local FS"]
    S3["S3 Storage"]
    QueryRunner["Query Runner"]
    WebhookService["Webhook Service"]
    FileLayer["File Layer"]
    FrontCore["Front-End Core"]

    QueryRunner --> Postgres
    WebhookService --> Postgres
    WebhookService --> Redis
    FileLayer --> Postgres
    FileLayer --> LocalFS
    FileLayer --> S3
    FrontCore --> QueryRunner
    FrontCore --> FileLayer
    QueryRunner --> WebhookService
```

**Diagram sources**
- [webhook_service.rs:16-46](file://rust/crates/server/src/webhook/service.rs#L16-L46)
- [storage.rs:27-63](file://rust/crates/server/src/file/storage.rs#L27-L63)
- [search.rs:17-40](file://rust/crates/server/src/query/runner/search.rs#L17-L40)

**Section sources**
- [README.md:147-173](file://README.md#L147-L173)
- [webhook_service.rs:46-120](file://rust/crates/server/src/webhook/service.rs#L46-L120)

## Performance Considerations
- **Compiled server**: The project highlights fast cold start, low memory usage, and multi-core concurrency compared to interpreted stacks.
- **Indexed search**: PostgreSQL `tsvector` columns reduce full-table scans for text search.
- **Cursor pagination**: Search and listing results use cursor-based pagination to avoid costly offset queries.
- **Webhook concurrency**: The webhook dispatcher configures worker counts and rate limits to balance throughput without overwhelming external endpoints.
- **Presigned uploads**: With S3, large files can bypass the application server after validation, improving scalability.

Optimization recommendations:

1. Keep search-enabled columns concise and relevant to minimize index size.
2. Tune Redis queue polling and webhook worker count based on deployment load.
3. Avoid overly broad wildcard patterns in path validation if introducing new file folders.
4. Monitor SSIF-blocked webhook errors to catch misconfigured or unsafe endpoint destinations.

**Section sources**
- [README.md:95-144](file://README.md#L95-L144)
- [webhook_service.rs:46-75](file://rust/crates/server/src/webhook/service.rs#L46-L75)
- [webhook_sender.rs:10-60](file://rust/crates/server/src/webhook/sender.rs#L10-L60)

## Troubleshooting Guide

### Cannot Create or Update Records
- **Validation failures**: Inspect input against field types, composite schemas, enums, and required fields.
- **Permission errors**: Verify role, access group, row-level security, and record share rules.
- **Duplicate conflicts**: Review duplicate criteria defined on the standard object.
- **Database constraints**: Confirm nullable flags, unique indexes, and foreign relation targets.

**Section sources**
- [definitions.rs:1-120](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L120)
- [permissions.rs:140-246](file://rust/crates/server/src/standard_objects/permissions.rs#L140-L246)

### File Upload Fails
- **Invalid path**: Path contains backslashes, absolute segments, traversal sequences, or unsupported characters.
- **Disallowed extension**: The selected file folder restricts allowed extensions.
- **SVG injection risk**: Non-well-formed or dangerous SVG content is rejected.
- **Backend mismatch**: Local storage may reject operations expecting presigned URLs.
- **Signed download denial**: Missing or invalid file token blocks access.

**Section sources**
- [validation.rs:11-218](file://rust/crates/server/src/file/validation.rs#L11-L218)
- [sanitizer.rs:14-210](file://rust/crates/server/src/file/sanitizer.rs#L14-L210)
- [mod.rs:152-235](file://rust/crates/server/src/file/mod.rs#L152-L235)

### Webhooks Never Deliver
- **Workspace lookup failure**: Ensure the workspace identifier is valid and active.
- **No matching subscription**: Confirm the event name and operations match the subscription.
- **Rate limiting**: Too many calls in a short window can throttle delivery.
- **Network rejection**: Private or internal webhook targets are blocked.
- **Retry exhaustion**: Excessive failed attempts may mark jobs as permanently failed.

**Section sources**
- [webhook_service.rs:75-160](file://rust/crates/server/src/webhook/service.rs#L75-L160)
- [webhook_sender.rs:10-120](file://rust/crates/server/src/webhook/sender.rs#L10-L120)

## Conclusion
Nudge’s data-management layer combines declarative standard objects, a flexible metadata-driven schema, PostgreSQL-backed search, robust file storage abstraction, and an extensible webhook integrator. Standard objects like People, Companies, Deals, Notes, Tasks, Activities, and Attachments form the CRM foundation. Record operations go through layered validation, permission checking, duplicate detection, persistence, search vector updates, and event emission.

For teams planning to operate this system:

- Treat Postgres and file storage as the two primary durability boundaries.
- Define relationships and validations in metadata where possible instead of adding ad-hoc application logic.
- Use webhooks carefully, configure secrets, validate target endpoints, and monitor rate limiting and delivery outcomes.
- Back up Postgres and file storage consistently.
- Treat import, export, and transformation capabilities as product features guided by the documented roadmap while relying on the existing query and metadata layers for future implementations.