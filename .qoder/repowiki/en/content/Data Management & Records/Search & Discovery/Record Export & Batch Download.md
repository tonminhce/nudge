# Record Export & Batch Download

<cite>
**Referenced Files in This Document**
- [record_export.rs](file://rust/crates/server/src/query/record_export.rs)
- [file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [metadata/api.rs](file://rust/crates/server/src/metadata/api.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
- [server Cargo.toml](file://rust/crates/server/Cargo.toml)
</cite>

## Table of Contents
1. [Purpose and Scope](#purpose-and-scope)
2. [Entry Points](#entry-points)
3. [Permission Model](#permission-model)
4. [Lease Lifecycle](#lease-lifecycle)
5. [CSV Generation and Streaming](#csv-generation-and-streaming)
6. [File Storage and Lifecycle](#file-storage-and-lifecycle)
7. [Download Authentication and Consumption](#download-authentication-and-consumption)
8. [Error Handling and Cleanup](#error-handling-and-cleanup)
9. [Security Considerations](#security-considerations)
10. [Operational Behavior](#operational-behavior)
11. [Known Limitations](#known-limitations)

## Purpose and Scope

Record export is a backend feature that lets an authenticated workspace principal request a large dataset to be exported as CSV. The implementation exposes the operation as a GraphQL subscription named `exportRecords`, which streams progress updates until either a download link becomes available or an error occurs.

The flow has two major phases:

| Phase | Responsibility | Primary ownership |
|---|---|---|
| Export preparation and generation | Query validation, pagination, CSV row encoding, file creation, progress reporting, lease management | `rust/crates/server/src/query/record_export.rs` |
| File persistence and download | Signed-token enforcement, atomic claimed-state update, storage I/O, one-time-consumption semantics | `rust/crates/server/src/file/mod.rs`, with folder configuration in `rust/crates/server/src/file/folder.rs` |

The exporter uses the shared query runner through `rust/crates/server/src/query/runner/find_many.rs` but bypasses the normal record-export count cap so that exports can enumerate all matching records rather than being limited by `QUERY_MAX_RECORDS`.

```mermaid
flowchart TD
    Client["Client"] --> GraphQL["GraphQL Subscription<br/>exportRecords"]
    GraphQL --> Permissions["Permission snapshot<br/>and export flag check"]
    Permissions --> Lease{"Redis active-export<br/>lease available?"}
    Lease -->|No| Conflict["Conflict response"]
    Lease -->|Yes| Background["Background task"]
    Background --> Count["Count matching records"]
    Count --> Stream["Stream pages via find_many"]
    Stream --> Write["Write CSV through FileStorage"]
    Write --> Finalize["Finalize core.file<br/>status = UPLOADED"]
    Finalize --> Token["Create short-lived JWT download token"]
    Token --> Ready["Send download_path update"]
    Ready --> Download["GET /file/record-export/{id}?token=..."]
    Download --> Claim["Atomic claimed-flag update"]
    Claim --> StreamFile["Stream CSV from FileStorage"]
```

**Diagram sources**
- [metadata/api.rs:264-340](file://rust/crates/server/src/metadata/api.rs#L264-L340)
- [record_export.rs:148-533](file://rust/crates/server/src/query/record_export.rs#L148-L533)
- [file/mod.rs:162-584](file://rust/crates/server/src/file/mod.rs#L162-L584)

## Entry Points

The public entry point is a GraphQL subscription:

- Route handler path: `/file/{folder}/{id}` with special handling when `folder` equals `record-export`.
- GraphQL field: `exportRecords(input: JSON!)` on the metadata root.
- Response transport: server-sent events stream, beginning with an initial zero-progress event and continuing with subsequent progress or completion events.
- Success endpoint for downloads: `/file/record-export/{export_id}?token={jwt}`, requiring re-authentication and a signed token tied to the original export.

The metadata API dispatches subscriptions separately from ordinary queries. When the selected root field is `exportRecords`, it calls the specialized subscription handler rather than running the normal query dispatcher.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Server as "nudge-server"
    participant GraphQL as "GraphQL route"
    participant Export as "begin_record_export"
    participant Runner as "find_many"
    participant Storage as "FileStorage"
    
    Client->>Server: POST GraphQL subscription exportRecords
    Server->>Export: validate input, permissions, lease
    Export-->>Server: RecordExportHandle
    Server->>Export: start()
    Export->>Runner: page-by-page query with should_bypass_query_max_records
    Runner-->>Export: FindManyResult with next cursor
    Export->>Storage: streaming write CSV chunk
    Export->>Client: SSE progress updates
    Export-->>Client: final download_path update
    Client->>Server: GET /file/record-export/{id}?token
    Server-->>Client: streamed CSV download
```

**Diagram sources**
- [metadata/api.rs:264-340](file://rust/crates/server/src/metadata/api.rs#L264-L340)
- [record_export.rs:148-533](file://rust/crates/server/src/query/record_export.rs#L148-L533)

**Section sources**
- [metadata/api.rs:224-340](file://rust/crates/server/src/metadata/api.rs#L224-L340)
- [file/mod.rs:162-380](file://rust/crates/server/src/file/mod.rs#L162-L380)

## Permission Model

Export permission checks occur before any background work begins:

1. **Workspace identity**: The authenticated context must expose a workspace ID. Missing workspace identification is rejected.
2. **Principal validation**: Non-API-key MCP agents are rejected; only access tokens, playground tokens, or API keys may initiate exports.
3. **Request token**: A valid Bearer authorization header or session token is required. If neither is present, the request is treated as unauthenticated.
4. **User permission snapshot**: The export handler captures a serialized user permission snapshot that includes both user-level permission flags and record-level access group IDs.
5. **Export flag**: The snapshot's `permissionFlags.EXPORT_CSV` must be truthy.
6. **Record permission construction**: `records_permissions_for_auth` builds a `RunnerSchema` restricted to the records the user can read. The exporter then executes queries under these reduced permissions.
7. **Permission consistency checks during export**: Before each page of records and after each completed page, the exporter recomputes the permission snapshot and compares its hash against the snapshot taken at export start. If permissions changed, the export stops with a message directing the client to create a new export.

Important behavior verified from the source:

- Both `user_workspace_permissions_for_auth` and `records_permissions_for_auth` are invoked early to determine whether the authenticated user may export.
- The permission snapshot contains flattened access group mappings keyed by object ID, making later comparison fast and deterministic.
- Changes to record-level permissions are not silently allowed to continue an export; the change causes cancellation.

```mermaid
flowchart TD
    Start["Begin export"] --> Principal{"Auth token type allowed?"}
    Principal -->|No| RejectPrincipal["Reject non-API agent or unsupported token"]
    Principal -->|Yes| RequestToken["Validate request token"]
    RequestToken --> UserSnapshot["Compute user workspace permission snapshot"]
    UserSnapshot --> HasFlag{"EXPORT_CSV flag set?"}
    HasFlag -->|No| NoExportPermission["Forbidden"]
    HasFlag --> RecordSnap["Load flat metadata and build record permissions"]
    RecordSnap --> RedisLease["Acquire single-active Redis lease"]
    RedisLease --> Loop["While exporting..."]
    Loop --> CheckPermissions["Recompute snapshot hash"]
    CheckPermissions -->|Changed| Cancel["Cancel export"]
    CheckPermissions -->|Unchanged| Continue["Continue exporting"]
```

**Diagram sources**
- [record_export.rs:148-312](file://rust/crates/server/src/query/record_export.rs#L148-L312)
- [record_export.rs:663-788](file://rust/crates/server/src/query/record_export.rs#L663-L788)

**Section sources**
- [record_export.rs:148-312](file://rust/crates/server/src/query/record_export.rs#L148-L312)
- [record_export.rs:663-788](file://rust/crates/server/src/query/record_export.rs#L663-L788)

## Lease Lifecycle

### Single-Active Export Per Workspace

Only one export may run concurrently in a given workspace. The lock is stored in Redis with a key derived from the global Redis cache prefix, the workspace ID, and the constant suffix `record-export:active`. The key format is:

- With no Redis cache prefix: `{workspaceId}:record-export:active`
- With a configured prefix: `<prefix>:<{workspaceId}>:record-export:active`

The acquisition uses a Lua-equivalent SET operation with `NX` (set if absent) and `PX` (milliseconds TTL). The TTL is `RECORD_EXPORT_CONNECTION_TTL_MS`, defined as 30 seconds. If another export already holds the key, the attempt fails with a conflict response instructing the client to wait.

### Redis Lua Operations

Three Redis operations form the lease contract:

| Operation | Effect | Condition |
|---|---|---|
| Acquire lease | Sets the workspace export key atomically to the newly generated export UUID | Only when key does not exist |
| Renew lease | Extends expiry of the key | Only if current value equals the calling export UUID |
| Release lease | Deletes the key | Only if current value equals the calling export UUID |

This pattern ensures that lease renewal is safe across processes and avoids accidentally releasing another process’s lease.

### Heartbeat and Cancellation

After starting, the export spawns a heartbeat loop that runs every five seconds. Each iteration:

1. Attempts to renew the Redis lease.
2. Stops renewing if renewal fails or the heartbeat channel is closed.
3. Notifies a cancellation channel when the lease is lost.

The main export task races between:

- Completion within `RECORD_EXPORT_MAX_DURATION`.
- Loss of the Redis lease.

On timeout, the client receives a user-facing message indicating that the export took too long. On lease loss, it receives a message that the export was interrupted.

```mermaid
stateDiagram-v2
    [*] --> Attempting
    Attempting --> Running : "Acquired Redis lease"
    Attempting --> Failed : "Another export holds key"
    Running --> Renewing : "Every 5 seconds"
    Renewing --> Running : "Renew successful"
    Renewing --> Lost : "Renew failed"
    Running --> Completed : "All pages written"
    Running --> TimedOut : "Exceeded maximum duration"
    Running --> Failed : "Worker dropped"
    Completed --> Released
    TimedOut --> Released
    Failed --> Released
    Lost --> Released
```

**Diagram sources**
- [record_export.rs:184-312](file://rust/crates/server/src/query/record_export.rs#L184-L312)
- [record_export.rs:1167-1235](file://rust/crates/server/src/query/record_export.rs#L1167-L1235)

**Section sources**
- [record_export.rs:184-312](file://rust/crates/server/src/query/record_export.rs#L184-L312)
- [record_export.rs:1167-1235](file://rust/crates/server/src/query/record_export.rs#L1167-L1235)
- [record_export.rs:1237-1264](file://rust/crates/server/src/query/record_export.rs#L1237-L1264)

## CSV Generation and Streaming

### Page Size and Count Strategy

The exporter uses `RECORD_EXPORT_PAGE_SIZE`, which is 1000 records per page. It also supports pagination cursors, advancing `after` until `has_next_page` becomes false.

Before writing rows, the exporter first computes a total record count using `find_many` with `first: 0` and `include_total_count: true`. The count itself flows through the standard runner pipeline, including filters, ordering, and row-access security predicates. If the count cannot be materialized as a bounded `usize`, the export fails.

### Bypassing QUERY_MAX_RECORDS

Normal user-facing queries use `QUERY_MAX_RECORDS` as their upper limit unless explicitly overridden. The export code sets `should_bypass_query_max_records: true` on `FindManyArgs`. In `find_many.rs`:

| Flag state | Effective page limit |
|---|---|
| False | `QUERY_MAX_RECORDS` |
| True | Fixed page size of `1000` |

This confirms the intended design: export pagination is not constrained by the application-wide record query cap, although page size remains capped at 1000 per request.

### Column Resolution

Column resolution starts with an always-included `id` column. Additional columns come from caller-provided field metadata IDs. Validation ensures:

- The selected fields belong to the specified object metadata.
- Selected fields are still active.
- Field list contains no duplicates.
- There are no more than 500 field IDs.
- Optional filter is either null or an object.
- Optional order-by array is either null or contains no more than 50 entries.

Relation handling has specific rules:

- `MorphRelation` fields generate exported columns for their target relation fields rather than exporting the morph reference directly.
- Other relations are exported only when they are many-to-one relations, and are exported as `TargetName Id`.
- Columns constructed without an original `FlatFieldMetadata` include name and label data supplied by the builder.

### Streaming Write

Rows are encoded into an in-memory `String` buffer sized at `CSV_BUFFER_BYTES`, which is 64 KB. Each time the buffer reaches this capacity, it is written to the backing writer. After pagination completes, any remaining buffer content is flushed.

A running byte counter enforces `RECORD_EXPORT_MAX_FILE_BYTES`, which is approximately 1 GB. Writing past this threshold raises a file-size failure.

```mermaid
flowchart TD
    BuildColumns["Build export columns"] --> CreatePending["Insert core.file row<br/>status = PENDING"]
    CreatePending --> OpenWriter["Start FileStorage write<br/>text/csv"]
    OpenWriter --> CountPages["Count matching records"]
    CountPages --> Header["Append CSV header"]
    Header --> PageLoop{"Has next page?"}
    PageLoop -->|Yes| QueryPage["Run find_many<br/>with cursor and page size"]
    QueryPage --> EncodeRow["Encode row values"]
    EncodeRow --> BufferCheck{"Buffer >= 64 KB<br/>or end-of-chunk?"}
    BufferCheck -->|Yes| FlushBuffer["Write buffer to storage"]
    FlushBuffer --> UpdateProgress["Update progress percentage"]
    UpdateProgress --> PageLoop
    BufferCheck -->|No| PageLoop
    PageLoop -->|No| FinishWriter["Finish writer"]
    FinishWriter --> Complete["Set status = UPLOADED"]
```

**Diagram sources**
- [record_export.rs:312-533](file://rust/crates/server/src/query/record_export.rs#L312-L533)
- [find_many.rs:384-389](file://rust/crates/server/src/query/runner/find_many.rs#L384-L389)

**Section sources**
- [record_export.rs:312-533](file://rust/crates/server/src/query/record_export.rs#L312-L533)
- [find_many.rs:384-389](file://rust/crates/server/src/query/runner/find_many.rs#L384-L389)

## File Storage and Lifecycle

### Location

Exports live under the standard application and the dedicated `FileFolder::RecordExport` folder. The resource path inside storage is `{export_id}.csv`.

For file metadata:

- `core.file.id` is the export UUID.
- `core.file.path` is `record-export/{resource_path}`.
- `core.file.mimeType` is initially `application/octet-stream` while pending, then `text/csv` after successful completion.
- `core.file.status` progresses from `PENDING` to `UPLOADED`.
- `core.file.settings` marks temporary files and stores download claim state.

### Atomic Completion

Completion is an atomic conditional update:

```sql
UPDATE core.file
SET status = 'UPLOADED',
    size = $3,
    mimeType = 'text/csv'
WHERE id = $1
  AND "workspaceId" = $2
  AND path = $4
  AND status = 'PENDING'
```

If exactly one row is affected, completion succeeds. Otherwise, it fails. This prevents race conditions where multiple concurrent writers could claim the same export as complete.

### One-Time Consumption Through Metadata Change

The download phase performs an atomic claimed-state update on `core.file`. It sets `downloadClaimed` to `true` only when:

- The file record exists.
- Its `workspaceId` matches.
- It belongs to the correct path.
- Its `mimeType` is `text/csv`.
- Its `deletedAt` is null.
- Its `status` is `UPLOADED`.
- `settings.downloadClaimed` is not already `true`.

Because the download URL contains a short-lived JWT and the file’s claimed flag is persisted, downloading once consumes the right to use that token for further downloads. An attempt to reuse a downloaded-but-not-expired token yields a conflict response: “This export download has already started or expired.”

### Automatic Cleanup

Cleanup runs when the file is not kept:

1. Export lifecycle drop releases the Redis lease.
2. If `keep_file` is false, it deletes the storage file if present.
3. It deletes the corresponding `core.file` metadata row.

When a download begins, a cleanup guard is registered on the HTTP response body stream. When the response drops—whether the client finishes successfully, disconnects, or errors—the cleanup routine attempts to delete the exported file.

There is a subtle difference from the requirement text “auto-deletion when the file is not kept”:

- The general export lifecycle deletes the file when `keep_file` is false.
- During a successful download, `subscription.mark_download_ready()` sets `keep_file` to true, preventing automatic lifetime deletion.
- However, the HTTP response’s `Drop` trigger still requests deletion after the response ends.
- The actual deletion function tolerates missing storage files and is therefore designed to remove leftover metadata after a partial or cancelled download, even though a fully downloaded file would already have had its storage cleaned up earlier.

### Folder Configuration

`FileFolder::RecordExport` is explicitly allowed for:

- MIME type filtering (`text/csv`).
- Cache control, which returns `no-store` for exports.
- Explicit routing through the download handler.
- Specialized error formatting that returns structured JSON instead of an empty response.

```mermaid
flowchart TD
    PENDING["core.file status = PENDING"] --> COMPLETED["core.file status = UPLOADED<br/>mime = text/csv"]
    COMPLETED --> TOKEN["JWT download token issued<br/>TTL ~60 seconds"]
    TOKEN --> CLAIMED["downloadClaimed = true"]
    CLAIMED --> STREAMING["Stream CSV from FileStorage"]
    STREAMING --> CLEANUP["Response Drop triggers cleanup"]
    CLEANUP --> DELETED["Delete file and metadata<br/>if not already removed"]
    ERROR["Export error or cancellation"] --> RELEASE["Release Redis lease"]
    RELEASE --> DELETE["Delete temporary export file"]
```

**Diagram sources**
- [record_export.rs:635-679](file://rust/crates/server/src/query/record_export.rs#L635-L679)
- [record_export.rs:711-788](file://rust/crates/server/src/query/record_export.rs#L711-L788)
- [file/mod.rs:360-584](file://rust/crates/server/src/file/mod.rs#L360-L584)
- [folder.rs:1-15](file://rust/crates/server/src/file/folder.rs#L1-L15)
- [folder.rs:79-150](file://rust/crates/server/src/file/folder.rs#L79-L150)

**Section sources**
- [record_export.rs:635-679](file://rust/crates/server/src/query/record_export.rs#L635-L679)
- [record_export.rs:1237-1264](file://rust/crates/server/src/query/record_export.rs#L1237-L1264)
- [file/mod.rs:360-584](file://rust/crates/server/src/file/mod.rs#L360-L584)
- [folder.rs:1-15](file://rust/crates/server/src/file/folder.rs#L1-L15)
- [folder.rs:79-150](file://rust/crates/server/src/file/folder.rs#L79-L150)

## Download Authentication and Consumption

### Short-Lived Signed Tokens

The download token is a JWT signed as `TokenType::File` with a TTL of `RECORD_EXPORT_DOWNLOAD_TOKEN_TTL_SECONDS`, which is 60 seconds. The payload includes:

| Claim | Meaning |
|---|---|
| `purpose` | Must be `"record-export"` |
| `sub` | The export’s workspace ID |
| `workspaceId` | The expected workspace scope |
| `fileId` | The export ID passed in the URL |
| `requestTokenHash` | Hash of the original authorization token |
| `permissionsHash` | Snapshot hash of export permissions at creation |
| `filename` | Original suggested filename |

API-key users include `apiKeyId`; regular users include `userWorkspaceId`, `workspaceMemberId`, and an application ID field set to null.

### Token Verification

The file downloader verifies:

- The JWT is valid.
- Expiration applies for record exports.
- The path and file ID match.
- The token subject matches the requested workspace.
- The route recognizes `record-export` as a valid folder.
- The request carries a valid authorization header or session token.
- The requester matches the export’s authentication context.
- API-key exports require a matching API key ID.
- Regular-user exports match the workspace member identifiers and reject tokens whose application ID is populated.
- Current permission snapshots still equal the expected hash.

After initial validation, the file is retrieved, and validation is performed again before streaming begins. Any change since token issuance invalidates the request.

### One-Time Consumption Semantics

The implementation enforces one-time consumption primarily through the database-level `downloadClaimed` flag. Once a download succeeds enough to claim the file, repeated attempts are rejected with a conflict response. If the token expires before consumption, the download fails because expiration checking applies to record exports.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant FileHandler as "/file/record-export/{id}"
    participant Authz as "validate_export_download"
    participant DB as "core.file"
    participant Storage as "FileStorage"
    
    Client->>FileHandler: GET /file/record-export/export_uuid?token=jwt
    FileHandler->>FileHandler: Parse folder and UUID
    FileHandler->>FileHandler: Verify JWT expiration and fields
    FileHandler->>Authz: Validate token, auth context, permissions
    Authz->>Authz: Recompute permission snapshot hash
    Authz-->>FileHandler: OK or forbidden
    FileHandler->>DB: Atomic UPDATE ... SET downloadClaimed=true
    DB-->>FileHandler: Row only if not already claimed
    FileHandler->>Storage: Open read stream
    Storage-->>FileHandler: Data stream
    FileHandler->>Client: Streaming CSV
    FileHandler->>FileHandler: Drop triggers cleanup
```

**Diagram sources**
- [record_export.rs:711-788](file://rust/crates/server/src/query/record_export.rs#L711-L788)
- [file/mod.rs:398-584](file://rust/crates/server/src/file/mod.rs#L398-L584)

**Section sources**
- [record_export.rs:711-788](file://rust/crates/server/src/query/record_export.rs#L711-L788)
- [file/mod.rs:162-584](file://rust/crates/server/src/file/mod.rs#L162-L584)

## Error Handling and Cleanup

### Export Progress Reporting

During export, the client receives `RecordExportUpdate` events containing:

| Field | Initial state | Normal progression | Completion |
|---|---|---|---|
| `id` | Export UUID | Unchanged | Unchanged |
| `filename` | Object singular name plus `.csv` | Unchanged | Unchanged |
| `progress` | 0 | Increments toward 99 | 100 |
| `errorMessage` | null | null | Present on failure |
| `downloadPath` | null | null | Present on success |

Progress is calculated as `(processed_count * 100) / total_count`, capped at 99% until the final step. Because `total_count` comes from the query runner, unusual scenarios such as a zero total or a non-finite divisor do not crash the exporter; `unwrap_or_default()` provides a fallback.

### Failure Modes

| Category | Conditions | Client-visible result |
|---|---|---|
| Forbidden | Missing workspace, unauthorized token, missing request token, insufficient export permission | GraphQL error |
| Conflict | Another export currently holds the Redis lease | Conflict GraphQL error |
| Not found | Unknown object metadata, unknown field metadata | GraphQL error |
| User input | Bad UUIDs, duplicate fields, too many fields, malformed filter or ordering | GraphQL validation/user-input error |
| Timeout | Export longer than `RECORD_EXPORT_MAX_DURATION` | Progress 0 with message about taking too long |
| Lease lost | Redis connection dropped or lease renewed by another process | Message about interruption |
| File too large | Accumulated bytes exceed ~1 GB | Generic failure with specific size-exceeded message |
| Storage unavailable | Writer or finish operation fails | Generic failure |
| Download forbidden | Changed permissions, wrong session, expired or mismatched token | Structured JSON error |
| Download already consumed | Claimed flag is already true | Conflict response |
| Download missing | File or metadata not found | NOT_FOUND response |

### Cleanup Responsibilities

Multiple cleanup paths exist because failures can happen at several layers:

| Component | Cleanup action |
|---|---|
| Export lifecycle drop | Releases Redis lease; deletes export file if not kept |
| Failed writer | Aborts the underlying writer |
| Download response drop | Attempts to delete export file and metadata |
| Upload helper | De-duplicates existing storage deletions and removes metadata atomically |
| Invalidation cases | Deletes the export when permission changes invalidate a partially consumed download |

**Section sources**
- [record_export.rs:312-533](file://rust/crates/server/src/query/record_export.rs#L312-L533)
- [record_export.rs:711-788](file://rust/crates/server/src/query/record_export.rs#L711-L788)
- [record_export.rs:1237-1264](file://rust/crates/server/src/query/record_export.rs#L1237-L1264)
- [file/mod.rs:360-584](file://rust/crates/server/src/file/mod.rs#L360-L584)

## Security Considerations

### Authorization Boundary

Exports operate under the permissions granted to the requesting principal. Row-level security, field selection validation, relation restrictions, and record-read permission checks remain enforced through the query runner. Changing permissions mid-export is explicitly detected and cancels the operation.

### Session Binding

Download links bind to:

- Workspace scope.
- File identifier.
- Token type and associated credentials (API key or workspace member identifiers).
- Hash of the original authorization bearer token or session token.
- Permission snapshot hash.

This prevents reuse of export download URLs across sessions.

### Path Safety

Paths are validated in several places:

- Relative paths are sanitized.
- Record export filenames are normalized to ASCII alphanumerics, hyphens, underscores, and a trailing `.csv`.
- Stored file paths are checked to prevent traversal outside the expected folder.
- MIME types are validated against allowed types per folder.

### Token Risk

The download token TTL is short (60 seconds). However, unlike standard internal signed URLs, the primary one-time protection for exports is the persistent `downloadClaimed` flag rather than pure token expiration alone. This means expiring the token reduces risk, but the database flag ensures that a successful download cannot be repeatedly served by re-requesting within the TTL window.

**Section sources**
- [record_export.rs:148-312](file://rust/crates/server/src/query/record_export.rs#L148-L312)
- [record_export.rs:711-788](file://rust/crates/server/src/query/record_export.rs#L711-L788)
- [file/mod.rs:162-584](file://rust/crates/server/src/file/mod.rs#L162-L584)
- [file/mod.rs:602-660](file://rust/crates/server/src/file/mod.rs#L602-L660)

## Operational Behavior

### Concurrency Model

- One export per workspace due to the Redis lease.
- Background export processing is isolated from the GraphQL subscriber by spawning a Tokio task.
- Updates are delivered via a bounded Tokio mpsc channel with capacity 4.
- Progress updates are sent over an SSE stream backed by `async-stream`.
- Multiple independent components manage async tasks: heartbeat, lease loss notification, lifecycle cleanup, and download cleanup.

### File Growth Limits

The exporter tracks accumulated byte size across chunks and rejects writes exceeding approximately 1 GB. This protects storage backends from very large export payloads.

### Pagination Behavior

Pagination continues while `page_info.has_next_page` is true. The implementation guards against identical cursor advancement, returning a generic failure if the next page cursor equals the previous cursor. This prevents infinite loops if the underlying data changes unpredictably during export.

### Relationship Handling

Relations exported as IDs are constrained to many-to-one relationships. Morph relations expand into the concrete related objects referenced by the morph target, and those targets are themselves filtered to active non-head morph relation fields.

### Dependencies

The server crate depends explicitly on `futures-util` version `0.3`. The evidence shows this dependency declared in `rust/crates/server/Cargo.toml`. In `rust/crates/server/src/file/mod.rs`, the file router imports `futures_util::StreamExt`, confirming usage for streaming file responses.

**Section sources**
- [server Cargo.toml:19-45](file://rust/crates/server/Cargo.toml#L19-L45)
- [file/mod.rs:24-37](file://rust/crates/server/src/file/mod.rs#L24-L37)
- [record_export.rs:1-20](file://rust/crates/server/src/query/record_export.rs#L1-L20)
- [record_export.rs:469-533](file://rust/crates/server/src/query/record_export.rs#L469-L533)

## Known Limitations

| Area | Current behavior | Implication |
|---|---|---|
| Query count cap | Exports bypass `QUERY_MAX_RECORDS` | Exports can retrieve more than ordinary queries, but page size remains fixed at 1000. |
| Maximum file size | Approximately 1 GB | Large datasets beyond this limit fail with a size-related message. |
| Concurrent exports | One active export per workspace | Clients must retry after waiting; retries receive a conflict while another export is active. |
| Lease durability | 30-second Redis TTL with periodic renewal | Long-running exports depend on successful heartbeat renewal. |
| Download replayability | Atomic claimed flag applied once | A token may be unusable after one successful download attempt, even if still within the JWT TTL. |
| Permission drift detection | Checks snapshot hash at boundaries around page reads | Mid-query permission changes cancel the export rather than adapting it. |
| Temporary file handling | Uses `isTemporaryFile` metadata plus cleanup logic | Partially written or failed exports are candidates for background cleanup. |
| Filename sanitization | Replaces non-safe characters with underscores | Original filenames provided by object metadata can be normalized before use as attachment names. |

**Section sources**
- [find_many.rs:384-389](file://rust/crates/server/src/query/runner/find_many.rs#L384-L389)
- [record_export.rs:312-533](file://rust/crates/server/src/query/record_export.rs#L312-L533)
- [record_export.rs:184-312](file://rust/crates/server/src/query/record_export.rs#L184-L312)
- [file/mod.rs:398-584](file://rust/crates/server/src/file/mod.rs#L398-L584)