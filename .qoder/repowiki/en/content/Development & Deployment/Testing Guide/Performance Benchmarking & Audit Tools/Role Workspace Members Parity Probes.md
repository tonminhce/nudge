# Role Workspace Members Parity Probes

<cite>
**Referenced Files in This Document **
- [probe-ref-role-members.py](file://rust/parity/settings/leaf/probe-ref-role-members.py)
- [verify-port-role-members.py](file://rust/parity/settings/leaf/verify-port-role-members.py)
- [probe-ref-role-type.py](file://rust/parity/settings/leaf/probe-ref-role-type.py)
- [probe-ref-schema-roots.py](file://rust/parity/settings/leaf/probe-ref-schema-roots.py)
- [nudge-role-members-live.json](file://rust/parity/settings/leaf/nudge-role-members-live.json)
- [reference-role-members-live.json](file://rust/parity/settings/leaf/reference-role-members-live.json)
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

## Introduction
These probes establish parity for role workspace members between the ported Nudge server and the reference live workspace. They capture:
- Role type definitions and schema roots across metadata and GraphQL surfaces.
- Live `Role.workspaceMembers` payloads from the reference system.
- Live `Role.workspaceMembers` payloads produced by a temporary Nudge instance.
- A verification flow that starts Nudge, performs sign-up, queries roles, and records observable wire differences.

The most important observed difference is that null member email and avatar values become empty strings in both reference and Nudge outputs. Missing names produce an object whose `firstName` and `lastName` are empty strings rather than absent fields or nulls. The verification artifacts confirm this contract for both endpoints.

## Project Structure
The parity fixtures under `rust/parity/settings/leaf/` combine four scripts and two JSON artifacts:
- Reference probing scripts read authentication credentials from `/tmp/nudge-roles-members-ref-token.json`.
- The Nudge verification script creates its own temporary database, boots the local Nudge binary, performs sign-up, captures results, then stops the process.
- Two JSON artifacts record the respective captured wire shapes at fixed filenames so diffs can be compared across runs.

```mermaid
graph TB
    RefToken["Reference token file<br/>/tmp/nudge-roles-members-ref-token.json"]
    RefSchemaRoots["probe-ref-schema-roots.py"]
    RefRoleType["probe-ref-role-type.py"]
    RefRoleMembers["probe-ref-role-members.py"]
    RefArtifact["reference-role-members-live.json"]
    ServerEnv["Server environment file<br/>/tmp/nudge-roles-members-server.env"]
    VerifyScript["verify-port-role-members.py"]
    NudgeBin["Nudge server binary"]
    LocalDB["Local PostgreSQL database<br/>nudge_roles_members_live"]
    NudgeArtifact["nudge-role-members-live.json"]

    RefToken --> RefSchemaRoots
    RefToken --> RefRoleType
    RefToken --> RefRoleMembers
    RefRoleMembers --> RefArtifact
    ServerEnv --> VerifyScript
    VerifyScript --> NudgeBin
    VerifyScript --> LocalDB
    VerifyScript --> NudgeArtifact
```

**Diagram sources **
- [probe-ref-schema-roots.py:1-27](file://rust/parity/settings/leaf/probe-ref-schema-roots.py#L1-L27)
- [probe-ref-role-type.py:1-45](file://rust/parity/settings/leaf/probe-ref-role-type.py#L1-L45)
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

**Section sources**
- [probe-ref-schema-roots.py:1-27](file://rust/parity/settings/leaf/probe-ref-schema-roots.py#L1-L27)
- [probe-ref-role-type.py:1-45](file://rust/parity/settings/leaf/probe-ref-role-type.py#L1-L45)
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

## Core Components
Each component has a distinct responsibility:

| Component | Responsibility | Target Surface | Output or Side Effect |
|---|---|---|---|
| `probe-ref-schema-roots.py` | Inspect query root fields containing `ember` or beginning with `role` on `/metadata`, `/api/graphQL`, and `/graphql` | Three metadata/query entry points | Print root field hits per endpoint |
| `probe-ref-role-type.py` | Extract `Role` fields on `/metadata` and `/graphql`, plus `WorkspaceMember` fields on `/graphql` | Two query schemas | Print typed field structure |
| `probe-ref-role-members.py` | Capture role payload and workspace member list from the reference system using saved credentials | `/metadata` and `/graphql` | Write `reference-role-members-live.json` |
| `verify-port-role-members.py` | Start Nudge, create a workspace membership, query roles and members, and write `nudge-role-members-live.json` | Local Nudge binary and database | Process lifecycle and artifact |
| `nudge-role-members-live.json` | Recorded Nudge wire shape | Local run | Comparison artifact |
| `reference-role-members-live.json` | Recorded reference wire shape | Remote reference system | Comparison artifact |

**Section sources**
- [probe-ref-schema-roots.py:1-27](file://rust/parity/settings/leaf/probe-ref-schema-roots.py#L1-L27)
- [probe-ref-role-type.py:1-45](file://rust/parity/settings/leaf/probe-ref-role-type.py#L1-L45)
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

## Architecture Overview
The probe workflow separates reference observation from Nudge port verification.

```mermaid
sequenceDiagram
    participant Analyst as "Parity Analyst"
    participant Script as "Probe Script"
    participant Token as "Credential File"
    participant Metadata as "/metadata Endpoint"
    participant GraphQL as "/graphql Endpoint"
    participant Artifact as "JSON Artifact"

    Analyst->>Script: Execute parity probe
    Script->>Token: Read origin and access token
    Script->>Metadata: Query getRoles with Role.workspaceMembers
    Metadata-->>Script: Role objects and optional members
    Script->>GraphQL: Find workspace members
    GraphQL-->>Script: Paginated member edges
    Script->>Artifact: Write reference or Nudge artifact
```

**Diagram sources **
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

## Detailed Component Analysis

### Reference Schema Roots Probe
This probe checks whether `ember` or `role` appear in the query root fields of three candidate metadata paths. It treats missing data as raw response output for diagnostics. Its purpose is to locate the actual entry point exposing `getRoles` and related members.

```mermaid
flowchart TD
    Start(["Start schema roots probe"]) --> LoadCredentials["Load reference token"]
    LoadCredentials --> ForEachPath["For each path: /metadata, /api/graphQL, /graphql"]
    ForEachPath --> QuerySchema["Request __schema queryType fields"]
    QuerySchema --> ParseFields["Parse field names"]
    ParseFields --> FilterHits["Filter ember or starting-with-role"]
    FilterHits --> PrintResult["Print fields or raw response and role/member hits"]
    PrintResult --> Next{"More paths?"}
    Next -->|Yes| ForEachPath
    Next -->|No| End(["End probe"])
```

**Diagram sources **
- [probe-ref-schema-roots.py:1-27](file://rust/parity/settings/leaf/probe-ref-schema-roots.py#L1-L27)

**Section sources**
- [probe-ref-schema-roots.py:1-27](file://rust/parity/settings/leaf/probe-ref-schema-roots.py#L1-L27)

### Reference Role Type Probe
This probe inspects `Role` on both `/metadata` and `/graphql`, and `WorkspaceMember` on `/graphql`. It prints type name and normalized field types, including nested `ofType` chains when present.

```mermaid
classDiagram
    class RoleProbe {
        +load_reference_token()
        +query_metadata_role()
        +query_graphql_role()
        +query_workspace_member_type()
        +print_field_summary()
    }
    class CredentialStore {
        +origin
        +accessToken
    }
    RoleProbe --> CredentialStore : "reads"
```

**Diagram sources **
- [probe-ref-role-type.py:1-45](file://rust/parity/settings/leaf/probe-ref-role-type.py#L1-L45)

**Section sources**
- [probe-ref-role-type.py:1-45](file://rust/parity/settings/leaf/probe-ref-role-type.py#L1-L45)

### Reference Role Members Probe
The reference probe uses the credential file to call:
- `/metadata` to obtain `getRoles` with nested `workspaceMembers`.
- `/graphql` to obtain paginated `workspaceMembers`.

It writes a single JSON artifact containing endpoint metadata, queries, timestamps, role results, and member results. A diagnostic helper shortens UUIDs to eight characters while leaving other values unchanged.

```mermaid
sequenceDiagram
    participant Probe as "probe-ref-role-members.py"
    participant Creds as "Reference token file"
    participant Metadata as "/metadata"
    participant GraphQl as "/graphql"
    participant File as "reference-role-members-live.json"

    Probe->>Creds: Load origin and accessToken
    Probe->>Metadata: GET /metadata with GetRoles query
    Metadata-->>Probe: roles data
    Probe->>GraphQl: GET /graphql with workspaceMembers query
    GraphQl-->>Probe: members data
    Probe->>File: Write combined artifact
    Probe->>Probe: Print role/member identity diagnostics
```

**Diagram sources **
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)

**Section sources**
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)

### Nudge Port Verification Flow
The verification script builds a minimal runtime environment and follows these steps:
1. Load the server binary and arguments from `/tmp/nudge-roles-members-server.env`.
2. Start the Nudge process with PostgreSQL and Redis URLs, secrets, and frontend URLs.
3. Poll `/healthz` until the server becomes ready or fails after repeated retries.
4. Create a workspace user through `/auth/sign-up`.
5. Retrieve the access token from the sign-up response.
6. Query `getRoles` on `/metadata` and `workspaceMembers` on `/graphql`.
7. Record the wire shape into `nudge-role-members-live.json`.
8. Terminate the server process and wait briefly for cleanup.

```mermaid
flowchart TD
    Start(["Start verification"]) --> LoadEnv["Load /tmp/nudge-roles-members-server.env"]
    LoadEnv --> SpawnServer["Spawn Nudge binary with DB and Redis env"]
    SpawnServer --> HealthCheck{"/healthz ready?"}
    HealthCheck -->|No| WaitRetry["Wait and retry up to configured limit"]
    HealthCheck -->|Yes| SignUp["POST /auth/sign-up"]
    WaitRetry --> HealthCheck
    SignUp --> CaptureRoles["GET /metadata getRoles"]
    CaptureRoles --> CaptureMembers["GET /graphql workspaceMembers"]
    CaptureMembers --> WriteArtifact["Write nudge-role-members-live.json"]
    WriteArtifact --> Cleanup["Terminate and wait for Nudge"]
    Cleanup --> End(["Verification complete"])
```

**Diagram sources **
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

**Section sources**
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

### Parity Evidence: Null Email and Avatar Coalescing
Both captured artifacts demonstrate the same structural rule for null member email and avatar values:

| Field | Observed Nudge Value | Observed Reference Value | Interpretation |
|---|---|---|---|
| `userEmail` | Empty string when absent or unavailable | Empty string when absent or unavailable | Null is coalesced to an empty string |
| `avatarUrl` | Empty string when absent or unavailable | Empty string when absent or unavailable | Null is coalesced to an empty string |
| `name.firstName` | Empty string when absent | Empty string when absent | Null name components are represented as empty strings |
| `name.lastName` | Empty string when absent | Empty string when absent | Null name components are represented as empty strings |

The reference artifact includes three workspace members across admin and member role contexts, whereas the Nudge artifact contains exactly one freshly signed-up workspace member because the verification creates a fresh database and workspace. Both still follow the empty-string convention.

```mermaid
erDiagram
  ROLE_MEMBERS_NUDGE {
    string id
    string userId
    string userEmail
    string firstName
    string lastName
    string avatarUrl
  }
  ROLE_MEMBERS_REFERENCE {
    string id
    string userId
    string userEmail
    string firstName
    string lastName
    string avatarUrl
  }
  ROLE_MEMBERS_CONTRACT {
    string userEmail_contract
    string avatarUrl_contract
    string firstName_contract
    string lastName_contract
  }
  ROLE_MEMBERS_CONTRACT ||--|| ROLE_MEMBERS_NUDGE : "empty-string convention"
  ROLE_MEMBERS_CONTRACT ||--|| ROLE_MEMBERS_REFERENCE : "empty-string convention"
```

[No diagram sources needed since this diagram expresses the documented wire convention rather than exact source code]

**Section sources**
- [nudge-role-members-live.json:1-55](file://rust/parity/settings/leaf/nudge-role-members-live.json#L1-L55)
- [reference-role-members-live.json:1-100](file://rust/parity/settings/leaf/reference-role-members-live.json#L1-L100)

## Dependency Analysis
The scripts depend on external configuration files and runtime services:

| Dependency | Purpose | Failure Symptom |
|---|---|---|
| `/tmp/nudge-roles-members-ref-token.json` | Provides `origin` and `accessToken` for reference probes | Credential load failure |
| `/tmp/nudge-roles-members-server.env` | Provides server binary path and additional arguments | Nudge start failure |
| PostgreSQL running at `127.0.0.1:5444` | Stores `nudge_roles_members_live` | Database connection error |
| Redis running at `127.0.0.1:46501` and `/15` | Provides cache state during verification | Backend health failure |
| `/healthz` endpoint | Signals readiness before authentication and queries | Startup timeout |
| `/metadata/getRoles` and `/graphql/workspaceMembers` | Source of role and member wire shapes | Authentication or schema mismatch errors |

```mermaid
graph LR
    Credentials["/tmp/nudge-roles-members-ref-token.json"] --> RefProbes["Reference probes"]
    ServerEnv["/tmp/nudge-roles-members-server.env"] --> NudgeVerify["verify-port-role-members.py"]
    NudgeVerify --> Health["/healthz"]
    NudgeVerify --> Database["PostgreSQL nudge_roles_members_live"]
    NudgeVerify --> Cache["Redis 127.0.0.1:46501"]
    NudgeVerify --> API["/metadata and /graphql"]
    API --> NudgeArtifact["nudge-role-members-live.json"]
    RefProbes --> RefArtifact["reference-role-members-live.json"]
```

**Diagram sources **
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

**Section sources**
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)

## Performance Considerations
- Each probe uses lightweight HTTP calls with explicit timeouts. The reference role probe limits responses to roughly 40 seconds.
- The verification script polls `/healthz` repeatedly, preventing immediate failure when Nudge takes longer to initialize.
- Reference and Nudge probes cap returned workspace members to 20 nodes, limiting wire size during parity capture.
- Artifact writing occurs once per run, minimizing I/O frequency.
- UUID shortening is used only for terminal output; it does not affect artifact contents.

[No sources needed since this section provides general guidance based on the analyzed scripts]

## Troubleshooting Guide
| Problem | Likely Cause | Resolution |
|---|---|---|
| Reference probes cannot load credentials | Missing or malformed `/tmp/nudge-roles-members-ref-token.json` | Recreate the file with `origin` and `accessToken` |
| Reference probes receive raw output instead of parsed JSON | Response parsing failure or non-JSON body | Check endpoint availability and token freshness |
| Verification cannot reach `/healthz` | Nudge server failed to start | Review `/tmp/roles-members-server.log` and verify PostgreSQL and Redis connectivity |
| Sign-up succeeds but role query fails | Missing role schema or insufficient permissions | Confirm that the created token belongs to the new workspace and that `getRoles` is exposed on `/metadata` |
| Workspace member intersection is smaller than expected | Nudge verification starts a fresh database | Use multiple runs or seed known memberships if comparison requires shared membership sets |
| Diff shows unexpected empty strings | Expected behavior for null email, avatar, and name components | Treat empty strings as the normalized representation rather than data loss |

**Section sources**
- [verify-port-role-members.py:1-108](file://rust/parity/settings/leaf/verify-port-role-members.py#L1-L108)
- [probe-ref-role-members.py:1-56](file://rust/parity/settings/leaf/probe-ref-role-members.py#L1-L56)

## Conclusion
The role workspace members parity probes document that Nudge and the reference workspace normalize null member email and avatar fields to empty strings and represent missing name components as empty strings. The reference probe captures remote behavior, the Nudge verification bootstrap captures local behavior, and both artifacts provide a stable diff surface. Schema-root and role-type probes complement these artifacts by anchoring the discovery of `Role` and `WorkspaceMember` definitions across `/metadata` and `/graphql`. Future parity work should continue comparing these artifacts alongside schema introspection so that structural changes to `Role.workspaceMembers` remain detectable across environments.