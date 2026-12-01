# Secure HTTP Client

<cite>
**Referenced Files in This Document**
- [secure_http/mod.rs](file://rust/crates/server/src/secure_http/mod.rs)
- [secure_http/client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [secure_http/policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [secure_http/resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
- [secure_http/ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
- [secure_http/error.rs](file://rust/crates/server/src/secure_http/error.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Security Configuration Guide](#security-configuration-guide)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Monitoring Outbound Request Security](#monitoring-outbound-request-security)
11. [Conclusion](#conclusion)

## Introduction
Nudge’s secure HTTP client is an outbound request layer built on top of the `reqwest` HTTP library and integrated into Nudge’s server backend. Its primary purpose is to prevent accidental or malicious SSRF-style access by enforcing a security policy before every connection attempt and during redirects.

At runtime, it:
- Restricts allowed URL schemes to HTTP and HTTPS.
- Resolves hostnames through a guarded DNS resolver that checks whether resolved IP addresses are allowed.
- Maintains an environment-driven allowlist for internal hosts.
- Blocks dangerous private, link-local, loopback, multicast, and other internal IP ranges.
- Limits response payload size and redirect count.
- Provides structured error outcomes suitable for telemetry and auditing.

This document explains how these pieces interact, how to configure them safely, and how to interpret their behavior when monitoring outbound traffic.

## Project Structure
The secure HTTP implementation lives under the server crate:

| Path | Responsibility |
|---|---|
| `secure_http/mod.rs` | Module entry point and public module declarations. |
| `secure_http/client.rs` | HTTP client construction, configuration, preflight validation, redirect policy, instrumentation helpers. |
| `secure_http/policy.rs` | Guard policy: allowed internal hosts, enforcement flag, per-host rules, environment parsing helpers. |
| `secure_http/resolver.rs` | DNS abstraction, cached resolution, validated lookup integration, policy enforcement. |
| `secure_http/ip_range.rs` | IPv4/IPv6 range utilities, private-link detection, CIDR-like matching, encoded-address handling. |
| `secure_http/error.rs` | Structured errors, outcome classification, tracing metadata helpers, message formatting, URL redaction. |

```mermaid
graph TB
    Policy["GuardPolicy<br/>allowed internal hosts"] --> Resolver["GuardedResolver<br/>DNS + validation"]
    Resolver --> IpRange["IP Range Engine<br/>private/link-local/CIDR matching"]
    Client["SecureHttpClient<br/>preflight + redirect policy"] --> Policy
    Client --> Resolver
    Client --> Error["Structured Errors<br/>outcomes + attributes"]
    Resolver --> Transport["reqwest Client"]
```

**Diagram sources**
- [secure_http/client.rs:54-93](file://rust/crates/server/src/secure_http/client.rs#L54-L93)
- [secure_http/resolver.rs:155-205](file://rust/crates/server/src/secure_http/resolver.rs#L155-L205)
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/ip_range.rs:159-208](file://rust/crates/server/src/secure_http/ip_range.rs#L159-L208)
- [secure_http/error.rs:185-339](file://rust/crates/server/src/secure_http/error.rs#L185-L339)

**Section sources**
- [secure_http/mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)
- [secure_http/client.rs:18-46](file://rust/crates/server/src/secure_http/client.rs#L18-L46)
- [secure_http/policy.rs:1-20](file://rust/crates/server/src/secure_http/policy.rs#L1-L20)
- [secure_http/resolver.rs:1-40](file://rust/crates/server/src/secure_http/resolver.rs#L1-L40)
- [secure_http/ip_range.rs:1-35](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L35)
- [secure_http/error.rs:1-35](file://rust/crates/server/src/secure_http/error.rs#L1-L35)

## Core Components
| Component | Main Responsibilities | Key Types |
|---|---|---|
| Client | Builds the underlying HTTP client, enforces scheme and IP policy before dispatch, validates responses, instruments requests. | `SecureHttpClientConfig`, `SecureHttpClient` |
| Policy | Configures safe mode, allows specific internal hosts, and evaluates whether addresses should be blocked or allowed. | `GuardPolicy` |
| Resolver | Implements a pluggable DNS lookup, caches results, validates each address against the policy. | `DnsLookup`, `SystemLookup`, `DnsCache`, `GuardedResolver` |
| IP Range Engine | Represents and matches network ranges; detects private and link-local addresses; handles IPv4/IPv6 and special forms. | `CidrV4`, `CidrV6`, `AddressCheck` |
| Error Model | Maps transport errors, blocked operations, timeouts, and payload rejections into structured outcomes and log messages. | `SecureHttpError`, `OutboundRequestOutcome`, `OutboundRequestContext` |

**Section sources**
- [secure_http/client.rs:48-93](file://rust/crates/server/src/secure_http/client.rs#L48-L93)
- [secure_http/client.rs:95-176](file://rust/crates/server/src/secure_http/client.rs#L95-L176)
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/resolver.rs:105-205](file://rust/crates/server/src/secure_http/resolver.rs#L105-L205)
- [secure_http/ip_range.rs:120-208](file://rust/crates/server/src/secure_http/ip_range.rs#L120-L208)
- [secure_http/error.rs:36-122](file://rust/crates/server/src/secure_http/error.rs#L36-L122)
- [secure_http/error.rs:159-200](file://rust/crates/server/src/secure_http/error.rs#L159-L200)

## Architecture Overview
The client is not a raw HTTP call. Every request goes through a preflight that inspects the URL, resolves the target host securely, applies the redirection policy, and then runs the actual network operation.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Client as "SecureHttpClient"
    participant Pre as "Preflight<br/>client.rs"
    participant Resolver as "GuardedResolver"
    participant Cache as "DnsCache"
    participant IP as "IP Range Engine"
    participant Policy as "GuardPolicy"
    participant Reqwest as "reqwest::Client"

    Caller->>Client: Request(method, url)
    Client->>Pre: preflight(url)
    Pre->>Pre: check allowed schemes
    Pre->>Resolver: resolve_validated(host)
    alt Literal IP
        Resolver->>IP: validate(IP)
        IP-->>Resolver: Allowed / Blocked / Unvalidatable
        Resolver-->>Pre: validated IPs
    else Hostname
        Resolver->>Cache: get(host)
        alt Cache miss
            Resolver->>Resolver: DNS lookup
            Resolver->>IP: validate(all IPs)
            IP-->>Resolver: Allowed / Blocked / Unvalidatable
            Resolver->>Cache: insert(answers, TTL)
        end
        Cache-->>Resolver: answers
        Resolver-->>Pre: validated IPs
    end
    Pre-->>Reqwest: execute(request)
    Reqwest-->>Client: Response
    Client->>Client: enforce_payload_limit
    Client-->>Caller: Response
```

**Diagram sources**
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)
- [secure_http/resolver.rs:169-205](file://rust/crates/server/src/secure_http/resolver.rs#L169-L205)
- [secure_http/ip_range.rs:250-271](file://rust/crates/server/src/secure_http/ip_range.rs#L250-L271)

## Detailed Component Analysis

### Secure HTTP Client
The HTTP client encapsulates lifecycle, environment-driven defaults, policy binding, request builder, and execution logging. It constructs a shared instance using a static lock so connections can be reused without repeatedly creating transports.

Key behaviors:
- Construction reads environment values such as timeout, redirect limits, payload size limits, DNS cache settings, proxy preferences, and pool sizing.
- When policy enforcement is active, the effective maximum number of redirects is capped at the hardcoded limit.
- GET/POST/PUT/PATCH/DELETE return a guarded request wrapper whose builder already validates the initial URL scheme.
- Dispatch performs protocol checking, host resolution, actual request execution, and response payload validation.
- Optional request context enriches tracing output with workspace, source, user, workflow run, and step identifiers.
- URLs in logs and errors are redacted to remove credentials and query parameters where possible.

Important constants include default HTTP/HTTPS schemes, redirect caps, payload size defaults, and timeout values. The client also exposes accessors for its policy, configuration, and DNS cache.

```mermaid
classDiagram
    class SecureHttpClient {
        +new(policy, config)
        +with_lookup(policy, config, dns_lookup)
        +from_env()
        +public_hosts_only()
        +shared()
        +policy()
        +config()
        +dns_cache()
        +get(url)
        +post(url)
        +put(url)
        +patch(url)
        +delete(url)
        +request(method, url)
        +execute(request)
        +execute_with_context(request, context)
        +validated_host(hostname_or_url)
        -dispatch(url, request)
        -preflight(url)
        -enforce_payload_limit(response)
    }

    class SecureHttpClientConfig {
        +timeout
        +connect_timeout
        +max_redirects
        +max_payload_bytes
        +dns_cache_ttl
        +dns_cache_capacity
        +respect_env_proxy
        +pool_idle_per_host
        +from_env()
    }

    class GuardPolicy
    class GuardedResolver
    class DnsCache

    SecureHttpClient --> GuardPolicy : "uses"
    SecureHttpClient --> GuardedResolver : "uses"
    SecureHttpClient --> SecureHttpClientConfig : "reads"
    GuardedResolver --> DnsCache : "has"
```

**Diagram sources**
- [secure_http/client.rs:48-93](file://rust/crates/server/src/secure_http/client.rs#L48-L93)
- [secure_http/client.rs:95-176](file://rust/crates/server/src/secure_http/client.rs#L95-L176)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)
- [secure_http/resolver.rs:155-205](file://rust/crates/server/src/secure_http/resolver.rs#L155-L205)

**Section sources**
- [secure_http/client.rs:18-46](file://rust/crates/server/src/secure_http/client.rs#L18-L46)
- [secure_http/client.rs:48-93](file://rust/crates/server/src/secure_http/client.rs#L48-L93)
- [secure_http/client.rs:95-176](file://rust/crates/server/src/secure_http/client.rs#L95-L176)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)

### Policy Engine
The policy engine defines which internal hosts may reach internal network destinations. By default, safe mode is enabled from the environment, meaning only explicitly permitted internal hosts pass the guard unless the wildcard is present.

Core concepts:
- A normalized allowlist strips schemes, paths, ports, brackets, and lowercase letters so entries like `http://Internal.Example.Com:8080/path`, `[::1]`, `10.0.0.5`, and `*` are compared consistently.
- The wildcard value disables enforcement entirely, making all internal and external destinations allowed.
- Safe mode can be turned off through an environment flag, which sets the policy to allow all destinations.
- When enforcement is active, hostname evaluation blocks non-whitelisted internal addresses and always denies link-local addresses even for allowed hosts.
- Per-host address checks use the underlying IP range engine.

```mermaid
flowchart TD
    Start([Policy Check]) --> Enforced{"Enforcement Active?"}
    Enforced -->|No| AllowAll["Allow Destination"]
    Enforced -->|Yes| LookupHost{"Hostname in Allowlist?"}
    LookupHost -->|No| BlockNonWhitelisted["Block Internal Destinations"]
    LookupHost -->|Yes| LinkLocal{"Is Address Link-Local?"}
    LinkLocal -->|Yes| BlockLinkLocal["Block Link-Local Connection"]
    LinkLocal -->|No| PrivateOnly["Allow Private but Not Link-Local"]
    BlockNonWhitelisted --> End([Deny])
    BlockLinkLocal --> End
    PrivateOnly --> AllowPrivate["Allow Private Network Address"]
```

**Diagram sources**
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/policy.rs:113-153](file://rust/crates/server/src/secure_http/policy.rs#L113-L153)
- [secure_http/policy.rs:213-244](file://rust/crates/server/src/secure_http/policy.rs#L213-L244)
- [secure_http/ip_range.rs:250-271](file://rust/crates/server/src/secure_http/ip_range.rs#L250-L271)

**Section sources**
- [secure_http/policy.rs:1-20](file://rust/crates/server/src/secure_http/policy.rs#L1-L20)
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/policy.rs:113-153](file://rust/crates/server/src/secure_http/policy.rs#L113-L153)
- [secure_http/policy.rs:213-244](file://rust/crates/server/src/secure_http/policy.rs#L213-L244)

### DNS Resolver and Caching
The DNS resolver sits between the client and the system DNS stack. It implements a pluggable interface, allowing tests and controlled environments to substitute real system lookups with predictable stubs.

Key guarantees:
- Literal IP addresses do not trigger a DNS lookup; they are validated directly.
- Cached addresses bypass DNS while still being subject to policy when caching returns multiple records.
- Every resolved address is checked against the policy; a single blocked record rejects the entire answer.
- Empty answers produce a lookup error rather than falling back to unsafe behavior.
- Cache keys are lowercase ASCII strings, with eviction based on insertion time when capacity is reached.

Default configuration constants define a DNS cache TTL of five seconds and a default capacity of 4,096 entries. The resolver exposes a validated-resolution API, policy access, and cache access.

```mermaid
flowchart TD
    Enter([resolve_validated]) --> Literal{"Is Host a Literal IP?"}
    Literal -->|Yes| ValidateLiteral["Validate Address"]
    Literal -->|No| CacheGet["Look Up Cache Entry"]
    CacheGet --> Hit{"Cache Hit?"}
    Hit -->|Yes| ValidateCache["Validate All Cached Addresses"]
    Hit -->|No| ResolveRaw["Perform DNS Lookup"]
    ResolveRaw --> Empty{"Any Addresses?"}
    Empty -->|No| NotFound["Return Lookup Error"]
    Empty -->|Yes| ValidateAnswers["Validate All Answers"]
    ValidateAnswers --> InsertCache["Insert Into Cache"]
    ValidateLiteral --> Return[Return Validated Address]
    ValidateCache --> Return
    InsertCache --> Return
```

**Diagram sources**
- [secure_http/resolver.rs:169-205](file://rust/crates/server/src/secure_http/resolver.rs#L169-L205)
- [secure_http/resolver.rs:68-149](file://rust/crates/server/src/secure_http/resolver.rs#L68-L149)
- [secure_http/resolver.rs:1-40](file://rust/crates/server/src/secure_http/resolver.rs#L1-L40)

**Section sources**
- [secure_http/resolver.rs:1-40](file://rust/crates/server/src/secure_http/resolver.rs#L1-L40)
- [secure_http/resolver.rs:68-149](file://rust/crates/server/src/secure_http/resolver.rs#L68-L149)
- [secure_http/resolver.rs:155-205](file://rust/crates/server/src/secure_http/resolver.rs#L155-L205)

### IP Range Validation
The IP range engine provides the low-level classification of IPv4 and IPv6 addresses. It does not itself receive hostnames except indirectly through higher layers that parse literals first.

Supported behaviors:
- Private-range detection includes loopback, carrier-grade NAT ranges, documentation/test networks, multicast, broadcast-like prefixes, RFC1918 private networks, and cloud metadata addresses.
- Link-local-only detection covers link-local IPv4 and IPv6 ranges.
- IPv6-mapped IPv4 addresses are handled and classified correctly.
- Special encoded forms of IPv4, including decimal, hexadecimal, octal-like segments, and ambiguous multi-segment forms, are parsed defensively and typically treated as blocked or unvalidatable.
- CIDR-like matching uses bitwise masks over fixed-width integer representations.

The engine emits one of three states: allowed, blocked, or unvalidatable. Unparseable string targets cannot be confirmed as safe and are therefore treated conservatively.

**Section sources**
- [secure_http/ip_range.rs:1-35](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L35)
- [secure_http/ip_range.rs:120-208](file://rust/crates/server/src/secure_http/ip_range.rs#L120-L208)
- [secure_http/ip_range.rs:250-313](file://rust/crates/server/src/secure_http/ip_range.rs#L250-L313)
- [secure_http/ip_range.rs:315-427](file://rust/crates/server/src/secure_http/ip_range.rs#L315-L427)

### Redirect Policy
Redirect handling is another major defense-in-depth layer. Each redirect destination undergoes:
- Maximum redirect-count enforcement.
- Scheme validation limited to HTTP and HTTPS.
- Host presence validation.
- Direct literal IP checks.
- Address allowlist checks against the current policy.
- Cache-based IP address checks.

When redirects are disabled because the policy allows everything, the redirect policy still verifies schemes and hosts but does not apply internal-destination blocking.

```mermaid
flowchart TD
    Follow([Follow Redirect]) --> Count{"Within Redirect Limit?"}
    Count -->|No| RejectMaxRedirects["Reject Excessive Redirects"]
    Count -->|Yes| SchemeCheck{"HTTP or HTTPS Only?"}
    SchemeCheck -->|No| RejectScheme["Reject Disallowed Scheme"]
    SchemeCheck -->|Yes| HasHost{"Has Host?"}
    HasHost -->|No| RejectNoHost["Reject URL Without Host"]
    HasHost -->|Yes| LiteralHost{"Literal IP Host?"}
    LiteralHost -->|Yes| LiteralAllowed{"Allowed Under Policy?"}
    LiteralHost -->|No| Allowed{"Policy Allows All?"}
    Allowed -->|Yes| Continue["Follow Redirect"]
    Allowed -->|No| CheckCache["Check Cached Addresses"]
    CheckCache --> AnyBlocked{"Any Blocked Address?"}
    AnyBlocked -->|Yes| RejectConnection["Reject Connection"]
    AnyBlocked -->|No| Continue
```

**Diagram sources**
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)

**Section sources**
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)

### SSL/TLS Configuration
The repository’s secure HTTP client delegates transport-level details to the underlying `reqwest::Client`. In this code path:
- No explicit custom TLS certificate verifier, manual root CA override, cipher suite selection, client certificate setup, or mutual TLS configuration is constructed.
- The client sets timeouts, connect timeouts, proxy respect options, pool idle-per-host settings, DNS resolver wiring, redirect policy, and the overall `reqwest` timeout.
- As a result, SSL/TLS behavior follows `reqwest`’s default configuration unless the caller injects a custom underlying transport outside this module.

Practical implication: if mutual authentication or strict pinned certificates are required, callers must provide their own transport configuration at a higher level and inject it into a custom HTTP client. Within this module, no mutual TLS fields or custom cryptographic settings are present.

**Section sources**
- [secure_http/client.rs:70-93](file://rust/crates/server/src/secure_http/client.rs#L70-L93)

### Error Handling and Outcomes
Errors are modeled as a structured enum covering blocked connections, invalid URLs, DNS lookup failures, header issues, excessive redirects, oversized payloads, and underlying transport errors. Callers can:
- Detect whether an error is security-blocked.
- Extract a human-readable message.
- Infer an outcome category for monitoring: success, HTTP error, blocked, timeout, network error, or other error.
- Read upstream status codes where available.
- Obtain structured outcome details for telemetry.

URLs in logs and errors are redacted to origins plus paths, dropping sensitive query strings and fragments when possible.

```mermaid
classDiagram
    class SecureHttpError {
        +Blocked(message)
        +InvalidUrl(url)
        +Lookup(reason)
        +InvalidHeader(reason)
        +MaxRedirects
        +PayloadTooLarge(limit, declared)
        +Transport(reqwest_error)
        +blocked(message)
        +is_blocked() bool
        +message() string
        +status() Option<u16>
        +outcome()
        +details()
    }

    class OutboundRequestContext {
        +workspace_id
        +source
        +user_id
        +user_workspace_id
        +workspace_member_id
        +workflow_run_id
        +workflow_step_id
    }

    class OutboundRequestOutcome {
        +Success
        +HttpError
        +Blocked
        +Timeout
        +NetworkError
        +OtherError
    }

    SecureHttpError --> OutboundRequestOutcome : "computes"
```

**Diagram sources**
- [secure_http/error.rs:36-122](file://rust/crates/server/src/secure_http/error.rs#L36-L122)
- [secure_http/error.rs:124-200](file://rust/crates/server/src/secure_http/error.rs#L124-L200)
- [secure_http/error.rs:201-270](file://rust/crates/server/src/secure_http/error.rs#L201-L270)

**Section sources**
- [secure_http/error.rs:1-35](file://rust/crates/server/src/secure_http/error.rs#L1-L35)
- [secure_http/error.rs:36-122](file://rust/crates/server/src/secure_http/error.rs#L36-L122)
- [secure_http/error.rs:159-200](file://rust/crates/server/src/secure_http/error.rs#L159-L200)
- [secure_http/error.rs:201-270](file://rust/crates/server/src/secure_http/error.rs#L201-L270)

## Dependency Analysis
The following diagram shows the direct dependency direction among secure HTTP components.

```mermaid
graph LR
    Client["client.rs"] --> Policy["policy.rs"]
    Client --> Resolver["resolver.rs"]
    Client --> Error["error.rs"]
    Client --> IpRange["ip_range.rs"]
    Resolver --> Policy
    Resolver --> Error
    Resolver --> IpRange
    Policy --> IpRange
```

**Diagram sources**
- [secure_http/client.rs:5-14](file://rust/crates/server/src/secure_http/client.rs#L5-L14)
- [secure_http/resolver.rs:10-17](file://rust/crates/server/src/secure_http/resolver.rs#L10-L17)
- [secure_http/policy.rs:1-10](file://rust/crates/server/src/secure_http/policy.rs#L1-L10)

Coupling observations:
- The client is the main orchestrator and has the broadest set of imports.
- The resolver depends on both the policy and the IP range engine.
- The policy depends only on the IP range engine.
- The error module is primarily a utility layer consumed by client, resolver, and callers outside this module.

Cohesion observations:
- Each file has a focused responsibility: client orchestration, policy rules, DNS resolution, IP networking math, and structured errors.
- Test data exists alongside implementations to verify normalization, blocking decisions, and redirection behavior.

Potential risks:
- Changing the client’s dispatch logic requires checking interactions with policy, resolver, redirect policy, payload limits, and tracing output.
- Modifying allowed ranges or normalization rules affects policy evaluations and redirect validation.
- The transport itself remains coupled to `reqwest`; changes to timeout behavior or DNS integration require careful testing of preflight and redirected calls.

**Section sources**
- [secure_http/client.rs:5-14](file://rust/crates/server/src/secure_http/client.rs#L5-L14)
- [secure_http/resolver.rs:10-17](file://rust/crates/server/src/secure_http/resolver.rs#L10-L17)
- [secure_http/policy.rs:1-10](file://rust/crates/server/src/secure_http/policy.rs#L1-L10)

## Performance Considerations
- Global client sharing: `SecureHttpClient::shared()` constructs and caches a shared instance using a one-time lock, avoiding repeated client builds.
- Connection pooling: The configured pool idle per host defaults to 32 connections per host, reducing handshake and DNS overhead for repeated calls.
- Timeouts: Total timeout and connect timeout are configurable via environment variables, protecting against long-running or stuck connections.
- Redirect cap: Hardcoded maximum redirects and optional policy-enforced reduction protect against redirect loops or long redirect chains.
- Payload limits: Declared content length above the configured byte limit is rejected before returning the response to application code.
- DNS cache: A bounded FIFO-eviction cache with TTL reduces repeated lookups and policy checks while keeping stale data bounded.
- Environment proxy: The client can ignore environment-configured proxies when desired, simplifying deterministic outbound routing in tightly controlled deployments.

Optimization recommendations:
- Tune DNS cache TTL and capacity according to service topology and domain churn.
- Use `public_hosts_only()` in high-risk contexts where no internal destinations should be reachable.
- Reduce max redirects and max payload bytes for integrations that return large or unexpected payloads.
- Monitor DNS cache size and expiration patterns to balance performance versus resiliency.

**Section sources**
- [secure_http/client.rs:18-46](file://rust/crates/server/src/secure_http/client.rs#L18-L46)
- [secure_http/client.rs:70-93](file://rust/crates/server/src/secure_http/client.rs#L70-L93)
- [secure_http/client.rs:148-176](file://rust/crates/server/src/secure_http/client.rs#L148-L176)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/resolver.rs:21-30](file://rust/crates/server/src/secure_http/resolver.rs#L21-L30)
- [secure_http/resolver.rs:68-149](file://rust/crates/server/src/secure_http/resolver.rs#L68-L149)

## Security Configuration Guide

### Configure Security Policies with Environment Variables
Use these environment controls to tune safe outbound behavior:

| Variable | Type | Purpose | Notes |
|---|---|---|---|
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | Boolean-like flag | Enables restrictive policy when true; disabling it allows all hosts. | Default is enabled. |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Comma-separated list | Hostnames and hosts that are allowed to resolve to private/internal IPs. | Normalized through URL and IP helpers. |
| `OUTBOUND_HTTP_TIMEOUT_MS` | Milliseconds | Total HTTP request timeout. | Default is 60 seconds. |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Integer | Maximum redirect chain length. | Enforced against a hardcoded cap when policy is active. |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | Bytes | Rejected content-length threshold. | Default is 50 MiB. |
| `OUTBOUND_HTTP_DNS_CACHE_TTL_MS` | Milliseconds | DNS answer TTL. | Default is 5 seconds. |
| `OUTBOUND_HTTP_DNS_CACHE_CAPACITY` | Integer | Number of DNS cache entries. | Minimum value is clamped to 1. |
| `OUTBOUND_HTTP_RESPECT_ENV_PROXY` | Boolean-like flag | Whether environment proxy settings are applied. | Default respects proxy. |

Example configuration scenarios:
- Strict production deployment: enable safe mode, specify trusted internal domains, reduce payload size if downstreams return small JSON payloads, and keep redirects limited.
- Controlled development: temporarily disable safe mode only in a local dev environment; avoid shipping `*` into production configurations.

**Section sources**
- [secure_http/client.rs:56-93](file://rust/crates/server/src/secure_http/client.rs#L56-L93)
- [secure_http/policy.rs:64-96](file://rust/crates/server/src/secure_http/policy.rs#L64-L96)
- [secure_http/policy.rs:113-153](file://rust/crates/server/src/secure_http/policy.rs#L113-L153)

### Implement Host Allowlists
- Construct the policy from a comma-separated environment list when building the client from environment configuration.
- Normalization means entries like domains, URLs containing paths/schemes/ports, bracketed IPv6 values, and plain IP addresses are normalized consistently.
- The wildcard entry disables guard enforcement entirely; do not use it in production.
- Allowed internal hosts open private-network destinations for those specific hosts, but link-local addresses remain blocked.

```mermaid
flowchart TD
    Input["Environment List"] --> Normalize["Normalize Entries"]
    Normalize --> Wildcard{"Contains Wildcard?"}
    Wildcard -->|Yes| Disabled["Guard Enforcement Disabled"]
    Wildcard -->|No| Enforced["Guard Enforcement Enabled"]
    Enforced --> Whitelisted{"Host Is Whitelisted?"}
    Whitelisted -->|Yes| OpenPrivate["Allow Private Destination"]
    Whitelisted -->|No| BlockPrivate["Block Private Destination"]
```

**Diagram sources**
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/policy.rs:213-244](file://rust/crates/server/src/secure_http/policy.rs#L213-L244)

**Section sources**
- [secure_http/policy.rs:1-20](file://rust/crates/server/src/secure_http/policy.rs#L1-L20)
- [secure_http/policy.rs:39-96](file://rust/crates/server/src/secure_http/policy.rs#L39-L96)
- [secure_http/policy.rs:213-244](file://rust/crates/server/src/secure_http/policy.rs#L213-L244)

### Handle Connection and Security Errors
Common error categories:
- **Blocked**: Protocol disallowed, internal IP denied, unvalidatable address, excessive redirects, or underlying transport reported a blocked destination.
- **Lookup**: No DNS records found or system resolver failure.
- **Invalid URL**: Malformed request URL.
- **Payload too large**: Declared response exceeds configured limit.
- **Transport**: Timeouts, connection failures, HTTP status codes, and other transport-layer problems.

Recommended handling strategy:
- Treat any blocked error as a hard security rejection and log it at warning level.
- Map transport errors using `outcome()` so monitors can distinguish timeouts, network errors, HTTP errors, and security blocks.
- Use structured reasons for blocked outcomes; retain status information when available.
- Never silently retry blocked outcomes as ordinary transient errors unless an explicit admin override is part of your operational process.

**Section sources**
- [secure_http/error.rs:36-122](file://rust/crates/server/src/secure_http/error.rs#L36-L122)
- [secure_http/error.rs:159-200](file://rust/crates/server/src/secure_http/error.rs#L159-L200)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)

### Monitoring Outbound Request Security
Each request can emit attributes describing method, host, redacted URL, workspace identifier, source type, user identifiers, workflow identifiers, outcome, HTTP status, duration, and reason for security blocks.

Good practices:
- Correlate blocked requests with workspace and source labels to detect suspicious usage patterns across webhooks, workflow steps, AI tools, MCP servers, or connection providers.
- Monitor redirect chains that fail due to scheme restrictions or blocked internal destinations.
- Track DNS cache behavior to detect unusually high domain churn or frequent cache misses.
- Alert on repeated attempts to access cloud metadata endpoints or link-local addresses.

**Section sources**
- [secure_http/error.rs:36-122](file://rust/crates/server/src/secure_http/error.rs#L36-L122)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/client.rs:350-390](file://rust/crates/server/src/secure_http/client.rs#L350-L390)

## Troubleshooting Guide

| Symptom | Likely Cause | What to Check |
|---|---|---|
| Requests immediately fail with “internal IP address is not allowed” | Safe mode is enabled and destination resolves to a private or link-local IP. | Review `OUTBOUND_HTTP_SAFE_MODE_ENABLED`, `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS`, and target hostname. |
| Cloud metadata endpoint access is blocked even for an allowed host | Link-local destinations are never allowed, even for whitelisted hosts. | Do not rely on link-local metadata services; use provider-provided public endpoints instead. |
| DNS lookup fails after resolving a public domain | Multiple DNS records include a private address. | Inspect authoritative DNS records and restrict records or normalize expectations around allowed destinations. |
| Redirect fails after the second hop | Redirect destination contains an unauthorized scheme, no host, blocked IP, or exceeds redirect limit. | Check redirect target scheme, host, policy, and redirect depth. |
| Large response is rejected before application processing | Response Content-Length exceeds payload limit. | Increase `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` only if necessary and trusted. |
| Timeouts occur frequently | Connection or total timeout is too short, or downstream service is slow. | Tune `OUTBOUND_HTTP_TIMEOUT_MS` and `CONNECT_TIMEOUT` via environment and client configuration. |
| Unexpected proxy behavior | Environment proxy interaction is enabled or disabled unexpectedly. | Check `OUTBOUND_HTTP_RESPECT_ENV_PROXY` and environment proxy settings. |
| Mutual TLS or custom root CA needed | This client delegates TLS defaults to `reqwest` and does not construct custom SSL/TLS configuration here. | Inject a higher-level transport or client customization outside this module if mutual TLS or pinning is required. |

**Section sources**
- [secure_http/client.rs:18-46](file://rust/crates/server/src/secure_http/client.rs#L18-L46)
- [secure_http/client.rs:70-93](file://rust/crates/server/src/secure_http/client.rs#L70-L93)
- [secure_http/client.rs:227-264](file://rust/crates/server/src/secure_http/client.rs#L227-L264)
- [secure_http/client.rs:328-390](file://rust/crates/server/src/secure_http/client.rs#L328-L390)
- [secure_http/policy.rs:213-244](file://rust/crates/server/src/secure_http/policy.rs#L213-L244)
- [secure_http/error.rs:1-35](file://rust/crates/server/src/secure_http/error.rs#L1-L35)
- [secure_http/error.rs:159-200](file://rust/crates/server/src/secure_http/error.rs#L159-L200)

## Conclusion
Nudge’s secure HTTP client adds robust, layered protection for outbound HTTP requests. Rather than relying solely on the operating system DNS resolver, it enforces scheme restrictions, validated DNS resolution, policy-driven allowlisting, link-local protections, redirect inspection, payload limits, and structured error outcomes.

For secure-by-default deployments, safe mode should remain enabled, internal hosts should be explicitly allowlisted, redirect chains should be constrained, and outgoing requests should be monitored for blocked or suspicious destinations. Because SSL/TLS configuration is delegated to the underlying HTTP transport, mutual authentication and advanced certificate policies must be handled by callers who need stricter cryptographic control beyond the default transport behavior.