# Objective Completion Audit

<cite>
**Referenced Files in This Document**
- [rust/parity/objective-completion-audit.md](file://rust/parity/objective-completion-audit.md)
- [rust/UI_PARITY.md](file://rust/UI_PARITY.md)
- [rust/FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
- [rust/tools/test-workspace.sh](file://rust/tools/test-workspace.sh)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Purpose and Scope](#purpose-and-scope)
3. [Quality Gates](#quality gates)
4. [Audit Structure](#audit-structure)
5. [Requirement-by-requirement Status](#requirement-by-requirement-status)
6. [Open Rows and Ownership](#open-rows-and-ownership)
7. [Parity Artifacts Inventory](#parity-artifacts-inventory)
8. [Performance Claims Verified](#performance-claims-verified)
9. [Relationship to Other Audit Surfaces](#relationship-to-other-audit-surfaces)
10. [Auditor Contract](#auditor-contract)
11. [Troubleshooting a Broken Audit Row](#troubleshooting-a-broken-audit-row)
12. [Conclusion](#conclusion)

## Introduction

The `rust/parity/objective-completion-audit.md` document is the consolidated record for whether Nudge’s Rust twenty CRM port satisfies Twenty CRM 2.61.0 parity requirements. It does not declare overall completion until every row marked PARTIAL or CLOSED has an accompanying artifact under `rust/parity/`.

At the time captured here, the overall verdict is **PARTIAL**. The audit identifies nine requirement rows, records which live evidence supports each one, and lists the open rows together with the lane that owns them.

## Purpose and Scope

This audit covers parity between:

- A candidate Nudge build running against a local database.
- Twenty CRM 2.61.0 running inside the reference container.

For backend claims, the scope includes endpoints, GraphQL operations, error contracts, permission behavior, migrations, webhooks, workflows, events, wire shapes, and performance. For frontend claims, the scope includes pages, panels, settings screens, empty states, cell renderers, filter and sort UI, keyboard shortcuts, focus flow, overlays, command menu, drag interactions, visual diffs, and token or copy details.

The document requires two sides for closure:

1. Reference-side evidence.
2. Nudge-side evidence.

A capture alone is insufficient if it cannot be compared against both sides, nor is it sufficient without a comparison result showing the residual divergence count.

**Section sources**
- [rust/parity/objective-completion-audit.md:1-54](file://rust/parity/objective-completion-audit.md#L1-L54)

## Quality Gates

Before any parity row can reasonably be considered complete, the following gates must pass on the batch being audited:

| Gate | Required Result | Meaning |
|---|---:|---|
| `cargo fmt --all --check` | Exit code `0` | Formatting matches repository policy. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Exit code `0` | No clippy warning is treated as success; failures use `-D warnings`. |
| Canonical harness `rust/tools/test-workspace.sh` | Exit code `0` with all tests passing | Database and front-app tests pass. |
| Push verification | `origin/main` reflects verified progress | The working branch and main revision are identifiable. |

The audit captures exit codes such as `FMT_EXIT=0`, `CLIPPY_EXIT=0`, `HARNESS_EXIT=0`, and `PUSH_EXIT=0`. The harness launches the server database on port `5433` and Redis on port `6380`, then executes both the 1,521 server database tests and the front-app test set (recorded as 279 passing).

```mermaid
flowchart TD
    Start["Start CI or manual batch"] --> Merge["Merge lane into working branch"]
    Merge --> Fmt["Run cargo fmt --all --check"]
    Fmt --> FmtResult{"Exit == 0?"}
    FmtResult -->|No| StopFmt["Fail: formatting broken"]
    FmtResult -->|Yes| Clippy["Run cargo clippy -D warnings"]
    Clippy --> ClippyResult{"Exit == 0?"}
    ClippyResult -->|No| StopClippy["Fail: lint errors remain"]
    ClippyResult -->|Yes| Harness["Run rust/tools/test-workspace.sh"]
    Harness --> DB["Start local Postgres on :5433 and Redis on :6380"]
    DB --> Tests["Run server DB tests and front-app tests"]
    Tests --> HarnessResult{"Harness exit == 0?"}
    HarnessResult -->|No| FailHarness["Fail: tests reported defects"]
    HarnessResult -->|Yes| Push["Verify origin/main update"]
    Push --> Done["Batch may produce parity artifacts"]
```

**Diagram sources**
- [rust/parity/objective-completion-audit.md:9-16](file://rust/parity/objective-completion-audit.md#L9-L16)
- [rust/tools/test-workspace.sh](file://rust/tools/test-workspace.sh)

**Section sources**
- [rust/parity/objective-completion-audit.md:9-16](file://rust/parity/objective-completion-audit.md#L9-L16)

## Audit Structure

Each requirement row contains:

- A numbered objective requirement.
- A status: **CLOSED**, **PARTIAL**, or an implicit open state.
- Evidence describing the parity file or gate.
- An optional explanation of what was corrected, what still needs measurement, or what belongs to upstream.

Open rows appear after the main table. Each open row names:

- The failure surface.
- The relevant ledger location (`UI_PARITY.md`, line ranges, sections).
- The lane owning the work.

```mermaid
flowchart TD
    Root["Objective completion audit"] --> Requirements["Requirement-by-requirement table"]
    Requirements --> ClosedRows["Closed rows — evidence exists and comparison passes"]
    Requirements --> PartialRows["Partial rows — some evidence exists with open deltas"]
    Open["Open rows"] --> Where["Where it failed"]
    Open --> Owner["Lane owner"]
    Rule["Rule for next auditor"] --> EvidenceRule["Must have reference and port artifacts<br/>and recorded delta count"]
```

**Diagram sources**
- [rust/parity/objective-completion-audit.md:18-42](file://rust/parity/objective-completion-audit.md#L18-L42)
- [rust/parity/objective-completion-audit.md:44-54](file://rust/parity/objective-completion-audit.md#L44-L54)

**Section sources**
- [rust/parity/objective-completion-audit.md:18-54](file://rust/parity/objective-completion-audit.md#L18-L54)

## Requirement-by-requirement Status

### Requirement 1 — Animations and Transitions

| Aspect | Verdict | Summary of Evidence |
|---|---|---|
| Animation inventory | PARTIAL | The app uses Twenty duration tokens `0.075`, `0.15`, `0.3`, and `1.5`. Some earlier incorrect classifications about missing keyframes were corrected by identifying issues as Twenty website artifacts rather than Nudge defects. |
| Browser checks | PARTIAL | A Twenty 2.61.0 animation browser checklist exists. |
| Residual animation differences | PARTIAL | Residuals were closed through CSS changes plus a `main.rs` assertion, but release-frame-time measurement for the overlay animations remains open. |

The requirement is closer to complete than before because concrete behavioral and CSS residuals were tied to commits, but the audit explicitly leaves overlay frame timing as unresolved.

**Section sources**
- [rust/parity/objective-completion-audit.md:18-23](file://rust/parity/objective-completion-audit.md#L18-L23)

### Requirement 2 — Icons

| Aspect | Verdict | Summary of Evidence |
|---|---|---|
| Icon coverage | CLOSED | All icon colors and behavioral states were audited against an authenticated Twenty session. |
| Behavioral states | CLOSED | Default, hover, active, disabled, and focus states were captured using live Chrome DevTools Protocol dispatches. |
| Mapping stability | CLOSED | A unit test pins the mapping in the `icon-states` lane. |
| Artifact size | CLOSED | 25 artifacts were produced under `parity/icons/`. |

This is the first fully closed requirement, measured by a CDP sweep rather than static asset inspection.

**Section sources**
- [rust/parity/objective-completion-audit.md:23-26](file://rust/parity/objective-completion-audit.md#L23-L26)

### Requirement 3 — Backend Surface

| Aspect | Status | Notes |
|---|---|---|
| Endpoint shape parity | PARTIAL | Twelve root operations show shape parity, reduced from 1,581 deltas down to zero. |
| Error contract | PARTIAL | Variable coercion maps to `BAD_USER_INPUT`; literal, field, and unknown-argument errors map to `GRAPHQL_VALIDATION_FAILED`; validation runs before authentication. |
| Auth wording | PARTIAL | Probe results improved from 23 out of 80 to 65 out of 80. Remaining rows are listed as open. |
| Security behavior | PARTIAL | Read-deny semantics via RLS, webhook replay/worker behavior, file upload, rate limiting, and the event pipeline are exercised by the 1,521-test harness. |
| Dashboard chart transport and widget mutations | PARTIAL | Still open on the server side. |
| Remaining dashboard-related back-end follow-ups | PARTIAL | The dashboard edit-mode and mutation surfaces are tracked separately. |

The backend surface is substantially more auditable than a prose summary would imply because shape deltas, error mappings, and runtime behaviors are linked to specific probe artifacts.

**Section sources**
- [rust/parity/objective-completion-audit.md:26-33](file://rust/parity/objective-completion-audit.md#L26-L33)

### Requirement 4 — Frontend Surface

| Aspect | Status | Notes |
|---|---|---|
| Pages, panels, settings | PARTIAL | Settings leaves cover all twelve sections, including Members, Roles, Invite, Developers, Experience, Profile, Calendar, Data model, Layout, Apps, AI, and Communication. |
| Per-leaf diffs | PARTIAL | Node-pair diffs exist under `parity/settings/leaf/leaf-diff.md`. |
| Keyboard shortcuts | PARTIAL | The hotkey parity table contains 112 shortcut rows. |
| Empty states | PARTIAL | An audit exists, though per-state references remain open where not explicitly closed. |
| Animation/browser checklist | PARTIAL | 49 rows are tracked. |
| Overlays | PARTIAL | Focus handling, dismissal, stacking, and typeahead are exercised by browser evidence. |
| Remaining interactive areas | PARTIAL | Drag interactions in the record index and several U-numbered rows remain open. |

The frontend surface is large and partially implemented; the audit tracks it through `UI_PARITY.md` units U1 through U5, Shell, plus area-specific parity files.

**Section sources**
- [rust/parity/objective-completion-audit.md:33-40](file://rust/parity/objective-completion-audit.md#L33-L40)

### Requirement 5 — Visual and Copy Details

| Aspect | Status | Notes |
|---|---|---|
| Monospace font for AI code-token box | PARTIAL | Measured at 14px before and 16px after; vendored font bytes include their SHA-256. |
| Settings and 404 copy | PARTIAL | Matched to reference; further text and layout deltas are documented elsewhere. |
| Page titles and favicons | PARTIAL | Work merged earlier but the audit leaves additional detail gaps open. |
| Avatar-tile node pair | PARTIAL | Still open. |
| Dashboard placeholder slug | PARTIAL | Still open. |

These are small but important regressibility checks: they catch layout drift, copy mismatches, and asset substitutions even when functional parity holds.

**Section sources**
- [rust/parity/objective-completion-audit.md:40-43](file://rust/parity/objective-completion-audit.md#L40-L43)

### Requirement 6 — App Behaviors

| Behavior | Status | Evidence or Gap |
|---|---|---|
| Modal focus traps and dismissal | PARTIAL | Covered by overlay browser evidence. |
| Escape/backdrop/outside dismissal | PARTIAL | Overlay behavior asserted. |
| Enter/exit opacity and inert cleanup | PARTIAL | Overlay behavior asserted. |
| Typeahead | PARTIAL | Overlay behavior asserted. |
| Modal-over-popover stacking | PARTIAL | Overlay behavior asserted. |
| Tabs indicator | PARTIAL | Overlay behavior asserted. |
| Command menu | PARTIAL | Cmd-K, `/`, ARIA active descendant, stacking, focus return, and overflow restoration are recorded. |
| Side panels and deep links | PARTIAL | Routed side panel behavior covered. |
| Record-index drag interactions | PARTIAL | Explicitly open. |

This requirement focuses on user interaction parity rather than static visuals. Its evidence mixes structured JSON captures with narrative notes about observed behavior.

**Section sources**
- [rust/parity/objective-completion-audit.md:43-47](file://rust/parity/objective-completion-audit.md#L43-L47)

### Requirement 7 — Method

| Aspect | Status | Notes |
|---|---|---|
| Live-reference measurement | CLOSED | Every item is measured against the live reference. |
| Parity artifacts | CLOSED | 530 artifacts are catalogued across ui, settings, dashboards, icons, reference, kanban, backend, performance, drawer, overlays, dm-mono-font, tools, auth, record-show, and people-index. |
| Divergence tracking | CLOSED | `UI_PARITY.md` lists divergences with file and line information. |
| Container immutability | CLOSED | The reference container was never written to. |
| Capture reuse discipline | CLOSED | The auditor rule forbids reusing evidence outside its intended scope. |

This requirement defines how parity must be demonstrated rather than what feature is being tested. It provides the quality baseline for the other eight rows.

**Section sources**
- [rust/parity/objective-completion-audit.md:47-51](file://rust/parity/objective-completion-audit.md#L47-L51)

### Requirement 8 — Batch Discipline

| Aspect | Status | Notes |
|---|---|---|
| One fmt/clippy/harness gate per batch | CLOSED | Gates are enforced before claiming progress. |
| Commit-and-push verification | CLOSED | Main commit is pinned. |
| Local test services | CLOSED | Uses Postgres on `5433` and Redis on `6380`. |

**Section sources**
- [rust/parity/objective-completion-audit.md:51-54](file://rust/parity/objective-completion-audit.md#L51-L54)
- [rust/tools/test-workspace.sh](file://rust/tools/test-workspace.sh)

### Requirement 9 — Performance and Multithreading

The performance requirement is closed only partially because the remaining overlay frame-time measurement is outstanding. Verified measurements come from a dataset of approximately 2,001 people, 200 companies, and 19 buckets.

| Measurement | Before | After | Interpretation |
|---|---:|---:|---|
| Aggregate query p50 | 9.28 ms | 4.49 ms | Median latency roughly halved. |
| Aggregate query p95 | 14.21 ms | 5.65 ms | High tail latency reduced significantly. |
| 8-request throughput | 198 rps | 323 rps | Improved concurrent request throughput. |
| 8-way concurrent p95 | 52.12 ms | 37.37 ms | Concurrent queries reached the 95th percentile faster. |

Additional UX-related performance observations:

- Grid initial load at 1× CPU throttle reports 14 requests to the first data row in 520 ms.
- At 6× CPU throttle it takes 700 ms.
- The skeleton was temporarily redisplayed once before a fix and did not reappear afterward.
- Cold start first wave and worker-thread distribution are captured.
- The improvements are attributed to the cached per-workspace runner blueprint.

```mermaid
flowchart TD
    Start["Record-query performance audit"] --> Dataset["Dataset ≈ 2001 people / 200 companies / 19 buckets"]
    Dataset --> CacheBaseline["Baseline: uncached or cold per-workspace runner"]
    Dataset --> CacheAfter["After: cached per-workspace runner"]
    CacheBaseline --> Metrics["Measure p50, p95, throughput, concurrent p95"]
    CacheAfter --> Metrics
    Metrics --> Improvement["p50 9.28 → 4.49 ms<br/>p95 14.21 → 5.65 ms<br/>198 → 323 rps<br/>concurrent p95 52.12 → 37.37 ms"]
    Improvement --> Open["Overlay release-frame-time measurement still open"]
```

**Diagram sources**
- [rust/parity/objective-completion-audit.md:41-47](file://rust/parity/objective-completion-audit.md#L41-L47)

**Section sources**
- [rust/parity/objective-completion-audit.md:41-47](file://rust/parity/objective-completion-audit.md#L41-L47)

## Open Rows and Ownership

| Open Row | Affected Area | Owner |
|---|---|---|
| Authentication-side-by-side visual diff of the record index | `parity/people-index/` and `parity/record-show/` currently hold only Nudge PNGs | Lane `8fbd6fc1` (record-visual-diff) |
| Avatar-tile node pair, sticky header row, aggregate dropdown | Kanban/records ledgers | Lane `8fbd6fc1` |
| “Add New” grid row | `UI_PARITY.md` around line 732 | Lane `8fbd6fc1` |
| Record-index drag interactions | UI parity record-index section | Lane `a9748e31` (record-drag-drop) |
| Authenticated cache refresh and metadata-event E2E | UI parity “U2” remaining | Lane `2d50470b` (metadata-cache-e2e) |
| Dashboard edit-mode surface and `NoWidgets` placeholder slug | Dashboards open tasks 6–7 | Lane `1a716103` (dashboard-edit-mode) |
| Release-frame-time measurement of overlay animations | UI parity “U1” remaining | Unassigned |
| Authenticated metadata/search/conditional-command behavior and shell visual diff | UI parity “Shell” remaining | Unassigned |
| Dashboard chart transport and widget mutations | Dashboards open task follow-ups | Unassigned |
| Remaining auth-wording rows | Auth-wording section of parity ledger | Unassigned |

Every open row remains a condition preventing the overall objective from moving from PARTIAL to CLOSED.

**Section sources**
- [rust/parity/objective-completion-audit.md:48-53](file://rust/parity/objective-completion-audit.md#L48-L53)

## Parity Artifacts Inventory

The audit counts 530 artifacts under `rust/parity/`, grouped by area:

| Area | Count | Representative Evidence Path |
|---|---:|---|
| UI | 266 | Various parity JSON, MD, and fixture files under `parity/ui/` |
| Settings | 99 | `parity/settings/leaf/`, `parity/settings/wire/`, `parity/settings/server-data/` |
| Dashboards | 39 | `parity/dashboards/` port and reference layouts |
| Icons | 25 | `parity/icons/` state, reference, and port probes |
| Reference | 21 | `parity/reference/` contracts and comparisons |
| Kanban | 17 | Port and reference probes |
| Backend | 17 | `parity/backend/` endpoint and wire probes |
| Performance | 15 | `parity/performance/` benchmarks and profiling snapshots |
| Drawer | 11 | Workspace switcher and drawer geometry diffs |
| Overlays | 9 | Modal/popover/typeahead behavior evidence |
| DM monospace font | 4 | Vendor byte audit and reference probe |
| Tools | 2 | Supporting parity tooling |
| Auth | 2 | Credential and probe artifacts |
| Record show | 1 | Dedicated record view evidence |
| People index | 1 | Dedicated people index evidence |

The total is consistent across the partial rows because overlapping surfaces—particularly overlays, UI behavior, settings, and icons—are referenced by multiple requirement rows while counting once in the inventory.

**Section sources**
- [rust/parity/objective-completion-audit.md:47-51](file://rust/parity/objective-completion-audit.md#L47-L51)

## Performance Claims Verified

Only the claims explicitly backed by the audit’s measured datasets should be taken as confirmed:

1. Aggregate query median latency improved from 9.28 ms to 4.49 ms.
2. Aggregate query high latency improved from 14.21 ms to 5.65 ms at p95.
3. Eight-request throughput improved from 198 to 323 requests per second.
4. Concurrent 95th percentile latency improved from 52.12 ms to 37.37 ms.
5. Grid-first-render measurements under throttled CPUs were recorded with before/after artifacts.
6. Worker thread spread and cold-start query behavior were recorded.

Claims that remain unmeasured in this audit include overlay animation release-frame times, authentication email delivery parity, and a few backend mutation or dashboard surfaces listed in the open rows.

```mermaid
flowchart TD
    Claim["Performance claim"] --> Evidence["Live performance JSON artifacts"]
    Evidence --> Baseline["Cold or pre-cache baseline"]
    Evidence --> Improved["Cached per-workspace runner"]
    Baseline --> Compare["Compare p50, p95, rps, concurrent p95"]
    Improved --> Compare
    Compare --> Confirmed["Confirmed when residual deltas are explained"]
    Compare --> Unclear["Unclear when dataset or environment is undocumented"]
```

[No diagram sources needed since this diagram shows conceptual verification logic applied to the documented metrics.]

**Section sources**
- [rust/parity/objective-completion-audit.md:41-47](file://rust/parity/objective-completion-audit.md#L41-L47)

## Relationship to Other Audit Surfaces

The objective completion audit is the top-level parity ledger; it points to deeper surfaces rather than replacing them:

| Ledger | Responsibility | Interaction With Objective Audit |
|---|---|---|
| `FEATURE-PARITY.md` | Long-running functional parity between Nudge and upstream | Explains why certain backend gaps, relation-write defects, composite storage issues, and RLS branches existed during development; the objective audit inherits those findings where performance and backend claims depend on them. |
| `UI_PARITY.md` | Fine-grained UI and integration parity tasks | Provides line-numbered tracking for most open visual and behavioral gaps named in the objective audit. |
| Area-specific parity folders | Captures, reference fixtures, and comparison outputs | Provide the actual evidence required by requirement 7. |

The objective audit should not be treated as a substitute for these supporting documents. When opening a new gap, keep it in the area ledger and cross-reference the relevant objective row. When closing it, update both.

**Section sources**
- [rust/FEATURE-PARITY.md:1-184](file://rust/FEATURE-PARITY.md#L1-L184)
- [rust/UI_PARITY.md](file://rust/UI_PARITY.md)

## Auditor Contract

The rule for the next auditor is strict:

- Do not promote a row to CLOSED merely because a test passed.
- Do not promote a row merely because a lane reported success.
- Close a row only when:
  1. The referenced parity artifact exists for the reference implementation.
  2. The same artifact exists for the Nudge port.
  3. The comparison tool ran on both artifacts.
  4. The residual delta count is recorded.
- Do not reuse captures outside the surfaces they certify.
- Use `UI_PARITY.md` for per-area ledgers and consult its `Evidence that must not be reused` section before adopting existing artifacts for unrelated surfaces.

This contract makes the audit repeatable. Future auditors can reconstruct completeness without guessing what “parity” means in each case.

```mermaid
flowchart TD
    Candidate["Potential CLOSE action"] --> DualArtifact{"Reference AND port artifacts exist?"}
    DualArtifact -->|No| Reject["Reject closure"]
    DualArtifact -->|Yes| Comparison{"Comparison tool ran?"}
    Comparison -->|No| Reject
    Comparison -->|Yes| Deltas{"Residual delta count recorded?"}
    Deltas -->|No| Reject
    Deltas -->|Yes| ReuseCheck{"Evidence scope matches surface?"}
    ReuseCheck -->|No| Reject
    ReuseCheck -->|Yes| Close["Row may be closed"]
```

**Diagram sources**
- [rust/parity/objective-completion-audit.md:54-54](file://rust/parity/objective-completion-audit.md#L54-L54)

**Section sources**
- [rust/parity/objective-completion-audit.md:54-54](file://rust/parity/objective-completion-audit.md#L54-L54)

## Troubleshooting a Broken Audit Row

When a parity row fails future audits, follow this order:

1. Confirm the quality gates still pass with `cargo fmt`, `cargo clippy`, and `test-workspace.sh`.
2. Check whether the referenced parity artifact still exists.
3. Check whether the reference-side artifact still exists.
4. Re-run the comparison tool against both artifacts.
5. Record the new delta count rather than deleting the old one.
6. If the defect moved upstream, label it accordingly (as done in requirement 1 with Twenty website artifacts).
7. If the capture proves the wrong surface, mark it according to the auditor contract instead of promoting the row.
8. If a lane already exists, assign or reassign ownership so the open row can be closed.

Common causes of false closure include relying only on test pass status, comparing only the port, comparing incompatible environments, or reusing a welcome-page screenshot for a different UI surface.

**Section sources**
- [rust/parity/objective-completion-audit.md:9-16](file://rust/parity/objective-completion-audit.md#L9-L16)
- [rust/parity/objective-completion-audit.md:54-54](file://rust/parity/objective-completion-audit.md#L54-L54)

## Conclusion

The Nudge twenty CRM port has accumulated significant parity evidence, especially around icons, the method, batch discipline, selected backend operations, overlays, and aggregate query performance. However, the overall objective remains **PARTIAL** because several interactive and visual surfaces have no approved reference-plus-port comparison yet.

The most actionable next steps are not general parity improvements but targeted closures of the open rows:

- Add authenticated reference-and-port artifacts for the record index.
- Close avatar-tile, sticky header, and grid “Add New” gaps.
- Finish drag-interaction parity.
- Complete dashboard edit-mode and mutation parity.
- Measure overlay animation release frames.
- Improve the remaining auth-wording probe rows.
- Cover metadata, search, conditional commands, and shell visual parity.

Until all open rows are closed with the required dual artifacts and recorded deltas, the objective cannot be promoted to CLOSED.