# File Storage Abstraction

<cite>
**Referenced Files in This Document**   
- [mod.rs](file://rust/crates/server/src/file/mod.rs)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [validation.rs](file://rust/crates/server/src/file/validation.rs)
- [mime.rs](file://rust/crates/server/src/file/mime.rs)
- [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
- [drivers/mod.rs](file://rust/crates/server/src/file/drivers/mod.rs)
- [drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [config.rs](file://rust/crates/core/src/config.rs)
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
9. [Scaling, CDN, and Migration](#scaling-cdn-and-migration)
10. [Conclusion](#conclusion)

## Introduction
This document explains Nudge’s file storage abstraction: the pluggable driver architecture, upload pipeline, validation framework, MIME handling, SVG sanitizer, and the driver interface used by both local filesystem and S3-compatible backends. It focuses on how uploads are created, streamed, validated, stored, and later served under signed access control, while keeping paths safe and storage-scoped.

## Project Structure
The file system subsystem lives under `rust/crates/server/src/file/`. The layering is deliberately separated into policy, orchestration, and driver implementations:

```mermaid
graph TB
  subgraph "Public API"
    API["File routes<br/>signed downloads + uploads"]
    StorageAPI["FileStorage<br/>validated operations"]
  end

  subgraph "Policy"
    Validation["Path & extension validation"]
    Folder["Folder policy<br/>types, sizes, cache control"]
    Mime["MIME sniffing + mapping"]
    Sanitizer["SVG content sanitizer"]
  end

  subgraph "Driver Layer"
    VDriver["ValidatedDriver<br/>RawDriver enum dispatcher"]
    Raw["RawDriver { Local | S3 }"]
    Local["LocalDriver<br/>filesystem writer"]
    S3["S3Driver<br/>multipart uploads + presigned URLs"]
  end

  DB["Database<br/>file metadata"]
  Config["Server config<br/>STORAGE_* variables"]

  API --> StorageAPI
  StorageAPI --> Validation
  StorageAPI --> Folder
  StorageAPI --> Mime
  StorageAPI --> Sanitizer

  StorageAPI --> VDriver
  VDriver --> Raw
  Raw --> Local
  Raw --> S3

  API --> DB
  StorageAPI --> Config
  Local --> Config
```

**Diagram sources**
- [mod.rs:117-140](file://rust/crates/server/src/file/mod.rs#L117-L140)
- [storage.rs:17-24](file://rust/crates/server/src/file/storage.rs#L17-L24)
- [validation.rs:18-65](file://rust/crates/server/src/file/validation.rs#L18-L65)
- [folder.rs:39-67](file://rust/crates/server/src/file/folder.rs#L39-L67)
- [mime.rs:17-21](file://rust/crates/server/src/file/mime.rs#L17-L21)
- [sanitizer.rs:7-45](file://rust/crates/server/src/file/sanitizer.rs#L7-L45)
- [storage.rs:49-57](file://rust/crates/server/src/file/storage.rs#L49-L57)
- [drivers/local.rs:38-45](file://rust/crates/server/src/file/drivers/local.rs#L38-L45)
- [drivers/s3.rs:26-42](file://rust/crates/server/src/file/drivers/s3.rs#L26-L42)

**Section sources**
- [mod.rs:1-140](file://rust/crates/server/src/file/mod.rs#L1-L140)
- [storage.rs:1-57](file://rust/crates/server/src/file/storage.rs#L1-L57)

## Core Components
- **File routes and signing:** A shared router registers download and upload endpoints. Signed-file URLs carry a short-lived JSON Web Token tied to workspace, file identifier, and folder behavior. Downloads verify token scope and expiration per folder policy.
- **Upload pipeline:** Uploads create pending database records, choose either direct streaming through the server or a pre-signed S3 upload URL, enforce type/size policy, sanitize SVGs, validate paths, and write data incrementally.
- **Validation framework:** Path safety checks prevent null bytes, backslashes, absolute paths, parent traversal, unsafe segment characters, oversized segments, missing extensions, and folder-enforced extension allowlists.
- **MIME and sanitization:** Content sniffing detects actual binary formats; declared extensions are only trusted when compatible with detected MIME types. SVGs receive explicit tag and attribute whitelisting with XSS and dangerous URL guards.
- **Storage abstraction:** `FileStorage` exposes validated location-aware operations that delegate to `ValidatedDriver`, which dispatches among `RawDriver::Local` and `RawDriver::S3`.
- **Drivers:** The local driver persists atomically using partial files plus rename; the S3 driver performs streaming multipart uploads, conditional renames through copy/delete, range reads, and optional cloud provider pre-signed URLs.

**Section sources**
- [mod.rs:117-253](file://rust/crates/server/src/file/mod.rs#L117-L253)
- [upload.rs:147-210](file://rust/crates/server/src/file/upload.rs#L147-L210)
- [validation.rs:18-164](file://rust/crates/server/src/file/validation.rs#L18-L164)
- [mime.rs:17-83](file://rust/crates/server/src/file/mime.rs#L17-L83)
- [sanitizer.rs:7-45](file://rust/crates/server/src/file/sanitizer.rs#L7-L45)
- [storage.rs:156-233](file://rust/crates/server/src/file/storage.rs#L156-L233)

## Architecture Overview
Nudge separates request entry points from storage concerns. Clients interact with REST-style routes for uploads and signed downloads. The backend then validates permissions, location policy, MIME type, and path safety before delegating to the configured driver.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Router as "File Routes"
  participant JWT as "JWT Service"
  participant DB as "Workspace Database"
  participant Store as "FileStorage"
  participant Driver as "LocalDriver / S3Driver"

  Client->>Router: "GET /file/{folder}/{id}?token=..."
  Router->>JWT: "Verify typed file token"
  JWT-->>Router: "Signed payload"
  Router->>DB: "Lookup file record by id and folder"
  DB-->>Router: "Size, path, MIME, application id"
  Router->>Store: "Presigned download (if available)"
  Store-->>Router: "Direct URL or None"
  alt Pre-signed URL available
    Router-->>Client: "HTTP 302 redirect"
  else No pre-signed URL
    Router->>Driver: "Read file via open_read(start,length)"
    Driver-->>Router: "Streamed HTTP body"
    Router-->>Client: "200/206 with headers"
  end
```

**Diagram sources**
- [mod.rs:117-140](file://rust/crates/server/src/file/mod.rs#L117-L140)
- [mod.rs:200-320](file://rust/crates/server/src/file/mod.rs#L200-L320)
- [storage.rs:156-233](file://rust/crates/server/src/file/storage.rs#L156-L233)
- [drivers/local.rs:355-382](file://rust/crates/server/src/file/drivers/local.rs#L355-L382)
- [drivers/s3.rs:279-339](file://rust/crates/server/src/file/drivers/s3.rs#L279-L339)

## Detailed Component Analysis

### Pluggable Storage Driver Architecture
`RawDriver` is an internal enum separating local and S3 backends. `ValidatedDriver` adds path safety checks before every operation. `FileStorage` composes this driver with `FileLocation`, `FileFolder`, and validation helpers so callers never touch raw paths.

Key behaviors:
- Every exposed method validates the resource path against current folder policies.
- Location-scoped prefix validation prevents cross-workspace and cross-application escapes.
- Drivers are stateless except for shared HTTP clients and feature flags.
- Errors use a shared `StorageError` model with mapped HTTP responses at the route layer.

```mermaid
classDiagram
  class ValidatedDriver {
    +start_write(file_path, content_type) Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, byte_count) Vec<u8>
    +open_read(file_path, start, length) Body
    +rename(from, to, if_match_checksum) void
    +delete(file_path) void
    +presigned_upload_url(file_path, content_type, content_length, expires) String?
    +presigned_download_url(file_path, expires, content_type, disposition, cache_control) String?
  }

  class FileStorage {
    +resource_path(folder, relative_path) String
    +storage_path(location, resource_path) String
    +validate(location, resource_path) String
    +start_write(location, resource_path, content_type) Writer
    +metadata(location, resource_path) StoredFile?
    +move_file(from, from_path, to, to_path, checksum) void
    +delete_file(location, resource_path) void
    +presigned_upload_url(...) String?
    +presigned_download_url(...) String?
  }

  class RawDriver
  class LocalDriver
  class S3Driver
  class Writer
  class StoredFile {
    +size: u64
    +checksum: string?
  }

  ValidatedDriver --> LocalDriver : "dispatches"
  ValidatedDriver --> S3Driver : "dispatches"
  FileStorage --> ValidatedDriver : "composes"
  Writer --> LocalDriver : "local writer"
  Writer --> S3Driver : "s3 multipart writer"
```

**Diagram sources**
- [storage.rs:49-233](file://rust/crates/server/src/file/storage.rs#L49-L233)
- [drivers/local.rs:38-45](file://rust/crates/server/src/file/drivers/local.rs#L38-L45)
- [drivers/s3.rs:26-42](file://rust/crates/server/src/file/drivers/s3.rs#L26-L42)

**Section sources**
- [storage.rs:1-110](file://rust/crates/server/src/file/storage.rs#L1-L110)
- [storage.rs:156-233](file://rust/crates/server/src/file/storage.rs#L156-L233)

### Upload Handling System

#### Two-Picture Upload Models
Nudge supports:
1. **Direct server upload:** The client sends bytes directly to `/file-upload/{id}` over a signed upload URL.
2. **Pre-signed cloud upload:** For S3-compatible storage with presigning enabled, the client uploads straight to the storage provider without routing all traffic through the server.

Both flows share pending-state semantics: a database record is created first with status `PENDING`, then populated with real metadata after successful write completion.

```mermaid
flowchart TD
  Start(["Create upload"]) --> CheckFolder["Check folder allows direct upload"]
  CheckFolder --> SizeLimit["Assert size within folder maximum"]
  SizeLimit --> SvgCheck{"Is SVG above sanitize limit?"}
  SvgCheck -->|Yes| Reject["Reject too-large SVG"]
  SvgCheck -->|No| BuildName["Build stable file name"]
  BuildName --> ResolveApp["Resolve application identity"]
  ResolveApp --> CreateRecord["Insert PENDING file record"]
  CreateRecord --> Presigned{"Pre-signed upload URL supported?"}
  Presigned -->|Yes| ReturnPresigned["Return S3 presigned URL"]
  Presigned -->|No| ReturnServerUrl["Return signed server upload URL"]
```

**Diagram sources**
- [upload.rs:147-210](file://rust/crates/server/src/file/upload.rs#L147-L210)
- [upload.rs:246-315](file://rust/crates/server/src/file/upload.rs#L246-L315)
- [upload.rs:438-518](file://rust/crates/server/src/file/upload.rs#L438-L518)

#### Streaming Upload Completion
The streaming handler validates that the file is awaiting upload, enforces declared-size checks, streams chunks, applies SVG sanitization where appropriate, verifies final content length, marks the file uploaded, and updates MIME type and SHA. Errors include malformed streams, size mismatches, unsupported folders, missing tokens, and backend failures.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Upload as "Upload Handler"
  participant Store as "FileStorage"
  participant Driver as "Writer"
  participant DB as "Database"

  Client->>Upload: "PUT /file-upload/{id}?token=..."
  Upload->>Upload: "Validate JWT upload token"
  Upload->>DB: "Find pending file record"
  DB-->>Upload: "Pending file metadata"
  Upload->>Store: "Start write(location, resource_path, content_type)"
  Store->>Driver: "Open stream"
  loop Stream chunks
    Client->>Upload: "Byte chunk"
    Upload->>Driver: "write(chunk)"
  end
  Upload->>Driver: "finish()"
  Driver-->>Upload: "Success"
  Upload->>DB: "Mark file UPLOADED with final metadata"
  Upload-->>Client: "204 No Content"
```

**Diagram sources**
- [upload.rs:572-680](file://rust/crates/server/src/file/upload.rs#L572-L680)
- [storage.rs:235-283](file://rust/crates/server/src/file/storage.rs#L235-L283)

**Section sources**
- [upload.rs:147-210](file://rust/crates/server/src/file/upload.rs#L147-L210)
- [upload.rs:246-315](file://rust/crates/server/src/file/upload.rs#L246-L315)
- [upload.rs:438-518](file://rust/crates/server/src/file/upload.rs#L438-L518)
- [upload.rs:572-680](file://rust/crates/server/src/file/upload.rs#L572-L680)

### File Validation Framework
Validation runs at multiple layers:
1. **Raw path safety:** Rejects empty strings, null bytes, backslashes, absolute paths, parent traversal, unnamed files, oversized paths, empty path segments, trailing slashes, current-directory segments, and disallowed filename character sets.
2. **Extension policy:** Enforces folder-specific allowed extensions when present.
3. **Storage-level verification:** Converts logical resource paths into fully scoped storage paths and asserts they remain inside the expected workspace/application/folder prefix.

```mermaid
flowchart TD
  Input["Input resource path"] --> Safe["Relative, no null/backslashes,<br/>no traversal, no absolute"]
  Safe --> Segments["Segments: no empty,<br/>no '.', max 255 chars,<br/>alphanumeric/dot/dash/underscore"]
  Segments --> HasExt{"Filename has extension?"}
  HasExt -->|No| FailExt["Reject: filename must have extension"]
  HasExt --> Allowed["Check folder allowed extensions"]
  Allowed --> Scoped["Build scoped storage path"]
  Scoped --> PrefixCheck{"Scoped path starts with expected prefix?"}
  PrefixCheck -->|No| AccessDenied["Access denied"]
  PrefixCheck -->|Yes| Pass["Path valid"]
```

**Diagram sources**
- [validation.rs:37-164](file://rust/crates/server/src/file/validation.rs#L37-L164)
- [validation.rs:166-218](file://rust/crates/server/src/file/validation.rs#L166-L218)
- [storage.rs:193-213](file://rust/crates/server/src/file/storage.rs#L193-L213)

**Section sources**
- [validation.rs:18-164](file://rust/crates/server/src/file/validation.rs#L18-L164)
- [validation.rs:166-218](file://rust/crates/server/src/file/validation.rs#L166-L218)
- [storage.rs:193-213](file://rust/crates/server/src/file/storage.rs#L193-L213)

### MIME Type Inference and Filename Behavior
MIME processing prefers content sniffing when possible:
- Binary magic numbers determine formats such as PNG, JPEG, GIF, BMP, WebP, AVIF, HEIC, MP4, MOV, WAV, MP3, OGG, FLAC, PDF, ZIP, gzip, 7z, RAR, ELF, TIFF, and XML markup.
- If sniffing fails, declared extensions are consulted.
- Certain detectable formats reject mismatched extensions because trusting wrong MIME types could be a security risk.
- Server configuration can override inferred MIMEs for specific TypeScript source extensions.

Filename behavior during upload:
- Filenames without extensions are replaced with the UUID.
- Otherwise, names retain the original extension but are placed into a deterministic application-scoped path.
- Pending uploads add a hidden `.pending/<file_id>` prefix for separation from finalized files.

**Section sources**
- [mime.rs:17-83](file://rust/crates/server/src/file/mime.rs#L17-L83)
- [mime.rs:200-265](file://rust/crates/server/src/file/mime.rs#L200-L265)
- [mime.rs:266-322](file://rust/crates/server/src/file/mime.rs#L266-L322)
- [upload.rs:262-315](file://rust/crates/server/src/file/upload.rs#L262-L315)
- [validation.rs:166-200](file://rust/crates/server/src/file/validation.rs#L166-L200)

### Virus Scanning Hooks and Content Sanitization
There is no generic virus scanner hook in these files. The repository implements a focused sanitization mechanism:
- SVG sanitizer rejects doctypes, requires an `svg` root element, validates XML well-formedness, filters unknown tags, blocks event handlers, removes dangerous attributes, constrains anchor targets, permits only safe data-image prefixes, and rejects risky CSS patterns.
- Large SVGs bypass sanitization during direct upload creation and are rejected rather than accepted unsanitized.

This means SVG integrity depends on the whitelist and attribute filter logic rather than an external antivirus service. If virus scanning is required, it should integrate around upload validation and sanitization, since `file_storage` delegates writers rather than providing a post-write hook there.

**Section sources**
- [sanitizer.rs:7-45](file://rust/crates/server/src/file/sanitizer.rs#L7-L45)
- [sanitizer.rs:47-159](file://rust/crates/server/src/file/sanitizer.rs#L47-L159)
- [sanitizer.rs:200-310](file://rust/crates/server/src/file/sanitizer.rs#L200-L310)
- [upload.rs:246-268](file://rust/crates/server/src/file/upload.rs#L246-L268)

### Path Traversal Prevention
Path traversal protection is layered:
- Resource path validation rejects traversal, absolute paths, invalid characters, empty segments, and missing extensions.
- Local driver resolution canonicalizes paths and requires the resolved target to stay under the workspace/application folder scope. Symlinks are explicitly guarded.
- Download routes also apply Rust `path` component checks before reading files.

These protections work together to prevent directory escape even if one side misinterprets encoding.

**Section sources**
- [validation.rs:37-164](file://rust/crates/server/src/file/validation.rs#L37-L164)
- [drivers/local.rs:66-154](file://rust/crates/server/src/file/drivers/local.rs#L66-L154)
- [drivers/local.rs:156-200](file://rust/crates/server/src/file/drivers/local.rs#L156-L200)
- [mod.rs:339-418](file://rust/crates/server/src/file/mod.rs#L339-L418)

### Driver Interface and Custom Backend Contracts
There is no single Rust trait exposing the complete storage contract; instead, custom backends implement the implicit interface behind `RawDriver` and satisfy the behavior expected by `ValidatedDriver` and `FileStorage`:

Required operations:
- `start_write(file_path, content_type)` → streaming writer.
- `write(chunk)` → incremental upload.
- `finish()` → durable finalization.
- `abort()` → cleanup partial uploads.
- `metadata(file_path)` → optional size and checksum.
- `read_prefix(file_path, byte_count)` → small prefix reads.
- `open_read(file_path, start, length)` → ranged streaming read.
- `rename(from, to, if_match_checksum)` → atomic move with optional precondition.
- `delete(file_path)` → idempotent removal.
- `presigned_upload_url(file_path, content_type, content_length, expires)` → optional direct-to-storage PUT URL.
- `presigned_download_url(file_path, expires, content_type, disposition, cache_control)` → optional direct-to-storage GET URL.

Behavior contracts:
- All methods accept storage-safe paths constructed by `FileStorage`.
- Errors map to `StorageError` variants: `FileNotFound`, `AccessDenied`, `InvalidPath`, `PreconditionFailed`, `Backend`.
- Renames may be implemented via move or copy-plus-delete; conditional copies should return `PreconditionFailed` when the object changes.
- Presigned URLs are optional; drivers that cannot produce them return `None`.

If implementing a custom backend, create a new `RawDriver` variant and update `ValidatedDriver`’s match arms consistently with existing local and S3 behaviors.

**Section sources**
- [storage.rs:49-110](file://rust/crates/server/src/file/storage.rs#L49-L110)
- [storage.rs:156-283](file://rust/crates/server/src/file/storage.rs#L156-L283)
- [drivers/local.rs:355-499](file://rust/crates/server/src/file/drivers/local.rs#L355-L499)
- [drivers/s3.rs:341-672](file://rust/crates/server/src/file/drivers/s3.rs#L341-L672)

### Configuration Examples

#### Local Storage
Set the local backend through the standard configuration variable:

- `STORAGE_LOCAL_PATH`: Absolute filesystem root for local files. Defaults to `.local-storage` when unset.

Example deployment values:
```text
STORAGE_TYPE=local
STORAGE_LOCAL_PATH=/var/lib/nudge/storage
FILE_TOKEN_EXPIRES_IN=86400
```

Notes:
- Local writes use temporary partial files plus rename for durability.
- Local checksums are derived from inode, size, and modification timestamp where available.

**Section sources**
- [config.rs:59-120](file://rust/crates/core/src/config.rs#L59-L120)
- [drivers/local.rs:38-45](file://rust/crates/server/src/file/drivers/local.rs#L38-L45)
- [drivers/local.rs:355-416](file://rust/crates/server/src/file/drivers/local.rs#L355-L416)

#### S3-Compatible Storage
Use environment variables to configure the S3 driver and enable pre-signed URLs:

- `STORAGE_TYPE=s3`
- `STORAGE_S3_NAME`: Bucket name.
- `STORAGE_S3_REGION`: Region.
- `STORAGE_S3_ENDPOINT`: Optional base endpoint for both normal and presigned requests.
- `STORAGE_S3_PRESIGNED_URL_BASE`: Optional base endpoint reserved for presigned URLs.
- `STORAGE_S3_PRESIGNED_URL_ENABLED`: Enable direct client uploads/downloads.
- `STORAGE_S3_ACCESS_KEY_ID` and `STORAGE_S3_SECRET_ACCESS_KEY`: Required when pre-signing is enabled.
- `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN`: Default pre-signed URL lifetime; default is 900 seconds.

Example deployment values:
```text
STORAGE_TYPE=s3
STORAGE_S3_NAME=nudge-assets
STORAGE_S3_REGION=us-east-1
STORAGE_S3_ENDPOINT=https://s3.us-east-1.amazonaws.com
STORAGE_S3_PRESIGNED_URL_ENABLED=true
STORAGE_S3_PRESIGNED_URL_EXPIRES_IN=900
STORAGE_S3_ACCESS_KEY_ID=<access-key>
STORAGE_S3_SECRET_ACCESS_KEY=<secret-key>
```

Notes:
- Endpoint validation forbids embedded user credentials, query strings, fragments, and non-HTTP schemes.
- Presigned upload URLs require `Content-Length` and `Content-Type` signatures.
- Presigned download URLs can include `Content-Disposition`, `Content-Type`, and optional `Cache-Control`.

**Section sources**
- [upload.rs:212-243](file://rust/crates/server/src/file/upload.rs#L212-L243)
- [drivers/s3.rs:26-42](file://rust/crates/server/src/file/drivers/s3.rs#L26-L42)
- [drivers/s3.rs:122-201](file://rust/crates/server/src/file/drivers/s3.rs#L122-L201)
- [drivers/s3.rs:602-700](file://rust/crates/server/src/file/drivers/s3.rs#L602-L700)

### File Lifecycle Management
A file progresses through database states and physical storage:

1. **Declared pending:** A file record is inserted with status `PENDING`, declared size, and temporary settings.
2. **Uploaded:** Bytes are written via a streaming writer. Finalization updates status and metadata.
3. **Ready for download:** Access is gated through either server-side authorization or cloud-presigned URLs.
4. **Moved or renamed:** Drivers support conditional moves based on checksums where supported.
5. **Deleted:** Both backends treat deletion of missing objects as success to maintain idempotency.

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Uploaded : "stream write completed"
  Pending --> Pending : "resume retry"
  Uploaded --> Moved : "conditional rename"
  Uploaded --> Deleted : "explicit delete"
  Moved --> Deleted : "cleanup"
```

**Diagram sources**
- [upload.rs:481-518](file://rust/crates/server/src/file/upload.rs#L481-L518)
- [drivers/local.rs:391-499](file://rust/crates/server/src/file/drivers/local.rs#L391-L499)
- [drivers/s3.rs:398-456](file://rust/crates/server/src/file/drivers/s3.rs#L398-L456)

**Section sources**
- [upload.rs:438-518](file://rust/crates/server/src/file/upload.rs#L438-L518)
- [storage.rs:235-283](file://rust/crates/server/src/file/storage.rs#L235-L283)

### Access Control Integration
File access uses two complementary mechanisms:

- **Token-scoped file delivery:** Signed JWT payloads contain workspace ID and file ID, verified per route. Some folders ignore token expiration; others enforce it according to folder policy.
- **Database-backed visibility:** Downloads require the database record to exist, belong to the correct workspace, be uploaded, not deleted, and not represent a static asset or unregistered application unless permitted.
- **Folder-based policy:** MIME allowlists, expiration behavior, cache-control directives, and direct-upload eligibility come from `FileFolder`.

```mermaid
flowchart TD
  Request["Signed download request"] --> Verify["Verify JWT<br/>workspace and fileId"]
  Verify --> Record["Lookup file record"]
  Record --> FolderAllowed{"Folder allows MIME type?"}
  FolderAllowed -->|No| Forbidden["Forbidden or Not Found"]
  FolderAllowed -->|Yes| StoreURL{"Provider offers presigned URL?"}
  StoreURL -->|Yes| Redirect["HTTP 302 redirect"]
  StoreURL -->|No| RangeRead["Parse Range header<br/>serve full or partial"]
  RangeRead --> Headers["Apply Content-Type,<br/>Accept-Ranges, Cache-Control,<br/>Content-Disposition"]
```

**Diagram sources**
- [mod.rs:142-253](file://rust/crates/server/src/file/mod.rs#L142-L253)
- [folder.rs:88-155](file://rust/crates/server/src/file/folder.rs#L88-L155)

**Section sources**
- [mod.rs:117-253](file://rust/crates/server/src/file/mod.rs#L117-L253)
- [folder.rs:39-155](file://rust/crates/server/src/file/folder.rs#L39-L155)

### Performance Tuning

| Area | Current Behavior | Tuning Guidance |
|---|---|---|
| Streaming uploads | Server accepts chunked bodies and writes incrementally. | Increase connection timeouts if providers slow down; keep `COMPLETE_FILE_UPLOAD_DEADLINE_SECS` aligned with network conditions. |
| S3 multipart parts | Fixed 8 MiB parts, capped at 10,000 parts. | Suitable for files up to ~80 GiB; increase part size only if matching provider limits and latency profiles. |
| Multipart commit | Requires collecting ETags; failure aborts the upload. | Retry idempotently through the higher-level upload flow; avoid partial reuploads from stale upload IDs. |
| Range reads | Full and partial byte ranges are returned correctly. | Put a reverse proxy or CDN cache in front for repeated partial reads. |
| Local durability | Atomic rename after partial flush. | Mount underlying filesystems with robust fsync guarantees. |
| Presigned URLs | Expiration validated and URL signatures computed server-side. | Tune `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN` to balance link longevity and security. |
| SVG sanitization | Single-pass XML stream with whitelist filtering. | Keep upload size thresholds reasonable; large SVGs exceed sanitizable limits. |
| Concurrent transfers | Streams are buffered per writer; no global transfer pool. | Scale horizontally across servers; use external CDN or load balancer for high concurrency. |

[No sources needed since this section summarizes general guidance already introduced above]

## Dependency Analysis
The subsystem has clear forward dependencies:

```mermaid
graph LR
  Mod["file/mod.rs"] --> Storage["file/storage.rs"]
  Mod --> Upload["file/upload.rs"]
  Storage --> Local["file/drivers/local.rs"]
  Storage --> S3["file/drivers/s3.rs"]
  Upload --> Storage
  Upload --> Mime["file/mime.rs"]
  Upload --> Validation["file/validation.rs"]
  Upload --> Folder["file/folder.rs"]
  Storage --> Validation
  Storage --> Folder
```

**Diagram sources**
- [drivers/mod.rs:1-2](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [storage.rs:1-24](file://rust/crates/server/src/file/storage.rs#L1-L24)
- [upload.rs:1-41](file://rust/crates/server/src/file/upload.rs#L1-L41)
- [mime.rs:1-8](file://rust/crates/server/src/file/mime.rs#L1-L8)

There is no circular import between storage, upload, mime, and validation modules. Drivers depend only on their respective abstractions and shared error/type definitions. The primary coupling is in the choice of storage backend, controlled through `STORAGE_TYPE` and related environment variables.

**Section sources**
- [drivers/mod.rs:1-2](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [upload.rs:147-210](file://rust/crates/server/src/file/upload.rs#L147-L210)
- [storage.rs:17-24](file://rust/crates/server/src/file/storage.rs#L17-L24)

## Performance Considerations
- Prefer S3 presigned uploads for large files when cloud credentials are available; this reduces server memory, bandwidth, and CPU overhead.
- Use a CDN in front of presigned download URLs when repeat access is expected; cache public assets where applicable.
- Keep uploaded filenames stable and extension-consistent so cache keys remain predictable.
- Monitor multipart upload duration because each failed finalization triggers an upload abort.
- On local storage, ensure disk I/O performance and atomic rename semantics; consider dedicated volumes for storage roots.
- Reuse the shared secure HTTP client instead of creating per-request clients for cloud calls.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| `403 Forbidden` on signed download | Missing or malformed token; wrong workspace or file ID; expired token on enforced folders | Regenerate the signed URL; verify server URL and token expiry settings. |
| `404 Not Found` on download | Record deleted, suspended workspace, wrong MIME type, or path stripped by folder policy | Validate database record status and MIME allowlist. |
| `400 Bad Request` on upload | Unsupported folder, invalid declared size, unsafe path, or missing field metadata | Confirm `FileFolder` allows direct upload and sizes are within limits. |
| `413 Payload Too Large` | Declared size exceeds folder maximum or SVG exceeds sanitizable limit | Reduce file size or adjust folder policy. |
| `408 Gateway Timeout` | Upload deadline exceeded | Improve upstream connectivity or adjust deadlines. |
| `400/502 inconsistent errors` | Backend response missing metadata, bad multipart XML, or missing upload ID | Inspect S3 provider compatibility and response schema. |
| SVG renders with script or redirects unexpectedly | Uploaded SVG contained disallowed tags or attributes | Ensure client uploads sanitized SVG or run the built-in sanitizer before finalizing. |

**Section sources**
- [upload.rs:28-144](file://rust/crates/server/src/file/upload.rs#L28-L144)
- [drivers/s3.rs:701-1004](file://rust/crates/server/src/file/drivers/s3.rs#L701-L1004)
- [drivers/local.rs:416-499](file://rust/crates/server/src/file/drivers/local.rs#L416-L499)

## Scaling, CDN, and Migration

### Scaling Large File Uploads
- **Horizontal scale workers:** Each server instance constructs its own `FileStorage` and driver instance, allowing horizontal scaling.
- **Stateless uploads:** Prefer S3 presigned uploads so clients bypass web servers after initial authorization.
- **Resilient retries:** Re-create the pending record and resume uploads if earlier attempts fail; check record status is still `PENDING`.
- **Backoff on transient failures:** Map backend failures to retriable gateway errors at the caller.

### CDN Integration Strategy
- Serve public assets through presigned download URLs when safe; some folders intentionally ignore expiration.
- Configure provider-side cache controls through `ResponseCacheControl` parameters; Nudge honors per-folder cache directives where available.
- Set strict content security and `X-Content-Type-Options` at the edge to complement server-side MIME enforcement.
- Avoid caching sensitive exports; record export and workspace export folders use `no-store`.

### Storage Migration Between Backends
Migration procedures should treat the database file row as authoritative while the driver manages persistence:

1. **Plan paths:** Understand the `FileLocation` layout: workspace ID, application universal identifier, folder, and resource path.
2. **Validate destination path construction:** Use `FileStorage::storage_path` and `FileStorage::resource_path` rather than reconstructing paths manually.
3. **Move conditionally:** Use `FileStorage.move_file` with checksums when the destination driver supports conditional copies.
4. **Handle fallback renames:** For backends without conditional copy semantics, expect a retry if the source object changed.
5. **Verify completeness:** After move, compare sizes and any provider checksums via `metadata`.
6. **Cutover:** Switch production traffic to the new backend by changing `STORAGE_TYPE`; do not point a running server simultaneously at two different stores.
7. **Clean up:** Delete old objects only after successful reads and downstream reconciliation.

```mermaid
flowchart TD
  Start["Start migration"] --> ReadOld["Read list of file rows"]
  ReadOld --> ValidateSrc["Validate source path and existence"]
  ValidateSrc --> Move["Conditional move to destination"]
  Move --> ChecksumOK{"Checksum and size match?"}
  ChecksumOK -->|Yes| Repoint["Switch STORAGE_TYPE"]
  ChecksumOK -->|No| Retry["Retry or reconcile conflict"]
  Repoint --> Verify["Verify live reads and CDN invalidation"]
  Verify --> Cleanup["Delete legacy objects"]
```

**Diagram sources**
- [storage.rs:193-265](file://rust/crates/server/src/file/storage.rs#L193-L265)
- [drivers/local.rs:391-453](file://rust/crates/server/src/file/drivers/local.rs#L391-L453)
- [drivers/s3.rs:398-456](file://rust/crates/server/src/file/drivers/s3.rs#L398-L456)

**Section sources**
- [storage.rs:193-265](file://rust/crates/server/src/file/storage.rs#L193-L265)
- [drivers/local.rs:391-453](file://rust/crates/server/src/file/drivers/local.rs#L391-L453)
- [drivers/s3.rs:398-456](file://rust/crates/server/src/file/drivers/s3.rs#L398-L456)

## Conclusion
Nudge’s file storage abstraction cleanly separates policy from implementation. Policy—paths, extensions, MIME types, folder rules, sizes, caching, and signing—is enforced before data touches any storage driver. Implementations focus on correctness: atomic local renames, streamed multipart uploads, ranged reads, conditional renames, and optional presigned URLs. Extending the system requires respecting the implicit driver contract, validating paths through `FileStorage`, and adding any additional hooks such as virus scanning near the upload completion path. For production scale, rely on presigned transfers, CDN-friendly cache policies, and careful migration workflows that prioritize database-authoritative locations and backend-appropriate atomicity.