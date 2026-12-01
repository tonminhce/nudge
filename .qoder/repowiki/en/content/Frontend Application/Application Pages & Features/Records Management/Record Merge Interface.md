# Record Merge Interface

<cite>
**Referenced Files in This Document**
- [record_merge.rs](file://rust/crates/front-app/src/record_merge.rs)
- [command_menu.rs](file://rust/crates/front-app/src/command_menu.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Where Merge Is Accessible](#where-merge-is-accessible)
3. [Merge Dialog State Machine](#merge-dialog-state-machine)
4. [Data and Permission Model](#data-and-permission-model)
5. [Dry-Run Preview](#dry-run-preview)
6. [Destructive Merge Execution](#destructive-merge-execution)
7. [Survivor Path Resolution](#survivor-path-resolution)
8. [Cancellation, Lifecycle, and Error Handling](#cancellation-lifecycle-and-error-handling)
9. [Performance Characteristics](#performance-characteristics)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
The record merge interface is a destructive user flow for combining multiple records into one survivor. It lives on both the standard Twenty-style record show page and Nudge’s record index page, and it is launched from dedicated UI controls rather than being embedded inside ordinary listing selection semantics. The component provides:

- Candidate record search and ordered selection.
- A dry-run preview mutation that does not mutate live data.
- A final confirmation step before the destructive merge.
- A success state that returns control to the caller so the parent can refresh queries and navigate to the surviving record.

This document explains how the `RecordMergeDialog` component owns its state, how it prevents premature cancellation during long-running operations, how it resolves the survivor route through `/objects/<object>/<id>` or `/object/<singular>/<id>`, and how permission gates determine whether the merge is available.

## Where Merge Is Accessible
Two integration points connect this dialog with the application:

| Integration point | Caller behavior |
|---|---|
| Standard Twenty record show page (`pages.rs`) | Opens the dialog when merging that object; after success it reloads the merged query and navigates directly to the survivor using the object name singular and returned ID. |
| Nudge record index page (`record_index.rs`) | Opens the dialog with the current view’s selected records; after success it clears selections, regenerates permissions, increments a refresh revision, and exposes an “Open merged record” path callback for manual navigation. |

The twenty record show handler constructs two callbacks around a shared `merged_record_path(object.name_singular, record_id)`:

| Callback purpose | Behavior |
|---|---|
| `on_merge_success` | Increments a merge-specific reload generation, then immediately navigates to the survivor record path. |
| `on_open_merged` | Closes the dialog first, then navigates to the survivor path. |

```mermaid
sequenceDiagram
    participant User as "User"
    participant Twenty as "Twenty Record Page"
    participant Dialog as "RecordMergeDialog"
    participant Index as "Record Index Page"
    
    User->>Twenty: Select merge action<br/>or continue selection
    User->>Index: Open merge dialog from index
    
    Note over Twenty,Index: Shared modal lifecycle; callbacks differ per context
    
    Twenty->>Dialog: on_merge_success(record_id)
    Index->>Dialog: on_merge_success(_: String)
    Twenty->>Twenty: Reload merged query
    Twenty->>Twenty: Navigate to merged_record_path
    Index->>Index: Clear selections<br/>Refresh permissions<br/>Increment revision
```

**Section sources**
- [pages.rs:426-450](file://rust/crates/front-app/src/pages.rs#L426-L450)
- [record_index.rs:1430-1450](file://rust/crates/front-app/src/record_index.rs#L1430-L1450)
- [record_merge.rs:18](file://rust/crates/front-app/src/record_merge.rs#L18)

## Merge Dialog State Machine
The dialog models its lifecycle as an explicit stage-and-event transition table. Each event is validated against the current stage; invalid transitions are rejected silently by `transition`.

| Stage | Meaning | Common events that enter or leave it |
|---|---|---|
| `SelectRecords` | Initial candidate search and selection. | Transition to `Configure` only when two or more distinct records are selected. |
| `Configure` | Choose priority and prepare preview. | Can return to `SelectRecords`; otherwise begins preview. |
| `Previewing` | Executes dry-run merge. | Rejected closure while busy; completes with readiness or error. |
| `PreviewReady` | Dry-run result is displayed. | Can edit settings, confirm, or cancel. |
| `Confirming` | Explicit destructive confirmation step. | Back to preview, retry failed merge, or start merge. |
| `Merging` | Executing the live merge mutation. | Ignores normal cancellation. |
| `PreviewFailed(String)` | Dry-run error. | Retry preview or cancel. |
| `MergeFailed(String)` | Live merge error. | Review again without restarting selection. |
| `Succeeded(String)` | Live merge completed with survivor ID. | Done or open merged record. |

```mermaid
stateDiagram-v2
    [*] --> SelectRecords
    SelectRecords --> Configure : "Continue with 2..=MAX_MERGE_RECORDS"
    Configure --> SelectRecords : "Back to selection"
    Configure --> Previewing : "Begin preview"
    Previewing --> PreviewReady : "Dry run succeeds"
    Previewing --> PreviewFailed : "Dry run fails"
    PreviewReady --> Configure : "Edit settings"
    PreviewReady --> Confirming : "Ask confirmation"
    Confirming --> PreviewReady : "Cancel confirmation"
    Confirming --> Merging : "Confirm merge"
    PreviewFailed --> Previewing : "Retry preview"
    Merging --> Succeeded : "Merge succeeded"
    Merging --> MergeFailed : "Merge failed"
    MergeFailed --> Confirming : "Retry merge"
    Succeeded --> [*]
```

**Diagram sources**
- [record_merge.rs:36-112](file://rust/crates/front-app/src/record_merge.rs#L36-L112)

**Section sources**
- [record_merge.rs:36-112](file://rust/crates/front-app/src/record_merge.rs#L36-L112)

## Data and Permission Model
### Selection Rules
Selection normalization removes duplicate record IDs by string identity and keeps insertion order for subsequent merge operations. The normalized collection is then checked to ensure each entry has a non-empty ID.

| Rule | Enforcement |
|---|---|
| Minimum records | At least two distinct records must be selected. |
| Maximum records | Hard limit `MAX_MERGE_RECORDS`, currently nine. |
| Ordering | Selected records remain in addition order; later code expects this order when selecting candidates. |
| Priority record | Must be one of the selected records. If removal changes priority, it defaults back to the first selected record. |

### Object-Level Merge Availability
An object may support merging if:

- It is active.
- It is not a system object.
- Its singular name is neither `workflow` nor `dashboard`.
- The current workspace permissions allow update and destroy for that object.

### Record-Level Merge Availability
A selection is allowed for preview or execution only if every selected record reports both update and permanent delete permissions. These flags come from the server’s per-record permissions query and are attached to each record value under `recordPermissions`.

### Query Contract
Per-record permissions are requested using the `recordPermissions(targets:)` GraphQL query, which returns `canUpdate`, `canDelete`, and related fields per target.

```mermaid
flowchart TD
    Start(["Selection Updated"]) --> Normalize["Normalize and deduplicate records"]
    Normalize --> HasIDs{"All records have IDs?"}
    HasIDs -->|No| Reject["Reject invalid selection"]
    HasIDs -->|Yes| Count{"2..=MAX_MERGE_RECORDS"}
    Count -->|No| Reject
    Count --> CheckObject["Check object-level merge allowance"]
    CheckObject -->|Not allowed| Reject
    CheckObject --> CheckPerRecord["Load per-record update + delete permissions"]
    CheckPerRecord --> AllAllowed{"Every record allows update and permanent delete?"}
    AllAllowed -->|No| Reject
    AllAllowed -->|Yes| Allowed["Proceed to configure / preview / confirm"]
```

**Diagram sources**
- [record_merge.rs:114-154](file://rust/crates/front-app/src/record_merge.rs#L114-L154)
- [record_merge.rs:331-383](file://rust/crates/front-app/src/record_merge.rs#L331-L383)
- [record_merge.rs:244-305](file://rust/crates/front-app/src/record_merge.rs#L244-L305)

**Section sources**
- [record_merge.rs:10-17](file://rust/crates/front-app/src/record_merge.rs#L10-L17)
- [record_merge.rs:114-154](file://rust/crates/front-app/src/record_merge.rs#L114-L154)
- [record_merge.rs:244-305](file://rust/crates/front-app/src/record_merge.rs#L244-L305)
- [record_merge.rs:331-383](file://rust/crates/front-app/src/record_merge.rs#L331-L383)

## Dry-Run Preview
When the user begins preview from the configuration stage or retries a failed preview, the component builds a merge mutation document with `dry_run = true`. It calls the server’s generated merge endpoint with a response field named `merge{PascalCase(ObjectPlural)}`. The operation expects at least one record in the response and classifies the outcome as either preview-ready or preview-failed.

Key properties:

| Aspect | Behavior |
|---|---|
| Input parsing | No free-form `dryRun` text parameter is parsed in the frontend; `dryRun` is built structurally by `front_core::query_builder::merge_many_mutation` with a Rust boolean. |
| Authentication | Requires a bearer token; without authentication the dialog shows a sign-in error. |
| Validation order | Object metadata is checked before building the mutation. Selection permissions are checked before sending the preview. Required IDs and priority selection are checked during document construction. |
| Concurrency safety | Uses a local task spawned with `leptos::task::spawn_local` and an `operation_generation` counter to ignore stale results when another operation starts. |
| Error handling | Errors convert to a preview failure message; no unhandled error bubbles past the modal. |
| UI lock | While previewing, buttons are disabled via the shared `busy()` computation. |

```mermaid
sequenceDiagram
    participant UI as "Preview Button"
    participant Dialog as "RecordMergeDialog"
    participant Builder as "Query Builder"
    participant Server as "GraphQL Core API"
    
    UI->>Dialog: Begin preview
    Dialog->>Dialog: Validate object + selection + priority
    Dialog->>Builder: Build merge mutation with dry_run=true
    Dialog->>Server: Execute preview mutation
    Server-->>Dialog: Survivor record or error
    Dialog->>Dialog: Update stage to PreviewReady or PreviewFailed
    
    Note over Dialog,Server: Operation generation discards stale responses
```

**Diagram sources**
- [record_merge.rs:700-762](file://rust/crates/front-app/src/record_merge.rs#L700-L762)

**Section sources**
- [record_merge.rs:114-154](file://rust/crates/front-app/src/record_merge.rs#L114-L154)
- [record_merge.rs:700-762](file://rust/crates/front-app/src/record_merge.rs#L700-L762)

## Destructive Merge Execution
The destructive path begins only after explicit confirmation. Unlike the preview, it uses `dry_run = false` and expects a survivor record ID, not a full preview document.

Important safeguards:

- The transition to `Merging` requires `MergeEvent::ConfirmMerge`. Normal back-cancellation is handled separately.
- Closing the modal while merging is ignored: closing checks the current stage, but the `Merging` case returns without setting the modal closed.
- After the server returns a valid survivor ID, the dialog advances to `Succeeded`, triggers the parent’s `on_merge_success` callback, and optionally displays a “Merge complete” area with an “Open merged record” button.
- If the live merge fails, the dialog does not reset selection; it goes to `MergeFailed`, allowing review and confirmation again.

```mermaid
flowchart TD
    Confirm(["Confirm Merge"]) --> Validate["Validate object + selection + permission"]
    Validate --> BuildDocument{"Build live merge document"}
    BuildDocument -->|Invalid| Fail["Show merge error"]
    BuildDocument --> Auth{"Has bearer token?"}
    Auth -->|No| Fail
    Auth -->|Yes| Spawn["Spawn local async operation"]
    Spawn --> Mutate["Execute destructive merge mutation"]
    Mutate --> Result{"Valid survivor ID?"}
    Result -->|No| Fail
    Result -->|Yes| Success["Advance to Succeeded"]
    Success --> NotifyParent["Call on_merge_success"]
```

**Diagram sources**
- [record_merge.rs:820-873](file://rust/crates/front-app/src/record_merge.rs#L820-L873)

**Section sources**
- [record_merge.rs:820-873](file://rust/crates/front-app/src/record_merge.rs#L820-L873)
- [record_merge.rs:850-873](file://rust/crates/front-app/src/record_merge.rs#L850-L873)

## Survivor Path Resolution
After a successful merge, two paths converge on the same helper:

```
merged_record_path(object_name_singular: &str, record_id: &str) → "/object/{name_singular}/{record_id}"
```

The Twenty record show page passes `object.name_singular`, while the index-page test explicitly expects the same singular-based route for a person record.

This matters because command menu routing treats these URL shapes differently:

| URL shape | Interpretation |
|---|---|
| `/objects/<plural>` | Index page. |
| `/object/<singular>` or `/object/<singular>/<id>` | Single-record page. |
| `/objects/<plural>/<side-panel-id>` | Index page shown inside a side panel. |

Consequently, navigating to `/object/person/<person-id>` sets the command menu context to `CommandMenuPageType::Record`, selects that record ID, and marks `is_in_side_panel = false`. This means the merge survivor route targets the single-record view rather than the index-plus-side-panel layout.

```mermaid
flowchart TD
    SurvidorID["Merge Returns Survivor ID"] --> Helper["merged_record_path(singular, id)"]
    Helper --> Route["/object/<singular>/<id>"]
    Route --> CommandContext["Command Menu Context"]
    CommandContext --> PageType{"Single-record page?"}
    PageType -->|Yes| RecordView["CommandMenuPageType::Record<br/>is_in_side_panel=false"]
```

**Diagram sources**
- [record_merge.rs:36](file://rust/crates/front-app/src/record_merge.rs#L36)
- [command_menu.rs:38-75](file://rust/crates/front-app/src/command_menu.rs#L38-L75)
- [record_index.rs:1441-1447](file://rust/crates/front-app/src/record_index.rs#L1441-L1447)

**Section sources**
- [record_merge.rs:36](file://rust/crates/front-app/src/record_merge.rs#L36)
- [command_menu.rs:38-75](file://rust/crates/front-app/src/command_menu.rs#L38-L75)
- [pages.rs:426-441](file://rust/crates/front-app/src/pages.rs#L426-L441)
- [record_index.rs:1436-1447](file://rust/crates/front-app/src/record_index.rs#L1436-L1447)

## Cancellation, Lifecycle, and Error Handling
### Avoiding Cancellation Scopes Tied to the Handler’s Reactive Owner
Background work in this dialog should not fail merely because its owning reactive handler is dropped. The implementation achieves this by separating concerns:

| Responsibility | Implementation |
|---|---|
| Dialog lifecycle and state machine | Owned by the `RecordMergeDialog` component itself; stays coherent regardless of external task ownership. |
| Asynchronous operations | Spawns futures outside normal handler-owner scopes using dedicated spawning helpers. |
| Stale-result protection | Uses numeric generations and counters checked before updating signals. |
| Search lifecycle | Tracks cancellation explicitly so ongoing searches can stop their work when the dialog closes or when the query changes. |
| Close guard | Disallows normal modal close while merging is in progress. |

In the broader app module, there is a scoped future launcher backed by `spawn_local_scoped_with_cancellation`. The record merge dialog instead uses both `crate::app::spawn_scoped` where appropriate and `leptos::task::spawn_local` for direct browser-client requests. The key property observed in source is that async work is isolated from the immediate reactive owner and guarded by generation/version checks.

### Signal-Based Busy State
The shared `busy()` computation considers:

- Initial permission loading.
- Active candidate search.
- Any active operation stage marked as waiting (`Previewing` or `Merging`).

This prevents users from launching duplicate previews or merges while a previous asynchronous call is unresolved.

### Failure Recovery Paths
| Stage | Recovery option |
|---|---|
| Invalid or missing object metadata | Preview/merge failure. |
| Insufficient selected records | Configuration blocked; selection resets priority if needed. |
| Missing authentication | Error shown before request. |
| Bad server response | Stage set to preview or merge failure with message. |
| Merge success | Parent notified for reload/navigation. |

**Section sources**
- [record_merge.rs:331-383](file://rust/crates/front-app/src/record_merge.rs#L331-L383)
- [record_merge.rs:700-873](file://rust/crates/front-app/src/record_merge.rs#L700-L873)
- [record_merge.rs:874-950](file://rust/crates/front-app/src/record_merge.rs#L874-L950)
- [app.rs:140-150](file://rust/crates/front-app/src/app.rs#L140-L150)

## Performance Characteristics
| Area | Consideration |
|---|---|
| Candidate search | Runs asynchronously and can be cancelled when the dialog closes or when search state advances. |
| Duplicate selection normalization | Linear scan with a hash-set deduplication. |
| Ordered ID validation | Linear pass; rejects early on empty or repeated IDs. |
| Per-record permissions fetch | One batch query over all selected targets rather than N separate queries. |
| Preview vs live merge | Only the confirmed path performs destructive work. |
| Modal responsiveness | UI disables action buttons while background work is active. |
| Generation guards | Prevent unnecessary signal updates caused by late responses. |

There is no indication of pagination or cursor management inside this dialog itself; the limits are enforced by `MAX_MERGE_RECORDS`, making worst-case linear complexity practical for small user-selected sets.

[No sources needed since this section summarizes general performance observations]

## Troubleshooting Guide
| Symptom | Likely cause | Recommended check |
|---|---|---|
| Continue button is disabled | Fewer than two records, too many records, missing ID, or object not allowed to merge. | Verify selected count is between two and nine and that every record has an ID. |
| Preview fails with object metadata unavailable | Object metadata could not be loaded when preview started. | Confirm metadata cache contains the relevant object. |
| Preview says every selected record must allow update and permanent delete | Some selected records lack required per-record permissions. | Check the `recordPermissions` payload for each candidate. |
| Preview or merge reports missing record ID | The server response lacked the expected merged response field or ID. | Inspect the server’s GraphQL response for `merge{Object}`. |
| Dialog cannot be closed | Active destructive merge operation. | Wait until merge completes or fails. |
| Merge succeeds but UI does not navigate | Parent handler may not call its `on_merge_success` callback or may skip navigation when object metadata is missing. | Check the integration layer; Twenty automatically navigates, index provides `on_open_merged`. |
| Survivor opens index instead of record page | Unexpected URL used instead of `/object/<singular>/<id>`. | Verify `merged_record_path` is called with singular name and survivor ID. |

**Section sources**
- [record_merge.rs:114-154](file://rust/crates/front-app/src/record_merge.rs#L114-L154)
- [record_merge.rs:700-873](file://rust/crates/front-app/src/record_merge.rs#L700-L873)
- [pages.rs:426-450](file://rust/crates/front-app/src/pages.rs#L426-L450)
- [record_index.rs:1430-1450](file://rust/crates/front-app/src/record_index.rs#L1430-L1450)

## Conclusion
The record merge interface is a guarded, stateful user flow rather than a simple transaction call. Its design separates safe interactive stages from irreversible backend work, validates object and per-record permissions before expensive operations, isolates async lifecycles from normal reactive handlers, and delegates survivor navigation to parents while sharing a consistent record route format. On the Twenty record show page, merge success flows directly to the survivor record. On the record index, it resets selection state and gives the index full control over reload and navigation semantics. This separation makes merge reusable across contexts while keeping each page responsible for the higher-level record workflow after destruction.