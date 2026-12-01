# Email Templates & Rendering

<cite>
**Referenced Files in This Document**
- [templates.rs](file://rust/crates/server/src/email/templates.rs)
- [service.rs](file://rust/crates/server/src/email/service.rs)
- [queue.rs](file://rust/crates/server/src/email/queue.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [worker.rs](file://rust/crates/server/src/email/worker.rs)
- [config.rs](file://rust/crates/server/src/email/config.rs)
- [email_flow_e2e.py](file://rust/tools/email-flow-e2e.py)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Template Reference](#template-reference)
7. [Template Syntax, Variable Substitution, and Localization](#template-syntax-variable-substitution-and-localization)
8. [Rendering Pipeline, Delivery, and Queueing](#rendering-pipeline-delivery-and-queueing)
9. [Extending Templates and Adding Notification Types](#extending-templates-and-adding-notification-types)
10. [HTML Email Best Practices](#html-email-best-practices)
11. [Testing, Preview, and Debugging](#testing-preview-and-debugging)
12. [Relationship Between Template Versions and Workspace Configuration](#relationship-between-template-versions-and-workspace-configuration)
13. [Dependency Analysis](#dependency-analysis)
14. [Performance Considerations](#performance-considerations)
15. [Troubleshooting Guide](#troubleshooting-guide)
16. [Conclusion](#conclusion)

## Introduction
This document explains how Nudge renders and delivers email templates for both HTML and plain text recipients. The system uses fixed Rust string constants as template skeletons, applies token substitution, escapes sensitive values, formats dates and durations, and then dispatches messages through a configurable email driver with optional background delivery via Redis-backed queueing.

The template engine is intentionally simple: it does not implement a full programming language inside templates. Dynamic content is injected through named slots such as link, duration, locale, workspace_name, sender_email, and others. Conditional logic is supported indirectly by choosing between prebuilt template variants and formatting helpers rather than embedding expressions directly in the template strings.

## Project Structure
Nudge’s email subsystem lives under `rust/crates/server/src/email`. It separates concerns into configuration, template generation, message building, transport delivery, optional queueing, and worker lifecycle management.

```mermaid
graph TB
  subgraph "Email subsystem"
    Config["Config<br/>EmailSendConfig"]
    Templates["Templates<br/>Skeletons + slot renderers"]
    Service["Service<br/>Build and deliver emails"]
    Sender["Sender<br/>Retry and driver routing"]
    SMTP["SMTP<br/>TLS, EHLO, auth"]
    Queue["Queue<br/>Redis job primitives"]
    Worker["Worker<br/>Lease, poll, prune, finish"]
  end

  Caller["Application code<br/>or event handlers"]
  Upstream["Upstream SMTP server"]

  Caller --> Templates
  Templates --> Service
  Service --> Sender
  Sender --> SMTP
  Service --> Queue
  Queue --> Worker
  Worker --> Sender
  Sender --> Upstream
```

**Diagram sources**
- [service.rs:1-200](file://rust/crates/server/src/email/service.rs#L1-L200)
- [templates.rs:1-250](file://rust/crates/server/src/email/templates.rs#L1-L250)
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [smtp.rs:1-200](file://rust/crates/server/src/email/smtp.rs#L1-L200)
- [queue.rs:1-200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)

**Section sources**
- [mod.rs](file://rust/crates/server/src/email/mod.rs#L1-L11)

## Core Components
- **Configuration**: Determines whether the email driver is logger or SMTP, resolves from-name and from-address, and parses SMTP transport options such as host, port, authentication, TLS behavior, and client name.
- **Templates**: Define HTML and plain text skeletons, helper functions, and typed renderer functions that return a `RenderedEmail` containing both formats.
- **Service**: Constructs outgoing messages using configured headers and delegates to either direct delivery, spawned task delivery, or asynchronous queue enqueueing.
- **Sender**: Routes messages to the selected driver, applies exponential backoff retries, and produces stable diagnostic output for the logger driver.
- **SMTP transport**: Implements RFC-style SMTP over TCP/TLS without an external SMTP library, handling EHLO, STARTTLS/implicit TLS, data transmission, basic authentication advertisement detection, and server errors.
- **Queue**: Encodes Redis job state through Lua scripts for enqueueing, claiming, renewing, finishing, pruning, and leader leasing.
- **Worker**: Runs a long-lived polling loop, claims exclusive work leases, prunes expired jobs, processes claimed messages, and safely shuts down.

**Section sources**
- [config.rs:1-200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [config.rs:200-L409](file://rust/crates/server/src/email/config.rs#L200-L409)
- [templates.rs:1-L250](file://rust/crates/server/src/email/templates.rs#L1-L250)
- [service.rs:1-L200](file://rust/crates/server/src/email/service.rs#L1-L200)
- [sender.rs:1-L200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [smtp.rs:1-L200](file://rust/crates/server/src/email/smtp.rs#L1-L200)
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)

## Architecture Overview
The rendering architecture centers on skeleton templates paired with formatter functions. A caller chooses a notification category, prepares contextual inputs, invokes a renderer, and receives `RenderedEmail`. The service layer then wraps the rendered payload into a sendable mail message and routes it according to the configured driver and available queue infrastructure.

```mermaid
sequenceDiagram
  participant App as "Application code"
  participant Tpl as "Templates"
  participant Svc as "Service"
  participant Q as "Optional Queue"
  participant Wkr as "Queue Worker"
  participant Sen as "Sender"
  participant Smtp as "SMTP Transport"

  App->>Tpl: Call category renderer
  Tpl-->>App: RenderedEmail
  App->>Svc: send_transactional_email(to, subject, RenderedEmail)
  Svc->>Q: enqueue_transactional_email(...)
  alt Queue available
    Q-->>Wkr: Claim job
    Wkr->>Sen: Send email
  else Fallback or no queue
    Svc->>Sen: Direct delivery
  end
  Sen->>Smtp: Deliver over TCP/TLS
  Smtp-->>Sen: Success or error
  Sen-->>Q/Wkr/Svc: Result
```

**Diagram sources**
- [templates.rs:1039-L1130](file://rust/crates/server/src/email/templates.rs#L1039-L1130)
- [service.rs:85-L200](file://rust/crates/server/src/email/service.rs#L85-L200)
- [worker.rs:120-L316](file://rust/crates/server/src/email/worker.rs#L120-L316)
- [sender.rs:86-L186](file://rust/crates/server/src/email/sender.rs#L86-L186)
- [smtp.rs:1-L120](file://rust/crates/server/src/email/smtp.rs#L1-L120)

## Detailed Component Analysis

### Template Module
The template module provides:
- An HTML-safe escape helper for user-controlled values in HTML templates.
- Text-only value pass-through because plain text does not need HTML escaping.
- Formatting helpers for medium and long UTC dates and human-friendly durations.
- Absolute image URI normalization relative to a base server URL.
- Locale pair construction that injects a locale token into each template.
- Skeleton constants grouped by email category, each with HTML and text variants.
- Renderer functions that map domain inputs to concrete skeleton selection and slot replacement.

Key responsibilities:
- Keep templates readable as static string constants.
- Ensure every dynamic field goes through safe handling.
- Prefer explicit variant selection rather than runtime branching inside one large template.
- Use shared formatting for consistent appearance across categories.

Complexity notes:
- Token replacement scans the entire template once per skeleton and replaces all occurrences; this is linear in template size and very fast for short transactional emails.
- Date and duration formatting are constant-time helpers applied before substitution.
- Image URI normalization performs a small fixed set of string comparisons.

Error handling:
- Templates themselves do not raise application-level errors for missing fields; instead, they substitute empty or default values when an optional input is absent. This is appropriate because callers are responsible for preparing valid context.

```mermaid
classDiagram
  class RenderedEmail {
    +string html
    +string text
  }

  class TemplateModule {
    +escape_react(value)
    +capitalize(value)
    +image_absolute_uri(image_url, base_url)
    +format_medium_date_utc(value)
    +format_medium_long_utc(value)
    +format_long_date_utc(value)
    +format_duration_long(milliseconds)
    +send_email_verification_link_email(link, locale, is_email_update)
    +password_reset_link_email(duration, has_password, link, locale)
    +send_invite_link_email(link, workspace_name, workspace_logo, sender_email, sender_first_name, server_url, locale)
    +password_update_notify_email(user_name, email, link, locale, changed_at)
    +two_factor_*_email(...)
  }

  TemplateModule --> RenderedEmail : "returns"
```

**Diagram sources**
- [templates.rs:1-L250](file://rust/crates/server/src/email/templates.rs#L1-L250)
- [templates.rs:1039-L1420](file://rust/crates/server/src/email/templates.rs#L1039-L1420)

**Section sources**
- [templates.rs:1-L200](file://rust/crates/server/src/email/templates.rs#L1-L200)

### Service Layer
The service layer exposes several delivery strategies:
- Synchronous delivery.
- Direct spawning of a background Tokio task when a queue backend is unavailable or queue enqueue fails.
- Asynchronous Redis queue enqueueing with logging and automatic fallback.
- Message header resolution including explicit `from` override support.

It also stores a process-scoped email configuration after initialization and records the active driver and sender address at startup.

```mermaid
flowchart TD
  Start(["Call renderer"]) --> Build["Build SendMailOptions"]
  Build --> Driver{"Driver ready?"}
  Driver -->|No| FailConfig["Return config-related send error"]
  Driver -->|Yes| Strategy{"Delivery strategy"}
  Strategy --> Direct["Direct or queued spawn"]
  Strategy --> Enqueue["Enqueue Redis job"]
  Enqueue --> QueueOK{"Enqueue successful?"}
  QueueOK -->|Yes| ReturnTrue["Return enqueued true"]
  QueueOK -->|No| Fallback["Fallback to direct async delivery"]
  Direct --> Finish(["Deliver or report failure"])
  Fallback --> Finish
  FailConfig --> End(["Result returned"])
  Finish --> End
```

**Diagram sources**
- [service.rs:60-L200](file://rust/crates/server/src/email/service.rs#L60-L200)

**Section sources**
- [service.rs:1-L200](file://rust/crates/server/src/email/service.rs#L1-L200)

### Queue and Worker
The queue implementation is designed for durability and correctness under concurrent workers:
- Jobs use a prefixed key space and are kept as Redis hashes.
- Due times are stored in sorted sets for scheduling.
- Claims include expiration timestamps to avoid stale ownership.
- Workers acquire leadership and renew leases periodically.
- Jobs transition through states: pending, attempting, completed, and failed.
- Retention is time- and count-based for both success and failure histories.

The worker polls scheduled jobs, attempts delivery, updates results, and prunes old entries.

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Attempting : "claim_with_connection"
  Attempting --> Completed : "finish_job completed"
  Attempting --> Failed : "finish_job failed"
  Completed --> Archived : "retention prune"
  Failed --> Archived : "retention prune"
```

**Diagram sources**
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [worker.rs:120-L316](file://rust/crates/server/src/email/worker.rs#L120-L316)

**Section sources**
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)

### Sender and SMTP Transport
The sender abstracts away whether a message goes to a logger driver or SMTP transport. It supports four total attempts using exponential backoff with jitter.

The SMTP transport:
- Establishes TCP connections and optionally upgrades to TLS or uses implicit TLS on standard secure ports.
- Performs EHLO negotiation and inspects advertised capabilities.
- Reads multi-line SMTP responses safely and maps them to protocol errors.
- Encodes DATA payloads and handles server replies.
- Returns structured errors for I/O, protocol, TLS, and unsupported authentication conditions.

```mermaid
sequenceDiagram
  participant Sen as "Sender"
  participant Smtp as "SMTP"
  participant Net as "TCP/TLS"
  participant Srv as "SMTP Server"

  Sen->>Smtp: send(config, message)
  Smtp->>Net: Connect
  Net->>Srv: EHLO / HELLO
  Srv-->>Smtp: Capabilities
  Smtp->>Net: Optional TLS handshake
  Smtp->>Srv: MAIL FROM / RCPT TO / DATA
  Smtp-->>Sen: Ok or SmtpError
```

**Diagram sources**
- [sender.rs:86-L186](file://rust/crates/server/src/email/sender.rs#L86-L186)
- [smtp.rs:1-L120](file://rust/crates/server/src/email/smtp.rs#L1-L120)

**Section sources**
- [sender.rs:1-L200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [smtp.rs:1-L200](file://rust/crates/server/src/email/smtp.rs#L1-L200)

### Configuration
Configuration supports two drivers:
- Logger driver for development and testing.
- SMTP driver for production delivery.

Environment variables drive host, port, authentication, TLS behavior, sender names, and addresses. Defaults are supplied so applications can start with sensible non-production settings while logging messages instead of sending real emails.

**Section sources**
- [config.rs:1-L200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [config.rs:200-L409](file://rust/crates/server/src/email/config.rs#L200-L409)

## Template Reference
The following built-in template categories are defined in the template module. Each category includes HTML and plain text variants and is selected or composed by renderer functions.

| Category | Purpose | Primary Variables | Notes |
|---|---|---:|---|
| Email verification | Confirms new user registrations or email changes | link, locale | Chooses between initial verification and update flow based on flag |
| Password reset | Invites users to reset passwords | link, duration, locale, has_password | Selects reset or set-password variant depending on password presence |
| Workspace invite | Invites users to join a workspace | link, workspace_name, workspace_logo_url, sender_email, sender_name, locale | Chooses layout based on presence of logo and workspace name |
| Password change notification | Alerts a user when their password was updated | link, email, changed_at_display, user_name, locale | Uses medium date formatting |
| Two-factor backup code used | Notifies when backup codes were consumed | remaining_backup_code_count, workspace_display_name, locale | Security alert for credential recovery mechanisms |
| Two-factor backup codes regenerated | Notifies when backup codes were regenerated | workspace_display_name, locale | Security alert requiring review |
| Two-factor recovery code issued | Notifies when a recovery code was created | expires_at_display, actor_name, workspace_display_name, locale | Includes expiration display |
| Two-factor removed | Notifies when two-factor authentication was disabled | workspace_display_name, locale | Important security warning |
| Administrative warnings | Signals suspicious or suspended account activity | administrative and workspace-specific fields | Used for operator alerts |
| Billing notifications | Notifies renewal, conversion, or termination events | billing-specific variables | Admin-facing operations |

The template file contains additional administrative and operational alerts beyond these examples, following the same HTML/plain-text dual-skeleton pattern.

**Section sources**
- [templates.rs:133-L430](file://rust/crates/server/src/email/templates.rs#L133-L430)
- [templates.rs:431-L1038](file://rust/crates/server/src/email/templates.rs#L431-L1038)
- [templates.rs:1039-L1420](file://rust/crates/server/src/email/templates.rs#L1039-L1420)

## Template Syntax, Variable Substitution, and Localization

### Template syntax
Templates are HTML tables for rich clients and compact plain text for accessibility. There is no conditional expression syntax inside a template string. Instead:
- Renderer functions choose one of several prebuilt skeletons.
- Helper functions format values consistently before insertion.
- Slot tokens look like `{{name}}` and are replaced by a simple linear scanner.

Example token patterns present in templates include:
- Links: `{{link}}`
- Locale: `{{locale}}`
- Duration labels: `{{duration}}`
- Workspace identity: `{{workspace_name}}`, `{{workspace_logo_url}}`
- Sender identity: `{{sender_email}}`, `{{sender_name}}`
- User identity: `{{user_name}}`, `{{email}}`
- Display dates: `{{changed_at_display}}`, `{{expires_at_display}}`
- Counts: `{{remaining_backup_code_count}}`

### Escaping rules
- HTML templates escape special characters: ampersand, less-than, greater-than, double quotes, and single quotes.
- Plain text templates receive unescaped values because HTML entities would otherwise be visible to the recipient.

This design keeps HTML-safe rendering explicit in the HTML path while allowing links and plain messages to remain clean in the text path.

### Localization
Every HTML skeleton declares locale via the `lang` attribute and inserts a locale token. Plaintext templates receive a plain locale value. The current localization surface is therefore primarily about label translation or body language; the repository templates shown here remain English-oriented but accept a locale parameter for future extension.

There is no runtime branching such as if-then logic inside a template. Conditional visibility is expressed by switching to a different skeleton or by omitting fields where optional context is unavailable.

### Data injection model
Data injection follows a straightforward pipeline:
1. Prepare raw domain values.
2. Format complex values such as dates and durations.
3. Escape values intended for HTML output.
4. Combine base locale substitutions with payload-specific substitutions.
5. Replace placeholders in separate HTML and text skeletons.
6. Return both variants as a single result object.

```mermaid
flowchart TD
  Inputs["Domain inputs"] --> Format["Format dates, durations, labels"]
  Format --> Escape["Escape HTML values"]
  Escape --> Merge["Merge locale + payload slots"]
  Merge --> Html["Replace HTML skeleton"]
  Merge --> Text["Replace text skeleton"]
  Html --> Output["RenderedEmail"]
  Text --> Output
```

**Diagram sources**
- [templates.rs:1-L130](file://rust/crates/server/src/email/templates.rs#L1-L130)
- [templates.rs:1039-L1130](file://rust/crates/server/src/email/templates.rs#L1039-L1130)

**Section sources**
- [templates.rs:1-L130](file://rust/crates/server/src/email/templates.rs#L1-L130)
- [templates.rs:1039-L1130](file://rust/crates/server/src/email/templates.rs#L1039-L1130)

## Rendering Pipeline, Delivery, and Queueing

### Rendering call chain
Application code or an event handler should obtain the required domain data, call the appropriate template function, and pass the resulting `RenderedEmail` to the service. For example:
- Verification flows select the right skeleton based on whether it is an email update or initial registration.
- Password flows select reset versus set-password skeletons based on whether the workspace already has password login enabled.
- Invitation flows choose among logo/name/full/no-layout variants based on available workspace branding.

### Delivery choices
The service supports three delivery modes:
1. **Direct synchronous delivery**: Blocks briefly until the sender finishes retrying or failing.
2. **Spawned asynchronous delivery**: Starts a detached task when called outside a Tokio runtime or as a fallback.
3. **Redis-backed queue delivery**: Adds a persistent job processed by a long-lived worker.

When queue enqueue fails, the service falls back to direct asynchronous delivery and logs the issue.

```mermaid
sequenceDiagram
  participant Caller as "Caller"
  participant Tpl as "Template renderer"
  participant Svc as "Service"
  participant Wkr as "Worker (optional)"
  participant Sen as "Sender"

  Caller->>Tpl: Build RenderedEmail
  Caller->>Svc: send_transactional_email(...)
  alt Queue installed
    Svc->>Svc: Try enqueue_transactional_email
    Svc-->>Caller: Enqueue result
    Wkr->>Sen: Process later
  else No queue or enqueue failed
    Svc->>Svc: spawn_task deliver
    Svc-->>Caller: Spun task handled failures internally
  end
```

**Diagram sources**
- [service.rs:85-L200](file://rust/crates/server/src/email/service.rs#L85-L200)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [sender.rs:86-L186](file://rust/crates/server/src/email/sender.rs#L86-L186)

**Section sources**
- [service.rs:1-L200](file://rust/crates/server/src/email/service.rs#L1-L200)

## Extending Templates and Adding Notification Types

### Adding a new notification category
To add a new type of notification:
1. Add HTML and plain text skeleton constants under the appropriate category.
2. Create a renderer function that selects the correct skeleton and defines its substitution slots.
3. Escape all user-controlled values before putting them into HTML.
4. Pass unescaped values for the plain text skeleton.
5. Call a new service delivery method or reuse `send_transactional_email` with the newly produced `RenderedEmail`.
6. If the notification is important, prefer enqueue-based delivery so transient SMTP failures do not lose messages.
7. Add tests covering both HTML and text variants, plus cases for missing optional fields and locale injection.

### Adding custom fields
Custom fields should be added consistently:
- Choose a meaningful variable name such as `{{custom_field}}`.
- Add it to the HTML slots after calling `escape_react`.
- Add it to the text slots without HTML escaping.
- Provide defaults for optional fields where the template is shared across multiple contexts.
- Update any preview or debug helpers so the placeholder remains visible or shows the expected test value.

### Best practices for extensibility
- Keep templates narrow and focused per category.
- Avoid deeply nested dynamic blocks; split complex layouts into multiple skeleton variants if needed.
- Centralize shared formatting in helper functions rather than duplicating date formatting logic.
- Preserve the existing convention of always providing `{{locale}}`.
- Make sure plain text alternatives remain readable without relying on HTML semantics.

**Section sources**
- [templates.rs:1039-L1420](file://rust/crates/server/src/email/templates.rs#L1039-L1420)

## HTML Email Best Practices

### Responsive design considerations
- Use table-based layouts with constrained max widths for wide compatibility.
- Apply inline styles because many clients ignore stylesheet blocks.
- Avoid JavaScript, CSS animations, or modern layout features that older clients cannot execute.
- Keep primary calls-to-action clickable throughout the message and provide link fallbacks in plain text.
- Use readable font stacks such as sans-serif with explicit fallbacks.
- Prefer relative spacing and explicit line height for better mobile rendering.

### Client compatibility
- The templates use traditional table presentation structures suited for desktop and mobile clients.
- Anchor tags carry explicit visual styling and attributes suitable for Microsoft Outlook clients.
- Relative image URIs are normalized to absolute URLs pointing at the hosted files endpoint.
- HTML escaping prevents malformed markup when user-controlled content contains HTML-sensitive characters.

### Security
- Never trust raw user input in HTML templates; always run it through the HTML escape helper.
- Verify links generated outside templates before inserting them into messages.
- Avoid exposing internal URLs, tokens in unintended locations, or sensitive personal data.
- Treat email content as potentially visible to unauthorized recipients if interception occurs.

[No sources needed since this section provides general guidance derived from observed template patterns]

## Testing, Preview, and Debugging

### Supported testing approaches
- **Logger driver**: Set the email driver to logger output during development so message details appear in application logs instead of being sent remotely.
- **SMTP sink testing**: Unit and integration tests construct sendable messages and assert their textual or structural properties. Tests can use temporary TCP listeners or fake SMTP servers.
- **End-to-end flow testing**: The repository includes an end-to-end tool that exercises email flows, useful for validating the complete pipeline from triggering an action to observing delivery metadata or captured SMTP sessions.

### Previewing templates
Because templates are static skeletons, the simplest preview approach is:
1. Call the relevant renderer function with realistic sample data.
2. Capture the resulting HTML and text strings.
3. Inspect them in an HTML viewer and validate link behavior and localized labels.
4. Confirm that the plain text alternative remains readable and contains required actions.

### Debugging common issues
- **Blank or unescaped values**: Check that all HTML-slot values go through the HTML escape helper.
- **Broken images**: Confirm workspace logos are converted to absolute file URLs using the server base URL.
- **Missing locale tag**: Ensure the locale pair is merged for every HTML skeleton.
- **Wrong skeleton variant**: Verify branch conditions in the renderer match your intended workflow.
- **Delivery failures**: Distinguish between configuration errors, SMTP protocol errors, network timeouts, and queue-related failures.
- **Queue visibility problems**: Confirm that a Redis-backed queue worker is installed and able to claim leases.

**Section sources**
- [sender.rs:86-L186](file://rust/crates/server/src/email/sender.rs#L86-L186)
- [smtp.rs:1-L120](file://rust/crates/server/src/email/smtp.rs#L1-L120)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [email_flow_e2e.py](file://rust/tools/email-flow-e2e.py)

## Relationship Between Template Versions and Workspace Configuration
Within the referenced code, templates are not versioned per workspace at the code level. They are static constants in the template module, and workspace-related identity information is provided at render time as contextual variables such as workspace name, logo URL, and sender details. This means:
- All workspaces share the same default template variants shipped by the application.
- Branding differences appear as injected values, not separate template versions.
- Customization occurs by supplying different workspace context or replacing templates at a higher layer if necessary.

If Nudge adds workspace-specific template versions in the future, the current rendering interface expects only a `RenderedEmail` containing HTML and text, so workspace configuration could select the desired template bundle before invoking a renderer.

**Section sources**
- [templates.rs:1-L250](file://rust/crates/server/src/email/templates.rs#L1-L250)

## Dependency Analysis
```mermaid
graph LR
  Templates["Templates"] --> Service["Service"]
  Service --> Sender["Sender"]
  Service --> Queue["Queue"]
  Sender --> SMTP["SMTP"]
  Queue --> Worker["Worker"]
  Worker --> Sender
  Config["Config"] --> Service
  Config --> Worker
```

**Diagram sources**
- [templates.rs:1-L250](file://rust/crates/server/src/email/templates.rs#L1-L250)
- [service.rs:1-L200](file://rust/crates/server/src/email/service.rs#L1-L200)
- [sender.rs:1-L200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [smtp.rs:1-L200](file://rust/crates/server/src/email/smtp.rs#L1-L200)
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [config.rs:1-L200](file://rust/crates/server/src/email/config.rs#L1-L200)

**Section sources**
- [service.rs:1-L200](file://rust/crates/server/src/email/service.rs#L1-L200)

## Performance Considerations
- Template rendering is lightweight string processing and scales well with message size.
- HTML escaping is performed once per user-controlled HTML value.
- Image URI normalization avoids remote lookups and relies on local string checks.
- SMTP retry backs off exponentially with jitter to reduce thundering herds.
- The queue worker processes a single job at a time by default to maintain ordering and reduce contention.
- Lease-based work stealing ensures one worker owns a task for a limited period, avoiding duplicate delivery after restarts.
- Redis-based retention limits memory growth for completed and failed delivery history.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely cause | Recommended action |
|---|---|---|
| Emails log to stdout or logs instead of being sent | Logger driver configured | Switch to SMTP driver or configure SMTP host and port |
| Missing SMTP host/port error | SMTP driver requires transport options | Configure `EMAIL_SMTP_HOST` and `EMAIL_SMTP_PORT`, or remove TLS overrides only when testing locally |
| Template appears garbled in HTML clients | Unescaped user content | Run user data through the HTML escape helper |
| Plain text shows HTML entities | Wrong escaping path | Use plain text values without HTML escaping |
| Workspace logo does not load | Relative or incomplete image path | Ensure the logo URL is passed correctly so it becomes an absolute file URL |
| Email never arrives | Redis queue worker not running | Install the worker and verify Redis connectivity |
| Job stuck or repeated | Worker lease lost or connection failure | Check queue connection, lease renewal, and worker logs |
| SMTP connection fails | TLS misconfiguration, authentication problem, or unreachable server | Validate host, port, TLS mode, credentials, and server response logs |

**Section sources**
- [config.rs:1-L200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [sender.rs:1-L200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [smtp.rs:1-L200](file://rust/crates/server/src/email/smtp.rs#L1-L200)
- [worker.rs:1-L200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [queue.rs:1-L200](file://rust/crates/server/src/email/queue.rs#L1-L200)

## Conclusion
Nudge’s email system favors simplicity, safety, and clarity. Templates are static HTML and plain text skeletons populated by renderer functions that control which variation is used and how values are escaped or formatted. The service layer provides flexible delivery options, while the optional Redis queue improves resilience against transient failures. New notification types can be added by extending the template constants and renderer functions, keeping HTML security and plain-text readability in view.