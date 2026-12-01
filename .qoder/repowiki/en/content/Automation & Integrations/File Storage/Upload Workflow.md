# Upload Workflow

<cite>
**Referenced Files in This Document**
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [rust/crates/server/src/file/upload.rs](file://rust/crates/server/src/file/upload.rs)
- [rust/crates/server/src/file/storage.rs](file://rust/crates/server/src/file/storage.rs)
- [rust/crates/server/src/file/validation.rs](file://rust/crates/server/src/file/validation.rs)
- [rust/crates/server/src/file/mime.rs](file://rust/crates/server/src/file/mime.rs)
- [rust/crates/server/src/file/sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [rust/crates/server/src/file/folder.rs](file://rust/crates/server/src/file/folder.rs)
- [rust/crates/server/src/file/drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [rust/crates/server/src/file/drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [README.md](file://README.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Client-Side Upload Implementation Guide](#client-side-upload-implementation-guide)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document explains Nudge’s file upload pipeline from the first client request to a permanently stored, signed download URL. It covers:

- How the server initializes routes and security for uploads and downloads.
- The two-step protocol: create an upload target, then perform a direct PUT upload.
- Streaming body handling designed for large files without loading them entirely into memory.
- MIME detection using magic bytes combined with filename extension policies.
- Security validation of paths, folder permissions, content types, SVG sanitization, and temporary-file expiration.
- Concurrent upload handling and session state through a pending-file database record.
- Resume-style recovery when uploads are interrupted but their pending record still exists.
- S3-backed multipart behavior at the driver layer.
- Practical guidance for implementing compatible client uploaders.

The implementation uses an asynchronous Rust stack with Axum HTTP routing, tokio I/O, sqlx Postgres access, and either local filesystem storage or S3-compatible object storage.

## Project Structure
Upload-related code is centered under the `file` module. It exposes router initialization and routes, upload orchestration, persistent session metadata, MIME inference, strict path validation, SVG sanitization, storage abstraction, and concrete local/S3 drivers. Download routing coexists alongside upload routing in the same file module entry point.

```mermaid
graph TB
  FileMod["file/mod.rs<br/>Router and signed download"] --> UploadMod["file/upload.rs<br/>Create, stream, complete, cleanup"]
  UploadMod --> StorageAbstraction["file/storage.rs<br/>FileStorage + ValidatedDriver"]
  UploadMod --> MimeDetection["file/mime.rs<br/>Content sniffing + extension policy"]
  UploadMod --> Validation["file/validation.rs<br/>Path safety + extension checks"]
  UploadMod --> Sanitizer["file/sanitizer.rs<br/>SVG allowlist sanitizer"]
  StorageAbstraction --> FolderDef["file/folder.rs<br/>Folder policy"]
  StorageAbstraction --> LocalDriver["file/drivers/local.rs<br/>Scoped filesystem writer"]
  StorageAbstraction --> S3Driver["file/drivers/s3.rs<br/>S3 multipart and presigns"]
```

**Diagram sources**
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [rust/crates/server/src/file/upload.rs](file://rust/crates/server/src/file/upload.rs)
- [rust/crates/server/src/file/storage.rs](file://rust/crates/server/src/file/storage.rs)
- [rust/crates/server/src/file/validation.rs](file://rust/crates/server/src/file/validation.rs)
- [rust/crates/server/src/file/mime.rs](file://rust/crates/server/src/file/mime.rs)
- [rust/crates/server/src/file/sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [rust/crates/server/src/file/folder.rs](file://rust/crates/server/src/file/folder.rs)
- [rust/crates/server/src/file/drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [rust/crates/server/src/file/drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)

**Section sources**
- [README.md:125-200](file://README.md#L125-L200)
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)

## Core Components
- **Upload router**: Registers the `/file-upload/{id}` PUT endpoint used by clients to upload data after a target is created.
- **Download router**: Signs secure, time-limited URLs for permanent file retrieval.
- **Upload lifecycle controller**: Creates pending file records, resolves storage locations, streams incoming bodies, and finalizes storage moves plus DB updates.
- **Storage abstraction**: Validates requested paths against workspace/application/folder boundaries and dispatches to local disk or S3.
- **Validation module**: Prevents traversal attacks, restricts path segments, and enforces allowed filename extensions per folder.
- **MIME detection module**: Detects file type from the initial byte buffer; falls back to filename extension and folder policy rules.
- **SVG sanitizer**: Applies a narrow XML/event-based allowlist to uploaded SVGs.
- **Folder policy**: Controls which folders support direct upload, which MIME types are permitted, maximum sizes, caching headers, and whether signed token expiration applies.
- **Local driver**: Performs scope-bound file operations on the filesystem with symlink defenses and canonical-path verification.
- **S3 driver**: Configures bucket, region, endpoints, presigned URLs, concurrent multipart parts, and optional conditional copy capabilities.

Key responsibilities:
- Separate transient upload state (in Postgres) from persisted data (local path or S3 key).
- Reject unsafe or misconfigured requests early.
- Avoid holding entire uploads in process memory when streaming through Axum.
- Produce signed download URLs only after completion.

**Section sources**
- [rust/crates/server/src/file/upload.rs:201-270](file://rust/crates/server/src/file/upload.rs#L201-L270)
- [rust/crates/server/src/file/storage.rs:1-120](file://rust/crates/server/src/file/storage.rs#L1-L120)
- [rust/crates/server/src/file/validation.rs:1-120](file://rust/crates/server/src/file/validation.rs#L1-L120)
- [rust/crates/server/src/file/mime.rs:1-90](file://rust/crates/server/src/file/mime.rs#L1-L90)
- [rust/crates/server/src/file/sanitizer.rs:1-50](file://rust/crates/server/src/file/sanitizer.rs#L1-L50)
- [rust/crates/server/src/file/folder.rs:1-194](file://rust/crates/server/src/file/folder.rs#L1-L194)
- [rust/crates/server/src/file/drivers/local.rs:1-80](file://rust/crates/server/src/file/drivers/local.rs#L1-L80)
- [rust/crates/server/src/file/drivers/s3.rs:1-80](file://rust/crates/server/src/file/drivers/s3.rs#L1-L80)

## Architecture Overview
At a high level:

1. The client asks the server to start an upload for a particular file name, size, and folder.
2. The server validates the folder, creates a temporary database row marked `PENDING`, picks a storage location, and returns a secure upload target containing either:
   - An S3-presigned URL.
   - Or a server-signed Nudge upload endpoint URL.
3. The client sends the actual upload body directly to that URL or endpoint.
4. After receiving all frames, the server verifies the total bytes match the declared size.
5. On completion, it sniffs and validates MIME type, optionally sanitizes SVG, atomically moves the storage artifact into its final path, updates status to `UPLOADED`, and returns a signed download URL.

```mermaid
sequenceDiagram
    participant Client as "Client uploader"
    participant UploadApi as "Upload controller"
    participant Database as "Postgres file session"
    participant Store as "Local/S3 driver"

    Client->>UploadApi: "Create file upload<br/>filename, size, folder"
    UploadApi->>Database: "Insert PENDING file row"
    UploadApi->>Store: "Validate destination path"
    Store-->>UploadApi: "Valid location confirmed"
    UploadApi-->>Client: "Upload target {fileId, uploadUrl, expiresAt}"

    Client->>Store: "PUT upload body to uploadUrl"
    Note over Store,Client: "Direct storage write when presigned URLs are enabled"
    Store-->>UploadApi: "Upload completes when client finishes"

    Client->>UploadApi: "Complete file upload<br/>fileId"
    UploadApi->>Database: "Read PENDING record"
    UploadApi->>Store: "Read pending size/prefix"
    UploadApi->>UploadApi: "MIME sniff + extension check"
    UploadApi->>Store: "Move pending → final path"
    UploadApi->>Database: "Mark UPLOADED"
    UploadApi-->>Client: "Completed upload with signed URL"
```

**Diagram sources**
- [rust/crates/server/src/file/upload.rs:232-305](file://rust/crates/server/src/file/upload.rs#L232-L305)
- [rust/crates/server/src/file/upload.rs:368-560](file://rust/crates/server/src/file/upload.rs#L368-L560)
- [rust/crates/server/src/file/upload.rs:560-740](file://rust/crates/server/src/file/upload.rs#L560-L740)
- [rust/crates/server/src/file/upload.rs:852-1090](file://rust/crates/server/src/file/upload.rs#L852-L1090)
- [rust/crates/server/src/file/storage.rs:200-386](file://rust/crates/server/src/file/storage.rs#L200-L386)

## Detailed Component Analysis

### Router and Signed Download Entry Point
The file module registers:
- A GET route for signed file downloads keyed by folder and identifier.
- Merge-in of upload routes from the upload module.

Download access requires:
- A valid folder parameter.
- A valid UUID identifier.
- A JWT-type signed token validated with expected claims.
- The file existing, belonging to the workspace, being `UPLOADED`, and not matching restricted static asset patterns.

Signed URL generation embeds workspace ID, file ID, and subject identity, then encodes them into a token issued by the application’s JWT service. Some folders ignore expiration in this route.

```mermaid
flowchart TD
  Start(["GET /file/{folder}/{id}"]) --> ParseFolder["Parse folder path"]
  ParseFolder --> ParseId["Parse file ID"]
  ParseId --> HasToken{"Has signed token?"}
  HasToken -->|No| Forbidden["Return FORBIDDEN"]
  HasToken --> VerifyJwt["Verify typed JWT<br/>workspace + file + subject"]
  VerifyJwt --> CheckClaims["Validate exp, fileId, workspaceId"]
  CheckClaims --> QueryFile["Query Postgres for file<br/>status, path, MIME, app"]
  QueryFile --> Exists{"Exists and approved?"}
  Exists -->|No| Forbidden
  Exists --> ServeFile["Stream from storage"]
```

**Diagram sources**
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)

**Section sources**
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)

### Upload Creation Flow
The creation API validates:
- Direct upload is enabled for the folder.
- Declared size is positive and within folder limits.
- Large SVGs are rejected before processing because sanitization has an explicit max-byte limit.
- The resulting filename combines a generated UUID and detected extension when available.
- Resource location is resolved differently for field-based uploads versus workspace-scoped uploads.
- A pending database row is inserted with status `PENDING`, size, and JSON settings indicating a temporary file.

The returned upload target contains:
- `fileId`: caller’s reference.
- `uploadUrl`: S3 presigned URL if supported, otherwise a server-signed Nudge endpoint.
- `contentType`: currently fixed to `application/octet-stream` for the direct upload protocol.
- `expiresAt`: computed from configured presigned URL lifetime.

If S3 presigned URLs are disabled, the server signs an internal JWT intended for the file-upload endpoint rather than returning a cloud provider URL.

**Section sources**
- [rust/crates/server/src/file/upload.rs:232-305](file://rust/crates/server/src/file/upload.rs#L232-L305)
- [rust/crates/server/src/file/upload.rs:305-560](file://rust/crates/server/src/file/upload.rs#L305-L560)

### Direct Streamed Upload Handling
When the client uploads to the server’s own endpoint:
- The handler parses the path ID.
- Requires and verifies a typed JWT for `FileUpload`.
- Matches the token’s `fileId` with the route parameter.
- Retrieves the workspace-scoped `PENDING` row by file ID.
- Ensures the row is still awaiting upload.
- Builds a destination for a `pending`-prefixed storage path.
- Streams the request body chunk-by-chunk while maintaining a running received byte count.
- Aborts the writer on any stream or decode error.
- Fails if the total number of chunks does not equal the declared size.

For S3, the driver can return a presigned upload URL so the client writes directly to object storage, reducing long-lived connection and memory pressure on the Nudge process.

**Section sources**
- [rust/crates/server/src/file/upload.rs:368-560](file://rust/crates/server/src/file/upload.rs#L368-L560)
- [rust/crates/server/src/file/storage.rs:1-199](file://rust/crates/server/src/file/storage.rs#L1-L199)
- [rust/crates/server/src/file/drivers/s3.rs:61-120](file://rust/crates/server/src/file/drivers/s3.rs#L61-L120)

### MIME Detection and Extension Policy
The MIME system follows a clear priority:

1. Content analysis (`sniff`) inspects the first several dozen bytes for known magic signatures, including images, video containers, audio formats, PDFs, archives, compressed data, executables, AVIF/HEIC/MOV/MP4 variants, and simple XML markup.
2. If content cannot be identified, filename extension is used.
3. Special policy mappings override common JavaScript files like `.ts`/`.tsx`.
4. If the declared extension maps to a detectable MIME type but content detection disagrees, the server treats that as a content-mismatch error rather than blindly trusting the extension.
5. Otherwise, detected MIME and extension are recorded. If neither provides strong evidence, `application/octet-stream` is used.

During completion, the first portion of the uploaded file is read from storage and passed through this detector again before moving the artifact to its permanent location. If MIME type is forbidden by folder policy, completion fails early.

```mermaid
flowchart TD
  Begin(["Read prefix buffer"]) --> Sniff["Magic-byte sniff"]
  Sniff --> Detected{"Content detected?"}
  Detected -->|Yes| ReturnSniff["Use detected mime + extension"]
  Detected -->|No| UseExt["Use filename extension"]
  UseExt --> PolicyCheck{"Policy mapping for TS?"}
  PolicyCheck -->|Yes| ReturnTS["Return TypeScript MIME"]
  PolicyCheck -->|No| ExtMap{"Extension maps to MIME?"}
  ExtMap -->|Yes| Detectable{"Is MIME detectable?"}
  Detectable -->|Yes| Conflict["Return content mismatch"]
  Detectable -->|No| ReturnExt["Return mapped MIME"]
  ExtMap -->|No| Default["Return octet-stream"]
```

**Diagram sources**
- [rust/crates/server/src/file/mime.rs:1-150](file://rust/crates/server/src/file/mime.rs#L1-L150)
- [rust/crates/server/src/file/mime.rs:200-322](file://rust/crates/server/src/file/mime.rs#L200-L322)

**Section sources**
- [rust/crates/server/src/file/mime.rs:1-120](file://rust/crates/server/src/file/mime.rs#L1-L120)
- [rust/crates/server/src/file/mime.rs:200-322](file://rust/crates/server/src/file/mime.rs#L200-L322)

### SVG Sanitization
SVG upload includes extra safety checks:
- There is an explicit constant limiting the maximum size of SVG content that can be sanitized.
- During completion, if the uploaded MIME type is `image/svg+xml`, the full pending file is read up to the sanitizable limit.
- The sanitizer rejects DOCTYPE declarations, enforces an XML root `<svg>` element, filters elements to a whitelisted set, removes dangerous attributes, and ensures the output is well-formed.
- After sanitization, the rewritten content replaces the pending file and is re-read to confirm metadata consistency.
- If the file becomes malformed during sanitization or fails size/ETAG-like metadata checks, completion errors rather than storing a suspicious SVG.

This means SVG resilience depends on both content validity and size constraints.

**Section sources**
- [rust/crates/server/src/file/upload.rs:20-25](file://rust/crates/server/src/file/upload.rs#L20-L25)
- [rust/crates/server/src/file/upload.rs:960-1060](file://rust/crates/server/src/file/upload.rs#L960-L1060)
- [rust/crates/server/src/file/sanitizer.rs:1-100](file://rust/crates/server/src/file/sanitizer.rs#L1-L100)

### Stored File Row Mapping to Core Schema Columns
A critical detail of the upload completion flow is how database rows are read from the core schema. `StoredFileRow` models columns selected by camelCase aliases such as `workspaceId`, `mimeType`, `applicationId`, and `createdAt`. Its fields use `#[sqlx(rename = "...")]` annotations to map those alias names into struct fields named with Rust snake_case convention. This ensures queries selecting CamelCase alias columns no longer fail due to missing snake_case column matches, and completion routines reliably receive workspace identifiers, MIME types, application identifiers, and timestamps.

The GraphQL projectors then expose the relevant completion shape:
- `createFileUpload` projects `UploadTarget` as `FileUploadTarget` with fields `fileId`, `uploadUrl`, `contentType`, and `expiresAt`.
- `completeFileUpload` projects `CompletedUpload` as `FileWithSignedUrl` with fields `id`, `path`, `size`, `createdAt`, and `url`.

This distinction separates the transient upload preparation step from the finalized, downloadable result.

**Section sources**
- [rust/crates/server/src/file/upload.rs:126-162](file://rust/crates/server/src/file/upload.rs#L126-L162)
- [rust/crates/server/src/file/upload.rs:1177-1235](file://rust/crates/server/src/file/upload.rs#L1177-L1235)

### Storage Path and Permission Security
Every operation on the storage abstraction goes through path validation:
- Empty paths and null bytes are rejected.
- Backslashes and absolute paths are rejected.
- Parent traversal segments like `..` are blocked.
- Segment length and allowed character sets are enforced.
- Storage paths must resolve inside the expected scope under workspace/application/folder hierarchy.
- Local driver adds additional protections such as rejecting symlinks in writable scope, validating directory components, and ensuring canonical paths do not escape the root.

These layers prevent directory traversal, unauthorized replacement of sibling files, and unsafe symbolic-link targets.

**Section sources**
- [rust/crates/server/src/file/validation.rs:1-218](file://rust/crates/server/src/file/validation.rs#L1-L218)
- [rust/crates/server/src/file/storage.rs:120-220](file://rust/crates/server/src/file/storage.rs#L120-L220)
- [rust/crates/server/src/file/drivers/local.rs:80-200](file://rust/crates/server/src/file/drivers/local.rs#L80-L200)

### Temporary File Sessions and Cleanup
Upload sessions are modeled by rows in the core file table:
- Pending rows are inserted with settings marking the file as temporary.
- The `isTemporaryFile` flag drives cleanup logic and signed-download behavior.
- Dedicated completion may apply to certain folders where completion has separate mutations.
- Stale cleanup runs periodically and handles three categories:
  - Expired pending uploads older than the pending upload max age.
  - Record export files older than their dedicated max age.
  - Uploaded temporary items with expiration timestamps in the past.

Deletion attempts are best-effort for some steps; the counter reports successful deletions. Staggered cleanup avoids locking the server when many stale records exist.

```mermaid
flowchart TD
  Cron["Periodic cleanup loop"] --> Query["List stale records"]
  Query --> Classify{"Type?"}
  Classify -->|Record export| DeleteExport["Delete storage and row"]
  Classify -->|Uploaded temporary| DeleteUploaded["Delete storage and row"]
  Classify -->|Pending stale| CleanPending["Delete pending storage artifacts and row"]
  DeleteExport --> Count["Increment deleted"]
  DeleteUploaded --> Count
  CleanPending --> Count
  Count --> Log["Log removed count or warnings"]
```

**Diagram sources**
- [rust/crates/server/src/file/upload.rs:1250-1411](file://rust/crates/server/src/file/upload.rs#L1250-L1411)

**Section sources**
- [rust/crates/server/src/file/upload.rs:1200-1411](file://rust/crates/server/src/file/upload.rs#L1200-L1411)

### S3 Driver Multipart Behavior
The S3 driver implements multipart configuration:
- A default part size constant and a maximum part-count constant define capacity parameters for large uploads.
- The driver constructs base URLs depending on whether presigned mode is in use.
- Presigned support can be disabled explicitly.
- Credentials may be supplied but are optional when an external presign base is used.
- Endpoint parsing rejects unsafe schemes, embedded credentials, query strings, or fragments in configured endpoints.
- Conditional copy support is tracked through an atomic capability flag initialized for optimistic behavior.

While the upload controller streams the upload body rather than implementing custom part sequencing here, the driver’s constants and helpers indicate multipart-aware integration with S3 APIs.

**Section sources**
- [rust/crates/server/src/file/drivers/s3.rs:1-100](file://rust/crates/server/src/file/drivers/s3.rs#L1-L100)

## Dependency Analysis
The upload module depends on:
- Authentication/JWT services for file downloads and upload targets.
- Postgres via sqlx for reading workspaces, applications, fields, and file sessions.
- File folder policy for MIME/extension/size/caching decisions.
- Validation helpers for every attempted storage path.
- MIME detection utilities for pre-move validation.
- SVG sanitizer for image workflows allowing SVGs.
- The storage abstraction over local and S3 drivers.
- Configuration values read from environment variables.

```mermaid
graph LR
  Env["Environment config"] --> Upload["upload.rs"]
  Jwt["JWT service"] --> Download["mod.rs signed download"]
  Jwt --> Upload
  Postgres["Postgres core schema"] --> Upload
  Folder["folder.rs"] --> Upload
  Validator["validation.rs"] --> Upload
  Mime["mime.rs"] --> Upload
  Svg["sanitizer.rs"] --> Upload
  Storage["storage.rs"] --> LocalDriver["drivers/local.rs"]
  Storage --> S3Driver["drivers/s3.rs"]
  Upload --> Storage
```

**Diagram sources**
- [rust/crates/server/src/file/upload.rs:1-100](file://rust/crates/server/src/file/upload.rs#L1-L100)
- [rust/crates/server/src/file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [rust/crates/server/src/file/storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)

**Section sources**
- [rust/crates/server/src/file/upload.rs:1-100](file://rust/crates/server/src/file/upload.rs#L1-L100)
- [rust/crates/server/src/file/storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)

## Performance Considerations
Recommended techniques based on this implementation:

### Connection Pooling
- Use the shared axum/state infrastructure around Postgres connections provided by the server state; avoid creating one connection per request.
- For S3 calls going through the secure HTTP client, reuse pooled connections rather than constructing a new client per request. The S3 driver uses a shared secure HTTP client constructor.

### Buffer Tuning
- Avoid buffering whole uploads in application memory. Rely on Axum’s `Body::frame` iteration in `receive_file_stream`.
- Keep prefixes read for MIME detection small; the server already reads `FILE_CONTENT_SNIFF_BYTE_COUNT`-related prefix windows rather than the entire file before validation.
- S3 multipart part size and maximum part count are defined by constants tuned for large objects.

### CDN Integration Patterns
- Treat S3 presigned URLs as natural CDN offloads. When enabled, upload traffic bypasses the server for the heavy data transfer.
- Configure the CDN/cache layer according to folder cache-control policies:
  - Image folders often use immutable cache control.
  - Export folders use no-store cache control.
- Do not cache unauthenticated or private signed responses beyond their short token lifetime.

### Timeouts and Backpressure
- Completion operations wrap storage-heavy work in timeouts because storage backend latency should not hold GraphQL handlers indefinitely.
- Cleanup routines run on a schedule rather than per-request to avoid blocking normal upload flows.

[No sources needed since this section provides general guidance]

## Client-Side Upload Implementation Guide

### Matching the Server Protocol
A compatible client should:

1. Call the file upload creation API with:
   - `filename`.
   - `size` in bytes.
   - `fileFolder`.
   - Optional `fieldMetadataId` or `fieldMetadataUniversalIdentifier` when uploading into a specific field.
2. Read the returned `UploadTarget` / `FileUploadTarget`, which contains:
   - `fileId`: caller’s reference to track and later complete the upload.
   - `uploadUrl`: S3 presigned URL when cloud presign is enabled, otherwise a server-signed internal `/file-upload/{fileId}?token=...` endpoint.
   - `contentType`: currently `application/octet-stream` for the direct upload protocol.
   - `expiresAt`: deadline after which the upload URL or internal token is no longer usable.
3. Send the upload body exactly to `uploadUrl`.
   - If it is an S3-presigned URL, use HTTP PUT and follow the presign headers required by the provider.
   - If it is a server endpoint, ensure correct authorization headers, typically including the signed token embedded in the URL or headers as required by the client library.
4. Track response status codes and error payloads.
5. After the stream completes, call the completion API with `fileId`.
6. Read the completed upload result as `FileWithSignedUrl`, whose properties are:
   - `id`: the completed file identifier.
   - `path`: the persisted path or key.
   - `size`: final size reported by storage after any processed changes.
   - `createdAt`: timestamp recorded during upload preparation.
   - `url`: signed, scoped download link.

#### Error Response Shapes
Server-side upload and error handling produce structured JSON responses containing:
- HTTP status.
- A machine-readable error code string.
- A message detail.
- A user-friendly message suitable for display.

GraphQL mutations map these to standard GraphQL errors with a subcode extension for more precise diagnostics.

#### Handling Upload Progress Updates
As implemented, the server streams frames and writes them to storage but does not provide a real-time progress channel from `receive_file_stream`. To implement progress tracking:

- If using presigned S3 uploads, drive progress from the HTTP client’s upload-progress events.
- If uploading directly to the server endpoint, instrument your client’s streaming reader to report frames sent, rather than waiting for completion.
- Persist partial progress locally only if you need to resume later, because the current server semantics require a full match between declared size and received bytes.

#### Displaying Completion Notifications
After calling the completion mutation:
- Show success if the returned `CompletedUpload` value is present.
- Use `CompletedUpload.url` as a secure, signed link.
- Show errors extracted from GraphQL error extensions or HTTP error bodies, preferring the user-friendly message for UI text.

#### Recovering from Partial Uploads
Recovery is constrained by the current design:
- Interrupted uploads leave a `PENDING` row with a pending storage artifact under the `pending` prefix.
- Completion compares the actual storage size to the originally declared size.
- If bytes differ, it returns a mismatch error rather than resuming incrementally.

Practical recovery approaches:
- Retry the entire upload, not just the missing fragment.
- Cancel or wait out the old session if necessary, since the completion step expects the final declared size to match.
- Handle stale cleanup intervals so old pending uploads eventually disappear; retry after a short backoff if deletion or cleanup races occurred.
- Preserve client-side checksum or size expectations if you want to pre-validate uploads before starting the network flow.

#### Example Integration Outline
Below is a conceptual outline suitable for browser or desktop clients written in TypeScript or Rust:

```mermaid
flowchart TD
  SelectFile["User selects file"] --> ReadMeta["Read filename and size"]
  ReadMeta --> CreateTarget["Create file upload API call"]
  CreateTarget --> TargetGot{"Upload URL expired?"}
  TargetGot -->|Yes| RetryCreate["Retry creation before proceeding"]
  TargetGot -->|No| StreamUpload["Stream body to uploadUrl"]
  StreamUpload --> UploadDone{"HTTP 204/no-error?"}
  UploadDone -->|No| ShowError["Show upload error and allow retry"]
  UploadDone -->|Yes| Complete["Call complete file upload mutation"]
  Complete --> Success["Display completion notification"]
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]

## Troubleshooting Guide

### Common Errors and Their Meanings
| Symptom | Likely Cause | Suggested Action |
|---|---|---|
| “Direct upload is not supported for this file type.” | Folder does not belong to the direct-upload list. | Change `fileFolder` to an allowed value. |
| “The file is empty or exceeds the maximum allowed size.” | Declared size is zero or exceeds folder limit. | Validate local file size before calling creation. |
| “This SVG is too large to be processed.” | SVG exceeds the maximum sanitizable size. | Reduce SVG size or avoid storing large inline SVGs. |
| “Field metadata was not found” or “fieldMetadataId or fieldMetadataUniversalIdentifier must be provided” | Missing or invalid field metadata for field-specific uploads. | Resolve and pass the correct field identifier. |
| “Resource path leaves no room for the pending upload prefix.” | Too-long resource path prevents adding `pending` directory. | Shorten nested names or reduce filename length. |
| “The file is larger than declared.” | Received bytes exceeded declared size. | Ensure exact client side length matches declaration. |
| “Uploaded fewer bytes than declared.” | Connection closed early or client stopped transmission. | Restart the full upload or fix the transport layer. |
| “The file extension doesn’t match the file content.” | Magic-byte sniff disagrees with extension policy. | Rename with correct extension or replace the corrupted file. |
| “This file format is not supported.” | MIME type rejected by folder policy. | Convert or rename the file to an allowed format. |
| “This SVG could not be sanitized safely.” | Invalid markup, DOCTYPE, or dangerous content. | Edit the SVG externally or use a safe image type. |
| “File storage did not confirm the processed file.” | Metadata inconsistency after move or sanitize. | Retry completion; inspect storage backend logs. |
| “Stale files could not be listed.” | Background cleanup database query failed. | Monitor periodic cleanup logs and retry later. |

### Debugging Recommendations
- Inspect the `subCode` and user-friendly messages in GraphQL error extensions.
- Verify environment variables for storage configuration:
  - `STORAGE_TYPE`.
  - `STORAGE_S3_NAME`.
  - `STORAGE_S3_REGION`.
  - `STORAGE_S3_ENDPOINT`.
  - `STORAGE_S3_PRESIGNED_URL_BASE`.
  - `STORAGE_S3_ACCESS_KEY_ID`.
  - `STORAGE_S3_SECRET_ACCESS_KEY`.
  - `STORAGE_S3_PRESIGNED_URL_ENABLED`.
  - `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN`.
- Confirm that the client sends exactly the declared number of bytes.
- Check whether the returned upload URL points to S3 or the Nudge server endpoint.
- Review folder policy when MIME or extension validations fail unexpectedly.
- Observe cleanup logs when old pending uploads appear to disappear.

**Section sources**
- [rust/crates/server/src/file/upload.rs:232-305](file://rust/crates/server/src/file/upload.rs#L232-L305)
- [rust/crates/server/src/file/upload.rs:368-740](file://rust/crates/server/src/file/upload.rs#L368-L740)
- [rust/crates/server/src/file/upload.rs:852-1090](file://rust/crates/server/src/file/upload.rs#L852-L1090)
- [rust/crates/server/src/file/mime.rs:1-150](file://rust/crates/server/src/file/mime.rs#L1-L150)
- [rust/crates/server/src/file/sanitizer.rs:1-100](file://rust/crates/server/src/file/sanitizer.rs#L1-L100)

## Conclusion
Nudge’s upload pipeline prioritizes safety and correctness over convenience:

- It separates temporary upload state from final storage locations.
- It protects against path traversal, unsafe directories, suspicious SVGs, and unexpected MIME types.
- It supports both local disk and S3-backed uploads, enabling direct cloud writes through presigned URLs.
- It validates both declared sizes and detected content, failing clearly instead of silently accepting corrupted or malicious files.
- It produces signed, scoped download links only after successful completion.
- The upload protocol exposes a stable preparation shape (`FileUploadTarget`) and a finalized completion shape (`FileWithSignedUrl`) so clients can distinguish between preparing an upload and retrieving a signed download.
- The underlying database model correctly maps camelCase core-schema columns to Rust fields using SQLx rename annotations, avoiding broken queries when completion reads workspace identifiers, MIME types, application identifiers, and timestamps.

To integrate efficiently, build clients around exact length-aware streaming, tolerate retries and cleanup races, prefer S3 presigned uploads for large files, and treat the upload workflow as two distinct phases: preparation and completion. Future resilience improvements could add incremental resume semantics, richer real-time progress reporting, and better differentiation between transport failures and storage backend inconsistencies.