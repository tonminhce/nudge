# File Organization & Management

<cite>
**Referenced Files in This Document**   
- [mod.rs](file://rust/crates/server/src/file/mod.rs)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [validation.rs](file://rust/crates/server/src/file/validation.rs)
- [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [mime.rs](file://rust/crates/server/src/file/mime.rs)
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
10. [Appendices](#appendices)

## Introduction
This document explains Nudge’s higher-level file organization and management system. It sits above concrete storage backends and provides:

- A folder-based path model that namespaces files by workspace, application, semantic folder, and resource path.
- A uniform storage service that abstracts local disk and S3-compatible storage behind one interface.
- Secure upload flows, signed download URLs, MIME validation, SVG sanitization, and access controls tied to workspaces.
- Lifecycle semantics for pending uploads, completed files, temporary files, exports, and scheduled cleanup.

The main consumers are HTTP routes, GraphQL operations, background workers, and administrative scripts; they should never reach into backend-specific storage directly.

## Project Structure
The relevant code is organized under `rust/crates/server/src/file`:

```mermaid
graph TB
  subgraph "File System Layer"
    FILE_MOD["file/mod.rs<br/>HTTP router, URL signing, download, workspace flags"]
    STORAGE["file/storage.rs<br/>FileStorage API, Location validation, move/delete"]
    FOLDER["file/folder.rs<br/>Folder enum, allowed MIME, size limits, cache policy"]
    UPLOAD["file/upload.rs<br/>Upload target flow, completion, cleanup scheduler"]
    VALIDATION["file/validation.rs<br/>Path safety, extensions, pending paths"]
    SANITIZER["file/sanitizer.rs<br/>SVG allowlist sanitizer"]
    MIME["file/mime.rs<br/>Content sniffing and extension mapping"]
  end

  ROUTER["Axum Router"] --> FILE_MOD
  FILE_MOD --> UPLOAD
  FILE_MOD --> STORAGE
  UPLOAD --> STORAGE
  STORAGE --> FOLDER
  UPLOAD --> FOLDER
  UPLOAD --> VALIDATION
  UPLOAD --> MIME
  UPLOAD --> SANITIZER
```

**Diagram sources**
- [mod.rs:126-143](file://rust/crates/server/src/file/mod.rs#L126-L143)
- [storage.rs:206-386](file://rust/crates/server/src/file/storage.rs#L206-L386)
- [folder.rs:5-140](file://rust/crates/server/src/file/folder.rs#L5-L140)
- [upload.rs:200-240](file://rust/crates/server/src/file/upload.rs#L200-L240)
- [validation.rs:31-218](file://rust/crates/server/src/file/validation.rs#L31-L218)

The layer design is intentionally shallow:

- `folder.rs` defines the namespace.
- `validation.rs` rejects unsafe or malformed paths before any backend call.
- `storage.rs` constructs canonical storage paths and enforces cross-location constraints.
- `upload.rs` coordinates metadata, storage writes, completion validation, and cleanup.
- `mime.rs` and `sanitizer.rs` provide security-oriented content processing during upload completion.
- `mod.rs` exposes signed URL creation and the download route.

No domain logic in business services should bypass this stack. That includes imports to raw storage, database-only record manipulation, or direct URL generation without signed tokens.

**Section sources**
- [mod.rs:1-18](file://rust/crates/server/src/file/mod.rs#L1-L18)
- [folder.rs:5-140](file://rust/crates/server/src/file/folder.rs#L5-L140)
- [validation.rs:1-218](file://rust/crates/server/src/file/validation.rs#L1-L218)

## Core Components

### Folder Model
`FileFolder` is the central abstraction over where a file belongs. It encodes:

| Aspect | Behavior |
|---|---|
| Folder identity | Enum with explicit string identifiers such as `core-picture`, `files-field`, `record-export`, and others. |
| Path pattern | Each folder contributes a leading directory prefix under stored paths. |
| Allowed MIME types | Some folders restrict formats (for example, images only), while others accept all MIME types. |
| Extension rules | Build outputs, source files, and dependency packages have specific allowed suffixes. |
| Size limits | Some folders, notably core pictures, have stricter limits than the default maximum. |
| Expiration control | Certain folders ignore signed URL expiration; most enforce it. |
| Cache headers | Exports use `no-store`; reusable assets may be immutable or publicly cached. |

#### Valid Folder Categories
| Category | Examples | Purpose |
|---|---|---|
| Direct-upload folders | Files field, workflow, email attachment, agent chat, email image, app tarball, core picture | Clients create an upload target and then upload data. |
| Dedicated-completion folders | App tarball, core picture | Completion is restricted to a specialized mutation. |
| Export and lifecycle folders | Record export, workspace data export, generated SDK client, dependencies | Usually short-lived, sensitive, or system-generated. |
| Workspace-scoped content | Source, built logic/front components, public asset, DPA | Tied to workspace and application context. |

New file types should add a new enum variant rather than using ad hoc strings. If the folder has special validation, size limits, MIME restrictions, caching, or completion behavior, update both the folder enum and any matching logic.

```mermaid
classDiagram
    class FileFolder {
        <<enum>>
        +RecordExport
        +CorePicture
        +AgentChat
        +BuiltLogicFunction
        +BuiltFrontComponent
        +PublicAsset
        +Source
        +FilesField
        +Dependencies
        +Workflow
        +EmailAttachment
        +EmailImage
        +AppTarball
        +GeneratedSdkClient
        +Dpa
        +WorkspaceDataExport
        +as_str() str
        +parse(value) FileFolder?
        +pattern() str
        +from_path(path) FileFolder?
        +ignores_expiration_token() bool
        +cache_control() str?
        +allowed_mime_types() str[]?
        +allows_mime_type(mime) bool
        +allowed_extensions() str[]?
        +max_file_size_bytes() u64
    }
```

**Diagram sources**
- [folder.rs:5-140](file://rust/crates/server/src/file/folder.rs#L5-L140)

**Section sources**
- [folder.rs:5-194](file://rust/crates/server/src/file/folder.rs#L5-L194)

### Storage Address Model
Files are addressed hierarchically:

```text
{workspace_id}/{application_universal_identifier}/{folder}/{resource_path}
```

Key concepts:

- **`FileLocation`** is not a physical path; it is an immutable address composed of workspace ID, application universal identifier, and folder.
- **`resource_path`** is a user-controlled path inside the folder namespace.
- **`FileStorage::storage_path`** collapses them into one backend path.
- The filesystem tree uses workspace/application scoping for isolation.
- There are no explicit parent-folder tables; “parent” is expressed by `resource_path`, typically including the record, field, or entity identifier when applicable.
- The “virtual folder” concept is implemented through the enum-driven prefixes rather than nested filesystem tables.

```mermaid
flowchart TD
    Start["Client or service calls FileStorage API"] --> Validate["Validate resource path against folder policy"]
    Validate --> Construct["Construct storage path:<br/>workspace / application / folder / resource"]
    Construct --> PrefixCheck{"Does constructed path stay under expected prefix?"}
    PrefixCheck -->|Yes| Backend["Call Local or S3 driver"]
    PrefixCheck -->|No| Deny["Return AccessDenied or InvalidPath"]
```

**Diagram sources**
- [storage.rs:216-386](file://rust/crates/server/src/file/storage.rs#L216-L386)

**Section sources**
- [storage.rs:14-23](file://rust/crates/server/src/file/storage.rs#L14-L23)
- [storage.rs:216-386](file://rust/crates/server/src/file/storage.rs#L216-L386)

### Storage Service Interface
`FileStorage` is the only high-level contract callers should use. Its responsibilities include:

| Operation | Meaning |
|---|---|
| `start_write(location, resource_path, content_type)` | Creates a writer backed by local or S3. |
| `metadata(location, resource_path)` | Reads size and optional checksum from storage. |
| `read_prefix(location, resource_path, byte_count)` | Reads bytes for content sniffing or small preview logic. |
| `open_read(location, resource_path, start, length)` | Streams a range of file bytes. |
| `move_file(from, from_resource_path, to, to_resource_path, if_match_checksum?)` | Moves or renames a file with optional checksum verification. |
| `delete_file(location, resource_path)` | Deletes a backend resource. |
| `presigned_upload_url(...)` | Produces backend-signed upload URL when supported. |
| `presigned_download_url(...)` | Produces backend-signed download URL when supported. |

All methods validate the requested resource path first, then delegate to `RawDriver`. This keeps drivers simple and keeps validation centralized.

```mermaid
classDiagram
    class FileStorage {
        -ValidatedDriver driver
        +new(driver)
        +resource_path(folder, relative_path) String
        +storage_path(location, resource_path) String
        +validate(location, resource_path) String
        +start_write(location, resource_path, content_type) Writer
        +metadata(location, resource_path) StoredFile?
        +read_prefix(location, resource_path, byte_count) Vec<u8>
        +open_read(location, resource_path, start, length) Body
        +move_file(from, from_path, to, to_path, if_match_checksum) void
        +delete_file(location, resource_path) void
        +presigned_upload_url(location, resource_path, content_type, content_length, expires) String?
        +presigned_download_url(location, resource_path, expires, content_type, disposition, cache_control) String?
    }

    class StoredFile {
        +size u64
        +checksum String?
    }

    FileStorage --> StoredFile : "returns"
```

**Diagram sources**
- [storage.rs:14-23](file://rust/crates/server/src/file/storage.rs#L14-L23)
- [storage.rs:206-386](file://rust/crates/server/src/file/storage.rs#L206-L386)

**Section sources**
- [storage.rs:14-386](file://rust/crates/server/src/file/storage.rs#L14-L386)

## Architecture Overview

### Upload Architecture
Nudge separates upload preparation, transport, and completion. For direct-upload folders:

1. Create an upload target with filename, declared size, and folder.
2. Insert a pending row with status `PENDING` and temporary settings.
3. Obtain either:
   - An S3 presigned upload URL, or
   - A tokenized server-side upload route.
4. Client uploads content to the determined destination.
5. On successful transport, complete the upload.
6. Completion validates size, content type, MIME consistency, optionally sanitizes SVG, moves pending bytes to their final location, updates the database, and returns a signed download URL.

```mermaid
sequenceDiagram
    participant Caller as "GraphQL/REST Caller"
    participant Upload as "Upload Logic"
    participant DB as "Database"
    participant Storage as "FileStorage"
    participant Backed as "Local/S3 Driver"
    participant Signer as "Signed URL Builder"

    Caller->>Upload: "create_file_upload(workspace, filename, size, folder)"
    Upload->>DB: "Insert PENDING file record"
    Upload->>Storage: "Prepare presigned upload URL if supported"
    Storage->>Backed: "S3 presigned upload URL"
    Backed-->>Storage: "Presigned URL or None"
    Upload-->>Caller: "{fileId, uploadUrl, contentType, expiresAt}"

    Caller->>Storage: "PUT uploaded bytes to uploadUrl"
    Storage->>Backed: "Write bytes"

    Caller->>Upload: "complete_file_upload(fileId, dedicated_folder?)"
    Upload->>DB: "Read file record"
    Upload->>Storage: "Read pending bytes and metadata"
    Upload->>Storage: "Optional SVG sanitization"
    Upload->>Storage: "Move pending path to final path"
    Storage->>Backed: "Rename file"
    Upload->>DB: "Update status to UPLOADED"
    Upload->>Signer: "Create signed download URL"
    Signer-->>Upload: "Signed URL"
    Upload-->>Caller: "{id, path, size, createdAt, url}"
```

**Diagram sources**
- [upload.rs:238-295](file://rust/crates/server/src/file/upload.rs#L238-L295)
- [upload.rs:305-406](file://rust/crates/server/src/file/upload.rs#L305-L406)
- [upload.rs:681-720](file://rust/crates/server/src/file/upload.rs#L681-L720)
- [upload.rs:725-770](file://rust/crates/server/src/file/upload.rs#L725-L770)
- [upload.rs:775-1030](file://rust/crates/server/src/file/upload.rs#L775-L1030)
- [mod.rs:39-111](file://rust/crates/server/src/file/mod.rs#L39-L111)

### Download Architecture
Downloads require a signed token for most folders. The download handler:

1. Parses the folder and file ID from the path.
2. Verifies the JWT payload and expiration policy.
3. Finds the corresponding file record, ensuring it is uploaded, undeleted, application-owned, and path-scoped correctly.
4. Validates MIME against the folder policy.
5. Prefers a backend presigned download URL.
6. Falls back to streaming range responses from local or S3.

```mermaid
sequenceDiagram
    participant Browser as "Browser or Client"
    participant Server as "Download Handler"
    participant Auth as "JWT Validator"
    participant DB as "Database"
    participant Storage as "FileStorage"
    participant Driver as "Local/S3 Driver"

    Browser->>Server: "GET /file/{folder}/{fileId}?token=..."
    Server->>Auth: "Verify typed token and expiration"
    Auth-->>Server: "Decoded payload"
    Server->>DB: "Lookup file by id, workspace, status, folder pattern"
    DB-->>Server: "size, path, mimeType, application"
    Server->>Storage: "Try presigned download URL"
    Storage->>Driver: "Backend signed URL"
    Driver-->>Storage: "URL or None"
    alt Backend signed URL available
      Storage-->>Server: "Redirect URL"
    else No backend signed URL
      Server->>Storage: "Open ranged read"
      Storage->>Driver: "Stream bytes with range"
      Driver-->>Storage: "Byte stream"
    end
    Server-->>Browser: "Response or redirect"
```

**Diagram sources**
- [mod.rs:126-143](file://rust/crates/server/src/file/mod.rs#L126-L143)
- [mod.rs:145-340](file://rust/crates/server/src/file/mod.rs#L145-L340)
- [storage.rs:314-345](file://rust/crates/server/src/file/storage.rs#L314-L345)

## Detailed Component Analysis

### Path Validation and Security
Path validation runs at multiple layers:

1. **Low-level storage path assertion:** Blocks empty values, null bytes, backslashes, absolute paths, traversal, and filenames consisting only of `.`, `/`, or empty segments.
2. **Resource path validation:** Requires relative paths, safe segments, valid lengths, no empty segments, no current-directory segment, and controlled character sets.
3. **Extension validation:** Applies folder-specific allowed extension lists.
4. **Storage-prefix enforcement:** Ensures constructed paths remain under `{workspace_id}/{application_universal_identifier}/{folder}/`.

This layered defense prevents accidental escape, traversal, unauthorized namespace writes, and unsafe file names.

```mermaid
flowchart TD
    Input["Incoming resource path"] --> CheckEmpty["Reject empty/null/backslash/absolute/traversal"]
    CheckEmpty --> SegmentCheck["Check slashes, trailing slash, dot segment, max lengths"]
    SegmentCheck --> ExtensionPolicy["Apply folder-specific extension rules"]
    ExtensionPolicy --> StorageBuild["Build full storage path"]
    StorageBuild --> PrefixGuard{"Under expected workspace/application/folder prefix?"}
    PrefixGuard -->|No| DenyAccess["AccessDenied"]
    PrefixGuard -->|Yes| SafePath["Accept and forward to driver"]
```

**Diagram sources**
- [validation.rs:31-218](file://rust/crates/server/src/file/validation.rs#L31-L218)
- [storage.rs:228-258](file://rust/crates/server/src/file/storage.rs#L228-L258)

**Section sources**
- [validation.rs:31-218](file://rust/crates/server/src/file/validation.rs#L31-L218)
- [storage.rs:228-258](file://rust/crates/server/src/file/storage.rs#L228-L258)

### Folder Resolution and Parent-Child Relationships
Folders are not implemented as explicit hierarchical parent pointers in a relational table. Instead:

- `FileFolder` provides the top-level semantic bucket.
- `resource_path` carries subpath information. For example, files fields use a field identifier combined with the generated name.
- `FileFolder::from_path` parses the first segment to infer which bucket a stored path belongs to.
- Temporary uploads use a hidden `.pending` prefix before promotion to the final path.

Conceptually, a resource path can represent child items because it can contain additional segments. However, there is no recursive folder traversal API in the current high-level surface. Any custom hierarchy must be modeled through chosen patterns in `resource_path`.

```mermaid
flowchart LR
    Bucket["FileFolder"] --> ResourcePath["resource_path"]
    ResourcePath --> ChildA["e.g., field-id/generated-name.ext"]
    ResourcePath --> ChildB["other logical children"]
    Pending[".pending/file-id/resource_path"] --> Promote["Final path on completion"]
```

**Diagram sources**
- [folder.rs:100-140](file://rust/crates/server/src/file/folder.rs#L100-L140)
- [validation.rs:179-218](file://rust/crates/server/src/file/validation.rs#L179-L218)
- [upload.rs:560-670](file://rust/crates/server/src/file/upload.rs#L560-L670)

**Section sources**
- [folder.rs:80-140](file://rust/crates/server/src/file/folder.rs#L80-L140)
- [validation.rs:179-218](file://rust/crates/server/src/file/validation.rs#L179-L218)

### Content Processing During Upload
During upload completion:

- Declared size must match backend-reported size.
- Bytes are sniffer-checked from the pending object.
- Extension vs. detected MIME mismatch can fail fast for sensitive types.
- Non-SVG files rely on extension-to-MIME rules.
- SVG files up to the configurable limit are read, parsed, sanitized against an allowed tag/attribute list, rewritten, and revalidated.
- The processed bytes are moved atomically from pending to the final path.

This ensures clients cannot place arbitrary executable or dangerous content through trusted paths, while still accepting common image/document shapes when consistent with their intended MIME type.

```mermaid
flowchart TD
    Begin["Complete pending upload"] --> ReadPending["Read pending bytes and metadata"]
    ReadPending --> SizeCheck{"Size within limits?"}
    SizeCheck -->|No| RejectSize["Reject size mismatch"]
    SizeCheck -->|Yes| Sniff["Sniff content for MIME/extension"]
    Sniff --> MimeTypeAllowed{"MIME allowed by folder?"}
    MimeTypeAllowed -->|No| RejectMime["Reject MIME"]
    MimeTypeAllowed -->|Yes| SvgCheck{"Is SVG under sanitize limit?"}
    SvgCheck -->|Yes| Sanitize["Allowlist-parse and rewrite SVG"]
    SvgCheck -->|No| MoveBytes["Skip sanitization"]
    Sanitize --> MoveBytes
    MoveBytes["Move pending path to final path"] --> UpdateStatus["Set status UPLOADED"]
    UpdateStatus --> ReturnUrl["Return signed download URL"]
```

**Diagram sources**
- [upload.rs:789-1030](file://rust/crates/server/src/file/upload.rs#L789-L1030)
- [mime.rs:1-63](file://rust/crates/server/src/file/mime.rs#L1-L63)
- [sanitizer.rs:1-59](file://rust/crates/server/src/file/sanitizer.rs#L1-L59)

**Section sources**
- [upload.rs:775-1030](file://rust/crates/server/src/file/upload.rs#L775-L1030)
- [mime.rs:1-63](file://rust/crates/server/src/file/mime.rs#L1-L63)
- [sanitizer.rs:1-59](file://rust/crates/server/src/file/sanitizer.rs#L1-L59)

### Access Control and Signed Downloads
File downloads are protected through signed URLs and workspace-scoped database queries:

- Token payloads carry workspace ID, file ID, and a subject tied to the workspace.
- Tokens can be required or ignored depending on folder policy.
- Database selection joins workspace, application, file, and status filters.
- Suspended workspaces block access except for permitted core picture paths.
- Download handlers verify MIME against folder policy and reject unsafe MIME values.

This means access is bound to both an expiring token and an in-memory/workspace-qualified record lookup.

```mermaid
flowchart TD
    Request["Signed download request"] --> ParseToken["Parse and verify JWT"]
    ParseToken --> PolicyCheck{"Folder requires expiration?"}
    PolicyCheck -->|Yes| RequireExp["Require token expiration"]
    PolicyCheck -->|No| SkipExp["Skip expiration requirement"]
    RequireExp --> Query["Query file record scoped by workspace, status, application, folder pattern"]
    SkipExp --> Query
    Query --> MimePolicy{"MIME allowed for folder?"}
    MimePolicy -->|No| NotFound["Return NOT FOUND"]
    MimePolicy -->|Yes| Deliver["Deliver via presigned URL or byte range"]
```

**Diagram sources**
- [mod.rs:145-340](file://rust/crates/server/src/file/mod.rs#L145-L340)
- [folder.rs:120-194](file://rust/crates/server/src/file/folder.rs#L120-L194)

**Section sources**
- [mod.rs:145-340](file://rust/crates/server/src/file/mod.rs#L145-L340)

### Lifecycle States
File records follow these conceptual states and flags:

| State/Flag | Meaning |
|---|---|
| `PENDING` | Upload target exists but content has not been confirmed yet. Temporary uploads may expire. |
| `UPLOADED` | Final state after successful completion and storage migration. |
| `isTemporaryFile` | Marks short-lived uploads or exported/temporary resources eligible for cleanup. |
| `expiresAt` | Optional expiry timestamp used to schedule removal of temporary uploaded content. |
| `deletedAt` | Soft-delete marker used during download filtering and some maintenance paths. |

There are also related workspace-level lifecycle hooks in the file module that mark workspace suspended and unsuspended states and set soft delete markers on individual files. These complement application-layer deletion and do not automatically erase underlying storage objects.

```mermaid
stateDiagram-v2
    [*] --> Pending : "Create upload target"
    Pending --> Uploaded : "Complete upload"
    Pending --> Reaped : "Cleanup expired pending files"
    Uploaded --> TempExpired : "Cleanup temporary uploaded files"
    Uploaded --> Deleted : "Soft delete record"
```

**Diagram sources**
- [upload.rs:775-1030](file://rust/crates/server/src/file/upload.rs#L775-L1030)
- [upload.rs:1277-1399](file://rust/crates/server/src/file/upload.rs#L1277-L1399)
- [mod.rs:665-721](file://rust/crates/server/src/file/mod.rs#L665-L721)

**Section sources**
- [upload.rs:1277-1399](file://rust/crates/server/src/file/upload.rs#L1277-L1399)
- [mod.rs:665-721](file://rust/crates/server/src/file/mod.rs#L665-L721)

## Dependency Analysis

```mermaid
graph TB
  Mod["file/mod.rs"] --> Folder["file/folder.rs"]
  Mod --> Storage["file/storage.rs"]
  Mod --> UploadMod["file/upload.rs"]

  Upload["file/upload.rs"] --> Storage
  Upload --> Validation["file/validation.rs"]
  Upload --> Mime["file/mime.rs"]
  Upload --> Sanitizer["file/sanitizer.rs"]

  Storage --> Validation
  Storage --> Folder

  Drivers["drivers/local, drivers/s3"] --> Storage
```

**Diagram sources**
- [storage.rs:14-17](file://rust/crates/server/src/file/storage.rs#L14-L17)
- [storage.rs:206-386](file://rust/crates/server/src/file/storage.rs#L206-L386)
- [upload.rs:200-240](file://rust/crates/server/src/file/upload.rs#L200-L240)
- [upload.rs:775-1030](file://rust/crates/server/src/file/upload.rs#L775-L1030)
- [mod.rs:145-340](file://rust/crates/server/src/file/mod.rs#L145-L340)

### Coupling and Cohesion
- `FileStorage` is cohesive around a single concern: constructing and validating storage addresses and delegating I/O.
- `FileFolder` is cohesive around static configuration per namespace bucket.
- `upload.rs` is the most coupled component because it connects HTTP requests, authentication, database rows, storage, MIME sniffing, and cleanup. Splitting helper responsibilities out of it reduces churn when adding new upload features.
- External coupling includes:
  - PostgreSQL pool for file and workspace metadata.
  - JWT service for signed tokens.
  - Environment variables for backend configuration.
  - Local filesystem or S3-compatible backend.

### Potential Circularity Risks
Currently, file modules form a directed dependency graph without circular import-style cycles. Keep folder, validation, and storage free of upload-specific business logic to avoid pulling routing or GraphQL concerns into lower layers.

**Section sources**
- [storage.rs:14-17](file://rust/crates/server/src/file/storage.rs#L14-L17)
- [upload.rs:200-240](file://rust/crates/server/src/file/upload.rs#L200-L240)

## Performance Considerations

- Streaming avoids loading large files fully into memory when receiving uploads.
- Range reads support partial content delivery for media playback and resume scenarios.
- SVG sanitization loads the entire sanitized fragment into memory up to its configured limit; oversized SVGs should be rejected early.
- Cleanup runs hourly and processes a bounded batch of stale rows.
- MIME sniffing reads a fixed prefix of content and therefore avoids scanning entire large objects unless needed.
- Presigned backend URLs reduce application load when the backend can serve files directly.
- Cache policies differ by folder: exports are not cached, while reusable images/components can benefit from immutable caching headers.

Practical guidance:

- Prefer presigned URLs for large or frequent transfers when configured.
- Keep resource path lengths reasonable to minimize metadata overhead and validation cost.
- Avoid unnecessary re-sniffing; reuse already validated MIME values when safe.
- Batch operations should still invoke the storage API exactly once per affected backend path instead of duplicating work across multiple layers.

[No sources needed since this section provides general guidance based on previously cited code behavior]

## Troubleshooting Guide

### Common Upload Failures
| Symptom | Likely Cause | Where to Investigate |
|---|---|---|
| Upload fails before bytes arrive | Target rejected because the folder does not permit direct upload, or declared size is invalid. | Upload target creation path. |
| Byte stream fails or upload incomplete | Client disconnected or chunk size exceeds expectations. | Upload body receiver loop. |
| Completed upload reports size mismatch | Backend reported a different size than the database declared size. | Completion validation path. |
| MIME mismatch error | Detected content does not match declared extension or is blocked by folder policy. | MIME sniffing and folder MIME policy. |
| SVG rejection | Disallowed tags, attributes, or oversized sanitized content. | SVG sanitizer. |
| “Already finalized” response | Status was already `UPLOADED` or the row was reaped. | Completion state checks. |
| Storage timeout | Completion waited too long for backend or database responses. | Timeout wrapper around completion. |

### Download Failures
| Symptom | Likely Cause | Where to Investigate |
|---|---|---|
| Forbidden response | Missing, expired, or incorrect token. | JWT verification and payload validation. |
| Not found | Row missing, deleted, wrong workspace, wrong status, wrong folder pattern, or backend object missing. | File query and storage metadata checks. |
| Wrong MIME served | MIME in database or path mismatch; handler applies header policy. | MIME header handling and folder policy. |
| Partial range failure | Invalid or unsatisfiable `Range` header. | Byte range parser. |
| Redirect to backend URL but link is expired | Presigned download URL expired. | Backend presigned URL lifetime. |

**Section sources**
- [upload.rs:238-406](file://rust/crates/server/src/file/upload.rs#L238-L406)
- [upload.rs:681-1030](file://rust/crates/server/src/file/upload.rs#L681-L1030)
- [mod.rs:145-340](file://rust/crates/server/src/file/mod.rs#L145-L340)
- [mime.rs:1-63](file://rust/crates/server/src/file/mime.rs#L1-L63)
- [sanitizer.rs:1-59](file://rust/crates/server/src/file/sanitizer.rs#L1-L59)

## Conclusion
Nudge’s file system is defined more by namespacing, validation, and lifecycle semantics than by a traditional filesystem table schema. The highest-value abstractions are:

- `FileFolder`, which captures bucket policy, security, and lifecycle characteristics.
- `FileLocation`, which ties storage addresses to workspace and application scope.
- `FileStorage`, which guarantees safe, validated operations regardless of local disk or S3 backend.
- The upload/completion pipeline, which treats pending bytes as transient, finalizes safely, and produces signed URLs.
- The cleanup pipeline, which removes stale or temporary storage objects tied to expired metadata.

When extending this system, prefer adding folder configuration or storage methods rather than creating parallel paths outside this layer.

## Appendices

### Practical Programming Patterns

The following examples describe how existing APIs should be used. Replace references to actual Rust code with appropriate function-call paths described here. Do not copy internal query text directly into application logic.

#### Move a File Between Folders
Use `FileStorage.move_file` with two distinct `FileLocation` objects:

1. Build the source `FileLocation` from the recorded workspace ID, application universal identifier, and original folder.
2. Compute the source `resource_path` by stripping the folder prefix from the stored path.
3. Build the destination `FileLocation` with the target folder.
4. Generate a destination `resource_path` according to the destination folder’s convention.
5. Call `move_file`. The method validates both paths and delegates to the backend’s rename operation.
6. If the backend supports conditional writes, pass the original checksum when you need optimistic concurrency.

Expected outcomes:

- Success moves the object only when both preconditions hold.
- Invalid path construction returns `InvalidPath`.
- Path escaping returns `AccessDenied`.
- Backend failures map to `PreconditionFailed` or `Backend`.

#### Batch Operations on Multiple Files
If moving or deleting many files:

- Resolve each file’s location independently.
- Preserve ordering or transaction-like intent at the caller level.
- Invoke `move_file` or `delete_file` for every object.
- Track successes and failures per item so partial success can be exposed clearly to the caller.
- Do not assume a database transaction covers backend storage changes.

Recommended batching considerations:

- Limit the number of concurrent backend operations to protect connection pools and rate limits.
- Retry transient backend errors with backoff where appropriate.
- Record enough context for audit logs: file ID, workspace ID, folder, old path, and new path.

#### Implement a Backup Procedure
For a reliable backup:

1. Identify files to back up using known folder patterns.
2. Read metadata through `FileStorage.metadata` to confirm size/checksum.
3. Use `FileStorage.open_read` to stream each file to the backup destination.
4. Optionally compute a secondary digest locally to detect corruption.
5. Record a backup manifest with file ID, workspace, folder, path, size, and checksum.
6. Treat backend errors as recoverable and retry limited times.
7. Never expose backend credentials from the server process during backup; keep backup systems read-only.

Because `FileStorage` can produce presigned download URLs when supported, a backup worker could download through signed URLs instead of proxying through the application server.

#### Migrate Data Between Storage Backends
To migrate between local and S3 storage:

1. Determine the current backend from environment configuration.
2. List files from the database using workspace/application boundaries.
3. For each file, construct `FileLocation` and `resource_path`.
4. Read bytes from the source backend through `FileStorage.open_read`.
5. Start a write to the destination backend through `FileStorage.start_write`.
6. Stream chunks and compare sizes/checksums where available.
7. Delete the source object only after successful destination verification.
8. Remove or archive the metadata record if the application permits source-side cleanup.

Risk controls:

- Run migrations for a subset first.
- Keep a replayable manifest.
- Avoid deleting source data until downstream consumers confirm success.
- Respect `FileFolder.allowed_mime_types` and `allowed_extensions` if applying policy during migration.

#### Maintain Efficiency Through Deduplication and Cleanup
Current implementation does not implement server-wide content deduplication. Files are identified primarily by storage path and upload session IDs. Deduplication would require:

- A content-hash index in addition to existing metadata.
- A decision rule for whether identical content should share a backend path.
- Careful handling of workspace scope and deletion.
- Atomic replace logic and robust rollback.

Until deduplication is added, efficiency should come from:

- Proper cleanup of pending, temporary, and exported files.
- Avoiding duplicate uploads by de-duplicating client-side when practical.
- Using presigned URLs to reduce server bandwidth.
- Caching immutable folders where cache headers permit.

### Cleanup Procedures
The built-in cleanup job identifies stale files using three categories:

1. Expired pending uploads older than a configured interval.
2. Record-export files older than a shorter interval.
3. Uploaded files marked as temporary with an `expiresAt` timestamp already passed.

It:

- Loads a bounded batch of rows.
- Resolves workspace and application metadata.
- Builds the exact storage locations.
- Deletes backend objects when appropriate.
- Removes the corresponding database rows or pending resources.

Operators running manual cleanup should follow the same logic:

- Filter by workspace, folder, status, timestamps, and `isTemporaryFile`.
- Resolve real storage paths.
- Delete backend content.
- Then remove metadata.

**Section sources**
- [upload.rs:1277-1399](file://rust/crates/server/src/file/upload.rs#L1277-L1399)
- [storage.rs:206-386](file://rust/crates/server/src/file/storage.rs#L206-L386)
- [folder.rs:5-194](file://rust/crates/server/src/file/folder.rs#L5-L194)