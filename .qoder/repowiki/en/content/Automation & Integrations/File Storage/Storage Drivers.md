# Storage Drivers

<cite>
**Referenced Files in This Document**
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [drivers/mod.rs](file://rust/crates/server/src/file/drivers/mod.rs)
- [local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [upload.rs](file://rust/crates/server/src/file/upload.rs)
- [folder.rs](file://rust/crates/server/src/file/folder.rs)
- [mod.rs](file://rust/crates/server/src/file/mod.rs)
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [schema.rs](file://rust/crates/server/src/query/entry/schema.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [GraphQL Surface and Upload Workflow](#graphql-surface-and-upload-workflow)
7. [Application Tarball Authorization Rules](#application-tarball-authorization-rules)
8. [Authorization Layer](#authorization-layer)
9. [Dependency Analysis](#dependency-analysis)
10. [Performance Considerations](#performance-considerations)
11. [Configuration Reference](#configuration-reference)
12. [Custom Driver Implementation Guide](#custom-driver-implementation-guide)
13. [Troubleshooting Guide](#troubleshooting-guide)
14. [Conclusion](#conclusion)

## Introduction
This document explains Nudge’s file storage driver architecture, upload workflow, and authorization rules for storage backends. The system provides a common abstraction over multiple storage targets:

- Local filesystem backend.
- S3-compatible object storage backend with presigned URL support for direct browser uploads and downloads.
- File upload orchestration layer that validates inputs, persists pending state, builds upload targets, streams uploaded bytes, and promotes completed files.
- Authorization gate that enforces workspace activation and rejects application tarball uploads from scoped applications.
- Download flow backed by signed JWT tokens and per-folder policies.
- Official GraphQL schema surface declaring `FileObject`, `FileUploadTarget`, and `FileWithSignedUrl`.

The central theme is path validation and scope enforcement before any storage operation reaches a specific backend, combined with an authorization layer that restricts who can start or complete uploads in certain folders such as `app-tarball`.

## Project Structure
The file subsystem lives under `rust/crates/server/src/file`. The relevant modules are:

| Module | Responsibility |
| --- | --- |
| `file::drivers` | Backend-specific implementations. |
| `file::drivers::local` | In-process filesystem storage. |
| `file::drivers::s3` | AWS S3 or compatible HTTP object storage. |
| `file::storage` | Common types, shared driver wrapping, validation helpers, and public operations. |
| `file::upload` | Upload request lifecycle, pending file state, presigned or proxied upload targets, and completion/abort handlers. |
| `file::folder` | Logical folder enum, MIME rules, cache policies, size limits, and upload capability markers. |
| `file::mod.rs` | File routing, signed URL helper, avatar signing flow, and file download handler. |
| `query::entry::graphql` | Core query entry points including upload mutations and their authorization checks. |
| `query::entry::schema` | SDL generation exposing `FileObject`, `FileUploadTarget`, and upload mutation signatures. |

```mermaid
graph TB
    Entry["Query entry point"] --> Router["GraphQL core fields"]
    Router --> Authz["require_file_upload_permission"]
    Authz --> UploadLayer["Upload orchestrator"]
    UploadLayer --> StorageFacade["FileStorage facade"]
    StorageFacade --> ValidatedDriver["ValidatedDriver"]
    ValidatedDriver --> LocalDriver["LocalDriver"]
    ValidatedDriver --> S3Driver["S3Driver"]
    Router --> Schema["SDL surface"]
    Schema --> FileTypes["FileObject / FileUploadTarget / FileWithSignedUrl"]
```

**Diagram sources**
- [graphql.rs:3275-3322](file://rust/crates/server/src/query/entry/graphql.rs#L3275-L3322)
- [upload.rs:577-666](file://rust/crates/server/src/file/upload.rs#L577-L666)
- [storage.rs:54-200](file://rust/crates/server/src/file/storage.rs#L54-L200)
- [schema.rs:226-231](file://rust/crates/server/src/query/entry/schema.rs#L226-L231)

## Core Components
Nudge’s storage layer has several conceptual roles:

1. **Backend contract**: A common interface surface implemented by each driver through enum-backed dispatch rather than a formal Rust trait; all concrete drivers share one set of methods through wrappers.
2. **Validation and location layer**: Builds and checks logical storage paths so every backend always operates inside a safe workspace-application-folder scope.
3. **Upload orchestration**: Translates business requests into backend calls, maintains pending file records, returns either presigned or proxy upload targets, and completes or aborts uploads.
4. **Authorization gate**: Enforces workspace activation and special protection for the `app-tarball` folder.
5. **Download flow**: Uses folder-aware signed URLs and database state to serve uploaded files safely.
6. **Public GraphQL contract**: Declares the output shapes and mutation signatures used by clients.

### Effective Driver Operations
The effective driver interface is represented by these operations:

| Operation | Meaning | Backends |
| --- | --- | --- |
| Start write | Open a new writer for sequential chunks. | Local and S3. |
| Metadata | Return file size and optional checksum. | Local and S3. |
| Read prefix | Read the first N bytes into memory. | Local and S3. |
| Open read | Stream a byte range to the caller. | Local and S3. |
| Rename | Move or atomically replace a stored object. | Local and S3. |
| Delete | Remove an object; semantics depend on the backend. | Local and S3. |
| Presigned upload URL | Generate a short-lived upload link. | Only S3 when enabled. |
| Presigned download URL | Generate a short-lived download link. | Only S3 when enabled. |

These operations are exposed through `ValidatedDriver`, which enforces input path safety before delegating to the selected backend. A higher-level `FileStorage` facade wraps this with location-based resource path construction and validation.

**Section sources**
- [storage.rs:28-74](file://rust/crates/server/src/file/storage.rs#L28-L74)
- [storage.rs:90-200](file://rust/crates/server/src/file/storage.rs#L90-L200)
- [storage.rs:285-384](file://rust/crates/server/src/file/storage.rs#L285-L384)

## Architecture Overview
The runtime flow uses `RawDriver` to choose between `LocalDriver` and `S3Driver` at startup time, then passes every call through `ValidatedDriver`. Callers do not need to branch logic based on storage type because they interact with the validated wrapper.

```mermaid
classDiagram
    class FileStorage {
        +resource_path(folder, relative_path) String
        +storage_path(location, resource_path) String
        +validate(location, resource_path) String
        +start_write(location, resource_path, content_type) Writer
        +metadata(location, resource_path) StoredFile?
        +read_prefix(location, resource_path, byte_count) Vec<u8>
        +open_read(location, resource_path, start, length) Body
        +move_file(from, from_resource_path, to, to_resource_path, if_match_checksum) void
        +delete_file(location, resource_path) void
        +presigned_upload_url(location, resource_path, content_type, content_length, expires_in_secs) String?
        +presigned_download_url(location, resource_path, expires_in_secs, content_type, content_disposition, cache_control) String?
    }

    class ValidatedDriver {
        -raw RawDriver
        +start_write(file_path, content_type) Writer
        +metadata(file_path) StoredFile?
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, if_match_checksum) void
        +delete(file_path) void
        +presigned_upload_url(file_path, content_type, content_length, expires_in_secs) String?
        +presigned_download_url(file_path, expires_in_secs, content_type, content_disposition, cache_control) String?
    }

    class RawDriver {
    }

    class LocalDriver {
        +new(root) LocalDriver
        +start_write(file_path) LocalWriter
        +metadata(file_path) StoredFile?
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, if_match_checksum) void
        +delete(file_path) void
    }

    class S3Driver {
        +new(options) Result
        +with_http_client(options, client) Result
        +metadata(object_key) StoredFile?
        +read_prefix(object_key, byte_count) Vec<u8>
        +open_read(object_key, start, length) Body
        +start_write(object_key, content_type) S3Writer
        +rename(from, to, if_match_checksum) void
        +delete(object_key) void
        +presigned_upload_url(object_key, content_type, content_length, expires_in_secs) Option~String~
        +presigned_download_url(object_key, expires_in_secs, content_type, content_disposition, cache_control) Option~String~
    }

    FileStorage --> ValidatedDriver : "wraps"
    ValidatedDriver --> RawDriver : "dispatches"
    RawDriver <|-- LocalDriver
    RawDriver <|-- S3Driver
    Writer <|.. LocalWriter
    Writer <|.. S3Writer
```

**Diagram sources**
- [storage.rs:54-200](file://rust/crates/server/src/file/storage.rs#L54-L200)
- [storage.rs:285-384](file://rust/crates/server/src/file/storage.rs#L285-L384)
- [local.rs:40-200](file://rust/crates/server/src/file/drivers/local.rs#L40-L200)
- [s3.rs:25-120](file://rust/crates/server/src/file/drivers/s3.rs#L25-L120)

**Section sources**
- [storage.rs:28-200](file://rust/crates/server/src/file/storage.rs#L28-L200)

## Detailed Component Analysis

### Driver Abstraction Layer
`RawDriver` is an enum that holds either `LocalDriver` or `S3Driver`. `ValidatedDriver` adds path safety validation before delegation. `FileStorage` translates high-level location parameters (`workspace_id`, `application_universal_identifier`, `folder`) into backend-safe storage paths.

Key design points:
- All public driver operations receive validated string paths constructed by `FileStorage::storage_path`.
- Path checks reject unsafe components, enforce minimum segment structure, and ensure final paths remain within their expected workspace-application-folder prefix.
- Errors are normalized to `StorageError` values instead of leaking backend-specific I/O errors up through the API surface.

```mermaid
flowchart TD
    Start["Public FileStorage method"] --> Validate["Validate resource path and scope"]
    Validate --> Build["Build canonical storage path"]
    Build --> Dispatch{"Selected backend?"}
    Dispatch -->|Local| LocalOp["Call LocalDriver"]
    Dispatch -->|S3| S3Op["Call S3Driver"]
    LocalOp --> Result["Return result or StorageError"]
    S3Op --> Result
```

**Diagram sources**
- [storage.rs:163-200](file://rust/crates/server/src/file/storage.rs#L163-L200)
- [storage.rs:285-384](file://rust/crates/server/src/file/storage.rs#L285-L384)

**Section sources**
- [storage.rs:28-161](file://rust/crates/server/src/file/storage.rs#L28-L161)
- [storage.rs:285-384](file://rust/crates/server/src/file/storage.rs#L285-L384)

### Local Filesystem Driver
The local driver stores files under an absolute root directory configured globally. Its responsibility extends beyond simple read/write: it manages scoped directories, partial uploads, symlink safety, rename preconditions, and stream ranges.

#### Directory Layout and Path Mapping
Storage paths follow this structure:

1. Workspace identifier.
2. Application universal identifier.
3. Folder name, such as `core-picture`, `files-field`, `workflow`, etc.
4. Optional additional hierarchy for resources like field-owned files.
5. Final file name.

For example: `workspace/application/folder/resource-path/file-name`.

The local driver requires at least four path segments because the workspace, application, and folder form its writable scope. Lower-level code also rejects empty names and controls trailing slash handling.

#### Path Safety and Scope Enforcement
The driver rejects:

- Paths containing non-UTF-8 segments.
- Unsafe path components.
- Paths shorter than four segments.
- Symlink directories used as storage prefixes.
- Target paths that escape the resolved scope after canonicalization.
- Writing directly into symlinks.

It also prevents writing through target paths that resolve to a symlink and treats intermediate symlinks carefully during writable scope traversal.

#### Permissions Handling
The driver creates missing directories when necessary during write and move operations. Before accessing any path:

- It resolves a root scope against the configured local storage path.
- It refuses to operate through existing symlinks as directories.
- It returns `AccessDenied` if canonical resolution escapes expected boundaries.
- It reports I/O failures as generic backend errors.

On POSIX systems, inode/device identity is used to distinguish whether an open handle refers to the same underlying file, helping catch race conditions during read operations.

#### Write Semantics and Partial Files
A new write creates a temporary partial file named `.uuid.part` in the target parent directory. After successful flush and shutdown, the partial file is atomically renamed to the target path. If writing fails, abort, or drop occurs, the partial file is removed.

#### Large File Reading
Streaming reads use a seekable handle, optional offset, and length-limited slice. Prefix reads allocate a buffer capped at 1 MiB unless less data is requested.

#### Conditional Renames
If a matching checksum is provided, the driver performs a promotion-style move:

1. Rename source to a `.promoting` temporary claim.
2. Compare the claim’s computed filesystem checksum with the expected value.
3. Move the claim to the final target only if they match.
4. Restore the original source path on failure.

On Unix, the checksum combines inode number, file length, and modification timestamp. On other platforms, it falls back to modification timestamp.

```mermaid
flowchart TD
    StartWrite["start_write(path)"] --> Resolve["Resolve writable path"]
    Resolve --> CreatePartial["Create .uuid.part"]
    CreatePartial --> AcceptChunks["accept chunk writes"]
    AcceptChunks --> Finish{"finish()?"}
    Finish -->|Success| AtomicRename["Rename partial to target"]
    Finish -->|Failure| Cleanup["Delete partial file"]
    AcceptChunks --> Abort["abort()"]
    Abort --> Cleanup
    AtomicRename --> End["Writable object exists"]
    Cleanup --> Error["Storage error"]
```

**Diagram sources**
- [local.rs:365-499](file://rust/crates/server/src/file/drivers/local.rs#L365-L499)

**Section sources**
- [local.rs:40-99](file://rust/crates/server/src/file/drivers/local.rs#L40-L99)
- [local.rs:100-200](file://rust/crates/server/src/file/drivers/local.rs#L100-L200)
- [local.rs:200-365](file://rust/crates/server/src/file/drivers/local.rs#L200-L365)
- [local.rs:365-499](file://rust/crates/server/src/file/drivers/local.rs#L365-L499)

### S3-Compatible Driver
The S3 driver implements AWS S3-compatible operations using a custom HTTP client and manual request signing. It supports:

- Bucket and region configuration.
- Custom endpoints for S3-compatible providers.
- Direct browser uploads via presigned PUT URLs.
- Direct downloads via presigned GET URLs with response headers like content disposition, content type, and cache control.
- Multipart upload for large files.
- Conditional copy fallback when a provider does not support `x-amz-copy-source-if-match`.

#### Configuration Model
`S3DriverOptions` includes:

| Field | Meaning |
| --- | --- |
| `bucket` | Target object bucket. |
| `region` | Region used for credential signing. |
| `endpoint` | Base URL for normal object requests. |
| `presign_base` | Base URL used for presigned upload/download URLs. Falls back to `endpoint` if unset. |
| `presign_enabled` | Enables generation of presigned URLs. |
| `credentials` | Optional explicit access key ID and secret access key. |

`S3Driver` exposes both `new` and `with_http_client`, allowing tests or alternate environments to inject a `SecureHttpClient`. Endpoint validation rejects unsupported schemes and embedded credentials.

#### Request Signing and URLs
The driver computes AWS Signature Version 4:

- Canonical URI from the request URL path.
- Sorted query parameters.
- Signed headers map.
- Payload hash.
- Credential scope formatted with date and region.
- HMAC-SHA256 signature derived from a signing key.

It then sends requests through `SecureHttpClient` with `Authorization`, content SHA-256, and date headers. For presigning, it generates `X-Amz-*` query parameters and uses an unsigned-payload convention where appropriate.

#### Large File Uploads
Multipart upload starts with a POST creating an upload ID. Each chunk is sent as a part numbered from 1 upward. The part size constant is 8 MiB, and there is an upper bound of 10,000 parts.

#### Browser Access with Presigned URLs
Presigned URLs are returned only when `presign_enabled` is true:

- Upload presigned URLs accept fixed content type and content length.
- Download presigned URLs allow response content-disposition, content type, and optional cache-control override.
- Expiration must be between 1 second and 604,800 seconds (7 days).

When presigned URLs are disabled, clients fall back to proxy uploads through the server’s `/file-upload/{id}` endpoint.

#### Conditional Copy Fallback
When renaming objects conditionally, the driver first tries copying with `x-amz-copy-source-if-match`. If a provider returns “not implemented,” it disables conditional copy for future attempts in that driver instance and retries the plain copy operation.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant UploadRoute as "/file-upload/{id}"
    participant Storage as "FileStorage"
    participant Driver as "S3Driver"
    participant S3 as "S3 Endpoint"

    Client->>UploadRoute: Prepare upload
    UploadRoute->>Storage: Build upload target
    Storage->>Driver: Presigned upload URL
    alt Presign enabled
        Driver->>S3: Sign URL
        S3-->>Driver: Signed URL
        Driver-->>UploadRoute: Return presigned URL
    else Proxy upload
        UploadRoute-->>Client: Proxied upload URL with token
        Client->>UploadRoute: Stream file bytes
        UploadRoute->>Storage: Start write and stream chunks
        Storage->>Driver: Part uploads
        Driver->>S3: Multi-part upload requests
        S3-->>Driver: Part responses
        Driver-->>UploadRoute: Complete multipart
    end
    UploadRoute-->>Client: Upload complete
```

**Diagram sources**
- [upload.rs:680-745](file://rust/crates/server/src/file/upload.rs#L680-L745)
- [s3.rs:520-672](file://rust/crates/server/src/file/drivers/s3.rs#L520-L672)

**Section sources**
- [s3.rs:25-120](file://rust/crates/server/src/file/drivers/s3.rs#L25-L120)
- [s3.rs:120-199](file://rust/crates/server/src/file/drivers/s3.rs#L120-L199)
- [s3.rs:200-400](file://rust/crates/server/src/file/drivers/s3.rs#L200-L400)
- [s3.rs:400-672](file://rust/crates/server/src/file/drivers/s3.rs#L400-L672)

### File Location and Path Composition
The location layer composes logical paths using:

- `FileLocation`: workspace, application universal identifier, and logical folder.
- `FileStorage::resource_path`: folder plus relative path.
- `FileStorage::storage_path`: workspace/application/folder/resource composition.
- `FileStorage::validate`: applies per-folder validation rules and ensures the resulting storage path starts with the expected prefix.

This separation lets the database store an application-aware path and lets storage backends treat each workspace-application-folder combination as an isolated namespace.

**Section sources**
- [storage.rs:33-47](file://rust/crates/server/src/file/storage.rs#L33-L47)
- [storage.rs:285-360](file://rust/crates/server/src/file/storage.rs#L285-L360)

### File Download and Signed URL Signing
The download route receives a folder slug and file identifier. It validates both values and requires a JWT token. The signed JWT contains:

- Workspace ID.
- File ID.
- Subject workspace ID.
- Optional expiration depending on folder policy.

Only active files with status `UPLOADED` are served, and static assets and application registrations are excluded. Some folders ignore expiration; most enforce expiration.

The helper `FileUrlSigner` signs tokens for direct picture access and generates server-relative URLs combining the configured server URL, folder, file ID, and token.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant FileRouter as "GET /file/{folder}/{id}"
    participant Signer as "FileUrlSigner"
    participant Database as "PostgreSQL"

    Browser->>FileRouter: Request with folder, id, token
    FileRouter->>Signer: Verify typed file token
    Signer-->>FileRouter: Decoded payload
    FileRouter->>Database: Check file exists and is uploaded
    Database-->>FileRouter: File record
    FileRouter-->>Browser: File bytes or Forbidden
```

**Diagram sources**
- [mod.rs:41-113](file://rust/crates/server/src/file/mod.rs#L41-L113)
- [mod.rs:115-200](file://rust/crates/server/src/file/mod.rs#L115-L200)
- [folder.rs:116-137](file://rust/crates/server/src/file/folder.rs#L116-L137)

**Section sources**
- [mod.rs:41-113](file://rust/crates/server/src/file/mod.rs#L41-L113)
- [mod.rs:115-200](file://rust/crates/server/src/file/mod.rs#L115-L200)
- [folder.rs:116-137](file://rust/crates/server/src/file/folder.rs#L116-L137)

### Upload Flow
The upload pipeline handles both direct browser uploads and server-proxied uploads.

Key steps:

1. Decide storage backend from `STORAGE_TYPE`.
2. Validate folder and declared size.
3. Reject SVG uploads larger than the sanitizable threshold.
4. Compute the unique file name.
5. Resolve the application context from the workspace or field metadata.
6. Insert a pending file record with status `PENDING`.
7. Build an upload target:
   - Prefer an S3 presigned upload URL when available.
   - Fall back to a server-side upload URL protected by a file-upload JWT.
8. Stream incoming bytes to the configured backend through the correct writer.
9. Promote or mark the pending file completed.

The internal `UploadTarget` model carries `fileId`, `uploadUrl`, `contentType`, and `expiresAt`; these values are projected into the official GraphQL `FileUploadTarget` response type.

```mermaid
flowchart TD
    Start["create_file_upload"] --> ValidateSize["Validate folder and size"]
    ValidateSize --> ComputeName["Compute file ID and name"]
    ComputeName --> ResolveApp["Resolve workspace application or field metadata"]
    ResolveApp --> InsertPending["Insert PENDING file record"]
    InsertPending --> BuildTarget["Build upload target"]
    BuildTarget --> HasPresign{"S3 presign enabled?"}
    HasPresign -->|Yes| PresignURL["Return presigned upload URL"]
    HasPresign -->|No| ProxyURL["Return proxied upload URL with JWT"]
    ProxyURL --> StreamBytes["Receive file stream"]
    PresignURL --> StreamBytes
    StreamBytes --> Backend["Write chunks to Local or S3"]
    Backend --> Complete["Mark upload complete"]
```

**Diagram sources**
- [upload.rs:200-313](file://rust/crates/server/src/file/upload.rs#L200-L313)
- [upload.rs:321-358](file://rust/crates/server/src/file/upload.rs#L321-L358)
- [upload.rs:577-666](file://rust/crates/server/src/file/upload.rs#L577-L666)

**Section sources**
- [upload.rs:321-358](file://rust/crates/server/src/file/upload.rs#L321-L358)
- [upload.rs:577-666](file://rust/crates/server/src/file/upload.rs#L577-L666)

## GraphQL Surface and Upload Workflow
The server exposes three official file-upload mutations and the related output types through SDL and introspection:

### Output Types
- `FileObject` represents an uploaded file referenced by a record field. It declares:
  - `fileId` (`UUID!`).
  - `label` (`String!`).
  - `extension` (`String`).
  - `url` (`String`).
- `FileUploadTarget` is returned by `createFileUpload`:
  - `fileId` (`UUID!`).
  - `uploadUrl` (`String!`).
  - `contentType` (`String!`).
  - `expiresAt` (`DateTime!`).
- `FileWithSignedUrl` is returned by `completeFileUpload`:
  - `id` (`UUID!`).
  - `path` (`String!`).
  - `size` (`Float!`).
  - `createdAt` (`DateTime!`).
  - `url` (`String!`).

The `ObjectMetadata` structure used by the front-end includes a `color` field on projected file objects; this field powers object icon coloring in the command menu.

### Mutation Contract
| Mutation | Arguments | Returns | Purpose |
| --- | --- | --- | --- |
| `createFileUpload` | `filename: String!`, `size: Float!`, `fileFolder: String!`, `fieldMetadataId: String`, `fieldMetadataUniversalIdentifier: String` | `FileUploadTarget!` | Validates the folder, creates a pending file record, and returns the upload target. |
| `completeFileUpload` | `fileId: String!` | `FileWithSignedUrl!` | Confirms completion of the pending upload and returns the completed file URL. |
| `abortFileUpload` | `fileId: String!` | `Boolean!` | Cancels or removes the pending upload, optionally filtered by uploader. |

Field metadata of type `Files` maps to `[FileObject]` in GraphQL, not `RawJson`. Tests assert that this shape is intentionally aligned with the upstream contract, while scalars like `RawJson` and `Position` retain their own scalar type.

**Section sources**
- [schema.rs:226-231](file://rust/crates/server/src/query/entry/schema.rs#L226-L231)
- [schema.rs:400-414](file://rust/crates/server/src/query/entry/schema.rs#L400-L414)
- [schema.rs:447-461](file://rust/crates/server/src/query/entry/schema.rs#L447-L461)
- [schema.rs:892-915](file://rust/crates/server/src/query/entry/schema.rs#L892-L915)
- [upload.rs:190-196](file://rust/crates/server/src/file/upload.rs#L190-L196)
- [upload.rs:1395-1416](file://rust/crates/server/src/file/upload.rs#L1395-L1416)

## Application Tarball Authorization Rules
Starting with this implementation, calling application identity affects upload authorization for the `app-tarball` folder. This is a server-side protection designed to prevent workspace-scoped applications from uploading arbitrary application packages, while preserving normal behavior for OAuth-only integrations.

### Behavior Summary
For `createFileUpload` targeting `app-tarball`:

1. The GraphQL entry point resolves the declared folder.
2. It calls `require_file_upload_permission`, passing the folder and allowing workspace activation for upload creation.
3. If the folder is `app-tarball` and the request includes a calling application, the server queries `core.application.sourceType`.
4. Applications whose `sourceType` is anything other than `oauth-only` are denied even if they have member-level permissions or upload flags.
5. OAuth-only applications retain normal member-level permission checks; the `app-tarball` protection is bypassed for them.

In effect:

- Locally scoped or custom applications are denied regardless of UPLOAD_FILE flags.
- OAuth-only applications are treated as normal callers and may proceed if workspace activation and standard upload authorization succeed.
- Requests without a calling application are not rejected solely by the `app-tarball` check; they continue through the standard workspace-activation and permission gates.

This distinction matters because application tarballs represent deployment-capable packages. Blocking scoped applications prevents workspaces from elevating custom app identities into package-upload contexts, while still supporting integrations built as OAuth applications.

```mermaid
flowchart TD
    Request["createFileUpload(app-tarball)"] --> ResolveAuth["Resolve workspace and auth context"]
    ResolveAuth --> CheckApp{"Calling application?"}
    CheckApp -->|No| NormalGate["Standard workspace activation and permission gates"]
    CheckApp -->|Yes| QuerySourceType["Read core.application.sourceType"]
    QuerySourceType --> IsOAuthOnly{"sourceType == oauth-only?"}
    IsOAuthOnly -->|Yes| NormalGate
    IsOAuthOnly -->|No| Deny["PERMISSION_DENIED"]
    NormalGate --> Continue{"Workspace activated and permitted?"}
    Continue -->|Yes| Proceed["Proceed to upload orchestration"]
    Continue -->|No| Deny
```

**Diagram sources**
- [graphql.rs:3324-3359](file://rust/crates/server/src/query/entry/graphql.rs#L3324-L3359)
- [graphql.rs:3281-3298](file://rust/crates/server/src/query/entry/graphql.rs#L3281-L3298)

**Section sources**
- [graphql.rs:3324-3359](file://rust/crates/server/src/query/entry/graphql.rs#L3324-L3359)
- [graphql.rs:3275-3298](file://rust/crates/server/src/query/entry/graphql.rs#L3275-L3298)

## Authorization Layer
File uploads go through the GraphQL `createFileUpload`, `completeFileUpload`, and `abortFileUpload` entry points. Each of these invokes `require_file_upload_permission` with different parameters:

- `createFileUpload` sets `allow_workspace_activation = true` and forwards the intended `fileFolder`.
- `completeFileUpload` and `abortFileUpload` set `allow_workspace_activation = false` because the upload target was already created.

The current authorization gate covers two concerns:

1. **Application tarball restriction**: Scoped non-OAuth applications cannot create uploads in `app-tarball`.
2. **Workspace activation gate**: When allowed, workspace activation status participates in deciding whether the operation is permitted.

Errors raised by the permission flag gate are modeled as forbidden errors with subcode `PERMISSION_DENIED` and a user-friendly message directing users to contact their workspace administrator.

Tests validate both membership denial (without UPLOAD_FILE) and the application tarball restriction for scoped applications versus OAuth-only applications.

**Section sources**
- [graphql.rs:3275-3322](file://rust/crates/server/src/query/entry/graphql.rs#L3275-L3322)
- [graphql.rs:3324-3359](file://rust/crates/server/src/query/entry/graphql.rs#L3324-L3359)

## Dependency Analysis
The following diagram shows runtime dependencies among the storage-related modules.

```mermaid
graph LR
    Main["Server main"] --> FileModule["file/mod.rs"]
    FileModule --> Upload["file/upload.rs"]
    Upload --> Storage["file/storage.rs"]
    Storage --> Drivers["file/drivers/mod.rs"]
    Drivers --> Local["file/drivers/local.rs"]
    Drivers --> S3["file/drivers/s3.rs"]
    Storage --> Folder["file/folder.rs"]
    Main --> GraphQlEntry["query/entry/graphql.rs"]
    GraphQlEntry --> Upload
    GraphQlEntry --> Schema["query/entry/schema.rs"]
```

**Diagram sources**
- [mod.rs:1-20](file://rust/crates/server/src/file/mod.rs#L1-L20)
- [upload.rs:200-245](file://rust/crates/server/src/file/upload.rs#L200-L245)
- [storage.rs:1-12](file://rust/crates/server/src/file/storage.rs#L1-L12)
- [drivers/mod.rs:1-2](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [graphql.rs:3275-3322](file://rust/crates/server/src/query/entry/graphql.rs#L3275-L3322)
- [schema.rs:226-231](file://rust/crates/server/src/query/entry/schema.rs#L226-L231)

### Coupling and Boundaries
- `file::drivers` is intentionally minimal and focused on backend details.
- `file::storage` isolates callers from backend-specific initialization.
- `file::upload` depends on environment variables and database state but delegates persistence semantics to `FileStorage`.
- `file::folder` is read-only domain data about allowed MIME types, extensions, size limits, and cache policies.
- `file::mod.rs` owns HTTP wiring and token-signed download access.
- `query::entry::graphql` owns GraphQL authorization decisions for uploads.
- `query::entry::schema` owns SDL declarations for file-related types.

There is no circular dependency between the two concrete drivers. Both depend only on shared storage types and validation utilities.

**Section sources**
- [storage.rs:1-12](file://rust/crates/server/src/file/storage.rs#L1-L12)
- [drivers/mod.rs:1-2](file://rust/crates/server/src/file/drivers/mod.rs#L1-L2)
- [upload.rs:200-245](file://rust/crates/server/src/file/upload.rs#L200-L245)
- [folder.rs:1-63](file://rust/crates/server/src/file/folder.rs#L1-L63)
- [graphql.rs:3275-3322](file://rust/crates/server/src/query/entry/graphql.rs#L3275-L3322)
- [schema.rs:226-231](file://rust/crates/server/src/query/entry/schema.rs#L226-L231)

## Performance Considerations

### Local Storage
- Writing is buffered through a single write operation into a partial file, then atomically renamed once flushed.
- Streaming reads avoid loading entire large files into RAM when using byte-range streams.
- Prefix reads cap the buffer at 1 MiB.
- Conditional renames add extra metadata and temporary files to prevent races.
- Permission-sensitive path traversal checks occur before every I/O operation, adding filesystem stat calls.

Optimizations that could be considered without changing contracts:

- Use buffered writers sized appropriately for large files.
- Cache canonicalized roots to reduce repeated directory creation and canonicalization.
- Log failed path resolutions for faster troubleshooting.

### S3 Storage
- Multipart upload uses 8 MiB parts, which is appropriate for many S3-compatible providers and allows parallelizable uploads.
- Reads are streamed via HTTP range headers, avoiding full-object downloads when only portions are needed.
- Copy-and-delete renames transfer the full object again over the network, so frequent renames on large S3 objects may incur bandwidth and latency costs.
- Conditional copy introduces an extra request and a capability probe. Providers that fail once will downgrade to plain copy.

Recommended operational practices:

- Keep `STORAGE_S3_NAME` and `STORAGE_S3_REGION` accurate for each environment.
- Tune upload URL expiration through `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN` if browsers may stall before uploading.
- Avoid excessive rename operations on very large objects.
- Monitor network timeouts from `SecureHttpClient` because S3 operations can be latency-sensitive.

[No sources needed since this section provides general guidance]

## Configuration Reference

### Environment Variables Used by the Storage System
| Variable | Default | Meaning |
| --- | --- | --- |
| `STORAGE_TYPE` | `local` | Selects `local` or `s3` storage backend. |
| `STORAGE_LOCAL_PATH` | `.local-storage` | Absolute or relative filesystem root for the local driver. |
| `STORAGE_S3_NAME` | None | Bucket name for S3-compatible storage. |
| `STORAGE_S3_REGION` | None | Region for S3 credential signing. |
| `STORAGE_S3_ENDPOINT` | None | Base endpoint for normal S3 requests. |
| `STORAGE_S3_PRESIGNED_URL_BASE` | None | Base endpoint for presigned upload/download URLs. |
| `STORAGE_S3_ACCESS_KEY_ID` | None | Explicit S3 access key ID. |
| `STORAGE_S3_SECRET_ACCESS_KEY` | None | Explicit S3 secret access key. |
| `STORAGE_S3_PRESIGNED_URL_ENABLED` | Enabled unless explicitly false | Allows generating presigned upload/download URLs. |
| `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN` | 900 seconds | Default lifetime for direct upload URLs. |
| `FILE_TOKEN_EXPIRES_IN` | 86,400 seconds | Token lifetime for signed file downloads. |

Backends are selected as follows:

- `STORAGE_TYPE=local`: Use `LocalDriver` backed by `storage_local_path`.
- `STORAGE_TYPE=s3` or `STORAGE_TYPE=s_3`: Use `S3Driver` built from S3-related environment variables.
- Any other value produces a backend storage error.

### Per-Folder Limits and Policies
Folder behavior is governed by `FileFolder`:

- Maximum sizes differ by folder; core pictures are limited smaller than most other folders.
- MIME types can be restricted per folder.
- Cache control and expiration policies vary by folder.
- Some folders allow direct browser uploads.

**Section sources**
- [upload.rs:200-245](file://rust/crates/server/src/file/upload.rs#L200-L245)
- [folder.rs:1-194](file://rust/crates/server/src/file/folder.rs#L1-L194)

## Custom Driver Implementation Guide
Although Nudge currently defines drivers as enum variants rather than a Rust trait, extending the system with another storage backend should follow the same structural pattern.

### Required Additions
To add a new driver called `NewDriver`:

1. Implement a struct similar to `S3Driver` or `LocalDriver`.
2. Provide methods for:
   - Starting a write stream or multipart session.
   - Reading metadata.
   - Reading byte ranges or prefixes.
   - Renaming or moving objects.
   - Deleting objects.
3. If the backend supports temporary client-facing access, optionally add presigned URL generation.
4. Add a variant to `RawDriver`.
5. Update the switch in `ValidatedDriver` to dispatch the new backend through the same method signatures.
6. Optionally update driver enumeration and startup selection.

### Contract Rules
Keep these rules when implementing a new driver:

- Treat all public paths as opaque strings validated by higher layers.
- Never rely on raw caller input for filesystem or object-key resolution.
- Map missing objects consistently with `StorageError::FileNotFound` or `None` metadata where semantically appropriate.
- Map permission failures to `StorageError::AccessDenied`.
- Map network and provider failures to `StorageError::Backend`.
- Preserve atomicity guarantees where possible; local renames already aim for this through partial files and claims.
- Do not log secrets, especially S3 credentials or signed URLs.
- Keep timeout and retry strategy separate from the driver when possible, because the HTTP stack used by the S3 driver is provided by shared secure HTTP client infrastructure.

```mermaid
flowchart TD
    DefineDriver["Define NewDriver struct and methods"] --> WrapWithEnum["Add NewDriver to RawDriver enum"]
    WrapWithEnum --> RouteInValidator["Dispatch new variant in ValidatedDriver"]
    RouteInValidator --> PublicAPI["Expose through FileStorage"]
    PublicAPI --> Test["Test path validation, permissions, rename, and streams"]
```

**Diagram sources**
- [storage.rs:54-74](file://rust/crates/server/src/file/storage.rs#L54-L74)
- [storage.rs:90-161](file://rust/crates/server/src/file/storage.rs#L90-L161)

**Section sources**
- [storage.rs:54-161](file://rust/crates/server/src/file/storage.rs#L54-L161)

## Troubleshooting Guide

### General Symptoms
| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| All file operations fail at startup or first access | Invalid storage backend selection or missing configuration | Verify `STORAGE_TYPE`, local storage path, or S3 bucket and region settings. |
| Writes appear to hang locally | Permissions issue preventing directory creation or file write | Ensure the process user can create directories under `STORAGE_LOCAL_PATH`. |
| Local paths return `AccessDenied` | Path escapes workspace/application/folder scope or points through symlinks | Inspect generated storage paths and remove symlink directories used as storage prefixes. |
| S3 uploads return gateway timeout | Network timeout or presigned URL expiry before upload completes | Increase `STORAGE_S3_PRESIGNED_URL_EXPIRES_IN`; verify DNS and network connectivity. |
| S3 presigned uploads are unavailable | `STORAGE_S3_PRESIGNED_URL_ENABLED=false` or credentials missing | Enable presigned URL support and configure credentials if required. |
| S3 rename fails because object changed | Conditional checksum mismatch | Retry the rename; if it is a one-time inconsistency, re-uploading may be necessary. |
| Avatar download returns Forbidden | Missing or expired signed token or wrong workspace/file mapping | Refresh the signed avatar URL; verify token expiration policy. |
| Uploaded file never completes | Pending file was created but upload did not finish | Clean up orphaned pending files and check upload timeout logs. |
| Upload fails with `PERMISSION_DENIED` for app-tarball | Calling application has a scoped `sourceType`, not `oauth-only` | Change the calling application’s source type to `oauth-only` or avoid uploading application tarballs from scoped apps. |
| `createFileUpload` rejects invalid folder | Unknown or unsupported `fileFolder` value | Use a valid `FileFolder` string recognized by the server. |
| Upload target expiry causes upload failure | Browser stalled before uploading via presigned URL | Adjust expiration or improve frontend retry UX. |

### Local Storage Checklist
- Confirm `STORAGE_LOCAL_PATH` resolves to a writable directory.
- Verify the directory is not a symbolic link.
- Check that workspace/application subdirectories can be created.
- Avoid storing files directly through paths containing `..` or unsafe UTF-8 sequences.
- Investigate rename operations when concurrent uploads or worker processes might touch the same logical file.

### S3 Checklist
- Confirm bucket name and region are set.
- Validate that credentials, IAM policy, and endpoint are reachable from the server host.
- If using a custom S3-compatible endpoint, ensure `endpoint` and optionally `presign_base` use `http` or `https` with no embedded credentials or query strings.
- Verify CORS configuration if browsers send direct uploads to a non-AWS endpoint.
- Check IAM policies for `PutObject`, `ListMultipartUploadParts`, `CompleteMultipartUpload`, `CopyObject`, `GetObject`, `HeadObject`, and `DeleteObject`.
- Restrict the policy to the intended bucket.

### Authorization Checklist
- Verify workspace activation for upload creation when required.
- Check whether the request is routed through `createFileUpload`, `completeFileUpload`, or `abortFileUpload`; authorization differs slightly because only creation accepts a folder and may activate a workspace.
- If blocking application tarball uploads, inspect `core.application.sourceType` for the calling application.
- Treat `PERMISSION_DENIED` with subcode `PERMISSION_DENIED` as a signal that membership or the application tarball protection gate rejected the request.

[No sources needed since this section aggregates documented behavior rather than quoting code]

## Conclusion
Nudge’s storage system separates storage backend concerns from business upload, download, and authorization flows. The effective driver contract covers writing, reading, metadata, renaming, deletion, and optional presigned access. The local driver is suitable for development and simple deployments, while the S3 driver provides scalable object storage with direct browser upload and download support. Shared validation ensures that all backends operate within safe workspace-scoped paths, and the centralized error model makes failures easier to reason about across environments.

The server-side authorization additions tighten upload security around `app-tarball` by rejecting scoped non-OAuth applications, and the GraphQL surface now exposes well-defined `FileObject`, `FileUploadTarget`, and `FileWithSignedUrl` types that clients can rely on for inspection and direct access. Together, these changes make the file system more secure, more portable, and better documented for consumers integrating with Nudge’s backend.