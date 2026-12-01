# SSL/TLS Configuration

<cite>
**Referenced Files in This Document**
- [client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
- [ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
- [error.rs](file://rust/crates/server/src/secure_http/error.rs)
- [Cargo.toml](file://rust/Cargo.toml)
- [server Cargo.toml](file://rust/crates/server/Cargo.toml)
- [front-core client.rs](file://rust/crates/front-core/src/client.rs)
- [front-core client_config.rs](file://rust/crates/front-core/src/client_config.rs)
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
10. [Appendices](#appendices)

## Introduction
This document explains how the project’s secure HTTP subsystem configures and enforces network security for outbound requests. The implementation is centered around a guard-built HTTP client that sits on top of `reqwest`, adds policy-controlled DNS resolution, validates IP addresses before connecting, limits redirects, and classifies errors.

At the time of analysis:
- The server-side client does not expose direct settings for TLS versions, cipher suites, custom CA certificates, OCSP stapling, or certificate pinning. Those capabilities are delegated to `reqwest` and its underlying Rustls backend.
- Outbound request security is enforced at the URL scheme, redirect target, hostname, and resolved IP levels.
- Timeouts are configurable for the full request lifecycle and connection establishment.
- A separate front-end GraphQL client uses an unguarded `reqwest::Client` with only a single request timeout.

No sensitive configuration values or secrets are included here; references point only to repository file paths.

## Project Structure
The secure HTTP layer lives under the server crate’s `secure_http` module:

```mermaid
graph TB
  Client["client.rs"]
  Policy["policy.rs"]
  Resolver["resolver.rs"]
  Iprange["ip_range.rs"]
  Errors["error.rs"]

  Client --> Policy
  Client --> Resolver
  Client --> Errors
  Resolver --> Iprange
  Resolver --> Policy
  Resolver --> Errors
```

**Diagram sources**
- [client.rs:1-140](file://rust/crates/server/src/secure_http/client.rs#L1-L140)
- [policy.rs:1-60](file://rust/crates/server/src/secure_http/policy.rs#L1-L60)
- [resolver.rs:1-60](file://rust/crates/server/src/secure_http/resolver.rs#L1-L60)
- [ip_range.rs:1-80](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L80)
- [error.rs:1-40](file://rust/crates/server/src/secure_http/error.rs#L1-L40)

The secure HTTP module also exposes `client`, `error`, `ip_range`, `policy`, and `resolver` as public submodules.

**Section sources**
- [client.rs:1-10](file://rust/crates/server/src/secure_http/client.rs#L1-L10)

## Core Components

### Secure HTTP Client
The main outbound client is built from:
- A `reqwest::Client` wrapper called the inner client.
- A `GuardPolicy` describing allowed internal hosts and enforcement mode.
- A `GuardedResolver` implementing a custom DNS resolver that validates addresses.
- A `SecureHttpClientConfig` that controls timeouts, redirects, payload size, DNS cache behavior, proxy handling, and connection pooling.

Key behaviors:
- Only `http` and `https` schemes are accepted.
- Every outgoing request performs protocol and destination validation before dialing.
- Redirects are validated and limited.
- Response body sizes can be rejected based on declared content length.

Relevant API surface includes construction methods, environment-based configuration, per-request headers/body/query builders, synchronous-style send helpers wrapped in async execution, and diagnostics through `OutboundRequestContext`.

**Section sources**
- [client.rs:15-25](file://rust/crates/server/src/secure_http/client.rs#L15-L25)
- [client.rs:26-46](file://rust/crates/server/src/secure_http/client.rs#L26-L46)
- [client.rs:47-78](file://rust/crates/server/src/secure_http/client.rs#L47-L78)
- [client.rs:90-140](file://rust/crates/server/src/secure_http/client.rs#L90-L140)
- [client.rs:141-200](file://rust/crates/server/src/secure_http/client.rs#L141-L200)
- [client.rs:240-330](file://rust/crates/server/src/secure_http/client.rs#L240-L330)

### Security Guard Policy
`GuardPolicy` controls whether private/internal address checking is enforced and which hostnames may reach private ranges. It supports:
- Public-hosts-only mode.
- Allow-all mode.
- Custom allowlist entries loaded from code or environment variables.
- Hostname normalization, including bracketed IPv6 literals.
- Link-local protection that remains closed even for allowlisted hostnames.

Environment variables include safe mode toggling, allowed internal host lists, and numeric flags/parsers shared by client configuration.

**Section sources**
- [policy.rs:1-60](file://rust/crates/server/src/secure_http/policy.rs#L1-L60)
- [policy.rs:80-140](file://rust/crates/server/src/secure_http/policy.rs#L80-L140)
- [policy.rs:140-195](file://rust/crates/server/src/secure_http/policy.rs#L140-L195)

### Guarded DNS Resolver and Cache
`GuardedResolver` replaces the system DNS lookup used by `reqwest`:
- It implements reqwest’s `Resolve` trait.
- Literal IP hosts are validated without DNS when enforceable.
- For hostnames, it fetches one or more `SocketAddr` records.
- Every returned address is checked against the policy.
- Resolved answers are stored in an in-memory TTL-bounded cache.
- Blocked or unvalidatable results never enter the cache.

`DnsCache` provides basic capacity eviction using oldest-inserted eviction when full.

**Section sources**
- [resolver.rs:1-45](file://rust/crates/server/src/secure_http/resolver.rs#L1-L45)
- [resolver.rs:46-115](file://rust/crates/server/src/secure_http/resolver.rs#L46-L115)
- [resolver.rs:116-210](file://rust/crates/server/src/secure_http/resolver.rs#L116-L210)
- [resolver.rs:210-260](file://rust/crates/server/src/secure_http/resolver.rs#L210-L260)

### IP Range Validation
The IP range module defines private and link-local CIDR ranges for IPv4 and IPv6 and implements:
- Private address checks.
- Link-local address checks.
- Normalization of several IPv4 encodings, including dotted decimal, octal-like forms, and hex-like parts.
- Mapping of IPv6-mapped IPv4 addresses.
- An `AddressCheck` result type allowing Allowed, Blocked, or Unvalidatable outcomes.

Blocked classes cover loopback, RFC 1918 private space, carrier-grade NAT ranges, link-local, multicast, and documentation blocks.

**Section sources**
- [ip_range.rs:1-120](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L120)
- [ip_range.rs:240-300](file://rust/crates/server/src/secure_http/ip_range.rs#L240-L300)
- [ip_range.rs:300-427](file://rust/crates/server/src/secure_http/ip_range.rs#L300-L427)

### Error Handling and Outcome Classification
`SecureHttpError` distinguishes blocked requests, invalid URLs/DNS/header issues, max redirects, oversized responses, and transport-level failures. It also provides:
- Blocked status detection.
- User-facing messages.
- HTTP status exposure when available.
- Outcome classification for structured logging.
- Cause-chain walking to unwrap nested transport error messages.

Messages redact query strings and fragments for logged URLs where possible.

**Section sources**
- [error.rs:1-40](file://rust/crates/server/src/secure_http/error.rs#L1-L40)
- [error.rs:120-170](file://rust/crates/server/src/secure_http/error.rs#L120-L170)
- [error.rs:180-230](file://rust/crates/server/src/secure_http/error.rs#L180-L230)
- [error.rs:230-300](file://rust/crates/server/src/secure_http/error.rs#L230-L300)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Client as "SecureHttpClient"
    participant Guard as "GuardedRequest"
    participant Resolver as "GuardedResolver"
    participant DNS as "SystemLookup"
    participant Reqwest as "reqwest::Client"
    participant Remote as "Remote Server"

    Caller->>Client: GET POST PUT PATCH DELETE
    Client->>Guard: Build guarded builder
    Guard-->>Client: Send or build request
    Client->>Client: preflight()
    Client->>Resolver: resolve_validated(host)
    alt literal IP
        Resolver->>Resolver: validate_without_dns()
    else hostname
        Resolver->>DNS: lookup_host(host)
        DNS-->>Resolver: SocketAddrs
        Resolver->>Resolver: policy check every address
        Resolver-->>Client: validated addresses
    end
    Client->>Reqwest: execute(request)
    Reqwest->>Remote: TCP connect + HTTP/HTTPS handshake
    Remote-->>Reqwest: HTTP response
    Reqwest-->>Client: Response
    Client->>Client: enforce_payload_limit()
    Client-->>Caller: Result<Response, SecureHttpError>
```

**Diagram sources**
- [client.rs:200-330](file://rust/crates/server/src/secure_http/client.rs#L200-L330)
- [client.rs:330-380](file://rust/crates/server/src/secure_http/client.rs#L330-L380)
- [resolver.rs:140-260](file://rust/crates/server/src/secure_http/resolver.rs#L140-L260)

## Detailed Component Analysis

### Request Lifecycle and Security Checks

#### Pre-flight Phase
Before `reqwest` dials the connection:
1. The URL is parsed and validated for supported schemes.
2. The host is extracted.
3. The guarded resolver resolves and validates all IP addresses associated with the hostname.
4. If a literal IP is provided instead of a hostname, validation bypasses DNS but still rejects private/link-local targets when enforced.

This protects against SSRF-class risks such as DNS rebinding: if a host first resolves to a public IP but later returns a private IP, all returned addresses must pass policy checks.

**Section sources**
- [client.rs:200-240](file://rust/crates/server/src/secure_http/client.rs#L200-L240)
- [resolver.rs:140-210](file://rust/crates/server/src/secure_http/resolver.rs#L140-L210)

#### Redirect Phase
Redirect handling:
- Enforced policy caps maximum redirects according to the constant limit.
- Redirect targets must use `http` or `https`.
- Literal or resolvable redirect destinations are checked against the same blocking rules.
- Cached DNS answers are consulted during redirect evaluation.

**Section sources**
- [client.rs:380-420](file://rust/crates/server/src/secure_http/client.rs#L380-L420)

#### Execution and Payload Defense
After successful connection and response retrieval:
- The client logs outcome details when context is supplied.
- The declared response `Content-Length` is compared to the configured maximum payload size.
- Oversized responses become `PayloadTooLarge` rather than consuming excessive memory.

**Section sources**
- [client.rs:200-260](file://rust/crates/server/src/secure_http/client.rs#L200-L260)
- [client.rs:240-270](file://rust/crates/server/src/secure_http/client.rs#L240-L270)

### Certificate Validation Behavior
In this repository snapshot, the secure HTTP client builds a default `reqwest::Client` with no explicit TLS builder configuration. That means certificate validation relies on `reqwest`’s defaults and the selected TLS backend.

What is visible in the configuration:
- No custom CA certificates are loaded in the secure client.
- No explicit trust-store overrides exist in `SecureHttpClientConfig` or construction code.
- There is no application-level certificate pinning implementation.
- TLS version, cipher suite list, and SNI settings are not exposed as client options.

Security implication:
- Trust decisions come from the runtime TLS stack. When Rustls is used, platform-native CA roots are typically not loaded unless enabled explicitly by the dependency features.
- Administrators needing custom trusted roots should configure `reqwest` externally or wrap the inner client setup when integrating the secure HTTP layer into their service configuration.

Where to look for future extension points:
- `SecureHttpClientConfig` is the natural place to add CA stores, client certificates, pinning policies, TLS versions, and cipher preferences.
- The current construction path shows where a custom `reqwest::Client` could eventually be composed.

**Section sources**
- [client.rs:90-140](file://rust/crates/server/src/secure_http/client.rs#L90-L140)
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)

### Mutual TLS Support
There is no direct API for specifying client certificates in the server-side secure HTTP client in this snapshot. The guarded request builder provides bearer authentication, basic authentication, header injection, JSON/form bodies, query parameters, and per-request timeouts, but no mTLS configuration.

A conceptual mTLS workflow would require:
1. Loading a client identity certificate and private key.
2. Building a `reqwest::Client` configured for mutual TLS.
3. Optionally configuring the requested server CA list, hostname verification, and ALPN settings.
4. Injecting that configured client either into the current wrapper or replacing the inner client during integration with application startup configuration.

Until such wiring exists, mTLS is not available through `SecureHttpClient::new`, `from_env`, `with_lookup`, or any public guarded request method.

**Section sources**
- [client.rs:380-470](file://rust/crates/server/src/secure_http/client.rs#L380-L470)

### Cipher Suites, TLS Versions, and OCSP Stapling
None of these are directly configurable through the secure HTTP client:
- No cipher suite selection.
- No TLS version negotiation API.
- No OCSP stapling option.

These properties depend on the TLS backend chosen by `reqwest`. They must be configured through the underlying HTTP client stack rather than through the guard layer itself.

Best practice until such options are added:
- Pin the `reqwest` and TLS backends to known-good versions.
- Validate TLS behavior in an integration test matrix covering expected servers, intermediates, and edge-case certificates.
- Centralize TLS backend configuration at application bootstrap so downstream services share one verified transport stack.

**Section sources**
- [client.rs:90-140](file://rust/crates/server/src/secure_http/client.rs#L90-L140)
- [server Cargo.toml:35-50](file://rust/crates/server/Cargo.toml#L35-L50)
- [Cargo.toml:28-48](file://rust/Cargo.toml#L28-L48)

### Timeout Configuration

| Setting | Type / Unit | Default Behavior | Effect |
|---|---:|---|---|
| `timeout` | Milliseconds via `Duration` | Environment variable `OUTBOUND_HTTP_TIMEOUT_MS`; otherwise a constant default. | Maximum total duration for the complete request lifecycle. |
| `connect_timeout` | Seconds via `Duration` | 10 seconds default. | TCP/TLS handshake establishment timeout. |
| Per-request `timeout` | Optional via guarded request builder | Inherited from the client unless overridden. | Overrides the client-wide request deadline. |
| Redirect limit | Count | Constant maximum of five, further capped when policy is enforced. | Prevents redirect loops and excessive external hops. |
| Payload limit | Bytes | Environment variable allows override of a 50 MiB default. | Rejects responses whose declared `Content-Length` exceeds the limit. |
| DNS cache TTL | Milliseconds via `Duration` | Environment variable defaulting to a few seconds. | Controls cached address freshness. |
| DNS cache capacity | Entries | Minimum one after env parsing. | Limits memory for resolved host-to-IP mappings. |
| Idle connections per host | Connections | 32 idle connections per host by default. | Reuses established TCP connections. |
| Environment proxy respect | Boolean flag | Respects `ALL_PROXY` and related variables unless disabled. | Allows container/service-proxy routing, unless explicitly turned off. |

Timeout categories mapped to the request flow:

```mermaid
flowchart TD
  Start(["Outbound Request"]) --> Protocol["Validate http/https"]
  Protocol --> Resolve["Resolve and validate DNS"]
  Resolve --> Connect["Establish TCP + TLS connection"]
  Connect --> Handshake["TLS handshake"]
  Handshake --> Exchange["Send request and read response"]
  Exchange --> Deadline{"Within timeout?"}
  Deadline -->|No| TimeoutErr["Timeout error"]
  Deadline -->|Yes| Size["Check Content-Length"]
  Size --> TooBig{"Exceeds payload limit?"}
  TooBig -->|Yes| PayloadErr["Payload too large error"]
  TooBig -->|No| Success["Successful response"]
  TimeoutErr --> End(["End"])
  PayloadErr --> End
  Success --> End
```

**Diagram sources**
- [client.rs:15-25](file://rust/crates/server/src/secure_http/client.rs#L15-L25)
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)
- [client.rs:200-330](file://rust/crates/server/src/secure_http/client.rs#L200-L330)

Configuration notes:
- Use a smaller connect timeout for fast fail when downstream services are unreachable.
- Keep overall request timeout above connect timeout, especially over high-latency networks.
- Reduce payload limits for APIs that return bounded metadata or small payloads.
- Increase idle pool size conservatively; large pools consume file descriptors.

**Section sources**
- [client.rs:15-25](file://rust/crates/server/src/secure_http/client.rs#L15-L25)
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)
- [client.rs:121-135](file://rust/crates/server/src/secure_http/client.rs#L121-L135)
- [client.rs:200-330](file://rust/crates/server/src/secure_http/client.rs#L200-L330)

### Hostname Verification and Chain Validation
Application-level hostname verification beyond the TLS stack is not implemented as certificate pinning. Instead, the project enforces:
- Allowed protocols.
- Resolved IP address policy.
- Redirect-target policy.

Host verification is therefore primarily delegated to the HTTPS endpoint’s TLS handshake and certificate chain validation performed by the active TLS backend.

Security recommendation:
- Treat DNS and TLS separately. DNS guards reduce abuse and SSRF risk; TLS protects data-in-transit and authenticates the remote peer. Both are needed, not just one.

**Section sources**
- [client.rs:380-420](file://rust/crates/server/src/secure_http/client.rs#L380-L420)
- [resolver.rs:140-260](file://rust/crates/server/src/secure_http/resolver.rs#L140-L260)
- [ip_range.rs:240-300](file://rust/crates/server/src/secure_http/ip_range.rs#L240-L300)

### Environment Variables Summary

| Variable | Purpose | Notes |
|---|---|---|
| `OUTBOUND_HTTP_TIMEOUT_MS` | Overall request lifetime timeout | Parsed as unsigned milliseconds. |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Redirect count cap | Capped further by the internal constant when enforced. |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | Maximum declared response body size | Prevents large-response resource exhaustion. |
| `OUTBOUND_HTTP_DNS_CACHE_TTL_MS` | DNS cache entry lifetime | Nonnegative milliseconds. |
| `OUTBOUND_HTTP_DNS_CACHE_CAPACITY` | Maximum number of DNS cache entries | At least one after parsing. |
| `OUTBOUND_HTTP_RESPECT_ENV_PROXY` | Whether environment proxies apply | Can disable automatic proxy handling. |
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | Enables strict outbound access policy | Disabling sets allow-all behavior. |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Comma-separated internal host allowlist | Hostnames are normalized before matching. |

**Section sources**
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)
- [policy.rs:140-195](file://rust/crates/server/src/secure_http/policy.rs#L140-L195)

### Front-End Client Contrast
The front-end core client is distinct from the server-side secure HTTP client:
- It wraps `reqwest::Client` with a fixed request timeout.
- It does not perform SSRS/IP blocking, redirect redirection control, or DNS validation.
- It does not customize TLS configuration in the analyzed source.
- It is used for GraphQL operations and client configuration fetching in the UI layer.

For front-end HTTPS usage, TLS defaults come from the browser or WASM networking layer depending on the build target.

**Section sources**
- [front-core client.rs:95-145](file://rust/crates/front-core/src/client.rs#L95-L145)
- [front-core client.rs:145-200](file://rust/crates/front-core/src/client.rs#L145-L200)
- [front-core client_config.rs:38-85](file://rust/crates/front-core/src/client_config.rs#L38-L85)

## Dependency Analysis

### Transport and TLS Backend
The server crate enables Rustls support and integrates Tokio with Rustls for asynchronous I/O. The workspace `reqwest` is configured without default features and explicitly includes Rustls TLS support.

```mermaid
graph LR
  App["Application Code"]
  SecureClient["Server Secure HttpClient"]
  Reqwest["reqwest"]
  Rustls["rustls"]
  TokioRustls["tokio-rustls"]

  App --> SecureClient
  SecureClient --> Reqwest
  Reqwest --> Rustls
  Reqwest --> TokioRustls
```

**Diagram sources**
- [server Cargo.toml:35-50](file://rust/crates/server/Cargo.toml#L35-L50)
- [Cargo.toml:28-48](file://rust/Cargo.toml#L28-L48)

### Component Coupling
- `SecureHttpClient` depends on `GuardPolicy` for security decisions.
- `SecureHttpClient` composes `GuardedResolver`, which itself depends on `ip_range` policy logic.
- Errors and user-visible messages are centralized in `error.rs`.
- Redirect protection consults both policy and DNS cache.
- Tests exercise literal IPs, name resolution, redirection chains, and validated dialing.

```mermaid
classDiagram
  class SecureHttpClient {
    +policy()
    +config()
    +dns_cache()
    +request(method,url)
    +execute(request)
    +validated_host(hostname_or_url)
  }

  class GuardedRequest {
    +header(name,value)
    +typed_header(name,value)
    +headers(headers)
    +bearer_auth(token)
    +query(data)
    +json(value)
    +form(form)
    +body(body)
    +timeout(duration)
    +basic_auth(user,password)
    +send()
    +send_with_context(context)
  }

  class GuardedResolver {
    +resolve_validated(host)
    +resolve(name)
  }

  class DnsCache {
    +get(host)
    +insert(host,addresses)
    +len()
    +is_empty()
    +clear()
  }

  class GuardPolicy {
    +is_enforced()
    +check_address(host,address)
    +is_blocked_hostname(host)
    +from_env()
  }

  class IpRange
  class SecureHttpError

  SecureHttpClient --> GuardedRequest : builds
  SecureHttpClient --> GuardedResolver : owns
  GuardedResolver --> DnsCache : uses
  GuardedResolver --> GuardPolicy : validates
  SecureHttpClient --> GuardPolicy : enforces
  SecureHttpClient --> SecureHttpError : produces
```

**Diagram sources**
- [client.rs:80-140](file://rust/crates/server/src/secure_http/client.rs#L80-L140)
- [client.rs:380-470](file://rust/crates/server/src/secure_http/client.rs#L380-L470)
- [resolver.rs:116-260](file://rust/crates/server/src/secure_http/resolver.rs#L116-L260)
- [policy.rs:80-140](file://rust/crates/server/src/secure_http/policy.rs#L80-L140)
- [error.rs:120-230](file://rust/crates/server/src/secure_http/error.rs#L120-L230)

## Performance Considerations

### Connection Pooling
The client enables an idle connection pool with a default of 32 idle connections per host. This improves throughput for repeated outbound calls by reusing established TCP connections, avoiding repeated handshakes and three-way TCP exchanges.

Recommendations:
- Tune pool size according to observed concurrent outbound connections.
- Monitor process-level file descriptor and socket usage when increasing the pool.
- Avoid creating multiple unrelated clients with very large pools; prefer sharing the secure HTTP client.

**Section sources**
- [client.rs:98-135](file://rust/crates/server/src/secure_http/client.rs#L98-L135)

### DNS Cache
The DNS cache reduces repeated system DNS calls within its TTL window. It evicts the oldest entry when capacity is reached.

Recommendations:
- Keep TTL low enough for modern DNS infrastructures but high enough to avoid excessive queries.
- Use a reasonable cache capacity in high-throughput environments.
- Inspect cache metrics when tuning: length, hit rate, and stale resolutions.

**Section sources**
- [resolver.rs:46-115](file://rust/crates/server/src/secure_http/resolver.rs#L46-L115)

### Proxy Handling
By default, the client respects environment proxies. Disabling this avoids unintended routing through unexpected proxies, which can be important in controlled environments.

**Section sources**
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)
- [client.rs:121-135](file://rust/crates/server/src/secure_http/client.rs#L121-L135)

## Troubleshooting Guide

### Common TLS and Transport Errors
Use `SecureHttpError.outcome()` and `details()` to distinguish:
- **Blocked**: Explicitly denied by protocol, hostname, or IP policy.
- **NetworkError**: Connection, request failure, or DNS-related problems.
- **HttpError**: Successful transport operation returning a non-success HTTP status.
- **TimeoutError**: Exceeded configured timeouts.
- **OtherError**: Invalid URL, redirects, payload, or other unexpected issues.

`describe_transport` walks chained error causes, making it easier to identify root TLS or IO causes.

**Section sources**
- [error.rs:120-230](file://rust/crates/server/src/secure_http/error.rs#L120-L230)
- [error.rs:230-300](file://rust/crates/server/src/secure_http/error.rs#L230-L300)

### Redirect Problems
If an outbound request fails after following a redirect:
1. Check whether the redirect target uses HTTP or HTTPS.
2. Check whether the redirect hostname or its resolved IP is private/link-local under safe mode.
3. Verify the redirect hop count does not exceed five.
4. Inspect logs for the redacted URL and blocked reason.

**Section sources**
- [client.rs:380-420](file://rust/crates/server/src/secure_http/client.rs#L380-L420)
- [error.rs:280-300](file://rust/crates/server/src/secure_http/error.rs#L280-L300)

### DNS and SSRF Protections
Typical symptoms:
- Literal internal IPs are rejected immediately.
- Hostnames resolving to internal IPs are rejected before connection.
- Multi-record responses containing any blocked address are rejected.
- DNS cache is not populated with refused answers.

Investigation steps:
- Confirm the resolved address set and whether the target is private or link-local.
- Review environment configuration for safe mode and allowed internal hosts.
- Verify whether the hostname should be reachable through an approved tunnel or proxy.

**Section sources**
- [resolver.rs:140-260](file://rust/crates/server/src/secure_http/resolver.rs#L140-L260)
- [ip_range.rs:240-427](file://rust/crates/server/src/secure_http/ip_range.rs#L240-L427)
- [policy.rs:140-195](file://rust/crates/server/src/secure_http/policy.rs#L140-L195)

### Timeouts
Symptoms may overlap between TLS handshake, DNS, and request-body phases:
- A failing `connect_timeout` indicates the TCP/TLS connection cannot establish quickly enough.
- A failing `timeout` may indicate slow servers, large responses, or upstream stalls.
- Increasing timeouts alone should not mask infrastructure or misconfiguration issues.

Recommended approach:
- Measure latency separately for DNS, connection, TLS handshake, and application response.
- Set conservative connect and payload limits first.
- Raise overall request timeout only for documented long-running operations.

**Section sources**
- [client.rs:15-25](file://rust/crates/server/src/secure_http/client.rs#L15-L25)
- [client.rs:26-78](file://rust/crates/server/src/secure_http/client.rs#L26-L78)
- [client.rs:200-260](file://rust/crates/server/src/secure_http/client.rs#L200-L260)

### Missing TLS Capabilities
If custom CA bundles, mTLS, OCSP, pinned certificates, or TLS version restrictions are required:
- The current guard API does not expose these settings directly.
- Integrate through application configuration layers outside this module.
- Extend `SecureHttpClientConfig` or provide a pluggable HTTP client constructor where appropriate.

Do not weaken policy to work around missing TLS features. Prefer adding secure configuration to the transport layer.

**Section sources**
- [client.rs:80-140](file://rust/crates/server/src/secure_http/client.rs#L80-L140)
- [server Cargo.toml:35-50](file://rust/crates/server/Cargo.toml#L35-L50)
- [Cargo.toml:28-48](file://rust/Cargo.toml#L28-L48)

## Conclusion
The secure HTTP client prioritizes outbound destination safety through protocol, redirect, hostname, and IP validation. It delegates TLS implementation details to `reqwest` and Rustls in the analyzed snapshot. Administrators should pair:
- Strict outbound access policies via safe mode and allowed host lists.
- Correct transport configuration for TLS versions, cipher suites, certificate trust stores, and optional mutual TLS.
- Thoughtful timeout, payload, and connection-pool tuning.
- Observability around DNS resolution, redirect behavior, blocked requests, and outcome classification.

Future hardening should keep policy enforcement separate from TLS/backend configuration while exposing well-defined, auditable options for certificate management and protocol parameters.

## Appendices

### Key Types and Responsibilities

| Component | Responsibility |
|---|---|
| `SecureHttpClient` | Builds, validates, executes, and measures outbound HTTP requests. |
| `SecureHttpClientConfig` | Holds timeouts, redirect limits, payload limits, DNS cache, proxy, and pool settings. |
| `GuardPolicy` | Determines enforcement mode and allowed internal host rules. |
| `GuardedResolver` | Validates DNS answers before they are dialed. |
| `DnsCache` | Stores short-lived resolved addresses. |
| `IpRange` | Defines private, link-local, and encoded IP address rules. |
| `SecureHttpError` | Represents guard-specific and transport errors with outcome classification. |
| `GuardedRequest` | Provides guarded HTTP builder methods ending in async send operations. |

**Section sources**
- [client.rs:80-140](file://rust/crates/server/src/secure_http/client.rs#L80-L140)
- [client.rs:380-470](file://rust/crates/server/src/secure_http/client.rs#L380-L470)
- [policy.rs:80-140](file://rust/crates/server/src/secure_http/policy.rs#L80-L140)
- [resolver.rs:116-210](file://rust/crates/server/src/secure_http/resolver.rs#L116-L210)
- [ip_range.rs:240-300](file://rust/crates/server/src/secure_http/ip_range.rs#L240-L300)
- [error.rs:120-230](file://rust/crates/server/src/secure_http/error.rs#L120-L230)