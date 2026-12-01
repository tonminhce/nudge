# File Storage

<cite>
**Referenced Files in This Document**
- [file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [file/storage.rs](file://rust/crates/server/src/file/storage.rs)
- [file/drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [file/drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [file/upload.rs](file://rust/crates/server/src/file/upload.rs)
- [file/validation.rs](file://rust/crates/server/src/file/validation.rs)
- [file/sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [file/mime.rs](file://rust/crates/server/src/file/mime.rs)
- [file/folder.rs](file://rust/crates/server/src/file/folder.rs)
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
10. Appendices

## Introduction
This document explains Nudge’s file storage abstraction layer that supports multiple backends. It covers:

- The unified storage driver interface and its local filesystem and S3-compatible implementations.
- Path security, folder-based organization, content-type validation, and size limits.
- The client-to-storage upload workflow with multipart handling and progress-oriented errors.
- SVG sanitization, MIME detection, metadata considerations, and safety rules.
- Signed file URL access for secure retrieval.
- Practical configuration examples, custom processor ideas, bucket setup guidance, and performance recommendations.

## Project Structure
The file subsystem is organized under the server Rust crate as a feature-focused module:

```mermaid
graph TB
    Router["File HTTP Router"]
    Validator["Path & Extension Validators"]
    Folder["Folder Enum<br/>Policy, Limits, Cache-Control"]
    Upload["Upload Controller"]
    Sanitizer["SVG Sanitizer"]
    Mime["MIME Detection"]
    Storage["ValidatedDriver<br/>(Backend Abstraction)"]
    Local["Local Driver"]
    S3["S3 Driver"]
    Downloader["File Download Endpoint"]

    Router --> Upload
    Router --> Downloader
    Upload --> Validator
    Upload --> Mime
    Upload --> Sanitizer
    Upload --> Storage
    Storage --> Local
    Storage --> S3
    Validator --> Folder
    Mime --> Validator
```

**Diagram sources**
- [file/mod.rs:160-190](file://rust/crates/server/src/file/mod.rs#L160-L190)
- [file/upload.rs:1-80](file://rust/crates/server/src/file/upload.rs#L1-L80)
- [file/storage.rs:1-80](file://rust/crates/server/src/file/storage.rs#L1-L80)
- [file/drivers/local.rs:60-100](file://rust/crates/server/src/file/drivers/local.rs#L60-L100)
- [file/drivers/s3.rs:40-110](file://rust/crates/server/src/file/drivers/s3.rs#L40-L110)
- [file/folder.rs:1-60](file://rust/crates/server/src/file/folder.rs#L1-L60)
- [file/validation.rs:1-40](file://rust/crates/server/src/file/validation.rs#L1-L40)
- [file/mime.rs:1-40](file://rust/crates/server/src/file/mime.rs#L1-L40)

**Section sources**
- [file/mod.rs:1-60](file://rust/crates/server/src/file/mod.rs#L1-L60)
- [file/storage.rs:1-80](file://rust/crates/server/src/file/storage.rs#L1-L80)
- [file/folder.rs:1-60](file://rust/crates/server/src/file/folder.rs#L1-L60)

## Core Components
The abstraction provides one stable surface:

- `ValidatedDriver`: validates every storage path once, then delegates operations to the selected backend.
- `Writer`: represents a single ongoing write stream on either local disk or S3.
- `FileStorage`, exposed by the upload layer, wires route state to a chosen driver (`RawDriver`).
- `FileFolder` defines allowed folders, extensions, MIME types, cache-control policies, expiration behavior, and maximum file sizes.
- `Validation` functions protect against path traversal, unsafe characters, absolute paths, null bytes, and oversized segments.
- `MIME` detection sniffs magic headers before falling back to extension-based policy.
- `Sanitizer` processes SVGs through a strict whitelist while rejecting dangerous constructs such as DOCTYPE.

Key responsibilities per file:

| Module | Responsibility |
|---|---|
| `upload.rs` | Upload routes, error mapping, storage selection, temporary pending uploads, cleanup thresholds, constants for chunk sizes and deadlines. |
| `storage.rs` | Backend-agnostic API: start-write, metadata read, prefix read, byte-range read, rename with optional checksum precondition, delete, signed URLs. |
| `drivers/local.rs` | Local filesystem implementation with canonical scope checks, symlink safety, directory creation, checksum via inode/size/time, streaming read/write. |
| `drivers/s3.rs` | S3-compatible implementation with HMAC-SHA256 signing, endpoint/presign-base configuration, path-style vs virtual-hosted style objects, presigned upload/download URLs, conditionally detected copy behavior. |
| `validation.rs` | Safe-relative path checks, segment-level restrictions, extension allowlists per folder, resource-path builders. |
| `mime.rs` | Magic-byte sniffing, typed mapping for TypeScript sources, safe fallback behavior when content does not match expected MIME from extension. |
| `folder.rs` | Enumerates storage scopes, determines MIME/extension policies, cache control, and max-file-size thresholds. |
| `sanitizer.rs` | Streamed XML/SVG sanitizer using a fixed allowlist of tags and attributes. |

**Section sources**
- [file/storage.rs:1-110](file://rust/crates/server/src/file/storage.rs#L1-L110)
- [file/upload.rs:80-160](file://rust/crates/server/src/file/upload.rs#L80-L160)
- [file/folder.rs:120-194](file://rust/crates/server/src/file/folder.rs#L120-L194)

## Architecture Overview
Nudge treats file storage as pluggable. Routes do not call drivers directly; they use `ValidatedDriver`, which applies shared path safety checks and dispatches to the configured backend.

```mermaid
sequenceDiagram
    participant Client as "Browser / Client"
    participant Router as "File Router"
    participant Upload as "Upload Controller"
    participant Storage as "ValidatedDriver"
    participant Local as "Local Driver"
    participant S3 as "S3 Driver"

    Client->>Router: PUT "/file-upload/:id"
    Router->>Upload: Extract workspace, folder, file path
    Upload->>Upload: Validate filename, extension, MIME detection
    Upload->>Upload: Sanitize SVG when needed
    Upload->>Storage: start_write(storage_path, mime_type)
    alt Local storage
        Storage->>Local: Create writer
        Local-->>Storage: Writer handle
        Upload->>Storage: write(chunk)*
        Storage->>Local: Stream chunks
        Upload->>Storage: finish()
        Storage->>Local: Finalize
    else S3 storage
        Storage->>S3: Start write or return presigned URL
        S3-->>Storage: Stream handle or redirect
        Upload->>Storage: write()/finish() as applicable
    end
    Storage-->>Upload: Success or mapped error
    Upload-->>Client: Status + metadata
```

**Diagram sources**
- [file/upload.rs:130-190](file://rust/crates/server/src/file/upload.rs#L130-L190)
- [file/storage.rs:60-140](file://rust/crates/server/src/file/storage.rs#L60-L140)
- [file/drivers/local.rs:60-100](file://rust/crates/server/src/file/drivers/local.rs#L60-L100)
- [file/drivers/s3.rs:40-110](file://rust/crates/server/src/file/drivers/s3.rs#L40-L110)

## Detailed Component Analysis

### File Folder Hierarchy and Organization
The `FileFolder` enum defines the top-level storage namespaces and associated policies:

| Folder | Intended Use | Allowed MIME Types | Allowed Extensions | Cache Control | Max Size | Expiration Policy |
|---|---|---|---|---|---|---|
| `core-picture` | Workspace profile images | Image variants including PNG, JPEG, GIF, SVG, WebP | None restricted | Private, immutable | 10 MB | Expiration enforced unless explicitly ignored by token policy |
| `email-image` | Embedded email images | Restricted image set | None restricted | Private, immutable | 1 GB default per folder limit | May ignore expiration depending on route context |
| `record-export` | User downloads of exports | CSV only | None restricted | No-store | 1 GB | No-store prevents caching |
| `app-tarball` | Compressed application archives | GZIP only | None restricted | Usually none | 1 GB | Policy varies by folder |
| `workspace-data-export` | Workspace data bundles | ZIP, CSV, JSON | None restricted | No-store | 1 GB | No-store |
| `public-asset` | Static frontend assets | Any | Built artifacts or source depend on type | Public, shorter TTL | 1 GB | May ignore expiration |
| `source`, `dependencies`, `built-logic-function`, `built-front-component`, `workflow`, `agent-chat`, `files-field`, `generated-sdk-client`, `dpa` | Application-generated or user-facing artifacts | Varies | Built scripts restricted to `.mjs`, source files have an explicit allowlist, dependencies allow package-related extensions | Usually none or private immutable | 1 GB | Expiration may be required |

Additional details:

- Folders support a pattern string for database queries and URL routing, typically `{folder}/%`.
- Some folders are marked eligible for direct client uploads.
- Folders can choose whether signed tokens must enforce expiration.
- Folder-level MIME allowlists replace broad wildcard policies where security is higher.
- Maximum file size defaults to 1 GB except `core-picture` at 10 MB.

```mermaid
flowchart TD
    A["Incoming file path"] --> B{"Is folder known?"}
    B -->|No| X["Reject with invalid folder"]
    B -->|Yes| C["Resolve folder policy"]
    C --> D{"Check allowed MIME or extension"}
    D -->|Fails| Y["Reject invalid MIME/extension"]
    D -->|Pass| E{"Apply size limit"}
    E -->|Exceeds| Z["Reject too large"]
    E -->|OK| F["Produce storage path"]
```

**Diagram sources**
- [file/folder.rs:100-194](file://rust/crates/server/src/file/folder.rs#L100-L194)
- [file/validation.rs:140-218](file://rust/crates/server/src/file/validation.rs#L140-L218)

**Section sources**
- [file/folder.rs:1-194](file://rust/crates/server/src/file/folder.rs#L1-L194)
- [file/validation.rs:120-218](file://rust/crates/server/src/file/validation.rs#L120-L218)

### Local Filesystem Driver
The local driver stores files beneath a configurable root path and enforces strict scoping:

- `root` is resolved to a canonical filesystem path.
- Writable roots are created if missing, but existing symlinks in scope components are rejected as access violations.
- Readable scope resolution verifies the target stays inside the folder’s scoped directory.
- Writable scope resolution creates intermediate directories and rejects unsafe components, non-directory intermediates, trailing symlink targets, and escapes outside the computed scope.
- Paths with fewer than four components (workspace, application, folder, filename) are rejected.
- Platform-specific checksumming uses inode, file size, and modification time on Unix systems.
- Streaming reads wrap local files into Axum bodies using reader streams.

Security properties:

- All incoming paths are validated with shared path-safety routines.
- Symlinks can appear during traversal but must resolve inside the intended scope.
- Directories and files cannot be replaced with symlinks at write targets.

Performance characteristics:

- Sequential writes append chunks directly to the local file.
- Range reads open the file at a starting offset with a length limit.
- Small preview reads support reading prefixes without loading full files.

**Section sources**
- [file/drivers/local.rs:1-120](file://rust/crates/server/src/file/drivers/local.rs#L1-L120)
- [file/drivers/local.rs:120-230](file://rust/crates/server/src/file/drivers/local.rs#L120-L230)

### S3-Compatible Backend
The S3 driver abstracts an S3-compatible object store:

- Configuration options include bucket name, region, optional custom endpoint, optional separate presign base endpoint, enable/disable flags for presigning, and optional credential pairs.
- The constructor validates bucket and region presence, and rejects malformed endpoints that contain usernames, passwords, query strings, fragments, or unsupported schemes.
- Object URLs support both path-style and virtual-hosted-style addressing depending on whether an endpoint or custom presign base is configured.
- Presigned upload/download URLs can be generated for S3, while local drivers return no presigned URLs.
- Credentials can be omitted when relying on another mechanism for anonymous or inferred authentication.

S3 operation behaviors:

- Writes are initiated with a content-type so that metadata and server-side behavior can respect declared MIME types.
- Metadata reads obtain object size and optional checksum information.
- Renames can accept an optional `If-Match` style checksum precondition to avoid inconsistent overwrites.
- Conditional copy support is auto-detected and cached through an atomic boolean flag.

Configuration constraints:

- Bucket and region are mandatory.
- Custom endpoints must parse cleanly as valid HTTP(S) URLs without embedded credentials or extra query parameters.
- If credentials are required by environment and not provided, methods needing signed requests reject calls early.

**Section sources**
- [file/drivers/s3.rs:40-170](file://rust/crates/server/src/file/drivers/s3.rs#L40-L170)
- [file/storage.rs:110-220](file://rust/crates/server/src/file/storage.rs#L110-L220)

### Upload Workflow
The upload system coordinates validation, optional sanitization, and persistent storage:

1. Client issues an upload request targeting the upload router.
2. The controller extracts identifiers, folder, and raw file path.
3. Path and extension validators ensure the file can be stored safely under the desired folder.
4. MIME detection sniffs file headers to determine real content type and extension.
5. If the file is SVG and small enough, it passes through the SVG sanitizer.
6. The correct storage backend is selected according to runtime configuration.
7. A writer is started with the storage path and content type.
8. Chunks are streamed until completion.
9. Completion returns status codes, GraphQL-mapped errors, or success payloads.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Server as "Upload Route"
    participant Policy as "Folder/Validation"
    participant Mime as "MIME Detector"
    participant Svg as "SVG Sanitizer"
    participant Driver as "Validated Driver"
    participant Backend as "Local or S3"

    Browser->>Server: Start upload
    Server->>Policy: Validate folder and file path
    Policy-->>Server: Valid or error
    Server->>Mime: Detect type from buffer/filename
    Mime-->>Server: Detected MIME/ext
    alt SVG within size limit
        Server->>Svg: Sanitize SVG
        Svg-->>Server: Clean SVG or error
    end
    Server->>Driver: start_write(path, mime)
    loop Each chunk
        Server->>Driver: write(chunk)
        Driver->>Backend: Persist stream
    end
    Server->>Driver: finish()
    Driver-->>Server: Complete or map error
    Server-->>Browser: Final status
```

**Diagram sources**
- [file/upload.rs:120-240](file://rust/crates/server/src/file/upload.rs#L120-L240)
- [file/validation.rs:60-120](file://rust/crates/server/src/file/validation.rs#L60-L120)
- [file/mime.rs:40-120](file://rust/crates/server/src/file/mime.rs#L40-L120)
- [file/sanitizer.rs:1-80](file://rust/crates/server/src/file/sanitizer.rs#L1-L80)
- [file/storage.rs:90-160](file://rust/crates/server/src/file/storage.rs#L90-L160)

**Section sources**
- [file/upload.rs:1-200](file://rust/crates/server/src/file/upload.rs#L1-L200)

### File Validation Rules
Validation is applied early and consistently:

- Storage paths must not be empty, must not contain null bytes, must not use backslashes, must be relative, must not traverse upward, must contain a final filename, and must have acceptable path segments.
- Segment rules restrict length and allowable characters.
- Filename extraction and extension checking are folder-aware.
- Pending uploads are built under a dedicated `.pending` prefix for isolation.
- The file entity path helpers help remove the folder namespace before persisting storage keys.

These rules apply across both local and remote backends because `ValidatedDriver` invokes them before any I/O.

**Section sources**
- [file/validation.rs:1-218](file://rust/crates/server/src/file/validation.rs#L1-L218)
- [file/storage.rs:80-110](file://rust/crates/server/src/file/storage.rs#L80-L110)

### MIME Type Detection
MIME detection prioritizes actual file content over filename claims:

- The first buffer is examined for known magic-byte signatures.
- Supported detections include images, PDFs, audio/video containers, archives, fonts, and common executable/container formats.
- For TypeScript-like files, a special policy ensures the content type remains `application/typescript` rather than being changed by generic sniffing logic.
- When content has an extension that implies a detectable MIME type, but sniffing fails, the implementation prefers returning a mismatch error instead of guessing.
- Unrecognized files fall back to `application/octet-stream` unless a more specific policy exists.

Safety note:

- Do not trust browser-declared content types alone. Detection operates on binary magic headers.
- The system maps suspicious mismatches to user-friendly errors to reduce false positives while protecting users.

**Section sources**
- [file/mime.rs:1-140](file://rust/crates/server/src/file/mime.rs#L1-L140)
- [file/validation.rs:140-218](file://rust/crates/server/src/file/validation.rs#L140-L218)
- [file/folder.rs:140-194](file://rust/crates/server/src/file/folder.rs#L140-L194)

### File Sanitization
Only SVGs receive structural sanitization in this layer:

- Input must decode as UTF-8.
- Document types are rejected.
- Processing uses a streaming XML parser/writer.
- Only an allowed list of SVG elements and attributes is emitted.
- Unknown elements are suppressed safely without breaking nesting balance.
- The root element must be `svg`, the document must close correctly, and unclosed suppression counters are treated as malformed input.

This is not a complete HTML sanitizer. It focuses on minimizing risk when embedding SVGs by controlling namespace elements and attribute exposure.

**Section sources**
- [file/sanitizer.rs:1-200](file://rust/crates/server/src/file/sanitizer.rs#L1-L200)

### Signed File URL Access
Download protection requires short-lived signed URLs:

- A `FileUrlSigner` signs a JWT containing the workspace ID, target file ID, and subject identity.
- The route handler verifies the token, enforces expiration based on folder policy, extracts workspace and file IDs, checks database permissions and record state, and streams the file only when authorized.
- Some folders like public assets or trusted image families may ignore expiration, but most require valid tokens with a bounded lifetime.
- Graphical APIs that return avatars can automatically inject signed image URLs into results.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Signer as "FileUrlSigner"
    participant Router as "File Download"
    participant Database as "Application Database"
    participant Storage as "Storage Backend"

    Client->>Signer: Request signed URL for file
    Signer-->>Client: Signed URL
    Client->>Router: GET /file/{folder}/{id}?token
    Router->>Router: Verify JWT and expiration
    Router->>Database: Verify file existence and permissions
    Database-->>Router: File metadata
    Router->>Storage: Open range/read stream
    Storage-->>Router: Byte stream
    Router-->>Client: File content
```

**Diagram sources**
- [file/mod.rs:30-120](file://rust/crates/server/src/file/mod.rs#L30-L120)
- [file/mod.rs:160-260](file://rust/crates/server/src/file/mod.rs#L160-L260)

**Section sources**
- [file/mod.rs:20-140](file://rust/crates/server/src/file/mod.rs#L20-L140)
- [file/mod.rs:150-280](file://rust/crates/server/src/file/mod.rs#L150-L280)
- [file/folder.rs:140-170](file://rust/crates/server/src/file/folder.rs#L140-L170)

## Dependency Analysis
The following diagram shows how layers interact:

```mermaid
graph LR
    Mod["file/mod.rs"] --> DriversMod["drivers/"]
    Mod --> Folder["folder.rs"]
    Mod --> Storage["storage.rs"]
    Mod --> Upload["upload.rs"]
    Storage --> Local["drivers/local.rs"]
    Storage --> S3["drivers/s3.rs"]
    Upload --> Validation["validation.rs"]
    Upload --> Mime["mime.rs"]
    Upload --> Sanitizer["sanitizer.rs"]
    Validation --> Folder
    Mime --> Validation
```

**Diagram sources**
- [file/mod.rs:1-20](file://rust/crates/server/src/file/mod.rs#L1-L20)
- [file/storage.rs:1-20](file://rust/crates/server/src/file/storage.rs#L1-L20)
- [file/upload.rs:1-30](file://rust/crates/server/src/file/upload.rs#L1-L30)

### Coupling Observations
- `storage.rs` depends on both `local.rs` and `s3.rs` through `RawDriver` and `Writer`.
- `upload.rs` depends on validation, MIME detection, sanitizer, and folder policy to construct safe storage keys and choose behavior per folder.
- `folder.rs` is central to policy decisions: allowed types, cache controls, max sizes, and expiration semantics.
- `drivers/local.rs` adds platform-specific checksum logic and relies on standard Rust path semantics after initial validation.
- `drivers/s3.rs` introduces S3-specific HTTP signing logic and URL construction; it remains decoupled from application business logic.

Potential circular dependencies:

- None are visible among these modules. Each depends on lower layers and shared utilities.

External integration points:

- Database queries verify ownership, workspace status, deletion state, and record upload status before serving downloaded files.
- S3 operations rely on a shared secure HTTP client.
- Signed URLs use the server’s JWT service for issuance and verification.

**Section sources**
- [file/storage.rs:1-120](file://rust/crates/server/src/file/storage.rs#L1-L120)
- [file/drivers/s3.rs:1-170](file://rust/crates/server/src/file/drivers/s3.rs#L1-L170)
- [file/mod.rs:150-280](file://rust/crates/server/src/file/mod.rs#L150-L280)

## Performance Considerations

- Use `core-picture` as the primary image folder for workspace avatars; it has explicit MIME allowlists and a 10 MB size ceiling suitable for profile images.
- Avoid treating all folders as equal. Narrow MIME/extension policies reduce ambiguous uploads.
- Enable direct client uploads only for supported folders that need high-throughput transfers.
- For S3, tune endpoint and presign configuration to minimize round trips while respecting your deployment topology.
- Stream large content instead of buffering entire files in memory.
- Reuse the shared HTTP client used by the S3 driver to reduce connection overhead.
- Apply appropriate `Cache-Control` values. The folder system already suggests immutable policies for many asset folders; retain those for static content.
- For repeated previews or thumbnails, prefer prefix reads or cached derived representations rather than re-downloading entire files.
- Monitor S3 conditional copy capability through the driver’s detection mechanism; disable heavy conditional operations when the backend reports incompatibility.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common failure areas and their likely causes:

| Symptom | Likely Cause | Recommended Check |
|---|---|---|
| Path rejected immediately during upload | Unsafe path component, traversal, absolute path, illegal segment characters, empty filename, disallowed extension | Review `assert_storage_path_is_safe` and folder-specific extension rules |
| Local driver reports access denied or backend error | Scope resolution failed, symlink found in writable scope, component is not a directory, root cannot be canonicalized | Confirm filesystem layout and permissions around the configured root |
| S3 operation complains about credentials or invalid endpoint | Missing credentials, misconfigured bucket/region, endpoint contains embedded credentials or bad syntax | Inspect `S3DriverOptions`; validate bucket, region, endpoint, and presign base |
| Signed download returns forbidden | Invalid, expired, or misscoped JWT | Verify token issuer, expiration, workspace ID, and file ID |
| Uploaded image rejected despite correct extension | MIME sniffing did not detect the expected type | Check magic bytes; consider correcting the file or allowing content mismatch policy |
| SVG upload fails sanitization | Disallowed element, DOCTYPE, malformed XML, or unsupported attribute | Inspect sanitized output and adjust SVG to use only permitted markup |
| Large uploads fail due to timeout | Backend or network delay exceeded deadlines | Investigate storage backend latency, chunk size, and upload deadline configuration |

Useful diagnostics:

- Compare returned error codes: client-facing error types map to `NOT_FOUND`, `PAYLOAD_TOO_LARGE`, `BAD_REQUEST`, `GATEWAY_TIMEOUT`, or `BAD_GATEWAY`.
- Track whether errors originate from validation, MIME detection, sanitization, storage, or backend-specific operations.
- Log the folder, file ID, workspace ID, and final storage path before I/O; never log secrets.
- Use the folder policy table to confirm whether an extension or MIME type should be allowed.

**Section sources**
- [file/upload.rs:60-120](file://rust/crates/server/src/file/upload.rs#L60-L120)
- [file/validation.rs:20-80](file://rust/crates/server/src/file/validation.rs#L20-L80)
- [file/drivers/s3.rs:90-160](file://rust/crates/server/src/file/drivers/s3.rs#L90-L160)
- [file/mod.rs:170-240](file://rust/crates/server/src/file/mod.rs#L170-L240)

## Conclusion
Nudge’s file storage layer centers on a strict abstraction boundary between application logic and concrete storage backends. Folder policies define security boundaries, path validators prevent misuse, and MIME/sniffing tools reduce reliance on untrusted client declarations. The local driver provides simplicity with strong scope guarantees, while the S3 driver supplies cloud-scale object storage with configurable endpoints and presigned workflows. Together, they form a layered pipeline where validation, sanitization, permission checks, and streaming I/O keep files safe and efficient from upload to retrieval.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### Appendix A: Configuring Storage Drivers

#### Local Driver Example
When the runtime selects the local driver:

- Provide a writable storage root path.
- Ensure the process can create subdirectories beneath the root.
- Avoid exposing the root directly through a publicly traversable directory tree.
- Confirm the operating system enforces OS-level path semantics consistent with canonicalization.

Relevant implementation entry points:

- Root path initialization and scope computation.
- Safe path parsing and writable scope enforcement.
- Streaming write and range-read operations.

**Section sources**
- [file/upload.rs:180-220](file://rust/crates/server/src/file/upload.rs#L180-L220)
- [file/drivers/local.rs:60-120](file://rust/crates/server/src/file/drivers/local.rs#L60-L120)

#### S3-Compatible Driver Example
When selecting the S3 driver:

- Set bucket and region explicitly.
- Configure an endpoint if not using standard AWS global S3 routing.
- Optionally set a separate presign base endpoint when presigned URL generation requires different DNS or authentication routing.
- Supply `access_key_id` and `secret_access_key` only when the deployment needs explicit credentials; otherwise, rely on environment or instance credentials handled elsewhere.
- Enable or disable presigned uploads/downloads depending on infrastructure capabilities.

Important constraints:

- Endpoint and presign base must be valid HTTP(S) URLs without embedded user info, query strings, or fragments.
- Operations that sign requests require credentials if the implementation’s credential provider does not supply them automatically.

**Section sources**
- [file/drivers/s3.rs:40-170](file://rust/crates/server/src/file/drivers/s3.rs#L40-L170)
- [file/upload.rs:180-220](file://rust/crates/server/src/file/upload.rs#L180-L220)

### Appendix B: Implementing a Custom File Processor
To integrate custom processing logic into the upload pipeline:

1. Identify the stage where processing belongs:
   - Extension/MIME validation if filtering by format matters before storage.
   - Sanitization if content transformation or normalization is required.
   - Post-write processing if derived data should be created after persistence.
2. Add a new processing function that consumes the processed byte stream or storage path and returns a deterministic result, such as normalized metadata or a derived asset identifier.
3. Hook the processor into the upload controller where SVG sanitation or other inline transformations currently occur.
4. Add folder-specific allowlists and cache controls if the processor changes content characteristics.
5. Preserve existing error mapping so callers receive meaningful GraphQL or REST responses.

Guidelines:

- Keep processors deterministic and idempotent when possible.
- Reject clearly malicious content early through validation rather than trying to sanitize complex executable or archive formats.
- Respect folder size limits and CPU/memory constraints.
- Prefer streaming transformations for large files.

[No sources needed since this section provides general guidance]

### Appendix C: S3 Bucket Setup Recommendations
Recommended bucket posture:

- Enable versioning only if backward compatibility or disaster recovery requirements demand it; understand how versioning affects checksum and conditional operations.
- Restrict inbound traffic to the server’s IP ranges through bucket policies when feasible.
- Configure lifecycle rules to transition or expire stale uploads, especially temporary or export buckets.
- Use KMS encryption at rest if required by compliance.
- Separate buckets or prefixes by sensitivity: exports, logs, and application artifacts may deserve isolated storage accounts.
- Test presigned URL behavior for both upload and download paths using the same endpoint convention chosen in the driver configuration.

Operational notes:

- Choose an endpoint format that matches your S3-compatible provider.
- Keep bucket names unique per account and region.
- Keep region settings aligned with the provider’s regional routing.
- Use presigned URLs only over HTTPS and with short lifetimes where appropriate.

[No sources needed since this section provides general guidance]

### Appendix D: Optimizing File Access Performance
- Serve frequently accessed assets through folders with immutable cache-control policies.
- Avoid unnecessary signed-token lookups for intentionally public resources; use folder policies that ignore expiration when safe.
- Prefer S3 presigned download URLs for external clients to bypass the application proxy for large reads.
- Minimize database scans during download by keeping the query conditions precise and indexed.
- Tune S3 chunk size when implementing custom upload pipelines based on network latency and object sizes.
- Cache metadata such as content type, size, and last-known checksum only when it aligns with the eventual consistency model of the storage backend.

[No sources needed since this section provides general guidance]