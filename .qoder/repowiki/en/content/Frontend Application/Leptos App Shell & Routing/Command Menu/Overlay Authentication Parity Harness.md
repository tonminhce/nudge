# Overlay Authentication Parity Harness

<cite>
**Referenced Files in This Document**
- [rust/tools/parity-auth.mjs](file://rust/tools/parity-auth.mjs)
- [rust/tools/overlay-auth-parity.mjs](file://rust/tools/overlay-auth-parity.mjs)
- [rust/parity/overlays/u1auth-pair.json](file://rust/parity/overlays/u1auth-pair.json)
- [rust/parity/overlays/u1auth-port.json](file://rust/parity/overlays/u1auth-port.json)
- [rust/parity/overlays/u1auth-reference.json](file://rust/parity/overlays/u1auth-reference.json)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Purpose and Scope](#purpose-and-scope)
3. [Entry Point and Modes](#entry-point-and-modes)
4. [Click, Text, and Keyboard Helpers](#click-text-and-keyboard-helpers)
5. [Authentication Workflow](#authentication-workflow)
6. [Integration With Overlays](#integration-with-overlays)
7. [Error Handling and Timeouts](#error-handling-and-timeouts)
8. [Performance Characteristics](#performance-characteristics)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
`rust/tools/parity-auth.mjs` is a small Chromium DevTools Protocol (CDP) authentication harness for Nudge shell end-to-end overlay capture. It exports reusable browser interaction primitives and a top-level authentication function that navigates users away from the `/welcome` flow and leaves the page ready for overlay measurement.

Its primary role is not to serve a UI; instead, it encapsulates click coordinates, keyboard input, and session storage so automated tools can reproduce the same authenticated shell state behind reference, port, or paired captures.

The output artifacts are JSON overlay snapshots recorded under `rust/parity/overlays/u1auth-*.json`:
- `u1auth-pair.json` compares reference and port results.
- `u1auth-port.json` records only the port side.
- `u1auth-reference.json` records only the reference side.

## Purpose and Scope
This file belongs to the Rust tooling layer that drives real browsers over CDP during parity testing. Its responsibilities are deliberately narrow:
- Locate elements by expression, selector, or visible text.
- Synthesize mouse and keyboard events at accurate viewport coordinates.
- Authenticate against `/welcome`.
- Store credentials locally when running in port mode.
- Wait until the application surface is rendered.
- Return the final URL and theme information for downstream comparison.

It does not implement overlay discovery, DOM snapshotting, or screenshot logic itself; those belong to surrounding harness files such as `rust/tools/overlay-auth-parity.mjs`.

**Section sources**
- [rust/tools/parity-auth.mjs:1-11](file://rust/tools/parity-auth.mjs#L1-L11)
- [rust/parity/overlays/u1auth-pair.json:1-20](file://rust/parity/overlays/u1auth-pair.json#L1-L20)
- [rust/parity/overlays/u1auth-port.json:1-16](file://rust/parity/overlays/u1auth-port.json#L1-L16)
- [rust/parity/overlays/u1auth-reference.json:1-16](file://rust/parity/overlays/u1auth-reference.json#L1-L16)

## Entry Point and Modes

### `authenticate(session, config, landingPath?)`
`authenticate` is the main public entry point. It receives:
| Parameter | Type | Responsibility |
|---|---|---|
| `session` | CDP session wrapper | Provides navigation, evaluation, storage, and low-level CDP calls. |
| `config` | Plain object | Supplies runtime identity (`origin`, `mode`, credential paths). |
| `landingPath` | Optional string | Overrides the default post-authentication path `/objects/people`. |

#### Default behavior
1. Navigate to `<config.origin>/welcome`.
2. Wait until the document completes loading.
3. Choose between two authentication branches based on `config.mode`.
4. After authentication, navigate to the configured landing path.
5. Wait until an application shell element appears.
6. Return the observed URL and theme string.

#### Supported modes
| Mode | Value | Behavior |
|---|---|---|
| Port | `'port'` | Reads a pre-seeded token file, writes `nudge.token`, `nudge.workspaceId`, and optionally `nudge.serverUrl` into storage, then requests the landing path without form interaction. |
| Reference / other | any value other than `'port'` | Performs interactive email and password sign-in using captured credentials. |
| Default landing path | unspecified `landingPath` | Defaults to `/objects/people`. The function appends this path to `config.origin`. |

Note on the requirement wording: although the documentation objective mentions populating storage in port mode and navigating directly to the configured landing path after authentication, the current implementation always navigates to `/welcome` first, applies mode-specific login logic, and then performs a final navigation to the landing path. In port mode the landing path request may repeat because the stored credentials take effect during that navigation.

**Section sources**
- [rust/tools/parity-auth.mjs:58-91](file://rust/tools/parity-auth.mjs#L58-L91)

## Click, Text, and Keyboard Helpers

### Core coordinate strategy
Most helper actions do not rely on DOM selectors alone. Instead they compute viewport coordinates around the center of a candidate element’s bounding rectangle and use `Input.dispatchMouseEvent` through CDP. This avoids flakiness caused by overlay compositing, pointer interception, or detached nodes.

The shared helper `pointOf` evaluates an expression in the browser, returns normalized JSON containing an accessible label, an `x` coordinate centered in the width, and a `y` coordinate centered in the height. It returns `null` if no matching element exists.

### `clickExpr(session, desc)`
| Input | Description |
|---|---|
| `session` | Session returned by the upstream CDP harness. |
| `desc` | A string representing a JavaScript expression whose evaluated result resolves the target element. |

**Behavior**
1. Evaluates `desc` in the browser.
2. Parses the returned label, `x`, and `y`.
3. Dispatches a mouse move, press, and release at that point.
4. Returns the accessible label string or `null` when no element matches.

**Complexity**
- Time: dominated by browser-side evaluation and three CDP event dispatches per call.
- Space: minimal local state plus serialized DOM geometry.

Use `clickExpr` for cases where exact selection semantics must remain inside the browser context.

**Section sources**
- [rust/tools/parity-auth.mjs:7-14](file://rust/tools/parity-auth.mjs#L7-L14)

### `clickSelector(session, selector)`
Locates the first element matching a CSS selector, filters candidates to elements with nonzero measurable dimensions, and clicks the smallest match found.

Selection criteria:
- Elements are selected with `document.querySelectorAll`.
- Only elements with `width > 4` and `height > 4` participate.
- Candidates are sorted by area.
- The first smallest candidate is clicked.

This favors smaller control-like elements when multiple nodes match the same selector, which can help avoid clicking container backgrounds or invisible wrappers.

**Limitations**
- If no element satisfies the selector, it will attempt to evaluate an inner expression that still returns `null`; callers should treat a null return as selection failure.
- Area-based ordering assumes that more relevant controls tend to be smaller than containers, which is heuristics rather than a guarantee.

**Section sources**
- [rust/tools/parity-auth.mjs:16-21](file://rust/tools/parity-auth.mjs#L16-L21)

### `clickText(session, matcher)`
Finds interactive-looking elements whose accessible label or text matches a case-insensitive regular expression.

Supported target elements:
- `button`
- `[role="button"]`
- `a`
- `div`
- `span`
- `th`
- `td`

Filtering criteria:
- Measured `width > 6` and `height > 6`.
- Trimmed label length less than 60 characters.
- Regex test against the concatenation of `aria-label`, `textContent`, whitespace-normalized and trimmed.
- Sorted by area like `clickSelector`.

When `matcher` is the literal string `^continue$`, this pattern is especially useful for skipping `/welcome` progression buttons.

**Risk note**
Allowing user-supplied regex patterns means consumers should validate or sanitize inputs if `matcher` originates from external configuration.

**Section sources**
- [rust/tools/parity-auth.mjs:23-35](file://rust/tools/parity-auth.mjs#L23-L35)

### `pressKey(session, key, code, vk, modifiers)`
Dispatches a synthetic key event sequence through CDP.

Events emitted in order:
1. `keyDown`
2. `keyUp`

Special handling:
- If the key is Enter and the event type is `keyDown`, a `text` property set to `'\r'` is included.
- After dispatching both events, the function waits approximately 400 milliseconds.

Parameters exposed by this signature:
| Parameter | Meaning |
|---|---|
| `key` | Key name passed to CDP. |
| `code` | Physical key code passed to CDP. |
| `vk` | Windows virtual key code and native virtual key code. |
| `modifiers` | Modifier flags forwarded to CDP. |

**Caveats**
- The function currently does not handle asynchronous modifier state. Callers should ensure that previously pressed modifier keys are not carried across unrelated calls unless explicitly intended.
- The fixed settle delay smooths layout and rendering races but does not substitute for explicit waits on DOM readiness in complex flows.

**Section sources**
- [rust/tools/parity-auth.mjs:37-49](file://rust/tools/parity-auth.mjs#L37-L49)

### `typeText(session, value)`
Inserts a text value through the session interface and waits approximately 900 milliseconds.

This is intentionally different from raw CDP key presses. It delegates text insertion to the provided session abstraction rather than emitting one physical key event per character. The longer settle time compensates for framework input processing, validation, debounce behavior, and UI updates.

**Section sources**
- [rust/tools/parity-auth.mjs:51-56](file://rust/tools/parity-auth.mjs#L51-L56)

## Authentication Workflow

```mermaid
flowchart TD
    Start["Start authenticate(session, config, landingPath)"] --> Welcome["Navigate to origin + '/welcome'"]
    Welcome --> LoadReady["Wait for document.readyState complete<br/>timeout 40 seconds"]
    LoadReady --> Settled["Settle 2.2 seconds"]
    Settled --> ModeCheck{"config.mode === 'port'?"}
    
    ModeCheck -->|"Yes"| ReadToken["Read pre-seeded token file"]
    ReadToken --> WriteStorage["Store nudge.token,<br/>nudge.workspaceId,<br/>optional nudge.serverUrl"]
    WriteStorage --> LandingNavPort["Navigate to origin + landingPath"]
    
    ModeCheck -->|"No"| SkipContinue{"Clickable continue found?"}
    SkipContinue -->|"Yes"| SkipPause["Settle 2 seconds"]
    SkipContinue -->|"No"| FindEmail["Wait for input field<br/>timeout 40 seconds"]
    SkipPause --> FindEmail
    FindEmail --> ClickFirstOrEmail["Click input whose placeholder contains 'email'<br/>or first input"]
    ClickFirstOrEmail --> InsertEmail["Insert configured email"]
    InsertEmail --> PauseAfterEmail["Settle 800ms"]
    PauseAfterEmail --> SignInButton["Click button matching '^sign in$|^continue$|^log in$'"]
    SignInButton --> WaitForPassword["Wait for password input<br/>timeout 40 seconds"]
    WaitForPassword --> ClickPassword["Click password input"]
    ClickPassword --> InsertPassword["Insert configured password"]
    InsertPassword --> PauseAfterPassword["Settle 800ms"]
    PauseAfterPassword --> SubmitSignIn["Click button matching '^sign in$|^continue$|^log in$'"]
    SubmitSignIn --> LeaveWelcome["Wait until path is not '/welcome'<br/>timeout 90 seconds"]
    LeaveWelcome --> Settle3["Settle 2.5 seconds"]
    Settle3 --> LandingNavApp["Navigate to origin + landingPath"]
    LandingNavPort --> ShellReadyPort["Wait for grid/table/search-like element"]
    LandingNavApp --> ShellReady["Wait for input/search/table<br/>timeout 60 seconds"]
    ShellReadyPort --> FinalSettle["Settle 6 seconds"]
    ShellReady --> FinalSettle
    FinalSettle --> Return["Return url and theme"]
```

### Walkthrough

#### Common initialization
Both branches start at `/welcome`, wait for full document load, then apply a short settling delay.

#### Port branch
In port mode, the harness reads a JSON token file identified by `config.token`. The parsed object is expected to include at least `token` and `workspaceId`, and optionally `origin`. It writes:
- `nudge.token`
- `nudge.workspaceId`
- `nudge.serverUrl` when `seeded.origin` is present, otherwise reusing `config.origin`

The harness then navigates directly to the landing path.

#### Email/password branch
For non-port modes:
1. Read credential JSON from `config.creds`.
2. Optionally skip an early “continue” screen by clicking a node labeled exactly `continue`.
3. Find the email input by placeholder content and fall back to the first input.
4. Insert the email address.
5. Click a sign-in button matching either sign-in, continue, or log-in wording.
6. Find the password input.
7. Insert the password.
8. Submit again using the same button pattern.
9. Wait until the URL no longer starts with `/welcome`.

The function finally navigates to `config.origin + landingPath`, waits for an application surface selector, settles briefly, and returns the resolved URL and theme.

**Section sources**
- [rust/tools/parity-auth.mjs:51-91](file://rust/tools/parity-auth.mjs#L51-L91)

## Integration With Overlays

### Relationship to `rust/tools/overlay-auth-parity.mjs`
While the evidence tree includes `rust/tools/overlay-auth-parity.mjs`, its imports show only:
- File system utilities.
- `mkdir` and `writeFile`.
- `openSession` from `./ui-parity-cdp.mjs`.

It does **not** import `authenticate` from `rust/tools/parity-auth.mjs`. Instead, it implements its own inline welcome flow and click helpers closely aligned with the same CDP model. Consequently, the relationship is one of shared purpose rather than direct module consumption. Both files:
- Open CDP sessions.
- Navigate through `/welcome`.
- Support a port mode with seeded storage.
- Fall back to email/password sign-in for the reference server.
- Land on `/objects/people`.
- Record overlay data under `rust/parity/overlays`.

Therefore, the claim that `rust/tools/parity-auth.mjs` is directly consumed by `rust/tools/overlay-auth-parity.mjs` is not supported by the source import graph. They are sibling automation modules rather than consumer and provider.

```mermaid
graph TB
    Tools["Rust tooling layer"]
    Auth["parity-auth.mjs<br/>exports authenticate, click/text helpers"]
    OverlayHarness["overlay-auth-parity.mjs<br/>inline authentication and capture"]
    Session["ui-parity-cdp.mjs<br/>openSession"]
    Artifacts["u1auth-pair.json / u1auth-port.json / u1auth-reference.json"]

    OverlayHarness --> Session
    OverlayHarness -.-> Artifacts
    Auth --> Artifacts
```

**Diagram sources**
- [rust/tools/parity-auth.mjs:7-91](file://rust/tools/parity-auth.mjs#L7-L91)
- [rust/tools/overlay-auth-parity.mjs:1-6](file://rust/tools/overlay-auth-parity.mjs#L1-L6)
- [rust/parity/overlays/u1auth-pair.json:1-13](file://rust/parity/overlays/u1auth-pair.json#L1-L13)
- [rust/parity/overlays/u1auth-port.json:1-12](file://rust/parity/overlays/u1auth-port.json#L1-L12)
- [rust/parity/overlays/u1auth-reference.json:1-12](file://rust/parity/overlays/u1auth-reference.json#L1-L12)

### Output structure
The produced JSON payloads describe the same high-level state captured independently on each side:
| Field | Meaning |
|---|---|
| `capturedAt` | ISO timestamp of capture. |
| `viewport` | Recorded width, height, and device scale factor. |
| `origin` | Application origin used during capture. |
| `mode` | Side identifier such as `ref`, `port`, or combined context. |
| `surfaces` | Per-overlay measurement data keyed by surface name. |
| `reference` | In pair output, reference-side identity values and metadata. |
| `port` | In pair output, port-side identity values and metadata. |

The differences in `theme` and `url` fields reflect actual runtime appearance and location after authentication.

**Section sources**
- [rust/parity/overlays/u1auth-pair.json:1-20](file://rust/parity/overlays/u1auth-pair.json#L1-L20)
- [rust/parity/overlays/u1auth-port.json:1-16](file://rust/parity/overlays/u1auth-port.json#L1-L16)
- [rust/parity/overlays/u1auth-reference.json:1-16](file://rust/parity/overlays/u1auth-reference.json#L1-L16)

## Error Handling and Timeouts

| Step | Timeout or pause | Failure interpretation |
|---|---:|---|
| Initial document ready wait | 40 seconds | Indicates the initial `/welcome` page did not finish loading within the allowed period. |
| Token reading | No explicit try/catch | A missing or malformed `config.token` file will throw synchronously. |
| Credential reading | No explicit try/catch | A missing or malformed `config.creds` file will throw synchronously. |
| Email input gate | 40 seconds | The page did not expose an input field suitable for email entry. |
| Password input gate | 40 seconds | Sign-in did not progress to a password input. |
| Leaving `/welcome` | 90 seconds | The application remained stuck in the welcome flow. |
| Landing page readiness | 60 seconds | Neither input, search-like elements nor table/grid elements appeared. |

Most delays are hard-coded `setTimeout` promises using helper names such as `settle`. There are no explicit catch blocks around network, CDP, or selector failures in this file. Consumers relying on it should wrap calls appropriately or expect synchronous file-read errors and asynchronous promise rejections to propagate upward.

**Section sources**
- [rust/tools/parity-auth.mjs:3-4](file://rust/tools/parity-auth.mjs#L3-L4)
- [rust/tools/parity-auth.mjs:31-49](file://rust/tools/parity-auth.mjs#L31-L49)
- [rust/tools/parity-auth.mjs:58-91](file://rust/tools/parity-auth.mjs#L58-L91)

## Performance Characteristics

### Complexity
- Element lookup operations use `document.querySelectorAll` once per candidate action, followed by in-memory filtering and area-based sorting.
- Sorting by area makes selection O(n log n) among matched elements.
- Click sequences emit three mouse events per call; key presses emit two key events plus occasional text injection.
- Storage write in port mode is one storage update call regardless of token payload size.
- Authentication is bounded by several fixed waiting phases rather than continuous polling, so performance depends mostly on application rendering speed and user interactions in `/welcome`.

### Cost drivers
- Large numbers of DOM nodes increase query and geometric checks.
- Very wide forms increase the chance of ambiguous button matches in `clickText`.
- Long authentication screens, slow servers, or unexpected UI changes dominate runtime cost.
- The long `typeText` settle delay (900 ms) is intentional but adds latency to multi-step typing workflows.

### Optimization opportunities
- Cache repeated queries if the same logical element is accessed many times within one run.
- Add structured timeouts and descriptive errors for each `session.wait` call.
- Consider exposing a narrower `loginWithStoredCredentials` path for port-mode-only runs to remove unnecessary welcome navigation.
- Validate regex-based matchers before execution to avoid invalid expression costs.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely cause | Recommended check |
|---|---|---|
| Selectors match zero elements | The selector does not exist or is outside a visible area. | Verify the selector in a console on the same page version. Remember that `clickSelector` requires measured width and height greater than four pixels. |
| Wrong button is clicked by text | Multiple labels match the same regular expression. | Narrow the matcher, prefer an exact phrase, or switch to a selector-driven path. |
| Text does not appear | `insertText` delegated to the session, while `pressKey` uses CDP events separately. | Use the appropriate helper: `typeText` for bulk text, `pressKey` for discrete key simulation. |
| Port auth fails with missing token | `config.token` points to an absent file or invalid JSON. | Confirm the token seed exists and has `token` and `workspaceId`. |
| Reference sign-in hangs on password screen | The first button click did not submit successfully. | Inspect whether the page presented a different gate step or changed wording. |
| Login remains at `/welcome` | The response did not clear the welcome path within 90 seconds. | Check authentication backend logs and whether the session cookie/token was accepted. |
| Final landing page never becomes ready | Application rendering failed or selectors changed. | Reduce waiting timeout temporarily and inspect `document.readyState`, URL, and network errors. |
| Overlay outputs differ unexpectedly between ports | Different themes, origins, fonts, or renderers produce different computed styles. | Compare `theme`, `url`, and viewport settings in the `u1auth-*` payloads before blaming layout code. |

**Section sources**
- [rust/tools/parity-auth.mjs:16-56](file://rust/tools/parity-auth.mjs#L16-L56)
- [rust/tools/parity-auth.mjs:58-91](file://rust/tools/parity-auth.mjs#L58-L91)
- [rust/parity/overlays/u1auth-pair.json:5-19](file://rust/parity/overlays/u1auth-pair.json#L5-L19)

## Conclusion
`rust/tools/parity-auth.mjs` is a focused CDP interaction library for authenticated shell scenarios. Its helpers abstract low-level browser gestures behind stable operations: clicking by expression, selector, or text; pressing keys; and typing text. Its `authenticate` function standardizes how port and reference environments reach the landing application, including portable storage seeding for port-mode automation.

While it describes the same kind of workflow used by `rust/tools/overlay-auth-parity.mjs`, it is not imported by that harness; both scripts independently perform welcome authentication and produce overlay fixtures under `rust/parity/overlays`. For consumers adopting `parity-auth`, the important contract is the shape of its exports and the implicit expectation that the supplied `session` supports CDP dispatch, `goto`, waiting, storage mutation, and text insertion.

[No sources needed since this section summarizes without analyzing specific files]