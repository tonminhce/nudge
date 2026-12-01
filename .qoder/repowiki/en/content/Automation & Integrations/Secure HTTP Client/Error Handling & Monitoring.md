# Error Handling & Monitoring

<cite>
**Referenced Files in This Document**   
- [mod.rs](file://rust/crates/server/src/secure_http/mod.rs)
- [client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [error.rs](file://rust/crates/server/src/secure_http/error.rs)
- [policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
- [ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Error Type Hierarchy](#error-type-hierarchy)
4. [Request Execution Flow and Outcomes](#request-execution-flow-and-outcomes)
5. [DNS Resolution, Policy Enforcement, and Blocked Requests](#dns-resolution-policy-enforcement-and-blocked-requests)
6. [Monitoring, Logging, and Security Signals](#monitoring-logging-and-security-signals)
7. [Retries, Circuit Breakers, and Resilience Patterns](#retries-circuit-breakers-and-resilience-patterns)
8. [Integration with Application Monitoring](#integration-with-application-monitoring)
9. [Custom Error Handlers and Usage Examples](#custom-error-handlers-and-usage-examples)
10. [Performance Impact and Secure Logging Best Practices](#performance-impact-and-secure-logging-best-practices)
11. [Conclusion](#conclusion)

## Introduction
This document explains error handling and monitoring for the secure outbound HTTP client implemented inside `server`. It focuses on how requests are validated, how errors are categorized, how blocked or failed endpoints are represented, and how the system emits structured signals suitable for logging, metrics, tracing, and security alerting.

The implementation is a wrapper around the `reqwest` HTTP client that adds:
- Protocol validation (only HTTP and HTTPS).
- DNS resolution guarded by an IP-range policy.
- Redirect control constrained by a maximum redirect count.
- Structured request context, outcome classification, and tracing logs.
- A shared, configurable client with DNS caching and pluggable DNS lookup.

The codebase does not contain built-in retry logic, per-endpoint circuit breaker state, TLS-specific custom error types, or direct metric exporters. Instead, it provides durable foundation types—error classifications, outcome details, redacted URL helpers, and stable log attributes—that application code can consume to implement retries, circuits, observability, and compliance logging safely.

## Project Structure
The secure HTTP functionality lives under `rust/crates/server/src/secure_http` and exposes four primary modules through its module declaration:

```mermaid
graph TB
    secure_mod["secure_http/mod.rs"]
    client_mod["secure_http/client.rs"]
    error_mod["secure_http/error.rs"]
    policy_mod["secure_http/policy.rs"]
    resolver_mod["secure_http/resolver.rs"]
    ip_range_mod["secure_http/ip_range.rs"]

    secure_mod --> client_mod
    secure_mod --> error_mod
    secure_mod --> policy_mod
    secure_mod --> resolver_mod
    secure_mod --> ip_range_mod

    client_mod --> error_mod
    client_mod --> policy_mod
    client_mod --> resolver_mod
    resolver_mod --> ip_range_mod
    resolver_mod --> error_mod
    policy_mod --> ip_range_mod
    client_mod --> ip_range_mod
```

**Diagram sources**  
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)
- [client.rs:1-30](file://rust/crates/server/src/secure_http/client.rs#L1-L30)
- [resolver.rs:1-24](file://rust/crates/server/src/secure_http/resolver.rs#L1-L24)
- [error.rs:1-20](file://rust/crates/server/src/secure_http/error.rs#L1-L20)
- [policy.rs:1-10](file://rust/crates/server/src/secure_http/policy.rs#L1-L10)

Key responsibilities:

| Module | Responsibility |
| --- | --- |
| `client.rs` | Shared client builder, protocol assertion, request construction, execution pipeline, tracing, and redirection behavior. |
| `error.rs` | `SecureHttpError`, structured outcome labels, context, message redaction, and classification of transport vs blocked vs parsing failures. |
| `policy.rs` | Internal host allowlist, enforcement mode, normalized host matching, and environment-backed configuration. |
| `resolver.rs` | Guarded DNS resolution, address validation, TTL-based cache with capacity limits, and integration with `reqwest`'s resolver trait. |
| `ip_range.rs` | Private, link-local, and blocked IPv4/IPv6 classification, canonical normalization, and literal IP parsing. |
| `mod.rs` | Module exports for the secure HTTP subsystem. |

**Section sources**  
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)
- [client.rs:1-120](file://rust/crates/server/src/secure_http/client.rs#L1-L120)
- [error.rs:1-100](file://rust/crates/server/src/secure_http/error.rs#L1-L100)
- [policy.rs:1-90](file://rust/crates/server/src/secure_http/policy.rs#L1-L90)
- [resolver.rs:1-70](file://rust/crates/server/src/secure_http/resolver.rs#L1-L70)
- [ip_range.rs:1-60](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L60)

## Error Type Hierarchy
`SecureHttpError` is the primary error type representing failure from the secure HTTP subsystem. It distinguishes between policy decisions, transport-layer problems, payload limits, malformed input, and DNS lookup issues.

### Core Error Variants
| Variant | Meaning | Outcome Classification | Typical Caller |
| --- | --- | --- | --- |
| `Blocked(String)` | Explicit policy decision to reject a request or connection. | `OutboundRequestOutcome::Blocked` | Resolver, protocol check, policy helper. |
| `InvalidUrl(String)` | The caller-supplied URL cannot be parsed. | `OutboundRequestOutcome::OtherError` | Client `request()`. |
| `Lookup(String)` | DNS lookup did not produce addresses or returned an I/O error. | `OutboundRequestOutcome::NetworkError` | `GuardedResolver`. |
| `InvalidHeader(String)` | A provided header could not be used. | `OutboundRequestOutcome::OtherError` | Higher-level request builders. |
| `MaxRedirects` | Request followed too many redirects after internal cap. | `OutboundRequestOutcome::OtherError` | Redirect handler. |
| `PayloadTooLarge { limit, declared }` | Response body exceeds configured payload size. | `OutboundRequestOutcome::NetworkError` | Response processing. |
| `Transport(reqwest::Error)` | Underlying network, timeout, HTTP status, SSL/TLS failure, or proxy failure. | Mapped from `reqwest::Error` properties | Transport layer. |

### Outcome Mapping
`SecureHttpError::outcome()` maps into `OutboundRequestOutcome`:

```mermaid
flowchart TD
    Start(["SecureHttpError"]) --> Kind{"Error kind"}
    Kind -->|"Blocked"| BlockedOut["OutboundRequestOutcome::Blocked"]
    Kind -->|"Transport"| TransportKind["Transport reqwest::Error"]
    TransportKind --> IsStatus{"Is HTTP status?"}
    IsStatus -->|Yes| HttpErrorOut["OutboundRequestOutcome::HttpError"]
    IsStatus -->|No| IsTimeout{"Is timeout?"}
    IsTimeout -->|Yes| TimeoutOut["OutboundRequestOutcome::Timeout"]
    IsTimeout -->|No| IsConnectOrRequest{"Connect or request error?"}
    IsConnectOrRequest -->|Yes| NetworkErrorOut["OutboundRequestOutcome::NetworkError"]
    IsConnectOrRequest -->|No| OtherErrorOut["OutboundRequestOutcome::OtherError"]
    Kind -->|"InvalidUrl" | OtherErrorOut
    Kind -->|"Lookup" | NetworkErrorOut
    Kind -->|"PayloadTooLarge" | NetworkErrorOut
    Kind -->|"InvalidHeader" | OtherErrorOut
    Kind -->|"MaxRedirects" | OtherErrorOut
```

**Diagram sources**  
- [error.rs:110-180](file://rust/crates/server/src/secure_http/error.rs#L110-L180)

The outcome classification is intentionally coarse but semantically useful:
- **Blocked**: Intentional security denial.
- **HTTP status**: Remote returned a non-successful HTTP response.
- **Timeout / Network error**: Likely transient or infrastructure-related.
- **Other error**: Configuration, policy-cap, or metadata issue.

Note: TLS failures raised by `reqwest` do not receive a dedicated enum variant here; they surface as `Transport`. Their transient nature should be inferred from whether the underlying error is classified as a timeout, connect, request, or status error. Application code may add additional heuristics if more granular TLS signaling is required.

**Section sources**  
- [error.rs:80-180](file://rust/crates/server/src/secure_http/error.rs#L80-L180)
- [error.rs:234-290](file://rust/crates/server/src/secure_http/error.rs#L234-L290)

## Request Execution Flow and Outcomes
The secure client builds a guarded HTTP request, validates it once before dispatch, executes it with a configured request and connect timeout, and records structured telemetry when a rich `OutboundRequestContext` is present.

```mermaid
sequenceDiagram
    participant App as "Application Code"
    participant Client as "SecureHttpClient"
    participant Guard as "Policy / Resolver"
    participant HTTP as "reqwest Client"

    App->>Client: request(method, url)
    Client->>Client: parse url and assert allowed protocol
    Client-->>App: GuardedRequest

    App->>Client: execute(request, optional context)
    Client->>Client: build request attributes
    alt Context provided
        Client->>Client: tracing info: outbound request attributes
    end
    Client->>Client: start elapsed timer
    Client->>Guard: preflight(url)
    Guard-->>Client: pass or fail policy check
    Client->>HTTP: execute(request)
    HTTP-->>Client: Response or SecureHttpError
    alt Context provided
        Client->>Client: classify outcome and compute duration
        alt Outcome == Blocked
            Client->>Client: tracing warn: outbound outcome
        else Success or other error
            Client->>Client: tracing info: outbound outcome
        end
    end
    Client-->>App: Response or SecureHttpError
```

**Diagram sources**  
- [client.rs:140-210](file://rust/crates/server/src/secure_http/client.rs#L140-L210)
- [client.rs:210-250](file://rust/crates/server/src/secure_http/client.rs#L210-L250)

Important execution characteristics:
- The client allows building any `reqwest` method via `get`, `post`, `put`, `patch`, and `delete`.
- Each high-level method returns a `GuardedRequest`, which defers final URL and protocol checks until execution or submission.
- Successful `2xx` responses are treated as `Success`; all other HTTP statuses map to `HttpError`.
- Transient-looking failures include timeouts and lower-level network or request errors.
- Blocked outcomes use warning-level logs; successful or non-blocked failures use information-level logs.

**Section sources**  
- [client.rs:120-250](file://rust/crates/server/src/secure_http/client.rs#L120-L250)

## DNS Resolution, Policy Enforcement, and Blocked Requests
DNS and destination validation are central to preventing SSRF-style exposure to internal services. Validation occurs at multiple layers:

1. **Protocol check**: Only HTTP and HTTPS are permitted by default through explicit protocol assertions.
2. **Literal IP detection**: If the host is already an IP, no DNS query is performed; the address is validated directly.
3. **Cached lookup**: If enabled, previously resolved addresses are reused within the TTL.
4. **System DNS lookup**: Performed only when necessary.
5. **Full answer validation**: Every resolved address is checked against policy before allowing the connection.
6. **Allowlist exception**: Allowed internal hosts permit private addresses except link-local ranges such as cloud metadata addresses.

```mermaid
flowchart TD
    Start(["resolve_validated(host)"]) --> Literal{"Is host literal IP?"}
    Literal -->|Yes| LiteralCheck["Validate against policy"]
    LiteralCheck --> LiteralPass{"Allowed?"}
    LiteralPass -->|No| BlockedErr["Return SecureHttpError::Blocked"]
    LiteralPass -->|Yes| ReturnOne["Return single address"]
    Literal -->|No| CacheGet["Read DNS cache"]
    CacheGet --> CacheHit{"Cache hit and valid?"}
    CacheHit -->|Yes| CacheValidate["Validate cached addresses"]
    CacheValidate --> CachePass{"All allowed?"}
    CachePass -->|No| BlockedErr
    CachePass -->|Yes| ReturnCached["Return cached addresses"]
    CacheHit -->|No| DnsQuery["Perform system DNS lookup"]
    DnsQuery --> Empty{"Any addresses?"}
    Empty -->|No| LookupErr["Return Lookup error"]
    Empty -->|Yes| ValidateAll["Validate every returned address"]
    ValidateAll --> AllPass{"All allowed?"}
    AllPass -->|No| BlockedErr
    AllPass -->|Yes| InsertCache["Insert addresses into cache"]
    InsertCache --> ReturnResolved["Return validated addresses"]
```

**Diagram sources**  
- [resolver.rs:120-210](file://rust/crates/server/src/secure_http/resolver.rs#L120-L210)
- [ip_range.rs:210-280](file://rust/crates/server/src/secure_http/ip_range.rs#L210-L280)
- [policy.rs:60-120](file://rust/crates/server/src/secure_http/policy.rs#L60-L120)

### Policy Behavior
- **Public-hosts-only mode**: Blocks internal/private destinations by default and always blocks link-local addresses even for explicitly allowed internal hostnames.
- **Allowlisted hosts**: Allow specific private hosts while still rejecting link-local ranges such as cloud provider metadata endpoints.
- **Unenforced policy**: Used internally only when explicitly configured to allow all, typically in development scenarios.
- **Environment configuration**: Safe mode is controlled by `OUTBOUND_HTTP_SAFE_MODE_ENABLED`; allowed internal hosts are loaded from `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS`.

```mermaid
classDiagram
    class GuardPolicy {
        +new(entries)
        +public_hosts_only()
        +allow_all()
        +from_env()
        +is_enforced() bool
        +is_allowed_internal_host(host) bool
        +check_address(host, address) AddressCheck
        +is_blocked_hostname(host) bool
        +is_blocked_address(host, address) bool
    }

    class AddressCheck {
        <<enumeration>>
        Allowed
        Blocked
        Unvalidatable
    }

    class CidrV4 {
        +network u32
        +prefix u8
    }

    class CidrV6 {
        +network u128
        +prefix u8
    }

    GuardPolicy --> AddressCheck : "returns"
    AddressCheck <|-- IpRangeModule : "defined in ip_range.rs"
    IpRangeModule : Private/link-local ranges
```

**Diagram sources**  
- [policy.rs:30-120](file://rust/crates/server/src/secure_http/policy.rs#L30-L120)
- [ip_range.rs:1-60](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L60)
- [ip_range.rs:210-300](file://rust/crates/server/src/secure_http/ip_range.rs#L210-L300)

### Structured Failure Messages
The error module defines consistent messages for blocked connections and protocols. These messages also help distinguish policy violations from general network errors.

| Message Producer | Example Purpose |
| --- | --- |
| `blocked_request_message(address)` | When the original URL refers directly to an internal IP. |
| `blocked_connection_message(address)` | When DNS resolves to an internal or link-local address. |
| `unvalidatable_address_message(address)` | When an address cannot be parsed or validated. |
| `blocked_protocol_message(protocol)` | When a non-HTTP scheme such as `file:` is attempted. |

These messages feed into `find_blocked_message`, which scans the outer error and its source chain so that wrapped `reqwest` errors containing blocking language are normalized into `SecureHttpError::Blocked`.

**Section sources**  
- [resolver.rs:120-210](file://rust/crates/server/src/secure_http/resolver.rs#L120-L210)
- [ip_range.rs:210-300](file://rust/crates/server/src/secure_http/ip_range.rs#L210-L300)
- [policy.rs:60-150](file://rust/crates/server/src/secure_http/policy.rs#L60-L150)
- [error.rs:1-40](file://rust/crates/server/src/secure_http/error.rs#L1-L40)
- [error.rs:290-339](file://rust/crates/server/src/secure_http/error.rs#L290-L339)

## Monitoring, Logging, and Security Signals
The secure client uses the `tracing` ecosystem rather than exporting metrics or audit records itself. Application code should subscribe to these events and forward them to centralized logging, metrics, security alerting, and audit storage systems.

### Logging Signals
| Signal Level | Event Name | When Emitted | What It Indicates |
| --- | --- | --- | --- |
| `INFO` | Outbound HTTP request | Before dispatch, when context is supplied. | Intent to send an outbound call. |
| `INFO` | Outbound HTTP outcome | After success or non-blocked failure. | Normal completion or operational error. |
| `WARN` | Outbound HTTP outcome | When outcome is `Blocked`. | Security policy prevented access. |

Attributes include:
- Request method.
- Hostname.
- Path.
- Source identifier.
- Workspace and user identifiers when available.
- Workflow run and step identifiers when available.
- Final outcome.
- HTTP status when available.
- Elapsed duration in milliseconds.
- Reason for blocked outcomes.

URL redaction is provided by `redact_outbound_request_url`, which preserves origin and path for HTTP/HTTPS while dropping sensitive query strings and fragments. Non-HTTP schemes are displayed more conservatively.

### Recommended Application Integration
- **Structured logs**: Add fields like `source`, `workspace_id`, `http_method`, `host`, `path`, `status`, `outcome`, `duration_ms`, and `reason`.
- **Security alerts**: Watch for repeated blocked requests from unusual sources or targets.
- **Audit trails**: Persist the complete request and outcome record when required by compliance policies. Avoid writing secrets, tokens, or sensitive payloads; prefer endpoint category, host, path pattern, and failure reason.
- **Metrics**: Count outcomes by bucket (`success`, `http-error`, `timeout`, `network-error`, `blocked`) and expose latency distributions.
- **Circuit breaker state**: Record long-term health per hostname or target instead of emitting this data from the HTTP client itself.

### Important Boundary
Monitoring belongs above the secure client in the application stack. The client:
- Classifies errors consistently.
- Redacts URLs.
- Emits trace spans and log lines with enough semantic context.
- Returns structured `SecureHttpError` values.

It does not:
- Write audit database rows.
- Emit counters for Prometheus, StatsD, OpenTelemetry, or similar backends.
- Maintain per-endpoint failure-state or exponential-backoff state.

**Section sources**  
- [client.rs:160-220](file://rust/crates/server/src/secure_http/client.rs#L160-L220)
- [error.rs:240-290](file://rust/crates/server/src/secure_http/error.rs#L240-L290)

## Retries, Circuit Breakers, and Resilience Patterns
The secure client has no internal retry mechanism or circuit breaker. Its configuration focuses on timeouts, redirect caps, payload limits, DNS TTL, and connection pooling.

### Built-in Timeout and Redirect Limits
| Configuration | Default Value | Behavior |
| --- | ---: | --- |
| `OUTBOUND_HTTP_TIMEOUT_MS` | `60_000` ms | Maximum request lifetime. |
| Connect timeout | `10` seconds | Connection establishment deadline. |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Up to `5` | Reduced to internal maximum when safe mode is enforced. |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | `50 MiB` | Response payload upper bound. |
| DNS cache TTL | `5000` ms | Cached answers expire after this time. |
| DNS cache capacity | `4096` entries | Oldest entry evicted when full. |
| Proxy behavior | Respect environment proxies unless disabled | Controlled by `OUTBOUND_HTTP_RESPECT_ENV_PROXY`. |

### Retry Strategy Guidance
Use these guidelines above the secure client:

| Failure Category | Recommended Strategy |
| --- | --- |
| `OutboundRequestOutcome::Timeout` | Retry with exponential backoff and bounded jitter. |
| `OutboundRequestOutcome::NetworkError` | Retry cautiously; inspect rate-limit headers and remote errors. |
| `OutboundRequestOutcome::HttpError` | Retry only idempotent methods and known 5xx codes. |
| `OutboundRequestOutcome::Blocked` | Do not retry. |
| `OutboundRequestOutcome::HttpError` from retryable methods | Consider one short retry if appropriate. |

A robust retry implementation should:
- Treat HTTP redirects as part of the same logical request.
- Preserve the original intent and avoid bypassing protocol or destination checks.
- Use per-method semantics (no automatic retries for `POST`, `PATCH`, `PUT` unless they are truly idempotent).
- Cap total retries and cumulative delay.
- Record why a request is being retried.

### Circuit Breaker Pattern
The secure client exposes `SharedHttpClient::shared`, which gives an application-owned static client instance. Implement a circuit breaker outside the secure client using one of these approaches:

1. **Per-host state**: Track recent failures, successes, and latency for each hostname.
2. **State machine**: `Closed → Open → Half-Open → Closed`.
3. **Failure threshold**: Open the circuit when failures exceed a percentage within a sliding window.
4. **Probe request**: In `Half-Open`, allow one probe request to determine recovery.
5. **Fallback**: Return a controlled error or cached value instead of retrying a failing endpoint indefinitely.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open : "failure rate exceeds threshold"
    Open --> HalfOpen : "probe period elapsed"
    HalfOpen --> Closed : "probe succeeds"
    HalfOpen --> Open : "probe fails"
    Closed --> Open : "blocked outcome detected"
```

[No sources needed since this diagram shows conceptual resilience workflow, not actual code structure]

**Section sources**  
- [client.rs:20-120](file://rust/crates/server/src/secure_http/client.rs#L20-L120)
- [resolver.rs:20-120](file://rust/crates/server/src/secure_http/resolver.rs#L20-L120)
- [policy.rs:120-200](file://rust/crates/server/src/secure_http/policy.rs#L120-L200)

## Integration with Application Monitoring
To integrate securely observed outbound requests into application observability:

### Data Model for Events
| Field | Type | Required? | Meaning |
| --- | --- | :---: | --- |
| `trace_id` | string | Optional | Correlation identifier across services. |
| `span_id` | string | Optional | Sub-request identifier. |
| `event_type` | string | Yes | Always `outbound.http.request` or `outbound.http.outcome`. |
| `method` | string | Yes | HTTP method. |
| `hostname` | string | Yes | Host component of the URL. |
| `path` | string | Yes | Request path. |
| `source` | string | Yes | Where the request originated, e.g., webhook or workflow. |
| `workspace_id` | string | Optional | Workspace ownership. |
| `user_id` | string | Optional | Acting user, if applicable. |
| `workflow_run_id` | string | Optional | Long-running workflow identity. |
| `outcome` | string | Yes | `success`, `http-error`, `blocked`, `timeout`, `network-error`, `other-error`. |
| `status` | number | Conditional | HTTP status for success or HTTP errors. |
| `duration_ms` | number | Optional | Time from dispatch to completion. |
| `reason` | string | Conditional | Explanation for `blocked`. |

### Request Tracing Across Outbound Calls
- Generate a correlation ID at the boundary where the application initiates the outbound operation.
- Attach it to `OutboundRequestContext`.
- Include it in both request and outcome log entries.
- Forward downstream trace IDs through outgoing headers when the destination supports distributed tracing.

### Audit Logging for Security Compliance
Recommended audit entries:
- Initial blocked request event: method, redacted URL, host, policy result, source, workspace, actor.
- Final outcome event: outcome, status, duration, retry attempt index, circuit breaker state if applicable.
- Sensitive exceptions: never include request bodies, authorization headers, JWTs, query parameters with tokens, or certificate material. Prefer categorical descriptions.

**Section sources**  
- [client.rs:160-220](file://rust/crates/server/src/secure_http/client.rs#L160-L220)
- [error.rs:240-290](file://rust/crates/server/src/secure_http/error.rs#L240-L290)

## Custom Error Handlers and Usage Examples
Below are representative patterns showing how to handle different error types and build resilient application logic without printing sensitive details.

### Handling Different Error Types
When receiving `SecureHttpError`:

```mermaid
flowchart TD
    Entry(["Handle SecureHttpError"]) --> Outcome["Read outcome()"]
    Outcome --> Blocked{"Blocked?"}
    Blocked -->|Yes| LogWarn["Log warning with redacted URL and reason"]
    LogWarn --> NoRetry["Do not retry"]
    Outcome --> Timeout{"Timeout?"}
    Timeout -->|Yes| MaybeRetry["Consider retry with backoff"]
    Outcome --> Network{"Network error?"}
    Network -->|Yes| InspectRateLimit["Check for upstream rate limiting"]
    InspectRateLimit --> MaybeRetry
    Outcome --> Status{"HTTP status?"}
    Status -->|5xx| MaybeIdempotentRetry["Retry only if idempotent"]
    Status -->|4xx| FailFast["Fail fast and return user-facing error"]
    Outcome --> Other["Other error"]
    Other --> FailFast
```

**Diagram sources**  
- [error.rs:110-180](file://rust/crates/server/src/secure_http/error.rs#L110-L180)

Implementation guidance:
- Map `Blocked` to application policy violation; surface a controlled user message if relevant.
- Map `Timeout` and `NetworkError` to transient conditions that may justify cautious retries.
- Map HTTP status `5xx` to backend failure; retry only for idempotent requests.
- Treat `InvalidUrl`, `InvalidHeader`, and `MaxRedirects` as configuration or contract errors rather than transient network failures.

### Implementing Retry With Exponential Backoff
Pseudocode approach:
1. Check if the method is idempotent when the remote status indicates server failure.
2. Reject retries for `Blocked`.
3. Calculate base delay, apply exponential growth, and add jitter.
4. Stop when retry budget or maximum delay is reached.
5. Capture whether each attempt failed due to timeout, network, or HTTP status.
6. Report the final outcome to the secure client’s monitoring surface.

### Monitoring Blocked Requests
Blocked requests should trigger:
- Warning-level traces.
- Security event counters by `source` and destination category.
- Alerts if a single source repeatedly attempts access to forbidden endpoints.
- Audit records showing intent and policy decision.

### Creating Custom Error Handlers
An application handler should:
- Convert `SecureHttpError` into domain errors.
- Extract structured outcome details.
- Redact the URL before logging.
- Enrich logs with correlation IDs and owner metadata.
- Never copy raw response bodies or sensitive headers into audit records.

**Section sources**  
- [error.rs:110-180](file://rust/crates/server/src/secure_http/error.rs#L110-L180)
- [error.rs:240-339](file://rust/crates/server/src/secure_http/error.rs#L240-L339)
- [client.rs:160-250](file://rust/crates/server/src/secure_http/client.rs#L160-L250)

## Performance Impact and Secure Logging Best Practices
### DNS Cache Characteristics
- Cache key: lowercased hostname.
- TTL eviction: expired entries are removed on access.
- Capacity eviction: oldest entry is evicted when full.
- Locking: uses a mutex around an in-memory HashMap.
- Purpose: reduce repeated system DNS queries and shorten repeated lookups when addresses are stable.

Implications:
- High-throughput workloads benefit from avoiding frequent OS-level DNS calls.
- Very short TTLs increase resolver activity and memory churn.
- Large caches increase memory usage and lock contention during insert.
- The resolver performs per-address policy validation; multi-record responses validate every address.

### Client Lifecycle
- The shared client is constructed once via `OnceLock`.
- HTTP connection pooling uses per-host idle connections.
- Redirect behavior is set during client construction.
- DNS resolution is delegated to the guarded resolver.

### Secure Logging Best Practices
- Redact query strings, fragments, bearer tokens, cookies, and authorization headers.
- Keep host, method, path, status, outcome, and duration.
- Do not include request bodies, file paths that may contain credentials, or private keys.
- Separate developer/debug logs from compliance audit logs.
- Route blocked requests to security monitoring separately from routine operational metrics.
- Avoid storing full URLs in databases when query parameters may contain tokens.
- Use structured logging formats compatible with your log aggregation platform.

### Metrics Recommendations
Exposures recommended at the application layer:
- `outbound_http_requests_total` by `method`, `hostname_pattern`, `source`, `outcome`.
- `outbound_http_duration_seconds_bucket` by method and destination group.
- `outbound_dns_lookup_total` per hostname.
- `outbound_policy_block_total` by host and destination category.
- `outbound_retry_attempt_total` and `outbound_circuit_open_total`.

None of these are emitted by the secure client itself. They should be computed by wrapping the client or observing its tracing output.

**Section sources**  
- [client.rs:20-110](file://rust/crates/server/src/secure_http/client.rs#L20-L110)
- [resolver.rs:20-120](file://rust/crates/server/src/secure_http/resolver.rs#L20-L120)
- [resolver.rs:350-417](file://rust/crates/server/src/secure_http/resolver.rs#L350-L417)

## Conclusion
The secure HTTP client provides strong defaults for outbound security: protocol restriction, DNS-guarded destination validation, strict redirect limits, payload sizing, and structured error classification. It intentionally leaves retries, circuit breakers, metrics export, and audit persistence to application code, reducing internal complexity while giving callers stable types and signals to build resilient, observable systems.

For production deployments:
- Prefer `public_hosts_only()` or carefully curated allowlists.
- Monitor `Blocked` outcomes as a primary security signal.
- Implement cautious retries with bounded budgets and jitter.
- Add external circuit breakers for fragile endpoints.
- Emit structured logs and metrics enriched with workspace, user, workflow, outcome, and duration data.
- Redact URLs and never log secrets, certificates, tokens, or sensitive payloads.