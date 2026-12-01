# DNS Resolution & Allowlisting

<cite>
**Referenced Files in This Document**
- [client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [error.rs](file://rust/crates/server/src/secure_http/error.rs)
- [ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
- [mod.rs](file://rust/crates/server/src/secure_http/mod.rs)
- [policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Configuration Guide](#configuration-guide)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction

This document explains the outbound HTTP subsystem used by the server’s DNS resolver and secure HTTP client. Its primary security goal is to prevent Server-Side Request Forgery (SSRF) attacks by enforcing three layers of control:

- **Domain allowlisting:** Outbound requests are restricted to configured allowed hosts when guard mode is enabled.
- **Internal network blocking:** DNS-resolved IP addresses are checked against private, link-local, loopback, multicast, reserved, metadata-service, and other sensitive IPv4/IPv6 ranges.
- **Protocol restriction:** Only HTTP and HTTPS are permitted for outbound requests.

The resolver integrates with `reqwest` through a custom DNS resolver, so every connection—even those reached after redirects—goes through this validation pipeline. The implementation includes a process-scoped DNS cache, configurable TTLs and capacity, redirect-time safety checks, payload-size limits, structured error classification, and logging attributes suitable for monitoring blocked requests.

This system does not provide end-to-end encryption or transport verification itself; TLS configuration is delegated to the underlying HTTP transport. Instead, it focuses on where requests can be sent and which names/IPs may resolve there.

## Project Structure

The DNS allowlist and SSRF protection code lives under `secure_http`. It exposes:

- A secure HTTP client that builds, validates, executes, and monitors outbound HTTP requests.
- A guarded DNS resolver that caches results, resolves addresses safely, and enforces policy.
- An address classifier that understands IPv4 octal/hex forms, IPv6-mapped IPv4 addresses, bracketed IPv6 literals, private/public/link-local/metadata ranges, and malformed inputs.
- A guard policy derived from environment variables, host strings, URLs, and special modes such as public-only or wildcard-allow-all behavior.
- Error helpers that classify outcomes, redact request URLs, and recognize upstream blocked connection messages.

```mermaid
graph TB
  subgraph "Outbound HTTP Subsystem"
    Client["SecureHttpClient"]
    Resolver["GuardedResolver"]
    Cache["DnsCache"]
    Lookup["SystemLookup"]
    Policy["GuardPolicy"]
    IpRange["ip_range<br/>address rules"]
    Errors["SecureHttpError<br/>outcome helpers"]
  end

  Client --> Policy
  Client --> Resolver
  Client --> Errors

  Resolver --> Policy
  Resolver --> Cache
  Resolver --> Lookup
  Resolver --> IpRange

  Policy --> IpRange
```

**Diagram sources**
- [client.rs:20-110](file://rust/crates/server/src/secure_http/client.rs#L20-L110)
- [resolver.rs:40-120](file://rust/crates/server/src/secure_http/resolver.rs#L40-L120)
- [ip_range.rs:24-170](file://rust/crates/server/src/secure_http/ip_range.rs#L24-L170)
- [policy.rs:40-115](file://rust/crates/server/src/secure_http/policy.rs#L40-L115)
- [error.rs:10-50](file://rust/crates/server/src/secure_http/error.rs#L10-L50)

**Section sources**
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)

## Core Components

### GuardPolicy

`GuardPolicy` stores the normalized allowlist of internal hosts and an enforcement flag.

Key behaviors:

- **Normalization:** Host entries accept plain names, full URLs, bracketed IPv6 literals, and IP strings with ports. Ports, schemes, paths, query strings, and brackets are stripped before matching. Values are lowercased.
- **Wildcard behavior:** If the allowlist contains a wildcard entry, guard enforcement is disabled globally. This makes it possible to relax the policy rather than bypassing the entire security layer at runtime.
- **Construction modes:**
  - `new(entries)` parses and filters empty values, then disables enforcement if a wildcard appears.
  - `public_hosts_only()` creates an enforced policy with no internal host allowlist.
  - `allow_all()` sets a wildcard allowlist and disables enforcement.
- **Environment loading:** `from_env()` reads safe-mode and allowlist variables. When safe mode is disabled, the policy allows all internal hosts. Otherwise it loads a comma-separated list of allowed internal hosts.
- **Link-local restriction:** Even for allowlisted hosts, link-local/private metadata addresses remain blocked. This prevents accidental access to instance metadata services like `169.254.169.254`.

```mermaid
flowchart TD
  Start(["Construct GuardPolicy"]) --> Normalize["Normalize host entries"]
  Normalize --> HasWildcard{"Wildcard entry present?"}
  HasWildcard -->|Yes| DisableEnforcement["Disables enforcement"]
  HasWildcard -->|No| EnforceMode["Enables enforcement"]
  DisableEnforcement --> End(["Allowed"])
  EnforceMode --> End
```

**Diagram sources**
- [policy.rs:45-115](file://rust/crates/server/src/secure_http/policy.rs#L45-L115)

### ip_range Address Classifier

The address module defines the security-sensitive IP ranges and classification logic.

Protected categories include:

- IPv4:
  - All zero
  - Loopback (`127.0.0.0/8`)
  - Private RFC 1918 classes, including classful-private-like ranges handled here
  - Carrier-grade NAT space
  - Link-local (`169.254.0.0/16`)
  - Documentation/test ranges (`192.0.0.0/24`, `198.18.0.0/16`, `198.51.100.0/24`, `203.0.113.0/24`)
  - Shared/shared-exchange ranges
  - Multicast and reserved upper ranges
  - Cloud provider metadata endpoints
- IPv6:
  - Loopback
  - Unspecified address
  - Unique local
  - Link-local
  - IPv4-mapped IPv6 equivalents of the above IPv4 blocks

Important classification types:

| Result | Meaning |
|---|---|
| `Allowed` | The address is public enough or otherwise acceptable. |
| `Blocked` | The address matches a protected range and should deny the connection. |
| `Unvalidatable` | The input cannot be reliably parsed or interpreted as an IP address. This is conservative and typically treated as a denial path. |

Malformed IPv4 encodings—hex prefixes, leading octal digits, ambiguous partial octets, out-of-range octets, too many parts—are either rejected entirely or treated as invalid for safety.

```mermaid
flowchart TD
  Input(["Address string"]) --> StripBrackets["Strip '[' ']' brackets"]
  StripBrackets --> IsIPv6{"Contains ':' ?"}
  IsIPv6 -->|Yes| TryV6["Try parsing IPv6"]
  TryV6 --> V6Ok{"Parsed successfully?"}
  V6Ok -->|Yes| ClassifyV6["Classify as public or protected"]
  V6Ok -->|No| MaybePublic["Treat unparseable IPv6-like label as non-blocked for hostname matching"]
  IsIPv6 -->|No| ParseV4["Normalize IPv4 form"]
  ParseV4 --> V4Ok{"Normalized to valid IPv4?"}
  V4Ok -->|Yes| ClassifyV4["Classify as public or protected"]
  V4Ok -->|No| Unvalidatable["Return Unvalidatable"]
  ClassifyV4 --> Outcome["Allowed, Blocked, or link-local override"]
  ClassifyV6 --> Outcome
  MaybePublic --> Outcome
```

**Diagram sources**
- [ip_range.rs:30-170](file://rust/crates/server/src/secure_http/ip_range.rs#L30-L170)
- [ip_range.rs:220-310](file://rust/crates/server/src/secure_http/ip_range.rs#L220-L310)

### DnsCache

`DnsCache` is a shared, capacity-limited, TTL-bounded cache keyed by the lowercase version of the queried host.

Behavior highlights:

- Entries are stored with their resolved socket addresses and insertion time.
- On read, expired entries are removed.
- On write, once capacity is reached, the oldest entry is evicted before inserting a new one.
- Methods return safe defaults under lock contention rather than panicking.
- Lock granularity is simple but protects all internal state with a single `Mutex`.

Complexity considerations:

- Read operation: O(1) average hash-map lookup plus O(n) comparison cost only when finding the oldest entry for eviction. In practice, most operations are constant time except during capacity-triggered eviction.
- Space complexity: Proportional to the configured cache capacity, where each key contributes at least its host name and timestamp overhead plus its saved address vector.

```mermaid
flowchart TD
  GetStart["get(host)"] --> LowerKey["Lowercase host key"]
  LowerKey --> LockGet["Lock entries and lookup key"]
  LockGet --> Found{"Entry found?"}
  Found -->|No| Miss["Return None"]
  Found -->|Yes| CheckTTL{"Still within TTL?"}
  CheckTTL -->|Yes| CloneAddrs["Clone cached addresses"]
  CheckTTL -->|No| Expire["Remove expired entry"]
  Expire --> ReturnNone["Return None"]
  CloneAddrs --> ReturnAddrs["Return cached addresses"]
```

**Diagram sources**
- [resolver.rs:52-114](file://rust/crates/server/src/secure_http/resolver.rs#L52-L114)

### GuardedResolver

`GuardedResolver` orchestrates DNS resolution, caching, validation, and policy enforcement.

Main methods:

- `resolve_validated(host)`: Returns validated socket addresses or a blocked/unvalidated error.
- `validate(host, label)`: Applies policy to either the original host name or a concrete IP string depending on the call site.
- `validate_all(host, addresses)`: Ensures every returned DNS record passes the address classifier.
- `Resolve::resolve(name)`: Implements `reqwest`'s resolver integration.

Resolution order:

1. If the input is a literal IP address, validate immediately without DNS.
2. If the host exists in the DNS cache, use cached addresses and still validate them when enforcement is enabled.
3. Otherwise perform a raw lookup via the configured DNS backend.
4. Treat empty answers as a lookup error.
5. Validate every returned address.
6. Insert fresh results into the cache.
7. Return the addresses to the caller.

```mermaid
sequenceDiagram
  participant Caller as "Caller"
  participant Client as "SecureHttpClient"
  participant Resolver as "GuardedResolver"
  participant Cache as "DnsCache"
  participant Backend as "DnsLookup"

  Caller->>Client: Send HTTP request
  Client->>Resolver: resolve_validated(host)
  Resolver->>Cache: get(lowercase host)
  alt Cached hit
    Cache-->>Resolver: addresses
    Resolver->>Resolver: validate when enforced
    Resolver-->>Client: Ok(addresses)
  else Cache miss
    Resolver->>Backend: lookup(host)
    Backend-->>Resolver: SocketAddr list
    Resolver->>Resolver: validate every address
    Resolver->>Cache: insert addresses
    Resolver-->>Client: Ok(addresses)
  end
```

**Diagram sources**
- [resolver.rs:116-200](file://rust/crates/server/src/secure_http/resolver.rs#L116-L200)
- [client.rs:270-310](file://rust/crates/server/src/secure_http/client.rs#L270-L310)

### SecureHttpClientConfig and SecureHttpClient

`SecureHttpClientConfig` controls timeouts, redirect limits, payload limits, DNS cache settings, proxy behavior, and HTTP pool reuse. Defaults emphasize safety:

| Setting | Default value | Purpose |
|---|---:|---|
| `timeout` | 60 seconds | Overall request timeout |
| `connect_timeout` | 10 seconds | TCP/TLS connect deadline |
| `max_redirects` | 5 | Prevent redirect-based SSRF chains |
| `max_payload_bytes` | 50 MB | Limit response body size based on declared length |
| `dns_cache_ttl` | 5 seconds | Revalidate DNS frequently |
| `dns_cache_capacity` | 4096 | Keep a large per-process cache of resolved addresses |
| `respect_env_proxy` | true | Honor HTTP(S)_PROXY unless explicitly disabled |
| `pool_idle_per_host` | 32 | Reuse idle connections across frequent calls |

`SecureHttpClient` wraps `reqwest::Client` and attaches:

- The guard policy.
- The guarded DNS resolver via `dns_resolver2`.
- A custom redirect policy that also checks redirected targets.
- A request builder pipeline that constructs requests and records structured tracing information.

It provides constructors for normal use, public-hosts-only mode, environment-driven construction, and a shared singleton scoped to the current process.

**Section sources**
- [client.rs:20-110](file://rust/crates/server/src/secure_http/client.rs#L20-L110)
- [client.rs:185-270](file://rust/crates/server/src/secure_http/client.rs#L185-L270)
- [client.rs:310-360](file://rust/crates/server/src/secure_http/client.rs#L310-L360)

## Architecture Overview

The complete outbound-request flow is:

```mermaid
flowchart LR
  App["Application or SSO handler"] --> Builder["Request builder<br/>Method + URL + headers"]
  Builder --> PreFlight["Preflight<br/>Protocol + host + DNS"]
  PreFlight --> GuardCheck["Allowlist + IP range check"]
  GuardCheck --> Reqwest["reqwest::Client"]
  Reqwest --> Redirect["Redirect policy"]
  Redirect --> GuardCheck
  Redirect --> Response["HTTP response"]
  Response --> PayloadLimit["Payload size limit"]
  PayloadLimit --> Result["Success or SecureHttpError"]
```

**Diagram sources**
- [client.rs:230-360](file://rust/crates/server/src/secure_http/client.rs#L230-L360)
- [client.rs:330-390](file://rust/crates/server/src/secure_http/client.rs#L330-L390)

Validation occurs at multiple points:

1. **URL parsing:** Invalid URLs become `InvalidUrl` errors.
2. **Protocol check:** Only `http:` and `https:` are accepted.
3. **DNS preflight:** `preflight` asks the guarded resolver to resolve and validate the original host.
4. **Connection-level validation:** The custom DNS resolver applies policy and IP range checks to every resolved address.
5. **Redirect validation:** Redirect targets are checked for protocol, host presence, literal IPs, and cached IP addresses.
6. **Response handling:** Declared payload lengths exceeding the configured limit fail with `PayloadTooLarge`.
7. **Transport error mapping:** Upstream connection errors containing blocked-address messages are converted into `Blocked` errors.

## Detailed Component Analysis

### Domain Allowlisting Enforcement

The system does not implement a traditional domain-name wildcard syntax. Instead, the allowlist works at the level of normalized host labels:

- Normalized hosts are compared exactly after lowercasing and stripping scheme/port/path/brackets.
- There is no explicit suffix-match operator such as `.example.com`.
- Wildcard functionality is limited to the global `*` sentinel, which disables enforcement entirely.
- IP addresses can be added directly into the allowlist because normalization accepts bare IP strings.

This means a production deployer should add only the precise hostnames or IPs intended for outbound use. The safest operational mode is `public_hosts_only()`, where any internal destination—including private RFC 1918 and loopback addresses—is denied unless the entire guard is turned off by enabling the wildcard behavior or disabling safe mode.

```mermaid
flowchart TD
  Entry["Allowlist entry"] --> NormalizeHost["Strip scheme/port/path/brackets"]
  NormalizeHost --> ToLower["Lowercase host string"]
  ToLower --> MatchExact{"Exactly equals target host?"}
  MatchExact -->|Yes| Allowed["Allow internal host"]
  MatchExact -->|No| DenyNormal["Deny under enforced mode"]
```

**Diagram sources**
- [policy.rs:7-44](file://rust/crates/server/src/secure_http/policy.rs#L7-L44)
- [policy.rs:100-115](file://rust/crates/server/src/secure_http/policy.rs#L100-L115)

**Section sources**
- [policy.rs:12-115](file://rust/crates/server/src/secure_http/policy.rs#L12-L115)

### Internal Network Blocking

The resolver treats almost every well-known non-public IP block as blocked. The tests explicitly validate blocking for:

- `0.0.0.0/8`
- `10.0.0.0/8`
- `100.64.0.0/10`
- `127.0.0.0/8`
- `169.254.0.0/16`
- `172.16.0.0/12`
- `192.0.0.0/24`
- `192.0.2.0/24`
- `192.168.0.0/16`
- `198.18.0.0/16`
- `198.51.100.0/24`
- `203.0.113.0/24`
- Multicast and reserved upper ranges
- IPv6 loopback, unspecified, unique local, and link-local ranges

Metadata service detection is particularly important: cloud instance metadata endpoints such as `169.254.169.254` are blocked even when a host is allowlisted. This reduces SSRF risk where an attacker supplies a legitimate domain that resolves unexpectedly to a cloud controller address.

The same set of protections apply to IPv4-mapped IPv6 addresses, preventing attackers from encoding blocked IPv4 addresses inside IPv6 notation.

```mermaid
classDiagram
  class IpClassifier {
    +is_private_addr(addr) bool
    +is_link_local_addr(addr) bool
    +check_address(host, restricted_to_link_local) AddressCheck
    +normalize_ipv4(input) Option<Ipv4Addr>
    +strip_ipv6_brackets(host) str
    +parse_host_address(host) Option<IpAddr>
  }

  class RangeSets {
    +PRIVATE_RANGES_V4 : array
    +PRIVATE_RANGES_V6 : array
    +LINK_LOCAL_RANGES_V4 : array
    +LINK_LOCAL_RANGES_V6 : array
  }

  IpClassifier --> RangeSets : "uses"
```

**Diagram sources**
- [ip_range.rs:30-170](file://rust/crates/server/src/secure_http/ip_range.rs#L30-L170)
- [ip_range.rs:220-310](file://rust/crates/server/src/secure_http/ip_range.rs#L220-L310)

**Section sources**
- [ip_range.rs:24-170](file://rust/crates/server/src/secure_http/ip_range.rs#L24-L170)
- [ip_range.rs:220-427](file://rust/crates/server/src/secure_http/ip_range.rs#L220-L427)
- [resolver.rs:160-200](file://rust/crates/server/src/secure_http/resolver.rs#L160-L200)

### DNS Cache Poisoning Mitigation

The resolver mitigates several DNS poisoning and rebinding patterns:

1. **All answers are validated:** Even if a domain normally resolves to a public IP, if any answer in the response maps to a protected address, the whole result is rejected.
2. **Cache is rechecked on redirects:** Redirect handling uses the shared `DnsCache` and refuses redirect targets whose cached addresses fall into blocked ranges.
3. **Short TTL default:** The DNS TTL defaults to 5 seconds, reducing the window in which an attacker could alter DNS records between the initial request and follow-up usage.
4. **Literal IP bypass prevention:** Literal IP destinations skip DNS lookups but still pass through policy validation.
5. **Eviction under pressure:** Evicting the oldest entry helps bound memory, but the resolver remains defensive because every live DNS response is revalidated.

This is best-effort defense. The safest configuration is to run with an enforced policy so that only known public destinations and explicitly allowlisted private hosts can be reached.

```mermaid
flowchart TD
  Start(["DNS answer received"]) --> Empty{"Any addresses?"}
  Empty -->|No| Error["Reject with lookup error"]
  Empty -->|Yes| Iterate["Iterate every address"]
  Iterate --> Check["Validate address against policy and ranges"]
  Check --> AnyBad{"Any blocked/unvalidatable address?"}
  AnyBad -->|Yes| Reject["Block whole answer"]
  AnyBad -->|No| CacheInsert["Insert into DNS cache"]
  CacheInsert --> Accept["Accept addresses"]
```

**Diagram sources**
- [resolver.rs:130-175](file://rust/crates/server/src/secure_http/resolver.rs#L130-L175)
- [client.rs:340-390](file://rust/crates/server/src/secure_http/client.rs#L340-L390)

**Section sources**
- [resolver.rs:116-200](file://rust/crates/server/src/secure_http/resolver.rs#L116-L200)
- [resolver.rs:201-417](file://rust/crates/server/src/secure_http/resolver.rs#L201-L417)
- [client.rs:340-390](file://rust/crates/server/src/secure_http/client.rs#L340-L390)

### DNS over HTTPS / DNS over TLS

In this codebase, **DNS over HTTPS and DNS over TLS are not implemented directly**. The DNS resolution mechanism uses the Rust standard library resolver exposed through Tokio: `tokio::net::lookup_host`.

HTTPS for outbound HTTP connections is unrelated to how the DNS name is resolved. The HTTP transport handles TLS termination after DNS has resolved the host. Therefore, the DNS query itself can use the operating system’s resolver configuration unless a separate environment DNS proxy intercepts it.

If you need DNS encryption, integrate it at a different layer:

- Configure the operating system or container environment to use a DNS-over-HTTPS/DNS-over-TLS resolver.
- Replace the custom `DnsLookup` trait implementation with a wrapper around an encrypted DNS client.
- Inject that wrapper through `SecureHttpClient::with_lookup`.

```mermaid
flowchart TD
  App["Application"] --> SecureClient["SecureHttpClient"]
  SecureClient --> GResolver["GuardedResolver"]
  GResolver --> SystemLookup["SystemLookup<br/>Tokio std net resolver"]
  SystemLookup --> OsDns["Operating system resolver"]
  SecureClient --> HttpLayer["HTTP layer<br/>TLS terminated at endpoint"]
```

[No diagram sources needed since this diagram shows conceptual behavior, not direct code wiring]

**Section sources**
- [resolver.rs:30-48](file://rust/crates/server/src/secure_http/resolver.rs#L30-L48)

### Timeout Handling and Fallback Behavior

Timeouts and fallback characteristics:

- **Connect timeout:** Configurable via `connect_timeout`, defaulting to 10 seconds.
- **Overall timeout:** Configurable via `timeout`, defaulting to 60 seconds.
- **Request-level override:** Individual `GuardedRequest` instances can supply their own per-request timeout.
- **DNS timeout:** Not explicitly overridden in the shown code; DNS lookups use the Tokio resolver’s default behavior. Long or malicious DNS responses can therefore block longer than the HTTP timeout unless the OS resolver is configured differently.
- **Redirect fallbacks:** Redirects beyond the maximum count produce a `MaxRedirects` error. Non-HTTP/S protocols in redirects are blocked.
- **Transport errors:** Connection failures, timeouts, and HTTP status codes are mapped to `SecureHttpError`.
- **No automatic retry:** There is no built-in retry-on-DNS-failure policy. Failure is surfaced to the caller.

Monitoring is provided through structured tracing attributes: method, host, redacted URL, workspace context, source label, outcome, status, duration in milliseconds, and blocked reason.

**Section sources**
- [client.rs:20-110](file://rust/crates/server/src/secure_http/client.rs#L20-L110)
- [client.rs:200-310](file://rust/crates/server/src/secure_http/client.rs#L200-L310)
- [client.rs:310-410](file://rust/crates/server/src/secure_http/client.rs#L310-L410)
- [error.rs:105-170](file://rust/crates/server/src/secure_http/error.rs#L105-L170)

### Dynamic Allowlist Updates

The current implementation does not expose dynamic reloading. The main dynamic features available are:

- Environment-driven creation of policies and client configurations.
- Process-scoped shared HTTP client construction using `OnceLock`.
- Global DNS cache reset through `clear()`.
- Per-request host validation through `validated_host(hostname_or_url)`.
- Replacement of the DNS lookup backend through the `DnsLookup` trait and `with_lookup`.

If you need runtime reloadable allowlists, extend `GuardPolicy` to hold its entries behind a synchronized data structure and replace policy references at application boundaries. Avoid holding mutable configuration behind shared references used concurrently by many HTTP clients without proper synchronization.

```mermaid
stateDiagram-v2
  [*] --> Constructed
  Constructed --> Resolving : "resolve(host)"
  Resolving --> Validated : "addresses allowed"
  Resolving --> Blocked : "policy or range check failed"
  Resolving --> CacheMiss : "no cached records"
  CacheMiss --> Resolving : "raw lookup"
  Validated --> Cached : "insert in DnsCache"
  Cached --> Resolving : "next request in TTL window"
  Blocked --> [*]
```

**Diagram sources**
- [resolver.rs:130-200](file://rust/crates/server/src/secure_http/resolver.rs#L130-L200)

**Section sources**
- [client.rs:150-230](file://rust/crates/server/src/secure_http/client.rs#L150-L230)
- [resolver.rs:52-114](file://rust/crates/server/src/secure_http/resolver.rs#L52-L114)

## Dependency Analysis

```mermaid
graph TB
  ClientMod["client.rs"] --> ResolverMod["resolver.rs"]
  ClientMod --> PolicyMod["policy.rs"]
  ClientMod --> ErrorMod["error.rs"]
  ClientMod --> IpRangeMod["ip_range.rs"]
  ResolverMod --> PolicyMod
  ResolverMod --> ErrorMod
  ResolverMod --> IpRangeMod
  PolicyMod --> IpRangeMod
```

**Diagram sources**
- [client.rs:1-30](file://rust/crates/server/src/secure_http/client.rs#L1-L30)
- [resolver.rs:1-20](file://rust/crates/server/src/secure_http/resolver.rs#L1-L20)
- [policy.rs:1-15](file://rust/crates/server/src/secure_http/policy.rs#L1-L15)

Coupling observations:

- `SecureHttpClient` depends on both `GuardPolicy` and `GuardedResolver`, giving it broad view into policy state, DNS cache state, and request outcomes.
- `GuardedResolver` couples policy, DNS cache, and the pluggable DNS backend behind `Arc` references to enable sharing across HTTP client instances.
- `ip_range` is a reusable primitive used by policy, resolver, client, and tests, keeping address semantics consistent across the subsystem.
- `SecureHttpError` centralizes user-visible diagnostics and outcome classification.
- External coupling is primarily with `reqwest`, Tokio, and the operating system resolver.

Potential circular dependencies: none are visible among these modules. `secure_http/mod.rs` simply re-exports the submodule names.

**Section sources**
- [client.rs:1-30](file://rust/crates/server/src/secure_http/client.rs#L1-L30)
- [resolver.rs:1-20](file://rust/crates/server/src/secure_http/resolver.rs#L1-L20)
- [policy.rs:1-15](file://rust/crates/server/src/secure_http/policy.rs#L1-L15)
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)

## Performance Considerations

### Frequent DNS Lookups

Use the shared client wherever possible:

```text
SecureHttpClient::shared()
```

This returns a process-wide instance constructed from environment settings and caches the HTTP client, policy, resolver, and DNS cache.

If you need per-call configuration, construct `SecureHttpClient` once and reuse it. Avoid constructing a new client per request if the policy allows, because doing so repeatedly rebuilds HTTP pools and resolvers.

Key performance settings:

| Goal | Setting | Guidance |
|---|---|---|
| Reduce repeated DNS queries | `dns_cache_ttl` | Increase cautiously; higher values increase exposure to stale DNS records. |
| Reduce cache churn under load | `dns_cache_capacity` | Increase for environments resolving thousands of distinct domains. |
| Reduce TCP/TLS setup cost | `pool_idle_per_host` | Increase for high-throughput egress with long-lived connections. |
| Reduce latency spikes | `connect_timeout` | Tune conservatively; very small values may cause false negatives under transient load. |
| Bound request lifetime | `timeout` | Use per-request overrides for batch jobs with different SLAs. |

### Cache Complexity

- Lookup: O(1) average-time dictionary operation.
- Insertion: O(1) average-time insertion plus O(n) eviction scan only when capacity is reached.
- Memory: O(n) where n is the number of unique cached host keys.
- Thread safety: Single mutex protects the map. Under high contention, concurrent callers wait for one holder. If DNS cache throughput becomes critical, consider replacing the shared lock with a segmented or sharded design, but be careful about consistency between validation and caching.

### Redirect Overhead

Every redirect target undergoes host extraction, protocol validation, literal IP checking, and optional DNS/cache validation. This is intentional to prevent redirect-based SSRF, but it adds per-hop work. Keep `max_redirects` low in production to avoid redirect storms.

### Logging Cost

When a full `OutboundRequestContext` is supplied, each outbound request logs structured attributes and outcome metrics. For extremely high-frequency calls, consider reducing log verbosity or filtering at the tracing layer rather than building unnecessary context objects.

## Configuration Guide

### Environment Variables

| Variable | Type | Default | Description |
|---|---|---:|---|
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | Boolean | True | Enables guard enforcement when truthy. Disabled enables wildcard-allow-all behavior. |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Comma-separated host list | None | Normalized internal hosts allowed when safe mode is enabled. |
| `OUTBOUND_HTTP_TIMEOUT_MS` | Milliseconds | 60,000 | HTTP overall request timeout. |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Count | 5 | Maximum number of redirects. Capped by the internal maximum. |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | Bytes | 52,428,800 | Maximum accepted declared response payload size. |
| `OUTBOUND_HTTP_DNS_CACHE_TTL_MS` | Milliseconds | 5,000 | DNS cache entry lifetime. |
| `OUTBOUND_HTTP_DNS_CACHE_CAPACITY` | Count | 4,096 | DNS cache maximum entry count. Minimum is 1. |
| `OUTBOUND_HTTP_RESPECT_ENV_PROXY` | Boolean | True | Honor `HTTP_PROXY`/`HTTPS_PROXY`; disable by setting to false. |

### Construction Patterns

Pattern | Behavior | Use case
---|---|---
`SecureHttpClient::from_env()` | Loads policy and client settings from environment | Standard application initialization
`SecureHttpClient::public_hosts_only()` | Blocks all internal/hostnames outside public addresses | Production hardening
`SecureHttpClient::shared()` | Creates one process-scoped client from environment | Reused across handlers/services
`SecureHttpClient::with_lookup(policy, config, lookup)` | Injects a custom DNS resolver | Testing or encrypted DNS integrations

Example configuration concepts:

- **Strict production deployment:**
  - Enable safe mode.
  - Set allowed internal hosts to only known service discovery names.
  - Keep redirect count at 5 or lower.
  - Keep DNS TTL short.
  - Monitor blocked outcomes.

- **Development deployment:**
  - Disable safe mode or allow all hosts if debugging internal workflows.
  - Log outcome details to understand allowed vs blocked decisions.
  - Remember this mode intentionally weakens SSRF protection.

**Section sources**
- [policy.rs:66-115](file://rust/crates/server/src/secure_http/policy.rs#L66-L115)
- [client.rs:60-110](file://rust/crates/server/src/secure_http/client.rs#L60-L110)
- [client.rs:185-215](file://rust/crates/server/src/secure_http/client.rs#L185-L215)

## Troubleshooting Guide

### Blocked Requests

A blocked request usually indicates one of:

- The destination hostname resolves to a private, link-local, loopback, metadata, multicast, or reserved IP.
- The destination hostname is considered internal by the guard policy and was not explicitly allowlisted.
- A redirect target resolves to a prohibited address.
- A literal IP was supplied and is in a protected range.
- Safe mode is enabled and the domain is not in the allowlist.

Messages come from structured helpers and may refer to either:

- `"Request to internal IP address ... is not allowed"`
- `"Connection to internal IP address ... is not allowed"`
- `"Protocol ... is not allowed. Only HTTP and HTTPS are permitted."`
- `"Request to unvalidatable IP address ... is not allowed."`

Detection helper:

```text
SecureHttpError.is_blocked()
```

Outcome classification:

```text
SecureHttpError.outcome() == OutboundRequestOutcome::Blocked
```

### No Addresses Found

An empty DNS response produces a lookup error with text indicating that no addresses were found. This can occur for:

- DNS misconfiguration.
- Missing internal service discovery records.
- Short-lived caches combined with DNS flapping.
- Stubbed test lookups returning no records.

### Unvalidatable Addresses

Unparseable or ambiguous host-like strings do not automatically succeed. They are often classified as unvalidatable and then denied. Examples include malformed IPv4 forms, missing octets, out-of-range integers, and unrecognized representations.

Debugging steps:

1. Inspect the blocked message and extract the failing address.
2. Determine whether it came from the original host or a redirect.
3. Check the effective `GuardPolicy`:
   - Is enforcement enabled?
   - Does the allowlist contain the exact normalized host?
   - Was a global wildcard applied?
4. Validate DNS output separately for the affected domain.
5. Check the DNS cache TTL and capacity if responses appear inconsistent.
6. Review `trusted_internal_host` configuration and confirm the expected DNS records resolve publicly.
7. Temporarily switch to the public-hosts-only policy to verify whether the failure is due to internal classification.

Monitoring approach:

Enable structured tracing through `execute_with_context` and filter logs for:

- `outcome=blocked`
- Reason fields containing internal or unvalidatable address messages
- High-duration DNS lookups that may indicate DNS-layer problems
- Redacted URLs preserving only origin and path

**Section sources**
- [error.rs:10-50](file://rust/crates/server/src/secure_http/error.rs#L10-L50)
- [error.rs:105-170](file://rust/crates/server/src/secure_http/error.rs#L105-L170)
- [client.rs:230-310](file://rust/crates/server/src/secure_http/client.rs#L230-L310)
- [resolver.rs:160-200](file://rust/crates/server/src/secure_http/resolver.rs#L160-L200)

## Conclusion

The outbound DNS resolver and secure HTTP client protect the Nudge server against SSRF through layered validation:

- Only `http:` and `https:` are permitted.
- Every DNS response is validated before being cached or passed to the HTTP transport.
- Protected IP ranges are broadly defined and cover private, link-local, loopback, metadata, multicast, documentation, reserved, and IPv4-mapped IPv6 addresses.
- Redirect targets inherit the same strictness.
- Allowlisted internal hosts are supported, but link-local and metadata addresses remain blocked for those hosts.
- The DNS cache is small-by-default, short-lived, capacity-bound, and process-shared.
- Error and tracing utilities make blocked requests observable without leaking sensitive URL parts.

The most robust posture is to operate in enforced mode with explicit allowlists, monitor blocked outcomes, review DNS records regularly, and replace the default system resolver only when encrypted DNS must be controlled by the application rather than the environment.