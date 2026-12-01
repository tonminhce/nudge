# File Management

<cite>
**Referenced Files in This Document**
- [file module](file://rust/crates/server/src/file/mod.rs)
- [storage abstraction](file://rust/crates/server/src/file/storage.rs)
- [upload controller](file://rust/crates/server/src/file/upload.rs)
- [path and extension validation](file://rust/crates/server/src/file/validation.rs)
- [MIME sniffing and policy](file://rust/crates/server/src/file/mime.rs)
- [SVG sanitizer](file://rust/crates/server/src/file/sanitizer.rs)
- [folder configuration](file://rust/crates/server/src/file/folder.rs)
- [local storage driver](file://rust/crates/server/src/file/drivers/local.rs)
- [Amazon S3 storage driver](file://rust/crates/server/src/file/drivers/s3.rs)
- [front-core client-side upload orchestration](file://rust/crates/front-core/src/file_upload.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Client-Side Upload Integration](#client-side-upload-integration)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
Nudge’s file management system provides a unified, workspace-isolated interface for storing files on either the local filesystem or Amazon S3. It covers end-to-end file handling: generating upload targets, validating incoming files, signing secure access URLs, enforcing MIME types and size limits, sanitizing SVG content, moving pending uploads into their final locations, serving downloaded files with proper headers and range support, and orchestrating client-side uploads through task-aware lifecycle helpers.

This document explains the multi-backend architecture, the backend and frontend upload workflow, signed URL generation via `FileUrlSigner`, directory isolation per workspace, metadata and status tracking, lifetime rules for pending and temporary files, cancellation semantics, and performance and security considerations for large files.

## Project Structure
The file subsystem lives under `rust/crates/server/src/file`. Its design separates routing, backend selection, validation, and storage-specific drivers; the corresponding client-side integration lives in `rust/crates/front-core/src/file_upload.rs`:

```mermaid
graph TB
    Routes["HTTP Routes"]
    Signer["FileUrlSigner"]
    UploadController["Upload Controller"]
    StorageLayer["FileStorage<br/>ValidatedDriver"]
    LocalDriver["Local Driver"]
    S3Driver["S3 Driver"]
    Validator["Path, Extension, Folder Rules"]
    MimeSniffer["MIME Sniffer & Policy"]
    Sanitizer["SVG Sanitizer"]
    Database["PostgreSQL File Metadata"]
    FrontendUpload["Front-End Upload Orchestration"]
    Client["Browser / Leptos Task"]

    Routes --> Signer
    Routes --> UploadController
    UploadController --> StorageLayer
    StorageLayer --> LocalDriver
    StorageLayer --> S3Driver
    UploadController --> Validator
    UploadController --> MimeSniffer
    UploadController --> Sanitizer
    UploadController --> Database
    Routes --> Database

    FrontendUpload --> UploadController
    Client --> FrontendUpload
```

**Diagram sources**
- [file module:16-97](file://rust/crates/server/src/file/mod.rs#L16-L97)
- [upload controller:208-232](file://rust/crates/server/src/file/upload.rs#L208-L232)
- [storage abstraction:236-367](file://rust/crates/server/src/file/storage.rs#L236-L367)
- [local storage driver:1-60](file://rust/crates/server/src/file/drivers/local.rs#L1-L60)
- [Amazon S3 storage driver:1-60](file://rust/crates/server/src/file/drivers/s3.rs#L1-L60)
- [path and extension validation:1-40](file://rust/crates/server/src/file/validation.rs#L1-L40)
- [MIME sniffing and policy:1-40](file://rust/crates/server/src/file/mime.rs#L1-L40)
- [SVG sanitizer:1-40](file://rust/crates/server/src/file/sanitizer.rs#L1-L40)
- [front-core file upload orchestration:1-140](file://rust/crates/front-core/src/file_upload.rs#L1-L140)

**Section sources**
- [file module:1-45](file://rust/crates/server/src/file/mod.rs#L1-L45)
- [upload controller:1-60](file://rust/crates/server/src/file/upload.rs#L1-L60)
- [front-core file upload orchestration:1-140](file://rust/crates/front-core/src/file_upload.rs#L1-L140)

## Core Components

### Unified Storage Abstraction
`FileStorage` is the public entry point. It composes `ValidatedDriver`, which wraps a concrete backend driver:

| Concept | Meaning |
| --- | --- |
| `FileLocation` | Workspace identifier, application universal identifier, and folder name. |
| `ValidatedDriver` | Validates every operation against a safe storage path before delegating to `LocalDriver` or `S3Driver`. |
| `RawDriver` | Holds one concrete backend at a time. |
| `Writer` | Abstract stream writer supporting `write`, `finish`, and `abort`. |
| `StorageError` | Normalized error type used across drivers. |

Key responsibilities:
- Build stable storage paths from workspace, application, folder, and resource path.
- Validate destination prefixes so writes cannot escape their workspace and application boundary.
- Delegate read, metadata, rename, delete, presigned URL generation, and streaming reads to drivers.

```mermaid
classDiagram
    class FileStorage {
        +resource_path(folder, relative_path) String
        +storage_path(location, resource_path) String
        +validate(location, resource_path) Result<String, StorageError>
        +start_write(location, resource_path, content_type) Writer
        +metadata(location, resource_path) StoredFile?
        +read_prefix(location, resource_path, byte_count) Vec<u8>
        +open_read(location, resource_path, start, length) Body
        +move_file(from, from_resource_path, to, to_resource_path, if_match_checksum)
        +delete_file(location, resource_path)
        +presigned_upload_url(location, resource_path, content_type, content_length, expires_in_secs) String?
        +presigned_download_url(location, resource_path, expires_in_secs, content_type, content_disposition, cache_control) String?
    }

    class ValidatedDriver {
        -raw RawDriver
        +new(raw)
        +start_write(file_path, content_type) Writer
        +metadata(file_path) StoredFile?
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, if_match_checksum)
        +delete(file_path)
        +presigned_upload_url(file_path, content_type, content_length, expires_in_secs) String?
        +presigned_download_url(file_path, expires_in_secs, content_type, content_disposition, cache_control) String?
    }

    class RawDriver {
        <<enum>>
    }

    class LocalDriver
    class S3Driver
    class Writer {
        +write(chunk)
        +finish()
        +abort()
    }

    FileStorage --> ValidatedDriver : "uses"
    ValidatedDriver --> RawDriver : "wraps"
    RawDriver <|-- LocalDriver
    RawDriver <|-- S3Driver
    ValidatedDriver --> Writer : "creates"
```

**Diagram sources**
- [storage abstraction:19-46](file://rust/crates/server/src/file/storage.rs#L19-L46)
- [storage abstraction:48-116](file://rust/crates/server/src/file/storage.rs#L48-L116)
- [storage abstraction:118-200](file://rust/crates/server/src/file/storage.rs#L118-L200)
- [storage abstraction:236-367](file://rust/crates/server/src/file/storage.rs#L236-L367)
- [local storage driver:1-60](file://rust/crates/server/src/file/drivers/local.rs#L1-L60)
- [Amazon S3 storage driver:1-60](file://rust/crates/server/src/file/drivers/s3.rs#L1-L60)

**Section sources**
- [storage abstraction:19-200](file://rust/crates/server/src/file/storage.rs#L19-L200)
- [storage abstraction:236-367](file://rust/crates/server/src/file/storage.rs#L236-L367)

### File Organization and Directory Isolation
File resources are organized by workspace, application, and folder:

| Level | Meaning | Security Role |
| --- | --- | --- |
| Workspace ID | Separates tenant data. | Enforced by both upload routing and download database queries. |
| Application Universal Identifier | Separates different applications within the same workspace. | Used to build storage path prefix. |
| Folder | Logical category such as core pictures, email attachments, exports, and source artifacts. | Controls allowed MIME types, extensions, maximum size, and cache behavior. |
| Resource Path | User-controlled fragment inside a folder; further sanitized. | Must pass validation helpers before reaching any backend. |

The concrete on-disk or cloud key path looks like:

`{workspace_id}/{application_universal_identifier}/{folder}/{resource_path}`

#### Core Picture Isolation
`core-picture` is a special case:
- Allowed MIME types are limited to common image formats including GIF, JPEG, PNG, SVG, and WebP.
- Default maximum size is 10 MB.
- Downloads use immutable caching headers and inline disposition for supported image types.
- During download, the database query additionally requires that the path starts with `core-picture/`.

#### Folders That Ignore Expiration
Some folders intentionally ignore expiration on their signed tokens:
- `core-picture`
- `public-asset`
- `email-image`

All other folders require a fresh token.

```mermaid
flowchart TD
    Start["Resolve FileLocation"]
    BuildPath["Build workspace/application/folder path"]
    ValidatePrefix["Ensure resulting path starts with expected workspace-application-folder prefix"]
    EscapeAttempt{"Does resolved path stay inside prefix?"}
    AllowedPath["Allow operation"]
    AccessDenied["Deny operation"]

    Start --> BuildPath
    BuildPath --> ValidatePrefix
    ValidatePrefix --> EscapeAttempt
    EscapeAttempt -->|Yes| AllowedPath
    EscapeAttempt -->|No| AccessDenied
```

**Diagram sources**
- [storage abstraction:236-281](file://rust/crates/server/src/file/storage.rs#L236-L281)
- [validation helpers:27-64](file://rust/crates/server/src/file/validation.rs#L27-L64)

**Section sources**
- [folder configuration:1-194](file://rust/crates/server/src/file/folder.rs#L1-L194)
- [storage abstraction:236-281](file://rust/crates/server/src/file/storage.rs#L236-L281)
- [file module:99-153](file://rust/crates/server/src/file/mod.rs#L99-L153)

### Content Validation, MIME Checking, Size Restrictions
Validation is layered:

1. **Folder rules**: Determines whether direct upload is allowed, MIME type restrictions, extension whitelist, and maximum size.
2. **Resource path validation**: Prevents absolute paths, null bytes, backslashes, traversal, illegal segments, and overly long or malformed filenames.
3. **Extension validation**: Ensures that non-empty resource paths include an extension and match folder-allowed extensions where applicable.
4. **Declared size validation**: Rejects empty or too-large initial size declarations.
5. **Streaming size verification**: Counts received bytes and rejects mismatches with the declared size.
6. **MIME sniffing**: Inspects the first several kilobytes to detect actual content rather than trusting client-provided types.
7. **Policy matching**: Rejects detected MIME types outside the folder’s allowed list.
8. **SVG sanitization**: Rewrites SVG content through a strict allowed-element and attribute policy before finalizing an SVG file.

```mermaid
flowchart TD
    Input["Upload Input"]
    FolderRules["Folder Rules<br/>Direct upload, MIME, extension, max size"]
    PathValidation["Path Validation<br/>Traversal, slashes, segment safety"]
    DeclaredSize["Declared Size Check"]
    Streaming["Stream Bytes<br/>Enforce Declared Size"]
    Sniff["MIME Sniff<br/>First 64 KiB"]
    Policy{"MIME Allowed by Folder?"}
    Svg{"Is SVG Under Size Limit?"}
    Sanitize["Sanitize SVG"]
    Finalize["Move and Set Status UPLOADED"]
    Error["User-Friendly Upload Error"]

    Input --> FolderRules
    FolderRules --> PathValidation
    PathValidation --> DeclaredSize
    DeclaredSize --> Streaming
    Streaming --> Sniff
    Sniff --> Policy
    Policy -->|No| Error
    Policy -->|Yes| Svg
    Svg -->|Yes| Sanitize
    Svg -->|No| Finalize
    Sanitize --> Finalize
```

**Diagram sources**
- [folder configuration:96-194](file://rust/crates/server/src/file/folder.rs#L96-L194)
- [path and extension validation:27-218](file://rust/crates/server/src/file/validation.rs#L27-L218)
- [upload controller:304-366](file://rust/crates/server/src/file/upload.rs#L304-L366)
- [upload controller:508-624](file://rust/crates/server/src/file/upload.rs#L508-L624)
- [MIME sniffing and policy:21-116](file://rust/crates/server/src/file/mime.rs#L21-L116)
- [SVG sanitizer:87-194](file://rust/crates/server/src/file/sanitizer.rs#L87-L194)

**Section sources**
- [folder configuration:1-194](file://rust/crates/server/src/file/folder.rs#L1-L194)
- [path and extension validation:1-218](file://rust/crates/server/src/file/validation.rs#L1-L218)
- [MIME sniffing and policy:1-116](file://rust/crates/server/src/file/mime.rs#L1-L116)
- [SVG sanitizer:1-194](file://rust/crates/server/src/file/sanitizer.rs#L1-L194)
- [upload controller:508-1070](file://rust/crates/server/src/file/upload.rs#L508-L1070)

### JWT-Based Signed URL Generation
`FileUrlSigner` generates secure short-lived URLs tied to a specific file and workspace. The token payload includes:
- `workspaceId`: the workspace that owns the file.
- `fileId`: the UUID of the file being accessed.
- `sub`: sub claim set to the workspace ID to bound the token to one workspace.

For picture downloads, the signer produces a path like `/file/core-picture/{id}?token={...}`. For other folders, `signed_url_in_folder` can be used directly.

```mermaid
sequenceDiagram
    participant Controller as "Finalize Upload"
    participant Signer as "FileUrlSigner"
    participant JwtService as "JWT Service"
    participant Client as "Browser or Client"

    Controller->>Signer: "signed_url(file_id, workspace_id)"
    Signer->>JwtService: "sign(payload, TokenType::File, expiration)"
    JwtService-->>Signer: "Token string"
    Signer-->>Controller: "/file/folder/file_id?token=..."

    Note over Controller,Signer: "Other folders use signed_url_in_folder"

    Client->>Client: "Store returned URL"
    Client->>Client: "Use URL when showing preview or loading content"
```

**Diagram sources**
- [file module:36-87](file://rust/crates/server/src/file/mod.rs#L36-L87)

**Section sources**
- [file module:36-97](file://rust/crates/server/src/file/mod.rs#L36-L97)

## Architecture Overview
The overall request flow combines authentication, authorization, storage selection, and response handling:

```mermaid
flowchart TD
    Request["Incoming File Request"]
    Route{"Route Type?"}
    Download["Download Handler"]
    UploadRoute["Upload Route"]
    Validation["Workspace, Folder, and Path Validation"]
    Storage["FileStorage"]
    Backend["Local or S3"]
    SignatureCheck["JWT Token Check"]
    Range["Byte Range Handling"]
    Response["Response with Headers and Body"]

    Request --> Route
    Route -->|Download| Download
    Route -->|Upload| UploadRoute

    Download --> SignatureCheck
    SignatureCheck --> Validation
    Validation --> Storage
    Storage --> Backend

    Storage -->|Presign URL exists| Response
    Storage -->|Direct read| Range
    Range --> Response

    UploadRoute --> Validation
    Validation --> Storage
    Storage --> Backend
```

**Diagram sources**
- [file module:89-97](file://rust/crates/server/src/file/mod.rs#L89-L97)
- [file module:99-200](file://rust/crates/server/src/file/mod.rs#L99-L200)
- [upload controller:201-236](file://rust/crates/server/src/file/upload.rs#L201-L236)
- [storage abstraction:236-367](file://rust/crates/server/src/file/storage.rs#L236-L367)

## Detailed Component Analysis

### File Upload Workflow
The upload flow begins when the caller requests an upload target, not by sending bytes directly to final storage. Nudge creates a temporary pending upload, then validates, sanitizes, and moves it after the client has finished writing.

High-level stages:
1. **Create upload target**: validate folder, size, filename extension, and generate either an S3 presigned URL or a server-side upload endpoint.
2. **Client upload**: send file bytes over HTTP using the tokenized URL.
3. **Receive and verify size**: stream chunks and enforce declared size limits.
4. **Sanitize SVG**: optionally read the beginning of the file and sanitize if it is an SVG.
5. **Sniff and validate MIME type**: compare detected MIME type with folder policy.
6. **Move and finalize**: move the pending file into its final location and update database status to uploaded.
7. **Return signed download URL**: use `FileUrlSigner` to produce a workspace-scoped token for secure access.

```mermaid
sequenceDiagram
    participant Client as "Caller"
    participant Controller as "Upload Controller"
    participant DB as "Database"
    participant Storage as "FileStorage"
    participant Backend as "Local or S3 Driver"

    Client->>Controller: "create_file_upload(workspace_id, filename, size, folder)"
    Controller->>DB: "Insert pending file record"
    Controller->>Storage: "Build storage path and validate workspace/application scope"
    alt "S3 presigned upload enabled"
        Storage->>Backend: "Generate presigned upload URL"
        Backend-->>Storage: "Signed URL"
        Storage-->>Controller: "UploadTarget"
    else "Server-mediated upload"
        Storage->>Storage: "No presigned URL"
        Controller->>Controller: "Return /file-upload/{file_id}?token"
    end

    Client->>Controller: "PUT /file-upload/{file_id}"
    Controller->>DB: "Load PENDING file row"
    Controller->>Storage: "Start write to .pending/resource"
    loop "Stream chunks"
        Controller->>Storage: "Write chunk"
        Storage->>Backend: "Write chunk"
    end
    Storage-->>Controller: "Finish upload"

    Client->>Controller: "complete_file_upload(workspace_id, file_id)"
    Controller->>Storage: "Read prefix and sniff MIME"
    Controller->>Controller: "Sanitize SVG if needed"
    Storage->>Backend: "Rename pending path to final path"
    Controller->>DB: "Update status to UPLOADED"
    Controller->>Controller: "Sign secure download URL"
    Controller-->>Client: "CompletedUpload with url"
```

**Diagram sources**
- [upload controller:304-366](file://rust/crates/server/src/file/upload.rs#L304-L366)
- [upload controller:368-455](file://rust/crates/server/src/file/upload.rs#L368-L455)
- [upload controller:508-624](file://rust/crates/server/src/file/upload.rs#L508-L624)
- [upload controller:901-1070](file://rust/crates/server/src/file/upload.rs#L901-L1070)
- [file module:36-97](file://rust/crates/server/src/file/mod.rs#L36-L97)

**Section sources**
- [upload controller:201-236](file://rust/crates/server/src/file/upload.rs#L201-L236)
- [upload controller:304-624](file://rust/crates/server/src/file/upload.rs#L304-L624)
- [upload controller:901-1161](file://rust/crates/server/src/file/upload.rs#L901-L1161)

### File Metadata and Record Association
Files are stored in the database with meaningful metadata:

| Field | Purpose |
| --- | --- |
| `id` | Stable file identifier. |
| `workspaceId` | Ties the file to one workspace. |
| `applicationId` | Associates the file with a workspace application. |
| `universalIdentifier` | Resolves the application directory scope from application lookup during access. |
| `path` | Full logical path including folder prefix. |
| `mimeType` | Canonical MIME type assigned after validation/sniffing. |
| `size` | Confirmed size after completion. |
| `status` | Upload lifecycle state such as pending or uploaded. |
| `settings` | Internal options such as temporary upload flags and optional uploader identity. |
| `contentSha256` | Optional checksum field present in the insert/update query. |
| `deletedAt` | Soft-deletion marker. |

During complete upload:
- The status transitions from pending to uploaded.
- MIME type and confirmed size are updated.
- A `contentSha256` value is included in the pending insertion but may remain unset when no checksum is provided by storage.
- Final responses include a signed download URL associated with the completed record.

Temporary file handling uses the `isTemporaryFile` setting so that already-uploaded records can take a fast signed-completion path without reading storage again. Completed uploads that lack a persistent record association receive a 24-hour `expiresAt` in the settings; stale temporary records are reclaimed by the cleanup loop.

**Section sources**
- [upload controller:128-160](file://rust/crates/server/src/file/upload.rs#L128-L160)
- [upload controller:457-506](file://rust/crates/server/src/file/upload.rs#L457-L506)
- [upload controller:1000-1070](file://rust/crates/server/src/file/upload.rs#L1000-L1070)

### File Download and Token Verification
The download route is `/file/{folder}/{id}` with a `token` query parameter:

1. Parse and validate the folder.
2. Require and parse the signed JWT.
3. Enforce expiration unless the folder ignores expiration tokens.
4. Extract `workspaceId`, `fileId`, and `sub` claims.
5. Query the database only when the file:
   - Exists.
   - Belongs to the claimed workspace.
   - Is not deleted.
   - Has `UPLOADED` status.
   - Is not an unregistered external attachment.
   - Is not a static asset.
   - Matches the requested folder pattern.
6. If S3 presigned download is available, return a redirect instead of streaming.
7. Otherwise, open a streaming range-backed response with appropriate headers.

```mermaid
flowchart TD
    Start["GET /file/{folder}/{id}?token=..."]
    ParseFolder["Parse folder and file ID"]
    ParseToken["Verify JWT"]
    Claims{"Claims contain fileId,<br/>workspaceId, sub?"}
    Lookup["Query file metadata joined to workspace and application"]
    FolderMatch{"Allowed MIME and folder pattern match?"}
    Presigned{"S3 presigned download URL?"}
    StreamRange["Open readable stream with Range support"]
    Response["200 OK, Partial Content, or Redirect"]
    Forbidden["403 Forbidden"]
    NotFound["404 Not Found"]

    Start --> ParseFolder
    ParseFolder --> ParseToken
    ParseToken --> Claims
    Claims -->|No| Forbidden
    Claims -->|Yes| Lookup
    Lookup --> FolderMatch
    FolderMatch -->|No| NotFound
    FolderMatch -->|Yes| Presigned
    Presigned -->|Yes| Response
    Presigned -->|No| StreamRange
    StreamRange --> Response
```

**Diagram sources**
- [file module:89-97](file://rust/crates/server/src/file/mod.rs#L89-L97)
- [file module:99-200](file://rust/crates/server/src/file/mod.rs#L99-L200)

**Section sources**
- [file module:89-97](file://rust/crates/server/src/file/mod.rs#L89-L97)
- [file module:99-200](file://rust/crates/server/src/file/mod.rs#L99-L200)

### Multi-Backend Storage Details

#### Local Filesystem Driver
The local driver maps storage keys to a configurable root directory:
- Requires the root to exist or creates it safely.
- Resolves readable and writable scopes by canonicalizing directories.
- Rejects symlinks in certain positions to prevent escaping the storage root.
- Verifies that resolved paths actually start inside the expected workspace/application/folder scope.
- Supports reading bytes, prefix reads, range-based streaming, renaming, deletion, and metadata inspection.

Security boundaries:
- Absolute path checks, parent-segment detection, null byte rejection, and trailing slash protection are enforced before any filesystem operation.
- Writable scope resolution walks each intermediate path component and denies operations if unexpected symlink escapes occur.
- Readable scope canonicalization ensures the resolved path is exactly where expected.

**Section sources**
- [local storage driver:1-60](file://rust/crates/server/src/file/drivers/local.rs#L1-L60)
- [local storage driver:60-199](file://rust/crates/server/src/file/drivers/local.rs#L60-L199)

#### Amazon S3 Driver
The S3 driver supports:
- Direct S3 endpoints or custom endpoints and presign base URLs.
- Credentials from environment variables for access key and secret.
- Bucket and region requirements validated during construction.
- Presigned upload URLs when enabled.
- Presigned download URLs with optional cache control and content disposition.
- Streaming body upload through a custom `S3Writer` integration.
- Conditional copy and integrity checks when possible.

Configuration inputs:
- `bucket`: required object storage bucket.
- `region`: required AWS region.
- `endpoint`: optional explicit endpoint URL.
- `presign_base`: optional separate base for signed URL generation.
- `presign_enabled`: feature flag for enabling pre-signed links.
- `credentials`: optional access key and secret pair.

Endpoint validation prevents unsafe schemes, embedded credentials, query strings, or fragments in configured endpoints.

**Section sources**
- [Amazon S3 storage driver:1-60](file://rust/crates/server/src/file/drivers/s3.rs#L1-L60)
- [Amazon S3 storage driver:117-175](file://rust/crates/server/src/file/drivers/s3.rs#L117-L175)

### Server-Side Upload Endpoint Behavior
The `/file-upload/{id}` PUT endpoint:
- Requires a valid `TokenType::FileUpload` JWT containing the correct `fileId`, `workspaceId`, and sub claim.
- Streams chunks and enforces declared size strictly.
- Rejects interrupted or oversized uploads.
- Writes to a `.pending/{file_id}/{resource_path}` path to avoid exposing incomplete files.

If S3 presigned upload URLs are available, the creation phase returns a cloud URL. If not, the client uploads to Nudge’s own server under the tokenized endpoint.

**Section sources**
- [upload controller:508-624](file://rust/crates/server/src/file/upload.rs#L508-L624)
- [upload controller:1-60](file://rust/crates/server/src/file/upload.rs#L1-L60)

### Cancellation Lifecycle and Tombstoning Rules
Cancellation is not merely a client signal; it is a guarded contract between frontend and backend.

#### Frontend Guard Contract
The front-end upload integration maintains an in-memory list of tracked upload IDs with phases:

| Phase | Meaning |
| --- | --- |
| `InFlight` | The upload was registered immediately after creation and is still active. |
| `Unattached` | The upload completed and was detached from its owning draft, so subsequent removals should cancel it. |

Key behaviors:
- Register the upload ID immediately after creation so component unmount, navigation, or draft removal can abort a pending PUT.
- Refuse cancellation attempts for rows recorded as belonging to another user; co-workers who are not the recorded uploader do not have permission to cancel the upstream user’s pending upload.
- Keep cancelled rows tombstoned until both staged (pending) and stored objects disappear.
- Claim only still-temporary, unexpired rows before expiry sweep removes them.
- Project FILES selections without asking for `fileId`; the serialized GraphQL result exposes id, path, size, createdAt, and url fields.

#### Backend Cancellation Semantics
The cancellation controller:
1. Loads the file row within the expected workspace.
2. Restricts cancellation to direct-upload folders.
3. Records the authenticated principal as an uploader identity and refuses a workspace co-worker whose identity does not match the recorded uploader.
4. Rejects already-cancellable uploads unless they are PENDING or temporarily uploaded records eligible for expiration.
5. Tombstones the row atomically while retaining the original uploader reference.
6. Deletes both the `.pending/...` staging copy and the final stored object.
7. Completes cleanup by removing fully tombstoned rows.

#### Pending Cleanup and Expiry Sweep
The background cleanup loop handles three main cases:
- **Stale pending uploads**: PENDING rows older than 24 hours become soft-deleted candidates and their staged and stored objects are removed.
- **Stale record exports**: Rows under `record-export/%` older than 1 hour are reclaimed.
- **Expired temporary files**: Uploaded rows with `isTemporaryFile=true` whose `expiresAt` has passed are reclaimed.

A completed upload missing a permanent record receives an `expiresAt` calculated at completion time; temporary files are therefore cleaned up after 24 hours even when the originating record no longer references them.

**Section sources**
- [upload controller:78-160](file://rust/crates/server/src/file/upload.rs#L78-L160)
- [upload controller:508-624](file://rust/crates/server/src/file/upload.rs#L508-L624)
- [upload controller:950-1130](file://rust/crates/server/src/file/upload.rs#L950-L1130)
- [upload controller:1580-1899](file://rust/crates/server/src/file/upload.rs#L1580-L1899)
- [front-core file upload orchestration:60-160](file://rust/crates/front-core/src/file_upload.rs#L60-L160)
- [front-core file upload orchestration:690-919](file://rust/crates/front-core/src/file_upload.rs#L690-L919)

### SVG Sanitization Process
Large or malicious SVGs can carry scripts or dangerous attributes. Nudge sanitizes pending SVGs with these rules:
- Reject document types.
- Require an `svg` root element.
- Only allow a curated set of elements and attributes.
- Drop unknown elements and suppressed attributes.
- Fail if XML is malformed, root is missing or unclosed, or element nesting becomes inconsistent.

The threshold for SVG processing is 3 MB. Requests larger than this reject sanitization even before upload, and the same limit applies during completion when reading the file back from storage.

**Section sources**
- [SVG sanitizer:1-194](file://rust/crates/server/src/file/sanitizer.rs#L1-L194)
- [SVG sanitizer:195-333](file://rust/crates/server/src/file/sanitizer.rs#L195-L333)
- [upload controller:21-36](file://rust/crates/server/src/file/upload.rs#L21-L36)

## Client-Side Upload Integration
The front-end upload system lives under `rust/crates/front-core/src/file_upload.rs` and integrates with Nudge’s GraphQL API:

| Symbol | Responsibility |
| --- | --- |
| `FileUploadTarget` | Upload target returned by create, carrying file ID, upload URL, content type, and expiration timestamp. |
| `CompletedFileUpload` | Finalized upload result containing record id, path, size, createdAt, and signed URL. |
| `FileUploadState` | Front-end UI state for queued, uploading, completed, failed, and cancelled phases. |
| `TrackedUpload` | In-memory lifecycle tracking for uploads that must survive draft changes or coordinate with component unmount. |
| `files_field_value` | Produces the upstream-compatible `{fileId, label, extension, url}` shape. |
| `sanitize_files_field_value` | Removes extra client-side fields and keeps only `fileId` and `label`. |
| `create_file_upload` | Executes `CreateFileUpload` for the `files-field` folder. |
| `complete_file_upload` | Executes `CompleteFileUpload` after transfer succeeds. |
| `abort_file_upload` | Executes `AbortFileUpload` when the user cancels. |
| `upload_file_with_progress` | Main WASM entry point that coordinates creation, XHR PUT, progress, cancellation, and completion. |
| `XhrUploadGuard` | RAII guard that cleans up XHR event listeners and aborts the network request when it drops before terminal completion. |

### Orchestration Flow
```mermaid
sequenceDiagram
    participant Component as "Leptos Component"
    participant Task as "Task or AbortSignal"
    participant Frontend as "front-core Upload Helpers"
    participant GraphQl as "GraphQL Client"
    participant Backend as "Upload Controller"
    participant Storage as "Local/S3 Storage"

    Component->>Frontend: "Start file upload"
    Frontend->>Frontend: "Validate files-field size"
    Frontend->>GraphQl: "create_file_upload"
    GraphQl->>Backend: "CreateFileUpload"
    Backend->>Storage: "Register pending upload"
    Backend-->>GraphQl: "UploadTarget"
    GraphQl-->>Frontend: "file_id, upload_url, content_type, expires_at"
    Frontend->>Frontend: "Register TrackedUpload(InFlight)"
    Frontend->>Frontend: "Call on_created(file_id)"
    Frontend->>Storage: "PUT upload_url with file contents"
    loop "progress events"
        Storage-->>Frontend: "loaded, total"
    end
    Frontend->>GraphQl: "complete_file_upload"
    GraphQl->>Backend: "CompleteFileUpload"
    Backend->>Storage: "Validate, sanitize, finalize"
    Backend-->>GraphQl: "CompletedFileUpload"
    GraphQl-->>Frontend: "{id, path, size, createdAt, url}"
    Frontend->>Frontend: "Mark TrackedUpload(Unattached)"
    Frontend->>Component: "Return signed URL"

    Note over Component,Frontend: "On unmount/navigation: cancel active states and invoke abort"
```

**Diagram sources**
- [front-core file upload orchestration:1-140](file://rust/crates/front-core/src/file_upload.rs#L1-L140)
- [front-core file upload orchestration:401-498](file://rust/crates/front-core/src/file_upload.rs#L401-L498)
- [front-core file upload orchestration:830-919](file://rust/crates/front-core/src/file_upload.rs#L830-L919)
- [upload controller:1-60](file://rust/crates/server/src/file/upload.rs#L1-L60)

### Cancellation Through Task Disposal
On the WASM path, `upload_file_with_progress` wires the browser `AbortSignal` to three points:
- Cancellation before creating the upload.
- Cancellation after the upload completes but before confirmation.
- Cancellation during network progress.

When any branch triggers cancellation, the helper calls `abort_file_upload` and surfaces `ClientError::Cancelled`. The `XhrUploadGuard` implements `Drop` to remove all XHR event listeners and call `request.abort()` if the request ended unexpectedly. This means that normal component unmount or navigation—when the owning component’s task is disposed—will tear down listeners and stop the ongoing PUT.

### Files Field Lifecycle Summary
Frontend and backend together implement a precise contract:

1. **Register immediately**: Create the server-side upload and register the ID while the frontend tracks it as in-flight.
2. **Cancel ownership**: An in-flight tracked upload is eligible for cleanup through `cleanup_upload_ids`; a detached but completed upload is eligible for removal by calling `abort_file_upload`.
3. **Reject unauthorized co-workers**: Backend refusal protects another user’s pending upload.
4. **Tombstone, then clean**: Cancelled rows are kept until both staged and final storage objects are gone; the cleanup loop eventually deletes fully tombstoned rows.
5. **Expose stable fields**: The finalized response projects id, path, size, createdAt, and url without requiring a raw `fileId` selection.

**Section sources**
- [front-core file upload orchestration:1-160](file://rust/crates/front-core/src/file_upload.rs#L1-L160)
- [front-core file upload orchestration:401-498](file://rust/crates/front-core/src/file_upload.rs#L401-L498)
- [front-core file upload orchestration:690-919](file://rust/crates/front-core/src/file_upload.rs#L690-L919)
- [upload controller:950-1130](file://rust/crates/server/src/file/upload.rs#L950-L1130)
- [upload controller:1740-1899](file://rust/crates/server/src/file/upload.rs#L1740-L1899)

## Dependency Analysis
```mermaid
graph LR
    Mod["file/mod.rs"]
    Upload["file/upload.rs"]
    Storage["file/storage.rs"]
    Drivers["file/drivers/*"]
    Validation["file/validation.rs"]
    Mime["file/mime.rs"]
    Sanitizer["file/sanitizer.rs"]
    Folder["file/folder.rs"]
    Jwt["auth/jwt_service.rs"]
    Db["Database"]
    FrontCore["front-core/file_upload.rs"]

    Mod --> Jwt
    Mod --> Storage
    Mod --> Folder
    Upload --> Storage
    Upload --> Validation
    Upload --> Mime
    Upload --> Sanitizer
    Upload --> Folder
    Upload --> Db
    Storage --> Drivers
    Storage --> Validation
    FrontCore --> Upload
```

**Diagram sources**
- [file module:1-45](file://rust/crates/server/src/file/mod.rs#L1-L45)
- [upload controller:1-60](file://rust/crates/server/src/file/upload.rs#L1-L60)
- [storage abstraction:1-60](file://rust/crates/server/src/file/storage.rs#L1-L60)
- [drivers mod](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [front-core file upload orchestration:1-40](file://rust/crates/front-core/src/file_upload.rs#L1-L40)

**Section sources**
- [file module:1-45](file://rust/crates/server/src/file/mod.rs#L1-L45)
- [drivers mod:1-2](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [front-core file upload orchestration:1-40](file://rust/crates/front-core/src/file_upload.rs#L1-L40)

## Performance Considerations

| Scenario | Behavior | Optimization Notes |
| --- | --- | --- |
| Large downloads | Uses `Content-Range` range parsing and streams partial content with `PARTIAL_CONTENT`. | Enables resumable clients and reduces memory pressure for big files. |
| S3 downloads | May return a 302 redirect to a presigned URL if enabled. | Offloads payload transfer to S3 while still requiring server-side file token authorization. |
| S3 uploads | Can use presigned upload URLs. | Reduces server bandwidth for large binaries. |
| Pending uploads | Written to isolated `.pending/` paths with atomic-looking rename to final location. | Prevents clients or scanners from seeing incomplete files. |
| SVG processing | Limited to 3 MB during sanitization. | Protects CPU from expensive XML rewriting and blocks oversized assets early. |
| Concurrent avatar signing | Batched concurrent signing for search avatar results. | Avoids sequential latency while remaining safe under async execution. |
| Cache headers | Immutable caching for most content types and no-store for exports. | Improves browser and CDN reuse for stable content while keeping sensitive exports fresh. |
| Client-side cancellation | XHR guard tears down event listeners and aborts the network request; tracked uploads coordinate with `abortFileUpload`. | Reduces wasted I/O when a user navigates away or a component unmounts. |
| Cleanup loop | Runs hourly, bounded batch sizes, and handles pending uploads, record exports, soft-deleted rows, and temporary file expiry. | Prevents indefinite retention of abandoned uploads and stale blobs. |

Important constants:
- Content sniffing uses up to 64 KiB.
- Complete upload deadline is bounded to reduce hanging work.
- Pending cleanup batch size controls periodic maintenance throughput.
- `MAX_FILES_FIELD_SIZE_BYTES` allows up to 1 GiB on the frontend side.
- Pending uploads, temporary files, and record exports have distinct age thresholds enforced by the cleanup loop.

**Section sources**
- [file module:47-66](file://rust/crates/server/src/file/mod.rs#L47-L66)
- [file module:155-197](file://rust/crates/server/src/file/mod.rs#L155-L197)
- [upload controller:21-36](file://rust/crates/server/src/file/upload.rs#L21-L36)
- [upload controller:901-986](file://rust/crates/server/src/file/upload.rs#L901-L986)
- [folder configuration:52-60](file://rust/crates/server/src/file/folder.rs#L52-L60)
- [front-core file upload orchestration:1-40](file://rust/crates/front-core/src/file_upload.rs#L1-L40)
- [front-core file upload orchestration:401-498](file://rust/crates/front-core/src/file_upload.rs#L401-L498)
- [upload controller:1850-1899](file://rust/crates/server/src/file/upload.rs#L1850-L1899)

## Troubleshooting Guide

### Storage Backend Configuration Problems

| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| Backend error during `file_storage` | Unsupported `STORAGE_TYPE` value. | Set to `local`, `s3`, or `s_3`. |
| S3 driver construction fails | Missing or invalid bucket or region. | Provide both `STORAGE_S3_NAME` and `STORAGE_S3_REGION`. |
| S3 endpoint rejected | Invalid scheme, user/password, query parameters, or fragment. | Configure endpoints using plain http/https without embedded credentials or query strings. |
| S3 credentials error | Credentials not configured for presigned URL operations. | Provide `STORAGE_S3_ACCESS_KEY_ID` and `STORAGE_S3_SECRET_ACCESS_KEY`. |
| No presigned URLs generated | Presigned URLs disabled or unavailable. | Confirm `STORAGE_S3_PRESIGNED_URL_ENABLED`; note that local drivers never produce presigned URLs. |

**Section sources**
- [upload controller:201-236](file://rust/crates/server/src/file/upload.rs#L201-L236)
- [Amazon S3 storage driver:91-116](file://rust/crates/server/src/file/drivers/s3.rs#L91-L116)
- [Amazon S3 storage driver:117-175](file://rust/crates/server/src/file/drivers/s3.rs#L117-L175)

### Upload Failure Patterns

| Symptom | Error Indicator | Cause and Fix |
| --- | --- | --- |
| Immediate size rejection | `FILE_TOO_LARGE` | Declared size is zero or exceeds folder maximum. Adjust client payload size or review folder limits. |
| SVG too large | `FILE_TOO_LARGE` with SVG message | Initial declaration exceeds the sanitizable SVG limit. Reduce file size or accept that large SVGs cannot be sanitized. |
| Field metadata upload rejected | Missing field identifiers for `files-field` | Provide either `fieldMetadataId` or `fieldMetadataUniversalIdentifier`. |
| File does not exist during upload | `FILE_NOT_FOUND` | The file ID is invalid, expired, or belongs to another workspace. Reinitiate the upload creation step. |
| Interrupted upload | Generic bad request or mismatch | Client dropped the connection or sent fewer/more bytes than declared. Retry after recreating the upload target. |
| Completed upload timed out | `STORAGE_TIMEOUT` | Storage backend was too slow during completion. Retry completion within the configured lifetime. |
| Cancellation timed out | `STORAGE_TIMEOUT` | Cancellation exceeded the bounded timeout. Retry after confirming the row was tombstoned. |
| Inconsistent storage state | `STORAGE_INCONSISTENT` | Backend did not confirm size, checksum, or existence after rewrite or cleanup. Retry after confirming backend health. |

**Section sources**
- [upload controller:115-174](file://rust/crates/server/src/file/upload.rs#L115-L174)
- [upload controller:304-366](file://rust/crates/server/src/file/upload.rs#L304-L366)
- [upload controller:508-624](file://rust/crates/server/src/file/upload.rs#L508-L624)
- [upload controller:986-1070](file://rust/crates/server/src/file/upload.rs#L986-L1070)
- [upload controller:1130-1161](file://rust/crates/server/src/file/upload.rs#L1130-L1161)
- [upload controller:1580-1899](file://rust/crates/server/src/file/upload.rs#L1580-L1899)

### Permission and Access Issues

| Symptom | Expected Status | Explanation |
| --- | --- | --- |
| Missing or invalid token | `FORBIDDEN` | Download requires a valid signed URL token. Generate a new token via completion or a dedicated signing operation. |
| Wrong file ID in token | `FORBIDDEN` | Token payload does not match requested file ID. Use the token issued for the exact file UUID. |
| Cross-workspace access attempt | `FORBIDDEN` or `NOT_FOUND` | Sub claim must match workspace, and download database query filters by workspace. |
| Expired token for restricted folder | `FORBIDDEN` | Folders other than core pictures, public assets, and email images ignore token expiration only when configured; many flows explicitly enforce expiration. |
| Wrong MIME type for folder | `NOT_FOUND` | Download handler verifies folder MIME policy. Ensure file metadata matches the requested folder constraints. |
| Path escapes workspace or application | `NOT_FOUND` or `ACCESS_DENIED` | Storage validation or driver scope checks reject unauthorized storage paths. |
| Unauthorized cancellation attempt | `BAD_REQUEST` or `FILE_NOT_FOUND` | A co-worker cannot cancel a pending upload recorded for another user. |
| Already attached record cannot be cancelled | `BAD_REQUEST` | Temporary files once attached to records transition away from cancellable pending state. |

**Section sources**
- [file module:99-153](file://rust/crates/server/src/file/mod.rs#L99-L153)
- [file module:424-435](file://rust/crates/server/src/file/mod.rs#L424-L435)
- [storage abstraction:236-281](file://rust/crates/server/src/file/storage.rs#L236-L281)
- [local storage driver:160-199](file://rust/crates/server/src/file/drivers/local.rs#L160-L199)
- [upload controller:950-1130](file://rust/crates/server/src/file/upload.rs#L950-L1130)

### Cancellation and Stale File Troubleshooting
| Symptom | Explanation | Action |
| --- | --- | --- |
| Client aborts but blob remains | Row was tombstoned, but storage cleanup has not yet removed the staging or final object. | Rely on the hourly cleanup loop or verify backend storage health; do not manually guess the storage path. |
| Another user cannot cancel upload | Backend refuses unauthorized `uploader` identities. | Do not expose cancellation to unrelated workspace users; cancellation is scoped to the recorded uploader. |
| Temporary file appears permanently | Expiration sweep needs the configured 24-hour window and successful claim-and-delete sequence. | Check server logs, database records with `isTemporaryFile`, and the cleanup loop output. |
| Cleanup reports failures | Storage object deletion failed but row tombstone succeeded, or vice versa. | Investigate the failing backend (local filesystem permissions or S3 access), then retry or repair the orphaned object. |

**Section sources**
- [upload controller:950-1130](file://rust/crates/server/src/file/upload.rs#L950-L1130)
- [upload controller:1740-1899](file://rust/crates/server/src/file/upload.rs#L1740-L1899)

## Conclusion
Nudge’s file management system combines clear workspace and application boundaries with a multi-backend storage layer. It separates temporary pending uploads from finalized records, enforces workspace-scoped JWT tokens for access, validates content aggressively, supports efficient streaming for both local and S3 storage, and adds a coordinated frontend lifecycle for task cancellation.

Production deployments should choose between server-mediated uploads and S3 presigned URLs based on expected payload sizes and infrastructure, configure folders with tight MIME and size policies, tune storage backend credentials correctly, and monitor timeouts and backend health because completion, sanitization, cancellation, and cleanup are synchronous-ish operations around storage I/O. The client-side helpers should register uploads immediately, track them until completion, and let task disposal or navigation trigger cancellation through the guard contract.