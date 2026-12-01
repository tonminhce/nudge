# File Validation & Sanitization

<cite>
**Referenced Files in This Document**   
- [mod.rs](file://rust/crates/server/src/file/mod.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [validation.rs](file://rust/crates/server/src/file/validation.rs)
- [sanitizer.rs](file://rust/crates/server/src/file/sanitizer.rs)
- [mime.rs](file://rust/crates/server/src/file/mime.rs)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Security Model and Allowed Formats](#security-model-and-allowed-formats)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Operational Guides](#operational-guides)
11. [Conclusion](#conclusion)

## Introduction
Nudge’s file subsystem protects uploaded content through a layered security model. Upload requests enter HTTP handlers, create temporary file records, validate paths, enforce size limits, sniff and reconcile declared versus detected file types, optionally sanitize vulnerable formats such as SVG, write the content into validated storage, update metadata, and expose files through signed URLs.

The system distinguishes between:
- **Validation:** deciding whether a path, extension, MIME type, or size is acceptable for a given business folder.
- **Sanitization:** transforming untrusted text-based binary or markup content into a safe representation before final storage.
- **Storage enforcement:** refusing to read, write, rename, delete, or generate URLs for unsafe storage paths.
- **Access control:** issuing short-lived tokens for direct upload endpoints and private file downloads.

This document focuses on those security and integrity layers rather than general CRM features.

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)

## Project Structure
Nudge implements its file subsystem under `rust/crates/server/src/file/`:

```mermaid
graph TB
    Handler["File HTTP Handlers<br/>mod.rs"] --> Router["Upload Routes<br/>upload.rs router()"]
    Router --> ValidatePath["Path & Extension Validator<br/>validation.rs"]
    Router --> MIME["MIME Sniffer & Policy<br/>mime.rs"]
    Router --> Sanitizer["SVG Sanitizer<br/>sanitizer.rs"]
    Router --> Storage["Storage Abstraction<br/>storage.rs"]
    Storage --> Drivers["Local / S3 Drivers<br/>drivers/"]
    Handler --> Folder["Folder & Rules<br/>folder.rs"]
    Handler --> URLSigner["Signed Download URL Builder<br/>mod.rs"]
```

The handler routes are grouped into:
- A public download route under `/file/{folder}/{id}` requiring signed access.
- Direct upload routing under `/file-upload/{id}` with JWT-authenticated PUT uploads.

The module entry point declares all submodules and wires both upload and download behavior to stateful services such as JWT signing and storage configuration.

**Diagram sources**
- [mod.rs:10-64](file://rust/crates/server/src/file/mod.rs#L10-L64)
- [mod.rs:153-161](file://rust/crates/server/src/file/mod.rs#L153-L161)
- [upload.rs:186-192](file://rust/crates/server/src/file/upload.rs#L186-L192)

**Section sources**
- [mod.rs:1-64](file://rust/crates/server/src/file/mod.rs#L1-L64)
- [mod.rs:153-161](file://rust/crates/server/src/file/mod.rs#L153-L161)

## Core Components

| Component | Purpose | Main Inputs | Main Outputs |
|---|---|---|---|
| Path validator | Rejects dangerous storage and resource paths | Resource path, folder | Validated or invalid validation result |
| MIME sniffer | Detects actual format from file headers and reconciles it with extensions | Uploaded buffer, filename | MIME type and detected extension |
| Folder rules | Maps storage destinations to allowed MIME types, extensions, cache behavior, and sizes | Folder identity | Allowlist and constraints |
| Storage adapter | Enforces safety at every I/O boundary | File location, path, bytes, offsets | Read, write, metadata, presigned URLs |
| SVG sanitizer | Trims SVG documents to an allowlisted element set and removes unsafe attributes/values | UTF-8 SVG bytes | Clean SVG or error |
| Upload pipeline | Coordinates token validation, metadata creation, buffering, sanitization, writing, and completion | Authenticated request, file ID | Success status or structured upload error |
| File downloader | Verifies token scope, workspace boundaries, MIME allowance, and content length | Signed URL, range header | Safe response stream or redirect to CDN |

**Section sources**
- [validation.rs:1-63](file://rust/crates/server/src/file/validation.rs#L1-L63)
- [mime.rs:9-18](file://rust/crates/server/src/file/mime.rs#L9-L18)
- [folder.rs:5-88](file://rust/crates/server/src/file/folder.rs#L5-L88)
- [storage.rs:31-65](file://rust/crates/server/src/file/storage.rs#L31-L65)
- [sanitizer.rs:14-67](file://rust/crates/server/src/file/sanitizer.rs#L14-L67)
- [upload.rs:194-217](file://rust/crates/server/src/file/upload.rs#L194-L217)
- [mod.rs:153-161](file://rust/crates/server/src/file/mod.rs#L153-L161)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant API as "Upload Handler"
    participant Metadata as "Metadata Store"
    participant Storage as "Validated Driver"
    participant S3 as "S3 Driver"
    participant Sanitizer as "SVG Sanitizer"

    Client->>API: "Create file upload"
    API->>API: "Validate folder, size, filename"
    API->>Metadata: "Insert PENDING file record"
    API-->>Client: "Upload target URL and expiry"

    Client->>API: "PUT file via target URL"
    API->>API: "Verify file upload JWT"
    API->>Metadata: "Lookup pending file"
    API->>MIME: "Sniff uploaded bytes"
    MIME-->>API: "Detected MIME and extension"
    alt "SVG and small enough"
        API->>Sanitizer: "sanitize_svg()"
        Sanitizer-->>API: "Clean SVG or error"
    else "Other or too large"
        API->>API: "Use raw bytes"
    end
    API->>Storage: "Write buffered content"
    Storage->>S3: "Optional pre-signed or backend write"
    Storage-->>API: "Success"
    API->>Metadata: "Mark UPLOADED, record MIME, size"
    API-->>Client: "204 No Content"
```

This sequence shows the critical integrity gates:
1. The server rejects folders that do not support direct uploading.
2. Size limits are enforced before metadata creation.
3. SVG files larger than 3 MiB are explicitly rejected because they cannot be safely sanitized.
4. MIME detection may override client-declared types when headers are detectable.
5. Storage writes go through the validated driver, which rejects unsafe storage paths.
6. Final status changes rely on completed storage writes and metadata updates.

**Diagram sources**
- [upload.rs:194-217](file://rust/crates/server/src/file/upload.rs#L194-L217)
- [upload.rs:219-262](file://rust/crates/server/src/file/upload.rs#L219-L262)
- [upload.rs:453-680](file://rust/crates/server/src/file/upload.rs#L453-L680)
- [storage.rs:82-120](file://rust/crates/server/src/file/storage.rs#L82-L120)
- [sanitizer.rs:14-67](file://rust/crates/server/src/file/sanitizer.rs#L14-L67)

## Detailed Component Analysis

### Path and Filename Validation
The path validation layer protects against storage escape attempts early in the pipeline. It checks:
- Empty storage paths.
- Null bytes.
- Backslashes.
- Absolute paths.
- Parent directory traversal using `..`.
- Path segment length.
- Invalid characters.
- Missing filename extensions.
- Allowed extensions per folder.

```mermaid
flowchart TD
    Start(["Start validate_file_path"]) --> CheckRelative["Reject absolute,<br/>null, backslash, .."]
    CheckRelative --> Segments["Check max total length,<br/>segment lengths, character set"]
    Segments --> HasExtension{"Filename contains '.'?"}
    HasExtension -->|No| ErrorMissing["Reject with 'must have an extension'"]
    HasExtension -->|Yes| ExtAllowed{"Extension allowed by folder?"}
    ExtAllowed -->|No| ErrorExt["Reject with allowed extension list"]
    ExtAllowed -->|Yes| Valid["Return valid"]
    CheckRelative -->|Fail| EarlyError["Return early invalid"]
```

Key design notes:
- `assert_storage_path_is_safe` raises a string error used by the storage layer as an invalid-path error.
- `validate_safe_relative_path` provides reusable relative-path rejection logic.
- `validate_path_segments_safety` caps each path segment at 255 characters and permits only ASCII alphanumerics, dots, underscores, and dashes.
- `validate_file_extension` consults the folder’s allowed extensions; some folders intentionally defer to other controls.

**Diagram sources**
- [validation.rs:17-63](file://rust/crates/server/src/file/validation.rs#L17-L63)
- [validation.rs:65-129](file://rust/crates/server/src/file/validation.rs#L65-L129)
- [validation.rs:131-185](file://rust/crates/server/src/file/validation.rs#L131-L185)
- [validation.rs:208-218](file://rust/crates/server/src/file/validation.rs#L208-L218)

**Section sources**
- [validation.rs:17-63](file://rust/crates/server/src/file/validation.rs#L17-L63)
- [validation.rs:65-185](file://rust/crates/server/src/file/validation.rs#L65-L185)

### MIME Detection and Type Policy
The MIME subsystem is a hybrid of signature sniffing, extension policy, and explicit fallbacks. Its primary data structure is:

```mermaid
classDiagram
    class FileInfo {
        +string mime_type
        +string ext
    }

    class MimeError {
        <<error>>
        +ContentMismatch{ext, expected}
        +message() String
    }

    class MimeSniffer {
        +extract_file_info(buffer, filename) FileInfo
        +sniff(buffer) Option<(ext, mime)>
        +extension_table() HashMap
        +detectable_mimes() Vec
    }

    MimeSniffer --> FileInfo : "returns"
    MimeSniffer --> MimeError : "may raise"
```

The processing rules are:
1. If the beginning of the file matches a known magic sequence, return the detected MIME and extension.
2. Otherwise, inspect the declared extension.
3. For TypeScript extensions `ts` and `tsx`, the server applies an internal policy mapping to `application/typescript`.
4. For extensions associated with known binary formats that could be misdetected, the sniffer rejects mismatches with a detailed error message.
5. For other extension-known MIME types, use the extension-derived MIME.
6. Default to `application/octet-stream` when neither signature nor meaningful extension mapping can resolve safely.

The detector supports PNG, JPEG, GIF, BMP, WebP, AVIF, HEIC/HEIF, QuickTime/MOV, MP4, M4A/WAV, OGG, FLAC, MP3, PDF, ZIP variants, GZIP, 7Z, RAR, ELF executables, ICO, TIFF, XML, and several others.

```mermaid
flowchart TD
    Input["Uploaded bytes and filename"] --> Signature{"Magic headers match?"}
    Signature -->|Yes| ReturnDetected["Return detected extension and MIME"]
    Signature -->|No| ExtPolicy{"TypeScript policy?"}
    ExtPolicy -->|Yes| TS["Return application/typescript"]
    ExtPolicy -->|No| MapExt["Map extension to candidate MIME"]
    MapExt --> KnownBinary{"Known binary MIME?"}
    KnownBinary -->|Yes| Reject["Return content-mismatch error"]
    KnownBinary -->|No| UseExt["Use extension-derived MIME"]
    ExtPolicy -->|No| Octet["Return application/octet-stream"]
```

**Diagram sources**
- [mime.rs:9-18](file://rust/crates/server/src/file/mime.rs#L9-L18)
- [mime.rs:31-89](file://rust/crates/server/src/file/mime.rs#L31-L89)
- [mime.rs:91-197](file://rust/crates/server/src/file/mime.rs#L91-L197)
- [mime.rs:200-322](file://rust/crates/server/src/file/mime.rs#L200-L322)

**Section sources**
- [mime.rs:31-89](file://rust/crates/server/src/file/mime.rs#L31-L89)
- [mime.rs:91-197](file://rust/crates/server/src/file/mime.rs#L91-L197)
- [mime.rs:200-322](file://rust/crates/server/src/file/mime.rs#L200-L322)

### SVG Sanitization Pipeline
The current sanitization focus is SVG. The sanitizer treats SVG as strict XML:
- The entire input must be valid UTF-8.
- DOCTYPE declarations are rejected.
- The root element must be `svg`.
- Only a fixed allowlist of tags survives.
- Event handler attributes beginning with `on` are stripped.
- Dangerous attribute names including action-related attributes are rejected.
- `href` attributes accept only anchor fragments.
- `src` attributes accept only a narrow allowlist of base64-encoded image data URIs.
- JavaScript schemes, HTML data URIs, CSS expressions, and certain imported styles are blocked.
- Styles containing external URLs without fragment targets are rejected.

```mermaid
stateDiagram-v2
    [*] --> ParseInput
    ParseInput --> UTF8Check : "Convert to UTF-8"
    UTF8Check --> DoctypeCheck : "If UTF-8 succeeds"
    UTF8Check --> Rejected : "UTF-8 fails"
    DoctypeCheck --> RootScan : "If no DOCTYPE"
    DoctypeCheck --> Rejected : "DOCTYPE found"
    RootScan --> ElementMode
    ElementMode --> SuppressBranch : "Tag not allowed"
    SuppressBranch --> ElementMode
    ElementMode --> WriteSafeElement : "Tag is allowed"
    WriteSafeElement --> AttributeFilter
    AttributeFilter --> WriteEvent
    WriteEvent --> ElementMode
    ElementMode --> CloseRoot : "svg root closes"
    CloseRoot --> Complete : "Tree balanced"
    Complete --> Accepted
    Complete --> Rejected : "Malformed or unclosed"
```

The sanitizer currently does not include generalized HTML sanitization. Text-based formats are inspected only where a dedicated sanitizer exists. The existing SVG filter removes embedded scripts and event handlers but does not implement full document metadata stripping for generic office archives at this time.

**Diagram sources**
- [sanitizer.rs:14-67](file://rust/crates/server/src/file/sanitizer.rs#L14-L67)
- [sanitizer.rs:69-139](file://rust/crates/server/src/file/sanitizer.rs#L69-L139)
- [sanitizer.rs:140-200](file://rust/crates/server/src/file/sanitizer.rs#L140-L200)
- [sanitizer.rs:201-333](file://rust/crates/server/src/file/sanitizer.rs#L201-L333)

**Section sources**
- [sanitizer.rs:14-200](file://rust/crates/server/src/file/sanitizer.rs#L14-L200)
- [sanitizer.rs:201-333](file://rust/crates/server/src/file/sanitizer.rs#L201-L333)

### Upload Pipeline and Integrity Checks
The upload flow coordinates authorization, metadata persistence, deferred storage writes, sanitization, and final status updates.

#### Upload Request Lifecycle

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Create as "create_file_upload()"
    participant Resolve as "resolve_upload_location()"
    participant DB as "Metadata Database"
    participant Target as "build_upload_target()"
    participant Server as "upload_by_id()"
    participant Receive as "receive_file_stream()"

    Client->>Create: "Request upload target"
    Create->>Create: "Validate folder + size"
    Create->>DB: "Insert PENDING row"
    Create->>Target: "Build presigned or server URL"
    Target-->>Client: "Upload URL, expiration"
    Client->>Server: "PUT file"
    Server->>Server: "Verify FileUpload JWT"
    Server->>DB: "Find pending file"
    Server->>Receive: "Stream body"
    Receive->>Receive: "Buffer, sniff MIME, sanitize if SVG"
    Receive->>DB: "Finalize as UPLOADED"
    Receive-->>Client: "204 No Content"
```

#### Key Constraints in the Upload Handler

| Constraint | Rule | Failure Behavior |
|---|---|---|
| Direct upload folder | Only specific folders allow direct client uploads | Bad request |
| Declared size | Must be greater than zero and within folder maximum | Too large |
| SVG size | Sanitization is limited to 3 MiB | Too large |
| Field attachment | Requires field metadata ID or universal identifier | Bad request or not found |
| Workspace resolution | Reads workspace custom application and validates application existence | Not found or inconsistent |
| Pending status | File must remain in `PENDING` | Bad request |
| Content length | Server verifies streamed size against declared size | Mismatch |
| Status transition | Rows are updated once storage write succeeds and status remains compatible | Backend or inconsistent error depending on storage failure |

Pending uploads also receive special treatment:
- A `.pending/<file_id>/<resource_path>` prefix is appended before storage validation.
- The initial database row stores `application/octet-stream`, status `PENDING`, and settings indicating temporary ownership.
- After successful completion, MIME type and checksum fields can be updated according to later stages.

**Diagram sources**
- [upload.rs:194-217](file://rust/crates/server/src/file/upload.rs#L194-L217)
- [upload.rs:264-451](file://rust/crates/server/src/file/upload.rs#L264-L451)
- [upload.rs:453-680](file://rust/crates/server/src/file/upload.rs#L453-L680)

**Section sources**
- [upload.rs:194-217](file://rust/crates/server/src/file/upload.rs#L194-L217)
- [upload.rs:264-451](file://rust/crates/server/src/file/upload.rs#L264-L451)
- [upload.rs:453-680](file://rust/crates/server/src/file/upload.rs#L453-L680)

### Storage Safety Enforcement
The storage abstraction adds an additional safety gate before any driver interaction. Every mutable or sensitive operation calls the storage path checker, ensuring:
- Paths passed to drivers never contain traversal or absolute escapes.
- Errors are surfaced as `InvalidPath`, mapped to user-friendly messages.
- Presigned URLs for local storage return `None`, meaning only cloud-compatible flows generate downloadable URLs through that helper.

```mermaid
flowchart TD
    Start(["Storage API call"]) --> Assert["assert_storage_path_is_safe()"]
    Assert --> Local{"RawDriver is Local?"}
    Local -->|Yes| LocalOp["Call local driver method"]
    Local -->|No| S3Op["Call S3 driver method"]
    LocalOp --> Result["Return driver result"]
    S3Op --> Result
    Assert -->|Failure| Invalid["Wrap as StorageError.InvalidPath"]
```

**Diagram sources**
- [storage.rs:82-175](file://rust/crates/server/src/file/storage.rs#L82-L175)
- [validation.rs:31-63](file://rust/crates/server/src/file/validation.rs#L31-L63)

**Section sources**
- [storage.rs:31-175](file://rust/crates/server/src/file/storage.rs#L31-L175)
- [validation.rs:31-63](file://rust/crates/server/src/file/validation.rs#L31-L63)

### Download Access Control and Signed URLs
Downloading a file requires:
- A path matching one of the supported folder slugs.
- A valid UUID for the file identifier.
- A query token.
- Successful verification of a typed JWT for file access.
- Matching workspace scope.
- Expiration semantics determined by folder policy.
- MIME type matching the stored type.
- Existence of an uploaded, undeleted record belonging to the correct workspace and application.

Once verified, the handler either redirects to an S3 presigned URL or streams the content directly with `nosniff` enabled, proper content disposition, optional caching, and partial-range support.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Download as "file_download()"
    participant JWT as "JWT Service"
    participant DB as "File Record Query"
    participant Storage as "FileStorage"
    participant S3 as "S3 Presigned URL"

    Browser->>Download: "/file/{folder}/{id}?token=..."
    Download->>Download: "Parse folder and ID"
    Download->>JWT: "Verify typed file token"
    JWT-->>Download: "WorkspaceId, fileId"
    Download->>DB: "SELECT size, path, mimeType, applicationId"
    DB-->>Download: "Record or None"
    Download->>Download: "MIME allowed for folder?"
    Download->>Storage: "Try presigned download URL"
    alt "Cloud presign available"
        Storage->>S3: "Generate temporary URL"
        S3-->>Download: "Redirect URL"
        Download-->>Browser: "302 Found"
    else "Stream directly"
        Storage->>Storage: "Open range reader"
        Storage-->>Download: "Body"
        Download-->>Browser: "OK or Partial Content"
    end
```

**Diagram sources**
- [mod.rs:161-271](file://rust/crates/server/src/file/mod.rs#L161-L271)
- [mod.rs:271-461](file://rust/crates/server/src/file/mod.rs#L271-L461)

**Section sources**
- [mod.rs:161-271](file://rust/crates/server/src/file/mod.rs#L161-L271)
- [mod.rs:271-461](file://rust/crates/server/src/file/mod.rs#L271-L461)

## Security Model and Allowed Formats

### Folder-Based Security Profiles
Each `FileFolder` represents a security domain with its own policy surface:

| Folder | Primary Security Purpose | Allowed MIME Types | Allowed Extensions | Maximum Size | Token Expiration Behavior |
|---|---|---|---|---|---|
| `record-export` | User-driven export | CSV only | None explicit | 1 GiB | No-store caching |
| `core-picture` | Avatars and images | Images plus SVG and WebP | None explicit | 10 MiB | Ignores token expiration |
| `agent-chat` | AI agent attachments | Any | None explicit | 1 GiB | Enforces expiration |
| `built-logic-function` | Compiled build output | Any | Built extensions | 1 GiB | No cached exposure |
| `built-front-component` | Frontend build outputs | Any | Built extensions | 1 GiB | No cached exposure |
| `public-asset` | Public static assets | Any | None explicit | 1 GiB | Public short cache |
| `source` | Source code and frontend resources | Any | Source extensions | 1 GiB | No cached exposure |
| `files-field` | User file fields | Any | None explicit | 1 GiB | Enforces expiration |
| `dependencies` | Package manager and lock files | Any | Dependency extensions | 1 GiB | No cached exposure |
| `workflow` | Workflow assets | Any | None explicit | 1 GiB | Enforces expiration |
| `email-attachment` | Email attachments | Any | None explicit | 1 GiB | Enforces expiration |
| `email-image` | Embedded email images | Narrow image list | None explicit | 1 GiB | Ignores token expiration |
| `app-tarball` | Application tarballs | Gzip | None explicit | 1 GiB | Enforces expiration |
| `generated-sdk-client` | Generated client artifacts | Any | None explicit | 1 GiB | No cached exposure |
| `dpa` | Domain-specific archive | Any | None explicit | 1 GiB | Enforces expiration |
| `workspace-data-export` | Workspace exports | ZIP, CSV, JSON | None explicit | 1 GiB | No-store caching |

`ANY_MIME_TYPE` means folder-level MIME checking delegates to other controls such as extension policies, sanitizers, upload validation, or business-layer decisions. Folders explicitly listing MIME types act as allowlists.

### Trusted File Types and Bypass Mechanics
The codebase uses a few mechanisms that relax normal client-trust assumptions:
- Direct upload allows selected folders to bypass server-side body parsing by returning presigned or token-scoped storage endpoints.
- Some folders permit any MIME type but constrain behavior through allowed extensions (source, dependencies, built outputs).
- `core-picture` ignores expiration on download tokens, meaning presentation-only images are treated differently from sensitive work product.
- Public assets serve with public cache control headers.
- `application/octet-stream` appears as a placeholder during upload preparation until MIME reconciliation occurs.

These mechanisms should not be interpreted as unconditional bypasses. They are contextual: size, path, token, folder permission, and downstream sanitization still apply where present.

**Section sources**
- [folder.rs:5-88](file://rust/crates/server/src/file/folder.rs#L5-L88)
- [folder.rs:90-194](file://rust/crates/server/src/file/folder.rs#L90-L194)

## Dependency Analysis

```mermaid
graph LR
    mod_rs["file/mod.rs"] --> upload_rs["file/upload.rs"]
    mod_rs --> storage_rs["file/storage.rs"]
    mod_rs --> folder_rs["file/folder.rs"]
    upload_rs --> validation_rs["file/validation.rs"]
    upload_rs --> sanitizer_rs["file/sanitizer.rs"]
    upload_rs --> mime_rs["file/mime.rs"]
    upload_rs --> storage_rs
    storage_rs --> validation_rs
    storage_rs --> local_driver["drivers/local.rs"]
    storage_rs --> s3_driver["drivers/s3.rs"]
    mime_rs --> validation_rs
```

Observed dependency directions:
- `validation.rs` is a foundational leaf: consumed by both storage and upload paths.
- `mime.rs` depends on `file_extension` from `validation.rs`, not the reverse.
- `sanitizer.rs` is standalone except for its constant allowlist and shared sanitizer function.
- `mod.rs` orchestrates routes, signing, and download behavior while delegating storage and validation details to the lower modules.
- `storage.rs` depends on validation and concrete drivers for disk and object storage.

There is no circular import among these modules; the graph is acyclic and hierarchical, reducing coupling complexity.

**Diagram sources**
- [mod.rs:1-12](file://rust/crates/server/src/file/mod.rs#L1-L12)
- [upload.rs:15-35](file://rust/crates/server/src/file/upload.rs#L15-L35)
- [storage.rs:8-11](file://rust/crates/server/src/file/storage.rs#L8-L11)
- [mime.rs:5-6](file://rust/crates/server/src/file/mime.rs#L5-L6)

**Section sources**
- [mod.rs:1-12](file://rust/crates/server/src/file/mod.rs#L1-L12)
- [upload.rs:15-35](file://rust/crates/server/src/file/upload.rs#L15-L35)
- [storage.rs:8-11](file://rust/crates/server/src/file/storage.rs#L8-L11)
- [mime.rs:5-6](file://rust/crates/server/src/file/mime.rs#L5-L6)

## Performance Considerations

| Area | Current Characteristic | Operational Implication |
|---|---|---|
| Header sniffing | Inspects up to several kilobytes and scans ZIP structures | Fast for common media and archives; avoids reading complete large files for type detection |
| SVG sanitization | Reads whole document and serializes through streaming XML writer; capped at 3 MiB | Large SVGs fail fast rather than consuming memory indefinitely |
| Upload buffering | Completeness check compares streamed byte count against declared size | Misdeclared sizes are rejected before persistent finalization |
| Range downloads | Parses and honors `bytes=` ranges | Reduces bandwidth for large media players and previewers |
| Cloud downloads | Prefers S3 presigned redirects when configured | Offloads large transfers to object storage infrastructure |
| Cache control | Sets explicit cache headers per folder | Minimizes repeated storage reads for immutable assets |
| Temporary cleanup constants | Constants exist for pending-file age, batch size, and deadlines | Supports background maintenance, though exact cleanup scheduling is implementation-dependent |

Optimization opportunities visible in the design include:
- Adding explicit content-size guards earlier when streaming large binary bodies.
- Streaming validators where feasible for complex archives beyond SVG.
- Centralizing audit hooks for suspicious MIME/path combinations.
- Logging rejected storage paths consistently through the storage abstraction.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Where to Look |
|---|---|---|
| Upload rejected as unsupported folder | Folder is not in the direct-upload list | Folder definition and upload entry validation |
| Too-large SVG error | Uploaded SVG exceeds 3 MiB | SVG size rule in upload target creation |
| File content mismatch error | Extension maps to a binary format whose header did not match | MIME extraction error path |
| Bad path or invalid path errors | Stored or requested path contains traversal, null bytes, backslashes, or absolute segments | Storage driver and path validators |
| 403 or forbidden on download | Invalid, expired, or wrong-scope download JWT | JWT verification and payload checks |
| 404 on download | Record missing, deleted, suspended app/workspace, MIME mismatch, or storage lookup failed | Download SQL query and fallback handling |
| 204 success but client sees empty or unexpected content | MIME changed after storage, or browser trusted extension over server response | Final MIME stored vs response headers |
| Export or workspace export files not cached | Intended no-store policy | Folder cache control mapping |

Common error codes returned through the upload handler include bad request, not found, file not uploaded, size mismatch, too large, storage timeout, and storage inconsistency. These map to standard HTTP statuses and structured GraphQL extensions when routed through that interface.

**Section sources**
- [upload.rs:43-141](file://rust/crates/server/src/file/upload.rs#L43-L141)
- [upload.rs:219-235](file://rust/crates/server/src/file/upload.rs#L219-L235)
- [mime.rs:12-30](file://rust/crates/server/src/file/mime.rs#L12-L30)
- [storage.rs:39-64](file://rust/crates/server/src/file/storage.rs#L39-L64)
- [mod.rs:171-177](file://rust/crates/server/src/file/mod.rs#L171-L177)

## Operational Guides

### Configuring Validation Rules for Different Workflows
Current configuration points:
- **Folder policy:** Choose the appropriate `FileFolder` for each workflow. That determines allowed MIME types, allowed extensions where applicable, maximum file size, and cache control behavior.
- **Direct uploads:** Only seven folders are exposed to direct upload clients. Restricting upload callers effectively selects safer workflows.
- **SVG sanitization threshold:** Fixed at 3 MiB in upload configuration constants. Increasing this value would require changing the constant and accepting higher memory cost for sanitization.
- **Cloud presigned URLs:** Controlled by environment variables for S3 credentials, region, endpoint, bucket, and presigned URL lifetime.
- **Local storage:** Used when the storage type resolves to local; otherwise uses S3 with presigned support.

Recommended operational practice:
- Keep restrictive MIME allowlists where possible (e.g., `core-picture`, `email-image`).
- Use extension allowlists for developer-facing directories (`source`, `dependencies`, `built-*`) to reduce ambiguity.
- Avoid treating `ANY_MIME_TYPE` as unrestricted unless combined with strong extension, sanitization, and review controls.
- Review expiration semantics per folder before exposing download endpoints externally.

**Section sources**
- [folder.rs:90-194](file://rust/crates/server/src/file/folder.rs#L90-L194)
- [upload.rs:31-42](file://rust/crates/server/src/file/upload.rs#L31-L42)
- [upload.rs:200-206](file://rust/crates/server/src/file/upload.rs#L200-L206)
- [upload.rs:200-235](file://rust/crates/server/src/file/upload.rs#L200-L235)

### Adding Support for a New File Format
Follow this order:

1. **Define or extend a folder role if the format needs isolation.**  
   - Add a variant in `FileFolder` only if the new format has distinct storage, access, or lifecycle concerns.
   - Set `allowed_mime_types`, `allowed_extensions`, `max_file_size_bytes`, cache policy, and direct-upload eligibility.

2. **Register the format’s MIME-to-extension mapping.**  
   - Extend `extension_table()` so the server recognizes the new extension.
   - If the format has a reliable signature, extend `sniff()` with magic bytes.
   - If it is binary and prone to extension misuse, add its MIME to `detectable_mimes()` so mismatches are rejected.

3. **Add sanitization or inspection if the format can execute code.**  
   - Implement a sanitizer function similar to the SVG sanitizer.
   - Call it conditionally in the upload pipeline based on MIME or extension.
   - Enforce a strict size cap for expensive sanitizers.

4. **Update download behavior if the format should be inline or protected.**  
   - Add the MIME to the inline list if browsers should render it.
   - Confirm folder-level cache control is appropriate.

5. **Test end-to-end.**  
   - Test malicious payloads, mismatches, range requests, and expiration behavior.

**Section sources**
- [folder.rs:5-88](file://rust/crates/server/src/file/folder.rs#L5-L88)
- [folder.rs:90-194](file://rust/crates/server/src/file/folder.rs#L90-L194)
- [mime.rs:200-322](file://rust/crates/server/src/file/mime.rs#L200-L322)
- [sanitizer.rs:14-67](file://rust/crates/server/src/file/sanitizer.rs#L14-L67)
- [mod.rs:351-415](file://rust/crates/server/src/file/mod.rs#L351-L415)

### Implementing Custom Sanitizers for Specialized Content Types
To implement a new sanitizer:

1. Define a new function receiving bytes and returning cleaned bytes or an error.
2. Reject malformed input early:
   - Check maximum size.
   - Reject unsafe constructs like DOCTYPE where applicable.
   - Validate encoding requirements.
3. Process content incrementally when possible to avoid excessive memory allocation.
4. Strip executable behavior first, then metadata, then content normalization.
5. Preserve only attributes, namespaces, links, and content necessary for rendering or display.
6. Wire the sanitizer into the upload handler based on MIME or extension.
7. Decide whether to reject on failure or fall back to raw content; rejection is safer for highly malicious formats.

The SVG implementation demonstrates recommended patterns: tag whitelisting, attribute filtering, scheme and URL validation, CDATA and comment handling, root element validation, and strict well-formedness checks.

**Section sources**
- [sanitizer.rs:14-67](file://rust/crates/server/src/file/sanitizer.rs#L14-L67)
- [sanitizer.rs:69-139](file://rust/crates/server/src/file/sanitizer.rs#L69-L139)
- [sanitizer.rs:140-200](file://rust/crates/server/src/file/sanitizer.rs#L140-L200)
- [sanitizer.rs:201-333](file://rust/crates/server/src/file/sanitizer.rs#L201-L333)

### Monitoring Upload Abuse and Security Threats
Although explicit centralized audit logging is not shown in these files, operators should instrument the following observable decision points:

| Threat | Control Point | Recommended Log Fields |
|---|---|---|
| Path traversal | Storage path assertion | Operation, rejected reason, caller context |
| Malicious MIME mismatch | MIME mismatch error | File ID, declared extension, detected type, error message |
| Oversized upload | Size validation and too-large upload error | File ID, claimed size, folder maximum |
| Unsafe SVG | SVG sanitizer rejection or size cutoff | File ID, rejection reason |
| Unauthorized download | Failed JWT verification or payload mismatch | Attempted file ID, workspace ID, token validity |
| Expired or cross-workspace access | Token expiration or workspace scope check | File ID, requested workspace ID |
| Stale pending uploads | Pending-file expiry configuration | Batch counts, oldest pending timestamp |

Suggested metrics:
- Count by rejection code.
- Time to reject for oversized files.
- Number of failed JWT verifications per folder.
- Rate of path-validation failures.
- SVG sanitization latency and failure rate.
- Presigned download redirection percentage.

**Section sources**
- [validation.rs:31-63](file://rust/crates/server/src/file/validation.rs#L31-L63)
- [upload.rs:43-141](file://rust/crates/server/src/file/upload.rs#L43-L141)
- [mime.rs:31-89](file://rust/crates/server/src/file/mime.rs#L31-L89)
- [mod.rs:161-271](file://rust/crates/server/src/file/mod.rs#L161-L271)

## Conclusion
Nudge’s file security model is deliberately conservative. It prioritizes:
- Explicit folder-based policy.
- Path sanitization before storage operations.
- Content-type detection stronger than relying on client-declared MIME values.
- Sanitization for the most visible executable-markup risk in SVG.
- Token-scoped access for uploads and downloads.
- Safe defaults such as disabling content-type sniffing on responses.

When extending the system, prefer allowlists for both formats and behaviors, keep sanitization bounded by size and throughput, and isolate risky formats behind narrower folders. The modular architecture clearly separates validation, sanitization, MIME policy, storage access, and HTTP routing, making it manageable to evolve security controls for new formats without rewriting the entire pipeline.