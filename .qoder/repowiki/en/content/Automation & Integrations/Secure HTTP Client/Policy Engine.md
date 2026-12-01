# Policy Engine

<cite>
**Referenced Files in This Document**
- [secure_http/mod.rs](file://rust/crates/server/src/secure_http/mod.rs)
- [secure_http/policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [secure_http/resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
- [secure_http/client.rs](file://rust/crates/server/src/secure_http/client.rs)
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
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Conclusion](#conclusion)

## Introduction
This document explains the secure HTTP client policy engine used by the Rust server crate. It focuses on how policies decide whether outbound connections are allowed, how hostnames are resolved and validated against private and link-local address ranges, which protocols are permitted, and how request-time enforcement works.

The policy model is primarily host-based: an allowlist of internal hosts can be configured, the system resolves DNS to addresses, checks those addresses for dangerous categories such as loopback, cloud metadata, private LAN, or link-local networks, and blocks unauthorized requests. Protocol validation restricts network schemes to HTTP and HTTPS. DNS results are cached briefly and shared across requests to reduce resolution overhead.

Important scope clarification: this implementation defines security policy for outbound HTTP clients inside the Rust server process. It does not implement TLS cipher suite lists, custom cipher selection, or certificate authority configuration. TLS and certificate handling remain delegated to `reqwest`. Any TLS tuning must be provided through `reqwest` integration; policy-level controls in these files are restricted to protocol scheme enforcement, DNS-based address classification, redirect validation, payload sizing, timeouts, and host allowlists.

## Project Structure
The secure HTTP client lives under the Rust server’s `secure_http` module with a clear layering:

- Module entry point registers public submodules.
- Policy model holds host allowlists and enforcement mode.
- Resolver performs controlled DNS lookups, caching, and validation.
- Client builds and executes HTTP requests with preflight guards, payload limits, and redirect checks.
- IP range utilities classify addresses into private, link-local, loopback, and unresolvable categories.
- Error types provide structured failures and user-visible messages.

```mermaid
graph TB
    Client["Client<br/>Build, dispatch, enforce"] --> Resolver["Resolver<br/>DNS cache + validation"]
    Client --> Policy["Policy<br/>Host allowlist + enforcement"]
    Resolver --> Policy
    Resolver --> IpRange["IP Range Rules<br/>Private, link-local, loopback"]
    Client --> Errors["Errors<br/>Blocked, transport, invalid URL"]
    Client --> Config["Config<br/>Timeouts, redirects, payload size"]
```

**Diagram sources**
- [secure_http/mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)
- [secure_http/policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)
- [secure_http/client.rs:1-250](file://rust/crates/server/src/secure_http/client.rs#L1-L250)
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)
- [secure_http/error.rs:1-200](file://rust/crates/server/src/secure_http/error.rs#L1-L200)

**Section sources**
- [secure_http/mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)

## Core Components
- GuardPolicy: policy state describing whether enforcement is active and which internal hosts are allowed.
- GuardedResolver: DNS lookup abstraction with caching, validation, and policy inspection hooks.
- DnsCache: TTL-capacitated in-process resolver cache.
- SecureHttpClient: request builder and execution facade enforcing protocol, redirect path, payload limit, and timeout settings.
- GuardedRequest: chained builder that carries unresolved policy errors forward until send time.
- AddressCheck: result of evaluating a label/IP against blocked/allowed/unvalidatable semantics.
- SecureHttpError: unified error type including blocked transport responses.

Key configuration surfaces:
- Outbound request timeouts and connect timeouts.
- Maximum redirects capped at five.
- Maximum response payload size enforced from Content-Length when available.
- DNS cache TTL and capacity.
- Environment proxy control flag.
- Idle connection pool setting per host.

Security defaults derived from environment:
- Safe outbound HTTP mode can disable all internal host checking when disabled.
- When safe mode is enabled, only explicitly listed internal hosts are allowed; otherwise the wildcard allows everything.

**Section sources**
- [secure_http/policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)
- [secure_http/client.rs:1-250](file://rust/crates/server/src/secure_http/client.rs#L1-L250)
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)
- [secure_http/error.rs:1-200](file://rust/crates/server/src/secure_http/error.rs#L1-L200)

## Architecture Overview
The request lifecycle passes through several guarded stages before reaching the real network stack.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Client as "SecureHttpClient"
    participant GuardedReq as "GuardedRequest"
    participant Pre as "Preflight"
    participant Resolve as "GuardedResolver"
    participant Cache as "DnsCache"
    participant Network as "reqwest::Client"

    Caller->>Client: GET /resource
    Client->>GuardedReq: Build guarded request
    Caller->>GuardedReq: Configure headers/body/query
    Caller->>GuardedReq: Send()
    GuardedReq->>Pre: Preflight(url)
    Pre->>Pre: Check scheme is http or https
    Pre->>Resolve: Validate hostname via DNS
    Resolve->>Cache: Try cached addresses
    alt Cache hit and enforced
        Cache-->>Resolve: Addresses
        Resolve->>Resolve: Validate each address
    else No cache or empty answer
        Resolve->>Resolve: System DNS lookup
        Resolve->>Resolve: Validate addresses
        Resolve->>Cache: Insert short-lived result
    end
    Pre-->>GuardedReq: Validation passed
    GuardedReq->>Network: Execute request
    Network-->>GuardedReq: Response
    GuardedReq->>Client: Enforce payload limit
    Client-->>Caller: Response or SecureHttpError
```

**Diagram sources**
- [secure_http/client.rs:200-350](file://rust/crates/server/src/secure_http/client.rs#L200-L350)
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)

### Request Flow
1. The caller starts an HTTP method through `SecureHttpClient`.
2. A `GuardedRequest` is created; early URL parsing validates the scheme.
3. On send, the client runs preflight:
   - Reject non-http and non-https schemes.
   - Resolve and validate hostname through `GuardedResolver`.
4. The underlying `reqwest::Client` makes the connection.
5. If the response declares more bytes than the configured maximum payload limit, the request fails with `PayloadTooLarge`.
6. Redirects go through a custom redirect policy that also checks target scheme, bare host rules, cached addresses, and overall block status.

### Policy Inheritance
There is no multi-level policy inheritance object hierarchy. Instead, there are factory helpers and environment-driven behavior:

- `GuardPolicy::new`: normalizes a set of allowed internal host entries and sets enforcement to true unless the wildcard is present.
- `GuardPolicy::public_hosts_only`: creates an always-enforced policy with an empty allowlist, blocking most internal destinations.
- `GuardPolicy::allow_all`: disables enforcement using a wildcard internal host.
- `GuardPolicy::from_env`: reads safe-mode and host allowlist flags from environment variables.
- `SecureHttpClient::shared`: globally caches one instance built from environment.
- `SecureHttpClient::public_hosts_only`: provides a strict preset without touching process-wide singleton state.

Default configuration comes from `SecureHttpClientConfig::default`, which is extended by `from_env`. Values like timeout, max redirects, payload size, DNS TTL, and DNS capacity can be overridden by environment variables, but some are intentionally bounded (for example, max redirects cannot exceed five).

**Section sources**
- [secure_http/client.rs:1-250](file://rust/crates/server/src/secure_http/client.rs#L1-L250)
- [secure_http/policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)

## Detailed Component Analysis

### Policy Model: GuardPolicy
`GuardPolicy` represents the host allowlist and enforcement flag. Its responsibilities include:
- Normalizing input host entries, trimming whitespace, removing scheme/path/query, lowering case, and stripping IPv6 brackets.
- Determining whether enforcement is active: the presence of an explicit wildcard disables enforcement.
- Evaluating whether a hostname appears blocked.
- Delegating IP-level checks to `ip_range` utilities.
- Exposing helper methods useful during redirect validation.

Environment integration:
- Safe mode flag enables or disables guard enforcement.
- Comma-separated list of allowed internal hosts populates the allowlist.

Complexity characteristics:
- Host normalization is linear in input length.
- Host matching iterates over configured allowed entries; evaluation time is O(n) in the number of configured hosts, plus string comparisons.
- Address checking uses IP parsing and range checks defined elsewhere.

Optimization opportunities:
- If the allowed host list becomes large, consider canonicalizing exact matches into a `HashSet<String>` so membership testing is O(1) while preserving the ability to represent a global wildcard disabling guard behavior.
- Add a small fast-path for literal IP inputs when enforcement is active, bypassing full host-string normalization.

Error surface:
- Policy construction itself does not fail, but policy outcomes produce explicit allow/block decisions consumed later by the resolver and client.

```mermaid
classDiagram
    class GuardPolicy {
        - allowed_internal_hosts : Vec~String~
        - enforced : bool
        + new(entries)
        + public_hosts_only()
        + allow_all()
        + from_env()
        + is_enforced() bool
        + allowed_internal_hosts() []String
        + is_allowed_internal_host(host) bool
        + restricts_to_link_local(host) bool
        + check_address(host, address) AddressCheck
        + is_blocked_address(host, address) bool
        + is_blocked_hostname(host) bool
    }
    class AddressCheck {
        <<enum>>
        Allowed
        Blocked
        Unvalidatable
    }
    class IpRangeUtil {
        <<module>>
    }

    GuardPolicy --> AddressCheck : "returns"
    GuardPolicy --> IpRangeUtil : "delegates IP classification"
```

**Diagram sources**
- [secure_http/policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)

**Section sources**
- [secure_http/policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)

### Address Classification
Address classification is performed against known network ranges:
- Private ranges for IPv4 and IPv6.
- Link-local ranges.
- Literal parsing support for IPv4 integer forms and various numeric representations.
- An `AddressCheck` enum captures three states: allowed, blocked, and unvalidatable.

Behavioral notes:
- The implementation defines constants and bit-masking helpers rather than using a general CIDR library.
- Loopback and cloud metadata addresses fall within the private range tables.
- Link-local classification is also exposed because it can affect policy sensitivity.

Complexity:
- Each check scans the constant private/link-local arrays.
- IPv4 prefix masking is O(1); IPv6 prefix masking is O(1), both operating on fixed-size integers.

Edge cases:
- Numeric IPv4 representations require careful validation to avoid ambiguity.
- IPv6 bracketed literal form is stripped before comparison.

```mermaid
flowchart TD
    Start["Address Input"] --> Parse["Parse IPv4 or IPv6"]
    Parse --> V4{"IPv4?"}
    V4 -->|Yes| MapV4["Apply masks to private/link-local ranges"]
    V4 -->|No| MapV6["Apply masks to private/link-local ranges"]
    MapV4 --> Classify{"In blocked range?"}
    MapV6 --> Classify
    Classify -->|Yes| Block["Return Blocked"]
    Classify -->|No| Allow["Return Allowed"]
    Parse --> Unparsable["Unparsable or ambiguous"]
    Unparsable --> Unvalidatable["Return Unvalidatable"]
```

**Diagram sources**
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)

**Section sources**
- [secure_http/ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)

### DNS Resolution and Caching
`GuardedResolver` centralizes name resolution and policy checks:
- Accepts a pluggable `DnsLookup` trait, defaulting to Tokio’s asynchronous resolver.
- Uses an in-process `DnsCache` keyed by ASCII-lowercased hostnames.
- On resolution:
  - Accepts literal IP strings without further DNS work.
  - Returns cached addresses when available.
  - Performs live DNS lookup and validates every returned address.
  - Inserts valid results back into the cache.
- The custom `Resolve` adapter integrates with `reqwest::dns_resolver2`.

TTL and capacity:
- Default TTL is a short window of milliseconds to balance stability and refresh needs.
- Default capacity avoids extreme memory growth by evicting the oldest entry when the map reaches its limit.
- Manual accessors let callers inspect or clear the cache.

```mermaid
classDiagram
    class GuardedResolver {
        - policy : Arc~GuardPolicy~
        - cache : Arc~DnsCache~
        - lookup : Arc~DnsLookup~
        + resolve_validated(host) Result<Vec<SocketAddr>, SecureHttpError>
        + policy() &GuardPolicy
        + cache() &Arc~DnsCache~
        + Resolve::resolve(name) Resolving
    }
    class DnsCache {
        - entries : HashMap~String, CachedLookup~
        - ttl : Duration
        - capacity : usize
        + get(host) Option<Vec<SocketAddr>>
        + insert(host, addresses)
        + len() usize
        + clear() void
    }
    class DnsLookup {
        <<trait>>
        + lookup(host) LookupFuture
    }

    GuardedResolver --> DnsCache : "reads and writes"
    GuardedResolver --> DnsLookup : "delegates network resolution"
    GuardedResolver --> GuardPolicy : "uses for blocking"
```

**Diagram sources**
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)

**Section sources**
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)

### Client Policy Enforcement
The client performs multiple layers of enforcement around raw HTTP:

Protocol restrictions:
- Only `http` and `https` schemes are accepted. Other schemes produce a blocked error message naming the rejected scheme.
- Redirect targets are rechecked for the same scheme restriction.

Prefix guards:
- Initial URL parse failure returns an invalid URL error.
- Missing host produces an invalid URL after redacting secrets from the request log.

Resolution:
- Every request triggers preflight resolution through `GuardedResolver`, ensuring address-classification policy applies before network activity.

Redirect strategy:
- The redirect policy rejects excessive redirect chains.
- Target host literals are parsed directly and may follow or fail depending on whether they are blocked.
- Cached DNS results are consulted without performing another network lookup, but individual cached addresses still go through policy checks.

Payload safety:
- Declared `Content-Length` values exceeding the configured limit reject the response before callers receive it.

Shared client and configuration:
- `SecureHttpClient::shared` constructs one global instance initialized from environment.
- Per-call `timeout` overrides are supported through `GuardedRequest::timeout`.
- Configuration supports disabling environment proxy usage when needed.

```mermaid
flowchart TD
    Enter["New Request"] --> ParseUrl["Parse URL"]
    ParseUrl --> UrlValid{"URL valid?"}
    UrlValid -->|No| InvalidUrl["Invalid URL error"]
    UrlValid -->|Yes| SchemeCheck["Scheme is http or https?"]
    SchemeCheck -->|No| BlockedProtocol["Blocked protocol error"]
    SchemeCheck -->|Yes| Preflight["Preflight"]
    Preflight --> ResolveHostname["Resolve hostname and validate addresses"]
    ResolveHostname --> Execute["Execute through reqwest"]
    Execute --> PayloadLimit{"Declared Content-Length within limit?"}
    PayloadLimit -->|No| TooLarge["Payload too large error"]
    PayloadLimit -->|Yes| Success["Successful response"]
```

**Diagram sources**
- [secure_http/client.rs:200-350](file://rust/crates/server/src/secure_http/client.rs#L200-L350)

**Section sources**
- [secure_http/client.rs:200-350](file://rust/crates/server/src/secure_http/client.rs#L200-L350)

### Redirect Policy Sequence
```mermaid
sequenceDiagram
    participant Net as "HTTP Transport"
    participant Redir as "Redirect Policy"
    participant Policy as "GuardPolicy"
    participant Cache as "DnsCache"

    Net->>Redir: "Redirect to target"
    Redir->>Redir: "Reject if redirects exceeded"
    Redir->>Redir: "Check target scheme"
    alt Target scheme allowed
        Redir->>Redir: "Extract host"
        Redir->>Policy: "Is host blocked literal?"
        alt Host is blocked literal
            Redir-->>Net: "Stop redirect"
        else Host allowed or unknown
            Redir->>Cache: "Get cached addresses"
            alt Found and any address blocked
                Redir-->>Net: "Stop redirect"
            else No blocking evidence
                Redir-->>Net: "Follow redirect"
            end
        end
    else Target scheme disallowed
        Redir-->>Net: "Stop redirect"
    end
```

**Diagram sources**
- [secure_http/client.rs:350-500](file://rust/crates/server/src/secure_http/client.rs#L350-L500)

**Section sources**
- [secure_http/client.rs:350-500](file://rust/crates/server/src/secure_http/client.rs#L350-L500)

### API Surface: GuardedRequest
`GuardedRequest` is a typed builder carrying either a successful `reqwest::RequestBuilder` or a policy-level error. Its design ensures that early validation errors short-circuit the call chain, preventing accidental construction and execution of forbidden requests.

Supported operations include:
- Setting headers and typed headers.
- Applying bearer or basic authentication.
- Sending JSON, form-encoded bodies, or raw bodies.
- Adding query parameters.
- Overriding request-level timeout.
- Sending normally or with contextual telemetry information.

Validation timing:
- Header value parsing can produce an `InvalidHeader` error.
- Building a request delegates transport construction and deferred execution to the client, where final preflight and enforcement occur.

Contextual logging:
- Optional context enriches logs with workspace identifiers, source, user identifiers, workflow identifiers, outcome, status code, duration, and reason.

**Section sources**
- [secure_http/client.rs:500-649](file://rust/crates/server/src/secure_http/client.rs#L500-L649)

### Error Model
Errors are unified under `SecureHttpError`, which covers:
- Blocked connections, invalid URLs, DNS lookup failures, malformed headers, redirect count violations, oversized payloads, and transport errors.
- Structured helpers distinguish blocked messages from general transport errors.
- Outcome conversion helps callers categorize failures without coupling to low-level details.

Message utilities:
- Distinct messages differentiate blocked request addresses versus blocked connections discovered later during validation.
- URL redaction helpers keep sensitive paths out of logs while preserving diagnostic clarity.
- `OutboundRequestContext` models caller identity and operation lineage for auditing.

**Section sources**
- [secure_http/error.rs:1-200](file://rust/crates/server/src/secure_http/error.rs#L1-L200)

## Dependency Analysis
The secure HTTP subsystem has layered dependencies:

- `client` depends on `policy`, `resolver`, `error`, and `ip_range`.
- `resolver` depends on `policy`, `error`, and `ip_range`.
- `policy` depends only on `ip_range`; it does not depend on networking code.
- `ip_range` has no internal dependencies in the secure HTTP subsystem.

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
    Error --> Reqwest["reqwest::Error"]
```

**Diagram sources**
- [secure_http/client.rs:1-200](file://rust/crates/server/src/secure_http/client.rs#L1-L200)
- [secure_http/resolver.rs:1-100](file://rust/crates/server/src/secure_http/resolver.rs#L1-L100)
- [secure_http/policy.rs:1-50](file://rust/crates/server/src/secure_http/policy.rs#L1-L50)
- [secure_http/error.rs:1-100](file://rust/crates/server/src/secure_http/error.rs#L1-L100)

Potential circularities: none. The dependency graph is acyclic and follows a single-pass flow from high-level request handling down to address classification.

**Section sources**
- [secure_http/client.rs:1-200](file://rust/crates/server/src/secure_http/client.rs#L1-L200)
- [secure_http/resolver.rs:1-100](file://rust/crates/server/src/secure_http/resolver.rs#L1-L100)
- [secure_http/policy.rs:1-100](file://rust/crates/server/src/secure_http/policy.rs#L1-L100)
- [secure_http/error.rs:1-100](file://rust/crates/server/src/secure_http/error.rs#L1-L100)

## Performance Considerations
- DNS cache reduces repeated lookups. The cache key is lowercased, and TTL-based eviction prevents stale answers from staying forever. Capacity limits force removal of the oldest entry, keeping bounded memory use.
- Cache lookups hold a mutex, which serializes concurrent access. This is simple and safe, but high-frequency systems may benefit from a lock-free or shard-by-host cache if contention is observed.
- Host allowlist lookup is linear in the number of configured entries. Keep the configured host list small and precise.
- Address classification operates over constant-sized ranges; cost is dominated by IP parsing and string conversions.
- Redirect validation deliberately avoids additional DNS work when cached results are present, relying on policy’s `check_address` for each cached address.
- Connection pooling is configured per host, reducing socket churn for repeated outbound calls.
- Timeout and payload checks occur before or during response processing, minimizing wasted processing for obviously invalid responses.

Recommended monitoring:
- Track DNS cache size and misses.
- Monitor blocked outbound requests by category: URL invalid, blocked protocol, blocked address, DNS failure, redirect blocked, payload too large.
- Measure average latency breakdown between preflight, DNS resolution, transport I/O, and response handling.

## Troubleshooting Guide

Common symptoms and likely causes:
- “Internal IP address... is not allowed”:
  - A hostname resolved to a private, loopback, cloud metadata, or link-local address under enforced policy.
  - Either permit the expected internal host in the environment-provided allowlist or move the destination outside blocked ranges.
- “Protocol ... is not allowed. Only HTTP and HTTPS are permitted”:
  - A URL uses an unsupported scheme such as FTP or file, or a redirect changes to an unsupported scheme.
- “Maximum number of redirects exceeded”:
  - A server issued too many redirects beyond the hard-capped limit of five.
- “Response of N bytes exceeds the M byte payload limit”:
  - A response declares more bytes than configured. Adjust the configured maximum or handle upstream compression.
- “No addresses found for X” or “Failed to lookup X”:
  - DNS did not return any addresses or raised a system resolution error. Check DNS configuration and service availability.
- Blocked due to environment proxy:
  - Environment proxies were not desired for this client instance; configure the client without respecting environment proxies when building it explicitly.

Operational checks:
1. Confirm safe mode and allowed internal host configuration from environment variables.
2. Inspect whether the policy is enforced or allowing everything through wildcard behavior.
3. Verify hostname resolution independently using the same DNS configuration.
4. Test redirects by checking final URLs and their classes.
5. Compare declared response sizes against the configured payload limit.
6. Review logs enriched by `OutboundRequestContext` to identify workspace, source, user, and workflow lineage.

Configuration examples grounded in the code:
- Strict outbound client for external-only calls:
  - Use the public-hosts-only preset or create a policy with an empty host list and enforced mode.
- Allow specific internal services:
  - Provide comma-separated hostnames or IP addresses through the allowed internal hosts environment variable.
  - Normalize helpers show that entries may include schemes, ports, paths, IPv6 brackets, or plain IPs; all are reduced to lowercase normalized hosts.
- Disable safe outbound mode:
  - Set the safe-mode flag to a false-like value so the policy permits everything internally. Be cautious in production.
- Tune DNS cache:
  - Adjust cache TTL and capacity through dedicated environment variables. The minimum capacity is one.

Testing guidance:
- Unit tests already demonstrate:
  - Normalization of mixed-case hostnames, schemes, IPv6 brackets, and port suffixes.
  - Wildcard policy disabling enforcement for all checks.
  - Stubbed DNS lookups returning controlled addresses and recording observed requests.
  - Stub HTTP servers emitting redirects and declared payload sizes to verify redirect handling and payload enforcement.

When adding new tests, prefer:
- Providing a mock `DnsLookup` so tests do not touch live DNS.
- Controlling stub server responses for redirects, success paths, and oversized payloads.
- Checking both successful outcomes and `SecureHttpError` variants, especially blocked and transport-error cases.

**Section sources**
- [secure_http/policy.rs:150-258](file://rust/crates/server/src/secure_http/policy.rs#L150-L258)
- [secure_http/resolver.rs:1-200](file://rust/crates/server/src/secure_http/resolver.rs#L1-L200)
- [secure_http/client.rs:500-649](file://rust/crates/server/src/secure_http/client.rs#L500-L649)
- [secure_http/error.rs:1-200](file://rust/crates/server/src/secure_http/error.rs#L1-L200)

## Conclusion
The secure HTTP client policy engine provides defense-in-depth for outbound requests through:

- Protocol enforcement limited to HTTP and HTTPS.
- Hostname allowlisting combined with IP address classification against private, loopback, cloud metadata, and link-local ranges.
- DNS caching with configurable TTL and capacity.
- Redirect validation applied to both immediate and chained redirects.
- Payload safety based on declared response size.
- Timeouts, redirect caps, and structured error reporting.

For broader TLS security goals such as restricting cipher suites or loading custom CA certificates, integrate those requirements at the `reqwest` client-builder level. The current policy module does not expose cipher suite configuration or certificate-chain configuration. Future extensions should preserve the clean separation between policy evaluation and transport-layer setup while making newly added TLS constraints part of policy validation so developers see one consistent denial or approval signal.