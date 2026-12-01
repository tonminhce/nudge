# File Storage & Upload Management

<cite>
**Referenced Files in This Document**
- [file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [validation.rs](file://rust/crates/server/src/file/validation.rs)
- [mime.rs](file://rust/crates/server/src/file/mime.rs)
- [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction
This document describes the Nudge server-side file storage and upload management subsystem. It covers how files are uploaded, validated, inspected, stored across local filesystem or Amazon S3 backends, and securely served. It explains chunked uploads, progress and completion workflows, MIME type detection, content inspection, SVG sanitization, deletion semantics, validation rules per folder, configuration options, and scaling considerations for large files and concurrent processing.

The implementation is built on Axum routes backed by a unified storage abstraction that delegates actual I/O to either a local filesystem driver or an Amazon S3 driver. All file access goes through strict path safety checks, folder policies, and temporary upload handling before finalizing a file.

[No sources needed since this section summarizes without analyzing specific files]

## Project Structure
The file system lives under `rust/crates/server/src/file`. Its major parts are:

- Routing and download controller in [file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- Unified storage API and error model in [storage.rs](file://rust/crates/server/src/file/storage.rs)
- Local filesystem driver in [drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- Amazon S3 driver with presigned URLs in [drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- Direct upload lifecycle, target creation, streaming upload, completion, and signing in [upload.rs](file://rust/crates/server/src/file/upload.rs)
- Path and extension security validations in [validation.rs](file://rust/crates/server/src/file/validation.rs)
- Magic-byte MIME sniffing and extension-based fallbacks in [mime.rs](file://rust/crates/server/src/file/mime.rs)
- SVG sanitizer using a whitelist of elements and attributes in [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- Folder classification, allowed MIME types, extensions, cache policies, direct-upload controls, and size limits in [folder.rs](file://rust/crates/server/src/file/folder.rs)

```mermaid
graph TB
  Client["Client"]
  Router["Axum Router<br/>/file/{folder}/{id} /file-upload/{id}"]
  Upload["Upload Handler<br/>create, stream, complete"]
  Storage["FileStorage<br/>ValidatedDriver"]
  DriverLocal["LocalDriver"]
  DriverS3["S3Driver"]
  Validation["Path & Extension Validator"]
  Mime["MIME Sniffer"]
  Sanitizer["SVG Sanitizer"]
  Folder["FileFolder Policy"]
  DB["PostgreSQL core.file Table"]

  Client --> Router
  Router --> Upload
  Upload --> Validation
  Upload --> Storage
  Storage --> DriverLocal
  Storage --> DriverS3
  Upload --> Folder
  Upload --> Mime
  Upload --> Sanitizer
  Upload --> DB
```

**Diagram sources**
- [mod.rs:73-89](file://rust/crates/server/src/file/mod.rs#L73-L89)
- [upload.rs:116-141](file://rust/crates/server/src/file/upload.rs#L116-L141)
- [storage.rs:50-200](file://rust/crates/server/src/file/storage.rs#L50-L200)
- [folder.rs:22-56](file://rust/crates/server/src/file/folder.rs#L22-L56)
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)
- [sanitizer.rs:30-180](file://rust/crates/server/src/file/sanitizer.rs#L30-L180)

**Section sources**
- [mod.rs:1-26](file://rust/crates/server/src/file/mod.rs#L1-L26)
- [storage.rs:1-49](file://rust/crates/server/src/file/storage.rs#L1-L49)
- [upload.rs:1-115](file://rust/crates/server/src/file/upload.rs#L1-L115)
- [folder.rs:1-21](file://rust/crates/server/src/file/folder.rs#L1-L21)
- [validation.rs:1-30](file://rust/crates/server/src/file/validation.rs#L1-L30)
- [mime.rs:1-29](file://rust/crates/server/src/file/mime.rs#L1-L29)
- [sanitizer.rs:1-29](file://rust/crates/server/src/file/sanitizer.rs#L1-L29)

## Core Components

### Storage Abstraction
`ValidatedDriver` provides a uniform interface over two concrete drivers:

| Operation | Local behavior | S3 behavior |
|---|---|---|
| Start write | Writes bytes to a scoped local path after creating directories as needed. Verifies directory components are real directories and not symlinks. | Returns a writer backed by S3 multipart or PUT operations depending on backend support. |
| Metadata | Reads file size and optional checksum from filesystem metadata and exposes it. | Reads object metadata including size and ETag/checksum fields provided by the S3-compatible service. |
| Read prefix | Reads the first N bytes of a file. | Streams the first N bytes over HTTP(S). |
| Open read | Opens a range request against the local filesystem for serving. | Sends a range HTTP request to S3-compatible storage. |
| Rename / move | Performs atomic renames within the same scope; requires matching checksum precondition if provided. | Performs conditional copy/delete when supported or retries otherwise; enforces same-bucket constraints where applicable. |
| Delete | Removes file from the filesystem after ensuring paths stay in scope. | Deletes object from bucket. |
| Presigned upload/download URL | Not available locally; returns `None`. | Can generate signed upload/download URLs when configured, otherwise falls back to server-streamed upload. |

Key data structures:

- `StoredFile`: stores file size and optional checksum.
- `FileLocation`: encodes the logical location (workspace, application, folder).
- `Writer`: wrapper around local or S3 writers; supports buffered writes, finishing, and aborting incomplete transfers.

**Section sources**
- [storage.rs:1-25](file://rust/crates/server/src/file/storage.rs#L1-L25)
- [storage.rs:26-73](file://rust/crates/server/src/file/storage.rs#L26-L73)
- [storage.rs:74-200](file://rust/crates/server/src/file/storage.rs#L74-L200)

### Folder Policy Registry
`FileFolder` defines every supported destination category and its behavior. For each folder it publishes:

- Human-readable path name and path pattern.
- Allowed MIME types.
- Allowed file extensions, where relevant.
- Maximum file size in bytes.
- Whether the folder supports direct client-to-storage uploads.
- Whether completion should use a dedicated mutation route.
- Cache-control header and whether signed token expiration applies.

Examples:
- Core pictures allow image MIME types such as GIF, JPEG, PNG, SVG, and WebP, with a 10 MiB limit.
- Record exports restrict uploads to CSV, while workspace data exports accept ZIP, CSV, and JSON.
- Some folders ignore signed-token expiration because they represent cached assets rather than user-private files.

```mermaid
flowchart TD
  Folder["FileFolder"] --> Rules["Per-folder Rules"]
  Rules --> MimeType["Allowed MIME Types"]
  Rules --> Extensions["Allowed Extensions"]
  Rules --> SizeLimit["Max File Size"]
  Rules --> DirectUpload["Direct Upload Support"]
  Rules --> DedCompletion["Dedicated Completion"]
  Rules --> CacheControl["Cache-Control"]
  Rules --> TokenExpiration["Signed-Token Expiration"]
```

**Diagram sources**
- [folder.rs:1-21](file://rust/crates/server/src/file/folder.rs#L1-L21)
- [folder.rs:57-193](file://rust/crates/server/src/file/folder.rs#L57-L193)

**Section sources**
- [folder.rs:22-56](file://rust/crates/server/src/file/folder.rs#L22-L56)
- [folder.rs:95-193](file://rust/crates/server/src/file/folder.rs#L95-L193)

### Authentication and Signed URLs
Two signed-URL patterns exist:

1. **Download URL**: A JWT containing workspace ID, file ID, and subject creates a short-lived server-generated download link `/file/{folder}/{id}?token=...`. The download handler verifies the token, validates the workspace-scoped record state, and streams the selected portion of the file.

2. **Upload URL**: Either:
   - A cloud provider-presigned URL for direct client uploads.
   - Or a server-mediated endpoint `/file-upload/{file_id}?token=...`, also JWT-protected, where the server streams request body into storage.

Tokens can be issued with different expiration policies depending on folder type; some folders do not enforce expiration during reads.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Routes as "Router"
  participant Uploader as "Upload Flow"
  participant Store as "ValidatedDriver"
  participant Backend as "Local or S3"
  participant DB as "Database"

  Client->>Routes: Request upload target
  Routes->>Uploader: create_file_upload()
  Uploader->>DB: Create PENDING file row
  Uploader->>Store: Try presigned upload URL
  alt Presigned URL available
    Store-->>Uploader: Direct S3 URL
  else No presigned URL
    Uploader->>Uploader: Sign server upload URL JWT
  end
  Uploader-->>Client: UploadTarget with URL and expiry

  Client->>Routes: PUT file to URL
  Routes->>Uploader: receive_file_stream()
  Uploader->>Store: start_write()
  Store->>Backend: Write chunks
  Uploader->>DB: Verify row state and sizes

  Client->>Routes: Complete upload
  Routes->>Uploader: complete_file_upload()
  Uploader->>Store: Read prefix, validate MIME
  Uploader->>Store: Move pending file to final path
  Uploader->>DB: Update to UPLOADED
  Uploader-->>Client: CompletedUpload with signed URL
```

**Diagram sources**
- [upload.rs:116-141](file://rust/crates/server/src/file/upload.rs#L116-L141)
- [upload.rs:220-468](file://rust/crates/server/src/file/upload.rs#L220-L468)
- [upload.rs:681-1045](file://rust/crates/server/src/file/upload.rs#L681-L1045)
- [mod.rs:73-189](file://rust/crates/server/src/file/mod.rs#L73-L189)
- [storage.rs:100-200](file://rust/crates/server/src/file/storage.rs#L100-L200)

**Section sources**
- [mod.rs:27-72](file://rust/crates/server/src/file/mod.rs#L27-L72)
- [mod.rs:73-189](file://rust/crates/server/src/file/mod.rs#L73-L189)
- [upload.rs:142-219](file://rust/crates/server/src/file/upload.rs#L142-L219)
- [upload.rs:681-1045](file://rust/crates/server/src/file/upload.rs#L681-L1045)

## Architecture Overview

```mermaid
classDiagram
  class ValidatedDriver {
    +start_write(file_path, content_type) Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, byte_count) Vec<u8>
    +open_read(file_path, start, length) Body
    +rename(from, to, if_match_checksum) void
    +delete(file_path) void
    +presigned_upload_url(...) Option<String>
    +presigned_download_url(...) Option<String>
  }

  class LocalDriver {
    +new(root)
    +start_write(file_path) Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, n) Vec<u8>
    +open_read(file_path, start, length) Body
    +rename(from, to, if_match) void
    +delete(file_path) void
  }

  class S3Driver {
    +bucket : String
    +region : String
    +endpoint : Option<String>
    +presign_enabled : bool
    +credentials : Option<S3Credentials>
    +start_write(file_path, content_type) S3Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, n) Vec<u8>
    +open_read(file_path, start, length) Body
    +rename(from, to, if_match) void
    +delete(file_path) void
    +presigned_upload_url(...) Option<String>
    +presigned_download_url(...) Option<String>
  }

  class FileStorage {
    +validate(location, resource_path) Result
    +resource_path(folder, resource_path) String
    +start_write(location, resource_path, mime) Writer
    +presigned_upload_url(...)
  }

  ValidatedDriver --> LocalDriver : "delegates"
  ValidatedDriver --> S3Driver : "delegates"
  FileStorage --> ValidatedDriver : "uses"
```

**Diagram sources**
- [storage.rs:74-200](file://rust/crates/server/src/file/storage.rs#L74-L200)
- [drivers/local.rs:36-120](file://rust/crates/server/src/file/drivers/local.rs#L36-L120)
- [drivers/s3.rs:33-130](file://rust/crates/server/src/file/drivers/s3.rs#L33-L130)

## Detailed Component Analysis

### Local Filesystem Driver
The local driver protects against path traversal, symlink escapes, non-directory segments, and out-of-scope writes. It constructs writable roots, canonicalizes them, checks every intermediate directory, ensures the final target is not a symlink, and requires the resolved path to remain under the expected scope.

Key behaviors:
- Root root directory resolution and permission-friendly creation.
- `safe_parts` enforces minimum path segments and UTF-8 normalization.
- `readable_scope` and `writable_scope` validate directory ownership and reject links.
- `resolve_move_source` is used during safe rename/move operations.
- Checksum derivation uses inode plus modification timestamp on Unix platforms and modified time elsewhere.

Security properties:
- Absolute paths, null bytes, parent segments, and arbitrary backslashes are rejected earlier in common validation.
- Directory and target components are canonicalized; unexpected redirects trigger `AccessDenied`.
- Symlink targets are explicitly rejected for final write destinations and checked carefully for intermediate directories.

Complexity characteristics:
- Resolution and scan time grows linearly with path depth.
- Range reads and writes are performed directly via Tokio file APIs.

Scaling considerations:
- The local backend is appropriate for single-node or tightly coupled deployments where fast shared disks or local volumes are available.
- For horizontally scaled deployments, a network filesystem or object store is preferred.

**Section sources**
- [drivers/local.rs:1-35](file://rust/crates/server/src/file/drivers/local.rs#L1-L35)
- [drivers/local.rs:36-88](file://rust/crates/server/src/file/drivers/local.rs#L36-L88)
- [drivers/local.rs:89-200](file://rust/crates/server/src/file/drivers/local.rs#L89-L200)

### Amazon S3 Driver
The S3 driver manages:
- Base URL construction for normal requests and presigned URLs.
- Path-style vs host-style addressing based on endpoint configuration.
- HMAC-SHA256 signature computation for custom credential scenarios.
- Conditional copy and ETag-based precondition checks when supported.
- Multipart-like internal boundaries and part-size constants.

Configuration options and their purpose:

| Environment variable | Purpose | Default or behavior |
|---|---|---|
| `STORAGE_TYPE` | Chooses backend between local and S3 | `local` |
| `STORAGE_S3_NAME` | S3 bucket name | Empty string required to be supplied by caller logic |
| `STORAGE_S3_REGION` | S3 region | Empty string required to be supplied by caller logic |
| `STORAGE_S3_ENDPOINT` | Custom S3-compatible endpoint URL | None; defaults to Amazon S3 host layout |
| `STORAGE_S3_ACCESS_KEY_ID` | AWS access key ID | Optional when running through IAM roles or other auth mechanisms |
| `STORAGE_S3_SECRET_ACCESS_KEY` | AWS secret access key | Optional when running through IAM roles or other auth mechanisms |
| `STORAGE_S3_PRESIGNED_URL_ENABLED` | Enables presigned URLs when set to anything besides `false` or `0` | Enabled unless explicitly disabled |
| `STORAGE_S3_PRESIGNED_URL_BASE` | Separate base for presigned requests | Falls back to regular endpoint when absent |
| `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN` | Lifetime of direct upload URLs in seconds | `900` seconds |

Important details:
- Endpoint validation rejects invalid schemes, embedded credentials, query strings, and fragments.
- Object URL generation handles bucket encoding differently for presign versus normal requests.
- Signature generation follows S3-compatible algorithms; unsigned payloads are used where appropriate.
- Conditional copy support is tested and cached behind an atomic flag.

Performance characteristics:
- Large objects are transferred as multipart chunks using an internal part size constant, reducing memory pressure while enabling resumable flows where supported.
- Range reads reduce bandwidth for previews and thumbnails.

Scaling considerations:
- Prefer presigned uploads so clients upload directly to S3, avoiding server egress bottlenecks.
- Use separate presign bases and endpoints for load isolation.
- Tune endpoint selection to colocate reads/writes with compute regions.
- Monitor S3 rate limits, request costs, and conditional-write retry behavior.

**Section sources**
- [drivers/s3.rs:1-32](file://rust/crates/server/src/file/drivers/s3.rs#L1-L32)
- [drivers/s3.rs:33-130](file://rust/crates/server/src/file/drivers/s3.rs#L33-L130)
- [drivers/s3.rs:131-200](file://rust/crates/server/src/file/drivers/s3.rs#L131-L200)
- [upload.rs:220-284](file://rust/crates/server/src/file/upload.rs#L220-L284)

### Upload Lifecycle and Processing Pipeline
The upload pipeline has three main phases:

1. **Create upload target**
   - Validates that the folder supports direct uploads.
   - Enforces maximum file size per folder.
   - Rejects unprocessable SVGs based on declared size.
   - Resolves workspace, application, and field metadata to a logical resource path.
   - Creates a PENDING database row with an initial `application/octet-stream` MIME type.
   - Returns either a presigned upload URL or a signed server-mediated upload URL.

2. **Stream upload**
   - Reads tokens and validates file ID ownership.
   - Fetches the PENDING record and verifies permissions and state.
   - Limits streamed bytes to the declared size.
   - Writes chunks incrementally into storage.
   - Aborts the writer on any partial failure.
   - Confirms that total received bytes match the declared size.

3. **Complete upload**
   - Applies an overall timeout for storage operations.
   - Checks folder-specific completion policies.
   - Verifies that the pending file exists and matches the declared size.
   - Reads only enough bytes to inspect content; does not load entire files into memory.
   - Detects MIME type via magic bytes, falling back to extension-safe policy where appropriate.
   - Enforces MIME-type allowlists per folder.
   - Sanitizes SVGs when detected.
   - Moves the pending file to its final location with optional checksum preconditions.
   - Atomically updates the database row to `UPLOADED` and updates MIME type and final size.
   - Generates a signed download URL.

```mermaid
flowchart TD
  Start(["Start Upload"]) --> Create["Create Target"]
  Create --> ValidateFolder{"Folder allows direct upload?"}
  ValidateFolder -->|No| ErrorForbidden["Reject Forbidden"]
  ValidateFolder -->|Yes| SizeCheck{"Size within folder limit?"}
  SizeCheck -->|No| TooLarge["Reject Too Large"]
  SizeCheck -->|Yes| Declare["Declare PENDING File"]
  Declare --> UploadMode{"Presigned URL available?"}
  UploadMode -->|Yes| ClientPut["Client uploads directly to cloud"]
  UploadMode -->|No| ServerPut["Client uploads to server"]
  ClientPut --> Complete["Complete Upload"]
  ServerPut --> Stream["Stream and Verify Bytes"]
  Stream --> Complete
  Complete --> Inspect["Read Prefix and Detect MIME"]
  Inspect --> AllowType{"Allowed by folder?"}
  AllowType -->|No| RejectMime["Reject Unsupported MIME"]
  AllowType -->|Yes| SvgCheck{"Is SVG?"}
  SvgCheck -->|Yes| Sanitize["Sanitize SVG"]
  SvgCheck -->|No| Move["Move Pending to Final Path"]
  Sanitize --> Move
  Move --> Confirm["Update Row to UPLOADED"]
  Confirm --> Done(["Return Signed Download URL"])
```

**Diagram sources**
- [upload.rs:220-468](file://rust/crates/server/src/file/upload.rs#L220-L468)
- [upload.rs:681-802](file://rust/crates/server/src/file/upload.rs#L681-L802)
- [upload.rs:803-1045](file://rust/crates/server/src/file/upload.rs#L803-L1045)
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)
- [sanitizer.rs:30-180](file://rust/crates/server/src/file/sanitizer.rs#L30-L180)
- [folder.rs:145-193](file://rust/crates/server/src/file/folder.rs#L145-L193)

**Section sources**
- [upload.rs:220-468](file://rust/crates/server/src/file/upload.rs#L220-L468)
- [upload.rs:681-1045](file://rust/crates/server/src/file/upload.rs#L681-L1045)

### File Validation Rules
Validation occurs at multiple layers:

| Layer | Rule | Implementation notes |
|---|---|---|
| Path safety | Reject empty strings, null bytes, backslashes, absolute paths, parent segments, trailing or empty segments, and disallowed characters. | Enforced in `assert_storage_path_is_safe` and segment validators. |
| Extension check | Folder-defined allowed extensions may apply during resource path construction. | Used when constructing pending upload locations. |
| Declared size | Upload targets verify positive size and per-folder maximum before recording pending status. | Prevents oversized declarations early. |
| Received-size guard | Streaming upload counts incoming frames and rejects overflow or mismatch. | Protects against malformed clients. |
| MIME allowance | After upload, actual file content determines MIME type, then folder allowlist is enforced. | Prevents disguised executable or unsupported formats. |
| SVG safety | SVG content must pass structured sanitization with allowed tags, whitelisted attributes, and no DOCTYPE. | Protects from unsafe scripting or rendering hazards. |
| Deletion and rename scope | Paths must resolve into valid scoped directories without escaping. | Backed by driver-level resolution and `AccessDenied` responses. |

The validation module provides helper utilities such as:
- `assert_storage_path_is_safe`
- `validate_safe_relative_path`
- `validate_path_segments_safety`
- `validate_file_extension`
- `validate_file_path`
- `build_pending_upload_resource_path`
- `remove_file_folder_from_file_entity_path`

These ensure that all generated storage paths are well-formed, safely scoped, and consistent with folder rules.

**Section sources**
- [validation.rs:1-65](file://rust/crates/server/src/file/validation.rs#L1-L65)
- [validation.rs:66-174](file://rust/crates/server/src/file/validation.rs#L66-L174)
- [validation.rs:175-218](file://rust/crates/server/src/file/validation.rs#L175-L218)

### MIME Type Detection
MIME detection prioritizes actual file content:

1. Inspect the first several dozen bytes.
2. Recognize binary signatures for images, audio/video formats, archives, executables, and markup.
3. If signature detection fails, fall back to extension mapping.
4. Special-certain known code-related extensions with fixed policy types.
5. When a suspicious but detectable content-extension mismatch is found, report it clearly.
6. Otherwise default to generic stream types.

```mermaid
flowchart TD
  Input["Buffer and Filename"] --> Sniff["Magic-Byte Sniff"]
  Sniff --> Found{"Signature Found?"}
  Found -->|Yes| ReturnSniff["Return Detected MIME and Extension"]
  Found -->|No| Ext["Derive Extension"]
  Ext --> Policy{"Policy Type Like TypeScript?"}
  Policy -->|Yes| ReturnPolicy["Return Fixed Policy MIME"]
  Policy -->|No| Map["Map Extension to Candidate MIME"]
  Map --> Known{"Known Detectable MIME?"}
  Known -->|Yes| ReportMismatch["Report Content-Extension Mismatch"]
  Known -->|No| Fallback["Use Candidate or Generic MIME"]
```

**Diagram sources**
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)
- [mime.rs:117-200](file://rust/crates/server/src/file/mime.rs#L117-L200)

Supported detections include common image formats, MP3/MP4/WebP/AVI/MOV containers, PDFs, ZIP/GZIP/TAR families, icon and TIFF headers, Ogg/Flac, WAV, ELF executables, and markup variants. Unknown binary types become generic octet-stream values until higher layers constrain them further.

**Section sources**
- [mime.rs:1-29](file://rust/crates/server/src/file/mime.rs#L1-L29)
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)
- [mime.rs:117-200](file://rust/crates/server/src/file/mime.rs#L117-L200)

### SVG Sanitizer
The SVG sanitizer treats SVG content as XML and rewrites it through a strict filter:

- Requires a top-level `<svg>` element.
- Disallows external document types.
- Only permits a curated set of elements.
- Strips unknown child elements rather than blindly trusting raw markup.
- Whitelists allowed attributes and removes dangerous or unnecessary attributes from known elements.
- Re-emits only sanitized nodes and preserves whitespace only where safe.

Constraints:
- SVG content must be valid UTF-8.
- Over-large SVGs can be rejected even before parsing to avoid CPU-intensive processing.
- Well-formedness and nesting balance are enforced; incomplete or malformed SVGs fail sanitization.

Integration points:
- Large SVGs are rejected during target creation based on a configurable byte threshold.
- During completion, SVGs are parsed, sanitized, written back to the same location, and verified again against metadata.

```mermaid
flowchart TD
  RawSVG["Raw SVG Bytes"] --> Utf8["Validate UTF-8"]
  Utf8 --> Doctype{"Has DOCTYPE?"}
  Doctype -->|Yes| RejectDoctype["Reject"]
  Doctype -->|No| Parse["Parse XML Events"]
  Parse --> Traverse["Traverse Elements"]
  Traverse --> IsRoot{"Is Root <svg>?"}
  IsRoot -->|No| FailRoot["Fail: Missing SVG Root"]
  IsRoot -->|Yes| Allowed{"Element Whitelisted?"}
  Allowed -->|No| Suppress["Suppress Element"]
  Allowed -->|Yes| Attributes["Whitelist Attributes"]
  Attributes --> Serialize["Serialize Output"]
  Serialize --> Balanced{"Well-Formed?"}
  Balanced -->|No| FailXML["Fail: Not Well-Formed"]
  Balanced -->|Yes| CleanSVG["Return Sanitized SVG"]
```

**Diagram sources**
- [sanitizer.rs:30-180](file://rust/crates/server/src/file/sanitizer.rs#L30-L180)
- [sanitizer.rs:181-333](file://rust/crates/server/src/file/sanitizer.rs#L181-L333)
- [upload.rs:942-1010](file://rust/crates/server/src/file/upload.rs#L942-L1010)

**Section sources**
- [sanitizer.rs:1-29](file://rust/crates/server/src/file/sanitizer.rs#L1-L29)
- [sanitizer.rs:30-180](file://rust/crates/server/src/file/sanitizer.rs#L30-L180)
- [sanitizer.rs:181-333](file://rust/crates/server/src/file/sanitizer.rs#L181-L333)
- [upload.rs:863-1045](file://rust/crates/server/src/file/upload.rs#L863-L1045)

### Secure File Deletion Behavior
Deletion is exposed through the storage abstraction and delegated to drivers:

- The outer `ValidatedDriver::delete` first validates the requested path.
- The local driver resolves scopes similarly to writes, rejects unsafe targets, prevents symlink escape, and removes the underlying filesystem entry.
- The S3 driver issues a delete against the corresponding object key.
- There is no built-in virus scanning integration point visible in the analyzed files, and the deletion logic itself does not call external malware scanners.

For robust production deletions, operators should consider:
- Implementing soft-delete policies through database records alongside physical deletion, similar to existing status and `deletedAt` checks in the download flow.
- Adding quarantine directories or buckets for potentially harmful files before removal.
- Integrating a virus scanner either during upload staging or just before permanent deletion.

**Section sources**
- [storage.rs:123-141](file://rust/crates/server/src/file/storage.rs#L123-L141)
- [mod.rs:142-189](file://rust/crates/server/src/file/mod.rs#L142-L189)
- [drivers/local.rs:121-200](file://rust/crates/server/src/file/drivers/local.rs#L121-L200)

### Thumbnail Generation Workflows
Within the analyzed files, there is no explicit thumbnail generation step. The system:

- Reads small prefixes from stored objects for MIME detection and lightweight inspection.
- Supports range reads so downstream consumers or separate workers could fetch image thumbnails without loading full files.
- Stores original files; any derived thumbnails would need to be implemented as additional files or separate asset pipelines.

Recommended approach:
- Use a worker that listens to successful `UPLOADED` events or observes metadata changes.
- For image MIME types, decode the prefix or stream, generate multiple resolutions, and store them under related paths or metadata-backed references.
- Keep thumbnails as immutable artifacts and refresh them on source replacement.

**Section sources**
- [storage.rs:109-122](file://rust/crates/server/src/file/storage.rs#L109-L122)
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)

## Dependency Analysis

```mermaid
graph LR
  Mod["file/mod.rs"] --> Upload["file/upload.rs"]
  Mod --> Storage["file/storage.rs"]
  Upload --> Validation["file/validation.rs"]
  Upload --> Mime["file/mime.rs"]
  Upload --> Sanitizer["file/sanitizer.rs"]
  Upload --> Folder["file/folder.rs"]
  Storage --> Local["file/drivers/local.rs"]
  Storage --> S3["file/drivers/s3.rs"]
```

**Diagram sources**
- [mod.rs:1-26](file://rust/crates/server/src/file/mod.rs#L1-L26)
- [upload.rs:1-40](file://rust/crates/server/src/file/upload.rs#L1-L40)
- [storage.rs:1-19](file://rust/crates/server/src/file/storage.rs#L1-L19)

Coupling summary:
- `file/mod.rs` coordinates routes, signed download URLs, and merges the upload router.
- `upload.rs` is the central workflow orchestrator and depends on almost every lower file.
- `storage.rs` isolates backend differences and relies on validation for all paths.
- Drivers depend only on the abstract storage error model and validation helpers.
- Folder policy is pure declarative metadata used everywhere routing decisions occur.

There is no circular dependency among these modules in the observed structure.

**Section sources**
- [mod.rs:1-26](file://rust/crates/server/src/file/mod.rs#L1-L26)
- [upload.rs:1-40](file://rust/crates/server/src/file/upload.rs#L1-L40)
- [storage.rs:1-19](file://rust/crates/server/src/file/storage.rs#L1-L19)

## Performance Considerations

### Large File Handling
- Avoid reading whole files into memory during MIME inspection; the implementation reads only the smallest necessary prefix.
- Use presigned uploads whenever possible to avoid routing client traffic through the application server.
- Keep chunk boundaries efficient and respect both declared sizes and folder maximums.

### Concurrent Upload Processing
- Each completed upload invokes storage operations under an overall deadline, preventing long-held connections.
- Signing avatar images and returning signed URLs happens asynchronously using task joins.
- Concurrency should be controlled at the infrastructure layer, especially for presigned client uploads.

### Storage Backend Selection Strategy
- Use the environment variable `STORAGE_TYPE` to choose `local` or `s3`.
- Prefer S3 for multi-instance deployments, global distribution, high durability, and scalable throughput.
- Prefer local storage for simple development environments or container-local ephemeral workloads.

### Memory Pressure
- Streaming upload bounds accumulation to the declared size.
- SVG sanitizer only processes files below a fixed byte threshold.
- Range reads enable preview functionality without full downloads.

**Section sources**
- [upload.rs:60-84](file://rust/crates/server/src/file/upload.rs#L60-L84)
- [upload.rs:803-880](file://rust/crates/server/src/file/upload.rs#L803-L880)
- [mime.rs:30-116](file://rust/crates/server/src/file/mime.rs#L30-L116)
- [drivers/s3.rs:18-31](file://rust/crates/server/src/file/drivers/s3.rs#L18-L31)

## Troubleshooting Guide

| Symptom | Likely Cause | Response |
|---|---|---|
| Upload URL expires before completion | `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN` too short, client slow, or browser suspension. | Increase timeout and encourage resume-friendly clients. |
| Declared size mismatch | Partial transfer or misreported `Content-Length`. | Retry the upload; verify client chunk behavior. |
| MIME type rejected | Uploaded content does not match folder allowlist. | Validate sender and prevent clients from choosing forbidden formats. |
| “Invalid path” errors | Path traversal, null byte, absolute path, disallowed segment, or insufficient segments. | Review generated resource path; prefer IDs and restricted filenames. |
| Local backend says `AccessDenied` | Symlink, wrong scope, component not a directory, or canonical redirect. | Fix filesystem permissions and avoid symbolic links near storage root. |
| S3 presign base invalid | Bad scheme, credentials embedded in URL, query string, or fragment. | Configure clean endpoint URLs without secrets in the base URL. |
| SVG sanitization fails | Unsafe DOCTYPE, unknown tags, attribute problems, or malformed XML. | Strip external resources, restrict input, and test sanitized output. |
| Upload times out | Storage backend response delay or completion deadline exceeded. | Investigate S3 latency, local disk performance, and database locks. |
| Cannot find file | Deleted, never uploaded, wrong workspace/file ID, or suspended asset policy. | Confirm `core.file` record state, deletion flags, and workspace validity. |

Error propagation is centralized:
- `UploadError` maps internal `StorageError` outcomes into REST-like and GraphQL-compatible responses with codes such as `FILE_NOT_FOUND`, `FILE_TOO_LARGE`, `FILE_SIZE_MISMATCH`, `STORAGE_TIMEOUT`, and `STORAGE_INCONSISTENT`.
- The upload endpoint returns JSON responses containing status code, error code, technical message, and user-friendly message.

**Section sources**
- [upload.rs:33-115](file://rust/crates/server/src/file/upload.rs#L33-L115)
- [storage.rs:26-49](file://rust/crates/server/src/file/storage.rs#L26-L49)
- [validation.rs:28-76](file://rust/crates/server/src/file/validation.rs#L28-L76)

## Conclusion
The Nudge file storage system combines layered validation, typed folder policies, content-aware MIME inspection, safe local or S3 storage, and secure signed download access. Uploads proceed through a staged lifecycle that separates temporary and final states, minimizing exposure and allowing verification before a file becomes publicly retrievable.

For production systems, recommend:
- Using S3 for distributed storage and direct client uploads.
- Keeping SVG sanitization and MIME allowlists enabled.
- Treating `core.file` as the authoritative metadata store and using its statuses and deletion markers.
- Building complementary thumbnail generators and virus scanners as independent workers integrated around the completed-upload event contract.
- Monitoring presign timeouts, backend latency, storage consistency checks, and workspace-scoped access enforcement.

[No sources needed since this section summarizes without analyzing specific files]