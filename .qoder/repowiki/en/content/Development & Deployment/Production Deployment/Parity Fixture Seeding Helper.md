# Parity Fixture Seeding Helper

<cite>
**Referenced Files in This Document**
- [seed-parity-fixture.py](file://rust/tools/seed-parity-fixture.py)
- [nudge-token.py](file://rust/tools/nudge-token.py)
- [seed-reference.py](file://rust/tools/seed-reference.py)
- [redact-capture.py](file://rust/tools/redact-capture.py)
- [parity-bench.py](file://rust/tools/parity-bench.py)
- [shape-diff-ops.py](file://rust/tools/shape-diff-ops.py)
- [capture-settings-leaf.mjs](file://rust/tools/capture-settings-leaf.mjs)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [RULES.md](file://rust/RULES.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Purpose and Scope](#purpose-and-scope)
3. [Usage](#usage)
4. [Prerequisites](#prerequisites)
5. [Execution Flow](#execution-flow)
6. [Configuration File Format](#configuration-file-format)
7. [Output and Environment Interaction](#output-and-environment-interaction)
8. [Error Handling and Diagnostic Output](#error-handling-and-diagnostic-output)
9. [Security Considerations](#security-considerations)
10. [Troubleshooting](#troubleshooting)
11. [Relationship to Other Tools](#relationship-to-other-tools)
12. [Operational Notes](#operational-notes)
13. [Conclusion](#conclusion)

## Introduction

`rust/tools/seed-parity-fixture.py` is a small Python helper used during Nudge UI/backend parity testing. Its job is not to recreate the entire reference system, but to seed a single fixture record into an isolated workspace so that both sides can be exercised against comparable state.

The script connects to a local PostgreSQL instance on `127.0.0.1:5444`, creates a dedicated database when missing, attempts workspace registration through the target server, locates or derives the per-workspace schema, inserts a hard-coded person row, and optionally persists a token file for downstream parity capture scripts.

## Purpose and Scope

At a high level, the tool supports three things:

| Responsibility | Behavior |
|---|---|
| Database setup | Connects to PostgreSQL, checks whether the named parity database exists, and creates it if required. |
| Workspace setup | Calls `/auth/sign-up` with credentials from a local JSON file so the workspace metadata and schema are created by the running server. |
| Fixture seeding | Inserts one known person row (`Bob Diaz`, UUID `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`) into the discovered per-workspace schema. |
| Token output | When sign-up returns a workspace ID and access token, writes an origin/token/workspace bundle to a configurable path. |

The helper is intended as preparation work before broader comparisons. It does not itself perform object-plane, DOM, pixel, icon, hotkey, setting, wire-shape, or permission parity measurements; those operations use separate harnesses that read data from the seeded database and from external references.

**Section sources**
- [seed-parity-fixture.py:1-132](file://rust/tools/seed-parity-fixture.py#L1-L132)
- [UI_PARITY.md:309-311](file://rust/UI_PARITY.md#L309-L311)

## Usage

### Command-line invocation

```sh
python3 rust/tools/seed-parity-fixture.py <database> [workspace-id]
```

Important behavior notes:

- `<database>` is required only as the first positional argument; the default database name is `nudge_ui_parity`.
- The second positional argument is accepted by the current implementation but is **not used** inside the function body. Do not rely on it controlling which workspace is selected.
- No additional flags exist in this file.

The script is invoked directly with `python3`; it does not declare a package entry point and has no shell wrapper in the repository snapshot provided.

### What happens after invocation

1. Reads configuration from `/tmp/nudge-parity-creds.json`.
2. Verifies the local Postgres server at `127.0:5444`.
3. Creates the target database if it is absent.
4. Sends a POST to `/auth/sign-up` on the configured origin.
5. Queries for an existing workspace if needed.
6. Discovers the first available `workspace_%` schema.
7. Inserts the fixture row using `INSERT ... ON CONFLICT (id) DO NOTHING`.
8. Writes the token bundle when applicable.

**Section sources**
- [seed-parity-fixture.py:1-13](file://rust/tools/seed-parity-fixture.py#L1-L13)
- [seed-parity-fixture.py:62-128](file://rust/tools/seed-parity-fixture.py#L62-L128)

## Prerequisites

### Local PostgreSQL

| Requirement | Value |
|---|---|
| Host | `127.0.0.1` |
| Port | `5444` |
| User | `postgres` |
| Password | Hardcoded as `postgres` for subprocess connections |
| Client binaries | Expected under `/opt/homebrew/opt/postgresql@17/bin` |
| Required clients | `psql` and `createdb` must be present under that directory |

The script constructs command lines and runs them with `subprocess.run`. If the expected Homebrew PostgreSQL path is missing, or if `psql`/`createdb` cannot execute, the process will fail rather than search the system PATH.

This is macOS-specific tooling and does not imply that the production server itself runs there; the paths indicate the author’s development environment.

### Parity application server

The script needs a running Nudge server exposed at the configured origin URL. It makes HTTPS requests through Python’s standard library HTTP client unless the configured origin is otherwise reachable; protocol choice depends entirely on the `origin` value stored in the parity creds file.

### Configuration file

A JSON credential file is required:

```text
/tmp/nudge-parity-creds.json
```

Its expected keys are documented below. The file is opened without a filesystem encoding option, relying on Python’s default text handling for JSON loading.

No runtime parameter overrides any of these paths.

**Section sources**
- [seed-parity-fixture.py:17-23](file://rust/tools/seed-parity-fixture.py#L17-L23)
- [seed-parity-fixture.py:62-71](file://rust/tools/seed-parity-fixture.py#L62-L71)

## Execution Flow

```mermaid
flowchart TD
    Start(["Start"]) --> ReadCreds["Read /tmp/nudge-parity-creds.json"]
    ReadCreds --> CheckPG["Connect to postgres at 127.0.0.1:5444"]
    CheckPG --> PGUp{"PostgreSQL reachable?"}
    PGUp -->|No| FailPG["Print diagnostic and exit 1"]
    PGUp -->|Yes| CheckDB["Check named database"]
    CheckDB --> DBExists{"Database exists?"}
    DBExists -->|No| CreateDB["Run psql createdb"]
    CreateDB --> SignUp["POST /auth/sign-up"]
    DBExists -->|Yes| SignUp
    SignUp --> HasWorkspace{"Sign-up returned workspaceId?"}
    HasWorkspace -->|Yes| QuerySchema["Query workspace% schema"]
    HasWorkspace -->|No| ExistingWorkspaces["Query existing core.workspace row"]
    ExistingWorkspaces --> FoundExisting{"Existing workspace found?"}
    FoundExisting -->|No| FailSignUp["Print error and exit 1"]
    FoundExisting -->|Yes| SkipToken["Leave token as None"]
    SkipToken --> QuerySchema
    QuerySchema --> SchemaFound{"Schema exists?"}
    SchemaFound -->|No| FailSchema["Exit 1 after diagnostic"]
    SchemaFound --> SeedRow["Insert Bob Diaz fixture row"]
    SeedRow --> HasToken{"Access token available?"}
    HasToken --> WriteToken["Write token file and set mode 0600"]
    HasToken --> PrintSeeded["Print seeded message"]
    WriteToken --> PrintSeeded
    PrintSeeded --> Success(["Exit 0"])
```

**Diagram sources**
- [seed-parity-fixture.py:25-132](file://rust/tools/seed-parity-fixture.py#L25-L132)

**Section sources**
- [seed-parity-fixture.py:25-132](file://rust/tools/seed-parity-fixture.py#L25-L132)

## Configuration File Format

### Required keys

| Key | Type | Meaning | Validation |
|---|---:|---|---|
| `origin` | String | Target API base URL used for workspace creation and later test flows. Trailing slashes are removed by the script. | Must be present in JSON. Missing key raises a normal JSON exception. |
| `email` | String | Email sent to `/auth/sign-up`. | Used verbatim. |
| `password` | String | Password sent to `/auth/sign-up`. | Used verbatim. |

The script expects exactly these keys in the root JSON object. It does not validate domain format, TLS validity beyond HTTP connection behavior, or field presence beyond dictionary lookup.

### Sign-up payload

When run, the helper sends the following conceptual request:

| Field | Source |
|---|---|
| `email` | Creds email |
| `password` | Creds password |
| `workspaceDisplayName` | Constant `"My Workspace"` |
| `locale` | Constant `"en"` |

After signing up or falling back to an existing workspace, it extracts two values:

| Field | Source |
|---|---|
| `accessToken` | Sign-up response key |
| `workspaceId` | Sign-up response key |

If either value is absent, the script falls back to querying `core.workspace` in the parity database.

**Section sources**
- [seed-parity-fixture.py:68-100](file://rust/tools/seed-parity-fixture.py#L68-L100)

## Output and Environment Interaction

### Token output path

| Path | Rule |
|---|---|
| Default | `/tmp/nudge-token-mine.json` |
| Customizable via | `NUDGE_TOKEN_OUT` environment variable |

Only a few parity-related tools read this token bundle:

| Tool | How it uses the token file |
|---|---|
| `seed-parity-fixture.py` | Writes it when sign-up returns a token. |
| `nudge-token.py` | Uses `NUDGE_TOKEN_OUT` with the same default path. |
| `shape-diff-ops.py` | Reads it directly as the “Nudge side” target file. |
| `capture-settings-leaf.mjs` | Reads it for settings leaf parity captures. |

The token bundle contains:

| Field | Type | Description |
|---|---:|---|
| `origin` | String | The normalized target origin. |
| `token` | String | The signed-in access token, if available. |
| `workspaceId` | String | The resolved workspace identifier. |

When written, the file is given Unix permissions `0o600`, meaning owner-read/write only.

### Console output

Typical successful output includes the database name, resolved workspace ID, and the token write destination. A successful completion returns exit code `0`.

Failure branches return non-zero exit codes and print diagnostics to standard output because all messages are printed through `print()`. There are no structured log levels or stderr-focused errors in this module.

**Section sources**
- [seed-parity-fixture.py:23](file://rust/tools/seed-parity-fixture.py#L23)
- [seed-parity-fixture.py:115-128](file://rust/tools/seed-parity-fixture.py#L115-L128)
- [nudge-token.py:46-49](file://rust/tools/nudge-token.py#L46-L49)
- [shape-diff-ops.py:7-10](file://rust/tools/shape-diff-ops.py#L7-L10)
- [capture-settings-leaf.mjs:19-24](file://rust/tools/capture-settings-leaf.mjs#L19-L24)

## Error Handling and Diagnostic Output

| Condition | Behavior | Return code |
|---|---|---:|
| Missing or unreadable `/tmp/nudge-parity-creds.json` | `json.load()` raises a file-loading exception; process fails normally. | Non-zero Python interpreter failure. |
| Missing `origin` key | Dictionary key exception. | Non-zero. |
| Unreachable PostgreSQL at `127.0.0.1:5444` | Prints `parity postgres on 5444 is unreachable - start it with LC_ALL=C` and returns `1`. | `1` |
| Missing parity database | Runs `createdb`; failure of the subprocess causes an unhandled exception. | Non-zero. |
| `/auth/sign-up` HTTP failure | Returns an object containing `_http` status and truncated response body. | Continues execution. |
| No workspace found after sign-up and no pre-existing row | Prints `sign-up failed:` followed by the response, then returns `1`. | `1` |
| No `workspace_%` schema detected | Prints that the schema is missing and exits without inserting anything. | `1` |
| Database query returns `None` instead of zero rows | Some branches interpret empty strings or `None` as missing data. | Potentially misleading exit behavior. |

Important limitation: HTTP errors are caught and returned as payloads, but the subsequent sign-up branch only looks for `accessToken` and `workspaceId`. A failed HTTP response object therefore lacks those keys, causing the fallback logic to treat every server error as “no workspace” before potentially failing later in the workspace query branch. This means network errors are not explicitly reported as HTTP failures by the outer flow.

Also important: the explicit return code after detecting no workspace schema may mask the underlying cause of why the schema was never created by the server.

**Section sources**
- [seed-parity-fixture.py:33-55](file://rust/tools/seed-parity-fixture.py#L33-L55)
- [seed-parity-fixture.py:75-113](file://rust/tools/seed-parity-fixture.py#L75-L113)

## Security Considerations

### Credentials storage

The parity credential file sits at `/tmp/nudge-parity-creds.json` by default. This location:

- Is world-readable by default on many Unix-like systems.
- Contains a plaintext email/password pair.
- Is listed alongside parity credentials by `redact-capture.py` when removing secrets from captured files.

The fixture token file written by this helper is more carefully protected: it is set to `0o600` once written.

### Connection passwords

The `psql` helper passes the password through `PGPASSWORD` in the inherited `os.environ`, merged with a newly built environment dict. This avoids embedding credentials in the process arguments while still leaving the password in memory.

### Hard-coded values

The script hard-codes:

| Value | Risk note |
|---|---|
| PostgreSQL host and port | Low risk locally, but tightly couples automation to `127.0.0.1:5444`. |
| PostgreSQL user and password | Password is embedded; change requires modifying source. |
| PostgreSQL binary prefix | macOS/Homebrew-specific path. |
| Fixed person ID and timestamps | Convenient determinism, but ties fixture identity to external reference state. |
| Hard-coded table and column names | Couples the script to backend schema layout. |

### Filesystem trust model

The token file assumes the operator trusts the local filesystem enough for parity automation to read `/tmp/nudge-token-mine.json`. Downstream scripts may reuse the token without additional validation, treating it as valid proof of signed-in identity.

**Section sources**
- [seed-parity-fixture.py:17-26](file://rust/tools/seed-parity-fixture.py#L17-L26)
- [seed-parity-fixture.py:109-119](file://rust/tools/seed-parity-fixture.py#L109-L119)
- [redact-capture.py:39-44](file://rust/tools/redact-capture.py#L39-L44)
- [capture-settings-leaf.mjs:19-24](file://rust/tools/capture-settings-leaf.mjs#L19-L24)

## Troubleshooting

### PostgreSQL is unreachable

**Symptoms:** Output similar to `parity postgres on 5444 is unreachable - start it with LC_ALL=C`.

**Likely causes:**

- PostgreSQL is not running.
- Not listening on `127.0.0.1:5444`.
- Authentication rejected.
- The expected client binaries do not exist under `/opt/homebrew/opt/postgresql@17/bin`.

**Checks:**

- Confirm `psql -h 127.0.0.1 -p 5444 -U postgres` succeeds outside the script.
- Ensure the directory and clients match the expectation.
- Use the suggested `LC_ALL=C` invocation described by the diagnostic when locale-dependent behavior interferes with `psql`.

### Named database already exists but is empty

If the database exists without a per-workspace schema, the script will:

1. Attempt `/auth/sign-up`.
2. Treat sign-up responses without `workspaceId` as a candidate fallback case.
3. Find no existing workspace.
4. Report the sign-up failure and exit `1`.

In this state, ensure the running server can create the workspace, or remove the orphaned database after inspection if safe.

### No workspace schema discovered

**Symptoms:** Output indicating no workspace schema yet, followed by exit code `1`.

**Explanation:** The script deliberately stops because schema discovery and insertion logic follows in later lines. If the server did not seed the per-workspace schema—either because sign-up did not resolve a workspace, or because the server skipped workspace provisioning—the fixture cannot be inserted safely.

**Remediation:**

- Verify the parity application server is reachable at the configured origin.
- Confirm `/auth/sign-up` succeeds and returns `workspaceId`.
- Inspect the database manually for `workspace_%` schemas.
- Re-run after the server has created the workspace.

### Token file is not written

Possible reasons include:

- The sign-up response lacked `accessToken`.
- An HTTP error produced an object without that key.
- The workspace fallback branch intentionally left the token blank.
- Writing or permissions changed between the last successful run and the current run.

Use `ls -l /tmp/nudge-token-mine.json` to inspect ownership and permissions after a successful run.

### Custom token path not honored

If another file is expected, verify `NUDGE_TOKEN_OUT`. The default remains `/tmp/nudge-token-mine.json` when the environment variable is absent.

**Section sources**
- [seed-parity-fixture.py:49-71](file://rust/tools/seed-parity-fixture.py#L49-L71)
- [seed-parity-fixture.py:100-128](file://rust/tools/seed-parity-fixture.py#L100-L128)

## Relationship to Other Tools

| Tool | Relationship |
|---|---|
| `seed-reference.py` | Provides reference-side seeding support; parity fixture seeding is narrower and focused on the Nudge parity database. |
| `nudge-token.py` | Another tool that can mint or normalize tokens and also uses `NUDGE_TOKEN_OUT` with the same default path. |
| `redact-capture.py` | Recognizes `/tmp/nudge-parity-creds.json` as a sensitive parity credential file during redaction. |
| `shape-diff-ops.py` | Assumes the fixture token file exists and reads it as Nudge’s target state for shape comparison. |
| `capture-settings-leaf.mjs` | Consumes the token file to obtain the working origin, access token, and workspace context. |
| `parity-bench.py` | Part of the broader parity automation surface, though it is not imported by this helper. |

```mermaid
graph LR
    SEED["seed-parity-fixture.py"] --> CREDS["/tmp/nudge-parity-creds.json"]
    SEED --> PG["Local PostgreSQL<br/>127.0.0.1:5444"]
    SEED --> SERVER["Nudge API<br/>/auth/sign-up"]
    SEED --> TOKEN["/tmp/nudge-token-mine.json"]
    SHAPES["shape-diff-ops.py"] --> TOKEN
    CAPTURE["capture-settings-leaf.mjs"] --> TOKEN
    REDACT["redact-capture.py"] --> CREDS
```

**Diagram sources**
- [seed-parity-fixture.py:17-23](file://rust/tools/seed-parity-fixture.py#L17-L23)
- [seed-parity-fixture.py:68-71](file://rust/tools/seed-parity-fixture.py#L68-L71)
- [seed-parity-fixture.py:109-119](file://rust/tools/seed-parity-fixture.py#L109-L119)
- [redact-capture.py:39-44](file://rust/tools/redact-capture.py#L39-L44)
- [shape-diff-ops.py:7-10](file://rust/tools/shape-diff-ops.py#L7-L10)
- [capture-settings-leaf.mjs:19-24](file://rust/tools/capture-settings-leaf.mjs#L19-L24)

**Section sources**
- [seed-parity-fixture.py:17-23](file://rust/tools/seed-parity-fixture.py#L17-L23)
- [seed-parity-fixture.py:62-128](file://rust/tools/seed-parity-fixture.py#L62-L128)
- [redact-capture.py:39-44](file://rust/tools/redact-capture.py#L39-L44)
- [shape-diff-ops.py:7-10](file://rust/tools/shape-diff-ops.py#L7-L10)
- [capture-settings-leaf.mjs:19-24](file://rust/tools/capture-settings-leaf.mjs#L19-L24)

## Operational Notes

### Deterministic fixture

The fixture record is intentionally stable:

| Attribute | Value |
|---|---|
| Name | Bob Diaz |
| Record ID | `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed` |
| Created timestamp | `2026-11-28T16:44:12.635Z` |
| Position field | `0` |

Using `INSERT ... ON CONFLICT (id) DO NOTHING` makes reruns idempotent for that record. Re-running the full script does not replace earlier workspace or server-created state; it only attempts to insert the same fixture row again.

### Test isolation rule

Although this helper targets an isolated parity database, repository rules caution developers against pointing DB-gated tests at shared Twenty parity databases. The default database name here, `nudge_ui_parity`, reflects that isolation intent, but operators must still confirm they are not unintentionally reusing a shared workload.

### Production scope boundary

Despite being labeled broadly within a parity and testing surface, this script is local-development automation:

- It connects to localhost PostgreSQL.
- It writes local temporary files.
- It executes platform-specific Postgres client binaries.
- It does not provision infrastructure, containerize itself, manage Kubernetes jobs, or implement secure remote deployment steps.

Do not copy its hardcoded credentials and paths into production configuration without review and hardening.

**Section sources**
- [seed-parity-fixture.py:24-26](file://rust/tools/seed-parity-fixture.py#L24-L26)
- [seed-parity-fixture.py:99-107](file://rust/tools/seed-parity-fixture.py#L99-L107)
- [RULES.md:59-63](file://rust/RULES.md#L59-L63)

## Conclusion

`seed-parity-fixture.py` is a targeted bootstrap helper for parity testing. It prepares a deterministic minimal dataset—a fixed-person row inside a per-workspace schema—and bridges the gap between local PostgreSQL state and a running parity server.

It is most useful when:

- The parity database is new or wiped.
- The parity application server is available at a configured origin.
- Operator credentials can be safely placed in `/tmp/nudge-parity-creds.json`.
- Downstream parity capture scripts need `/tmp/nudge-token-mine.json`.

Its main constraints are tight coupling to a local macOS development setup, a relatively simple error model around HTTP responses, limited configuration options, and the absence of strong secret-scoping for the parity credential file. Operators should treat the outputs as trusted local integration fixtures rather than production artifacts.

[No sources needed since this section summarizes without analyzing specific files]