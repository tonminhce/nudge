# IP Range Validation

<cite>
**Referenced Files in This Document**
- [ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
- [resolver.rs](file://rust/crates/server/src/secure_http/resolver.rs)
- [policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [mod.rs](file://rust/crates/server/src/secure_http/mod.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Configuration Examples
10. Testing SSRF Protection Scenarios
11. Conclusion

## Introduction
This document explains the repository’s outbound HTTP security controls that protect against server-side request forgery and internal network exposure. It covers:

- CIDR-like representation and matching for IPv4 and IPv6 ranges.
- Blocking private, loopback, link-local, metadata service, documentation, reserved, multicast, and unicast-zero destinations.
- Validation of direct connections against configured allowed host policies.
- Safe redirect following that validates final destination addresses when DNS resolves to internal IPs or redirects target internal hosts.
- IPv4-mapped IPv6 handling and bracketed IPv6 host handling.
- Data structures, algorithms, performance considerations, configuration options, testing guidance, and edge cases.

The implementation is written in Rust and belongs to the `secure_http` subsystem, which provides a hardened outbound HTTP client built on top of an existing HTTP stack with guard logic around parsing, DNS resolution, policy evaluation, and redirect inspection.

## Project Structure
The IP range validation and related protection features live under the server crate’s secure HTTP subsystem. The relevant modules are:

| Module | Responsibility |
| --- | --- |
| `ip_range` | CIDR-style address data, IPv4 normalization, IPv6 stripping, blocked/allowed checks, private and link-local classification |
| `resolver` | Guarded DNS resolution, DNS caching, per-address validation, hostname-to-address mapping |
| `policy` | Allowed internal host list, environment-based policy configuration, host normalization |
| `client` | HTTP client construction, protocol enforcement, preflight validation, redirect policy injection, payload limits |
| `mod` | Re-exports the four subsystem modules |

```mermaid
graph TB
    A["secure_http.mod"] --> B["client"]
    A --> C["resolver"]
    A --> D["policy"]
    A --> E["ip_range"]
    B --> C
    B --> D
    C --> D
    C --> E
    D --> E
```

**Diagram sources**
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)
- [client.rs:1-50](file://rust/crates/server/src/secure_http/client.rs#L1-L50)
- [resolver.rs:1-40](file://rust/crates/server/src/secure_http/resolver.rs#L1-L40)
- [policy.rs:1-30](file://rust/crates/server/src/secure_http/policy.rs#L1-L30)
- [ip_range.rs:1-25](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L25)

**Section sources**
- [mod.rs:1-7](file://rust/crates/server/src/secure_http/mod.rs#L1-L7)

## Core Components

### Address Representation and Range Matching

The system represents IPv4 and IPv6 ranges using small, copy-efficient CIDR-like structures. Each structure holds a numeric network identifier and a prefix length. IPv4 uses 32-bit integers and IPv6 uses 128-bit integers. Prefix masking is performed by constructing a mask from the prefix; zero prefixes match everything, and full-range prefixes match only exactly.

Key data types:

| Type | Fields | Purpose |
| --- | --- | --- |
| `CidrV4` | `network`, `prefix` | An IPv4 block stored as `u32` values |
| `CidrV6` | `network`, `prefix` | An IPv6 block stored as `u128` values |

IPv4 normalization supports several input forms:

- Plain dotted-decimal notation.
- Single integer encoding.
- Two-part decimal encodings.
- Three-part decimal encodings.
- Four-part decimal encodings.
- Leading-zero octets treated as octal when the entire part contains digits only.
- Hexadecimal octet segments prefixed by `0x`.
- Various malformed encodings return failure rather than being accepted.

These normalization rules intentionally make ambiguous or dangerous-looking IP literals fail parsing so they become “unvalidatable” addresses that are rejected by default in safe mode.

Matching works by applying a bitwise AND between the query address and the block’s prefix mask, then comparing that result to the block’s masked network identifier. For large sets of ranges, the current implementations iterate through slice entries using any-item predicate loops; there is no trie, segment tree, or binary search optimization in the shown code.

```mermaid
flowchart TD
    Start["Start range check"] --> Normalize["Convert address<br/>to numeric form"]
    Normalize --> Masking["Compute prefix mask"]
    Masking --> Compare{"Address masked equals<br/>block masked network?"}
    Compare -->|Yes| Allowed["Allowed by this block"]
    Compare -->|No| NextBlock{"More blocks?"}
    NextBlock -->|Yes| Masking
    NextBlock -->|No| Denied["Not matched by this set"]
```

**Diagram sources**
- [ip_range.rs:78-95](file://rust/crates/server/src/secure_http/ip_range.rs#L78-L95)

**Section sources**
- [ip_range.rs:1-25](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L25)
- [ip_range.rs:78-95](file://rust/crates/server/src/secure_http/ip_range.rs#L78-L95)

### Private and Link-Local Classification

The module exposes constants for commonly blocked IPv4 and IPv6 ranges. These include:

- Zero networks.
- Loopback and local-only ranges.
- RFC 1918 private networks (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`).
- Carrier-grade NAT shared-space ranges.
- Documentation and example-address ranges (`192.0.2.0/24`, `198.51.100.0/24`, `203.0.113.0/24`).
- Provider-assigned NAT testing ranges.
- Multicast and reserved upper ranges.
- IPv6 loopback and unspecified addresses.
- IPv6 unique-local addresses (`fc00::/7`, including the currently assigned `fd00::/8`).
- IPv6 link-local addresses (`fe80::/10`).
- Metadata-service and cloud-instance-metadata destinations such as `169.254.169.254`.

Private checks also treat IPv4-mapped IPv6 addresses as their mapped IPv4 equivalents. Link-local checks use a stricter subset consisting primarily of carrier-grade NAT space and IPv6 link-local prefixes. This distinction is important when an organization allows certain internal hostnames but still needs to block instance metadata endpoints and other sensitive link-local services.

```mermaid
flowchart TD
    Input["Input address"] --> Family{"IPv4 or IPv6?"}
    Family -->|IPv4| CheckV4["Check against IPv4 private/block lists"]
    Family -->|IPv6 Mapped| MapV4["Map to IPv4"]
    MapV4 --> CheckV4
    Family -->|Native IPv6| CheckV6["Check against IPv6 private/link-local lists"]
    CheckV4 --> Result["Allowed or blocked"]
    CheckV6 --> Result
```

**Diagram sources**
- [ip_range.rs:97-121](file://rust/crates/server/src/secure_http/ip_range.rs#L97-L121)

**Section sources**
- [ip_range.rs:26-77](file://rust/crates/server/src/secure_http/ip_range.rs#L26-L77)
- [ip_range.rs:97-121](file://rust/crates/server/src/secure_http/ip_range.rs#L97-L121)
- [ip_range.rs:123-174](file://rust/crates/server/src/secure_http/ip_range.rs#L123-L174)

## Architecture Overview

The outbound HTTP flow applies multiple layers of protection.

1. **Protocol checking**: Only `http:` and `https:` are allowed. Other schemes are rejected early.
2. **Host normalization**: Hosts are normalized before policy evaluation.
3. **DNS resolution and validation**: Literal IPs bypass DNS. Otherwise, DNS answers are validated per address. Unparseable addresses are rejected by default in safe mode.
4. **Redirect inspection**: Every redirect URL is checked for scheme, hostname, literal IP, and cached DNS results.
5. **Request execution**: After preflight passes, the underlying HTTP transport performs the request. Payload sizes are enforced after response reception.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Client as "SecureHttpClient"
    participant Resolver as "GuardedResolver"
    participant Policy as "GuardPolicy"
    participant DNS as "DnsLookup"
    participant Transport as "HTTP Transport"

    Caller->>Client: Outbound request
    Client->>Client: Protocol check
    Client->>Resolver: resolve_validated(host)
    alt Literal IP
        Resolver-->>Client: Validated SocketAddr
    else DNS lookup
        Resolver->>DNS: Lookup hostname
        DNS-->>Resolver: Address list
        Resolver->>Policy: Check each address
        Policy-->>Resolver: Allowed / Blocked / Unvalidatable
        Resolver->>Resolver: Cache allowed addresses
    end
    Resolver-->>Client: Resolved addresses
    Client->>Transport: Send request
    Transport-->>Client: Response
    Client->>Client: Enforce payload limit
    Client-->>Caller: Response or error
```

**Diagram sources**
- [client.rs:100-160](file://rust/crates/server/src/secure_http/client.rs#L100-L160)
- [client.rs:230-280](file://rust/crates/server/src/secure_http/client.rs#L230-L280)
- [resolver.rs:120-180](file://rust/crates/server/src/secure_http/resolver.rs#L120-L180)
- [policy.rs:65-120](file://rust/crates/server/src/secure_http/policy.rs#L65-L120)

## Detailed Component Analysis

### IP Range Module

#### Data Structures

- `CidrV4`: Represents an IPv4 network address and its prefix.
- `CidrV6`: Represents an IPv6 network address and its prefix.
- `AddressCheck`: Enumerates whether an address is `Allowed`, `Blocked`, or `Unvalidatable`.

These are all cheap-to-copy value types. They contain no heap allocations and carry only numeric fields and enum variants.

#### Public Interfaces

| Function or Constant | Purpose |
| --- | --- |
| `PRIVATE_RANGES_V4` | Static IPv4 ranges classified as private or otherwise blocked |
| `PRIVATE_RANGES_V6` | Static IPv6 ranges classified as private, loopback, unspecified, unique-local, or link-local |
| `LINK_LOCAL_RANGES_V4` | Narrower set for link-local-sensitive checks |
| `LINK_LOCAL_RANGES_V6` | IPv6 link-local range |
| `normalize_ipv4` | Parses several encoded IPv4 forms |
| `strip_ipv6_brackets` | Removes surrounding brackets from IPv6 host strings |
| `parse_host_address` | Extracts a literal `IpAddr` from a plain host string if possible |
| `check_address` | Classifies an address into allowed, blocked, or unvalidatable |
| `is_private_ip` | Convenience wrapper returning a boolean-compatible result |
| `is_link_local_ip` | Convenience wrapper with link-local semantics |
| `hostname_looks_blocked` | Quick hostname-level check based on the same rules as `check_address` |

#### Complexity

For a single address check against static constant arrays, time complexity is linear in the number of ranges evaluated:

- IPv4 private check: O(n₄).
- IPv6 private check: O(n₆).
- Combined public interface: O(n₄ + n₆), although usually one branch executes depending on family and mapping.

In the current codebase, `n₄` and `n₆` are small constants, so these operations are effectively constant-time from a practical standpoint. There is no indexing by prefix, radix trie, or segment partitioning. If an application grows to load large dynamic range sets, it should consider adding a more efficient lookup structure at the algorithm level.

#### Edge Case Handling

- IPv4-mapped IPv6 addresses are first converted to their IPv4 equivalent before private/link-local checks.
- Brackets are stripped from bracketed IPv6 host names before parsing.
- Malformed or invalid input returns `Unvalidatable` rather than false negatives. In enforced modes, this becomes blocked.
- Encoded IPv4 forms like multi-segment numeric representations and mixed hexadecimal/octetal patterns are supported where safe but deliberately cause parsing failures for out-of-range inputs.

**Section sources**
- [ip_range.rs:1-121](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L121)
- [ip_range.rs:176-222](file://rust/crates/server/src/secure_http/ip_range.rs#L176-L222)
- [ip_range.rs:224-427](file://rust/crates/server/src/secure_http/ip_range.rs#L224-L427)

### Policy Module

The policy module defines how an administrator allows selected internal hosts while rejecting others.

Key behaviors:

- Allowed entries are normalized by removing schemes, paths, ports where possible, lowercasing, and stripping IPv6 brackets.
- A special wildcard entry disables enforcement.
- Policy can be constructed programmatically with explicit allowlists or defaults.
- Environment variables control safe mode and allowed internal hosts.
- When enforcement is off, every address is immediately considered allowed.
- When enforcement is on, policy delegates to `ip_range::check_address`, with optional link-local restriction for explicitly allowlisted hosts.

Important interfaces:

| Interface | Behavior |
| --- | --- |
| `GuardPolicy::new(entries)` | Normalizes entries and enables enforcement unless the wildcard is present |
| `GuardPolicy::public_hosts_only()` | Disables internal networking by default |
| `GuardPolicy::allow_all()` | Allows all outgoing requests |
| `GuardPolicy::from_env()` | Reads safe-mode flag and allowed hostlist from environment |
| `is_enforced()` | Tells callers whether security checks must be applied |
| `check_address(host, address)` | Returns `Allowed`, `Blocked`, or `Unvalidatable` |
| `is_blocked_hostname(host)` | Checks hostname-level policy without resolving |
| `ALLOW_ALL_INTERNAL_HOSTS` | Special string that turns enforcement off |

This layer separates policy configuration from IP range matching. It also provides hostname normalization used by both resolver and policy comparisons.

**Section sources**
- [policy.rs:1-120](file://rust/crates/server/src/secure_http/policy.rs#L1-L120)
- [policy.rs:122-258](file://rust/crates/server/src/secure_http/policy.rs#L122-L258)

### Resolver Module

The resolver bridges domain names, cached DNS results, and the IP range checker.

Core responsibilities:

- Treat literal IP hosts differently from hostnames.
- Use pluggable DNS lookups, with a default implementation backed by the operating system.
- Apply policy validation to every resolved address.
- Cache address resolutions with TTL and capacity limits.
- Reject empty responses in enforced mode.
- Produce different error messages for direct request blocking versus connection-stage connection rejection.

```mermaid
flowchart TD
    Input["Host string"] --> Literal{"Is literal IP?"}
    Literal -->|Yes| ValidateLiteral["Validate without DNS"]
    Literal -->|No| CacheHit{"Cached answer exists?"}
    CacheHit -->|Yes| ValidateCache["Validate cached addresses"]
    CacheHit -->|No| ResolveRaw["Perform DNS lookup"]
    ResolveRaw --> Empty{"Any answers?"}
    Empty -->|No| NoRecords["Return lookup error"]
    Empty -->|Yes| ValidateResolved["Validate each address"]
    ValidateResolved --> Store["Insert into cache"]
    ValidateCache --> Return["Return validated addresses"]
    Store --> Return
```

**Diagram sources**
- [resolver.rs:120-180](file://rust/crates/server/src/secure_http/resolver.rs#L120-L180)
- [resolver.rs:60-120](file://rust/crates/server/src/secure_http/resolver.rs#L60-L120)

**Section sources**
- [resolver.rs:1-120](file://rust/crates/server/src/secure_http/resolver.rs#L1-L120)
- [resolver.rs:120-200](file://rust/crates/server/src/secure_http/resolver.rs#L120-L200)
- [resolver.rs:201-417](file://rust/crates/server/src/secure_http/resolver.rs#L201-L417)

### Client and Redirect Protection

The HTTP client integrates policy, resolver, and transport behavior.

Key protections:

- Protocol enforcement restricts outbound requests to HTTP and HTTPS.
- Preflight validates the original request host through the guarded resolver.
- Response payloads exceeding configured maximums are rejected.
- Redirect handling rejects non-HTTP(s) schemes.
- Redirect handler enforces a maximum redirect count.
- Redirect handler checks literal IP targets and cached DNS records before allowing redirection.
- If an address classifies as blocked during redirect processing, the redirect is stopped rather than followed.
- In enforced mode, redirect counts are capped even harder by clamping client configuration to a hard limit.

```mermaid
flowchart TD
    Start["Redirect encountered"] --> Limit{"Too many redirects?"}
    Limit -->|Yes| BlockMax["Reject due to redirect limit"]
    Limit -->|No| Scheme{"Allowed scheme?"}
    Scheme -->|No| BlockScheme["Reject disallowed redirect scheme"]
    Scheme -->|Yes| HostExtract{"Has host?"}
    HostExtract -->|No| BlockHost["Reject missing host"]
    HostExtract -->|Yes| PolicyCheck{"Policy enforced?"}
    PolicyCheck -->|No| FollowAllowAll["Follow without further checks"]
    PolicyCheck -->|Yes| Literal{"Target is literal IP?"}
    Literal -->|Yes| CheckLiteral["Check literal IP"]
    Literal -->|No| Cached{"Address in DNS cache?"}
    Cached -->|Yes| CheckCache["Check each cached address"]
    Cached -->|No| AllowRedirect["Follow redirect"]
    CheckLiteral --> FollowOrBlock{"Blocked?"}
    CheckCache --> FollowOrBlock
    FollowOrBlock -->|Blocked| BlockIP["Reject blocked IP redirect"]
    FollowOrBlock -->|Allowed| AllowRedirect
    AllowRedirect --> Continue["Continue follow"]
```

**Diagram sources**
- [client.rs:250-320](file://rust/crates/server/src/secure_http/client.rs#L250-L320)
- [client.rs:110-180](file://rust/crates/server/src/secure_http/client.rs#L110-L180)

**Section sources**
- [client.rs:1-110](file://rust/crates/server/src/secure_http/client.rs#L1-L110)
- [client.rs:230-320](file://rust/crates/server/src/secure_http/client.rs#L230-L320)
- [client.rs:320-420](file://rust/crates/server/src/secure_http/client.rs#L320-L420)

## Dependency Analysis

```mermaid
graph LR
    IP["ip_range"] --> API["Public IP check functions"]
    POL["policy"] --> IP
    RES["resolver"] --> POL
    RES --> IP
    CLI["client"] --> RES
    CLI --> POL
    CLI --> IP
```

- `policy` depends on `ip_range` for address blocking decisions.
- `resolver` depends on `policy` for host/address checks and on `ip_range` for parsing and normalization utilities.
- `client` depends on all three modules: `policy` for enforcement configuration, `resolver` for validated DNS, and `ip_range` for literal parsing and redirect host handling.
- Circular dependencies do not appear among these files; imports form a directed DAG.

**Diagram sources**
- [ip_range.rs:1-20](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L20)
- [policy.rs:1-15](file://rust/crates/server/src/secure_http/policy.rs#L1-L15)
- [resolver.rs:1-20](file://rust/crates/server/src/secure_http/resolver.rs#L1-L20)
- [client.rs:1-25](file://rust/crates/server/src/secure_http/client.rs#L1-L25)

**Section sources**
- [ip_range.rs:1-25](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L25)
- [policy.rs:1-30](file://rust/crates/server/src/secure_http/policy.rs#L1-L30)
- [resolver.rs:1-25](file://rust/crates/server/src/secure_http/resolver.rs#L1-L25)
- [client.rs:1-30](file://rust/crates/server/src/secure_http/client.rs#L1-L30)

## Performance Considerations

### Current Design

- Static const ranges avoid allocations.
- `CidrV4` and `CidrV6` are `Copy` and compact.
- DNS caching avoids repeated system lookups within the configured TTL.
- The DNS cache uses a simple hash map with capacity eviction based on insertion time.
- Address checks iterate small constant arrays.

### Measured Costs

| Operation | Current Cost | Notes |
| --- | --- | --- |
| IPv4 private/classification check | O(n₄) | n₄ is a small constant array size |
| IPv6 private/classification check | O(n₆) | n₆ is a small constant array size |
| Literal IP policy check | O(1) plus parser overhead | No DNS is needed |
| DNS lookup | Depends on resolver | Default is OS-resolver async lookup |
| Cached DNS lookup | O(k) where k is number of addresses per record | Validates each address |
| Redirect check per step | O(c) where c is cached answer count | Uses cached policy checks where available |

### Optimization Opportunities

- Replace linear scans over static ranges with prefix-indexed structures if dynamic range loading is introduced later.
- Partition IPv4/IPv6 ranges by leading bits or prefix groups for faster rejection of obvious subnets.
- Precompute masks instead of recomputing them for frequently reused ranges, although the current expressions are very fast.
- Consider batch validation APIs where many addresses are checked against the same range set.
- Keep DNS cache TTL appropriate to deployment stability requirements; too high may hide legitimate rotation, too low may increase resolver and validation overhead.
- Monitor DNS cache capacity relative to expected concurrent endpoint diversity.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Failure Categories

| Symptom | Likely Cause | Recommended Action |
| --- | --- | --- |
| Direct request to `127.0.0.1`, `169.254.169.254`, or another internal IP fails | Safe mode is enabled and the address is blocked | Confirm whether the destination should truly be reachable; if so, adjust allowed hosts or disable enforcement cautiously |
| A trusted hostname resolves to an internal IP and fails | DNS rebinding or misconfiguration caused an internal answer | Investigate DNS configuration, certificate authority behavior, or upstream proxy behavior |
| A redirect points to an internal IP or disallowed host | Redirect endpoint changed target or points to metadata/service endpoints | Inspect redirect URLs and tighten policy if automatic redirects are unsafe |
| Invalid or malformed IP strings are rejected | Normalization failed and the result is unvalidatable | Correct the input format or validate at the application boundary before calling this layer |
| Outbound requests unexpectedly connect to internal IPs | Enforcement was disabled or wildcard allow-all was used | Review `OUTBOUND_HTTP_SAFE_MODE_ENABLED` and allowed host configuration |

### Errors Observed in Tests and Code Paths

- **Blocked request message**: Returned when a directly specified literal host is blocked before DNS is necessary.
- **Connection message**: Returned when a resolved connection target is blocked.
- **Unvalidatable address message**: Returned when the address cannot be parsed and safe policy is applied.
- **No addresses found**: Returned when DNS produces an empty answer in enforced contexts.
- **Maximum redirect exceeded**: Returned when redirect chains exceed configured limits.
- **Payload too large**: Returned when the server declares a content length larger than the allowed maximum.

### Debugging Checklist

1. Check whether safe mode is enabled.
2. Verify allowed internal host entries.
3. Confirm whether the failing address is a hostname or literal IP.
4. Inspect DNS cache behavior when debugging intermittent failures.
5. Enable logging for outbound HTTP outcomes where available.
6. Test with public hosts first to confirm normal connectivity.
7. Add narrow allowlisted entries only for required internal hostnames; prefer link-local blocking whenever internal access is intentional but sensitive metadata services must remain blocked.

**Section sources**
- [resolver.rs:140-200](file://rust/crates/server/src/secure_http/resolver.rs#L140-L200)
- [client.rs:230-320](file://rust/crates/server/src/secure_http/client.rs#L230-L320)
- [client.rs:280-420](file://rust/crates/server/src/secure_http/client.rs#L280-L420)

## Configuration Examples

### Environment Variables

| Variable | Meaning | Example Values |
| --- | --- | --- |
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | Enables or disables strict outbound restrictions | `true`, `false`, `1`, `0` |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Comma-separated allowed internal hosts or literals | `internal.example,10.1.2.3,[::1]` |
| `OUTBOUND_HTTP_TIMEOUT_MS` | Overall HTTP timeout | `60000` |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Maximum redirect chain length, clamped at a hardcoded cap | `5` |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | Maximum declared response payload | `52428800` |
| `OUTBOUND_HTTP_DNS_CACHE_TTL_MS` | DNS cache lifetime | `5000` |
| `OUTBOUND_HTTP_DNS_CACHE_CAPACITY` | Maximum distinct host entries cached | `4096` |
| `OUTBOUND_HTTP_RESPECT_ENV_PROXY` | Whether environment proxies are respected | `true`, `false` |

### Programmatic Configuration

To enforce strict outbound behavior with no internal access:

- Construct the HTTP client using the public-hosts-only factory path.

To allow selected internal hosts:

- Provide specific hostnames or IPs to the policy constructor.
- Normalize hosts through the policy helper or pass normalized values.
- Leave bracketed IPv6 hostnames unbracketed internally where convenience helpers expect raw IPs.

To disable enforcement (for development or special cases):

- Configure safe mode off or supply the wildcard allowed host marker.
- Understand that this removes SSRF mitigation in the described layer.

### Allowed Ranges vs Named Hosts

The current policy module focuses on named host matching rather than configurable dynamic CIDR ranges. Therefore:

- Allow specific hostnames such as `api.internal.example`.
- Avoid relying solely on hostname normalization when internal access includes many similar subdomains.
- For fine-grained IP range policy, rely on the broader infrastructure configuration or extend policy matching to accept ranges.

**Section sources**
- [policy.rs:65-120](file://rust/crates/server/src/secure_http/policy.rs#L65-L120)
- [client.rs:40-110](file://rust/crates/server/src/secure_http/client.rs#L40-L110)

## Testing SSRF Protection Scenarios

### Direct Connection Targets

Test that the client blocks requests to:

- IPv4 loopback and link-local ranges.
- IPv4 documentation, reserved, multicast, and carrier-grade NAT ranges.
- IPv6 loopback, unspecified, unique-local, and link-local ranges.
- IPv4-mapped IPv6 forms of blocked IPv4 addresses.

Expected result: Requests should not reach internal destinations in enforced mode.

### DNS-Based SSRF

Test hostnames that resolve to internal addresses:

- Hostnames mapping to `127.0.0.1`.
- Hostnames mapping to `169.254.169.254`.
- Split-horizon or split-DNS setups returning public addresses normally and internal addresses under attack conditions.

Expected result: Every returned address is checked. Any internal address should cause rejection in enforced mode.

### Redirect Following

Test redirect chains:

- Redirect to another public site.
- Redirect to a disallowed scheme such as `ftp:` or `gopher:`.
- Redirect to a literal internal IP.
- Redirect to a hostname that resolves to an internal IP.
- Redirect chains exceeding the configured maximum.

Expected result: Invalid schemes, blocked literal IPs, blocked cached addresses, and excessive redirects must fail.

### IPv6 Deployments

Test:

- Bracketed IPv6 literals such as `[::1]` or `[fe80::1%zone]` where support varies by platform.
- Native IPv6 private ranges.
- IPv4-mapped IPv6 addresses that reference blocked IPv4 networks.
- Zone indices in IPv6 link-local addresses where applicable.

Expected result: Bracket stripping and IPv4-mapped IPv6 behavior should apply consistently according to the implementation’s parsing rules.

### Edge Cases

| Case | Behavior |
| --- | --- |
| IPv4-mapped IPv6 private address | Treated as its IPv4 equivalent and blocked where applicable |
| Bracketed IPv6 literal | Brackets removed before parsing |
| Zone index on IPv6 | Parsing depends on standard library behavior; unparseable forms become unvalidatable |
| Encoded IPv4 forms | Many encoded forms are supported; invalid forms are rejected as unvalidatable |
| Empty or null-like input | Classified as unvalidatable in enforced mode |
| Multiple DNS records | All records are validated; one internal record can reject the full answer |

**Section sources**
- [ip_range.rs:224-427](file://rust/crates/server/src/secure_http/ip_range.rs#L224-L427)
- [resolver.rs:201-417](file://rust/crates/server/src/secure_http/resolver.rs#L201-L417)
- [client.rs:250-320](file://rust/crates/server/src/secure_http/client.rs#L250-L320)

## Conclusion

The `secure_http` subsystem implements a layered defense against outbound SSRF and internal network exposure. Its core IP range logic recognizes common private, internal, link-local, metadata-service, and reserved IPv4 and IPv6 ranges, normalizes diverse IPv4 literal formats, and correctly handles IPv4-mapped IPv6 addresses. DNS resolution is guarded, cached, and validated per address. Redirect following inspects scheme, hostname, literal IPs, and cached DNS results before allowing redirects. Configuration can be strict, narrowly allowlisted, or temporarily relaxed via environment variables or explicit constructors.

For most deployments, the safest default is safe mode with a minimal allowed internal host set and link-local protection retained. Organizations with complex IPv6 deployments should test bracketed hosts, zone indices, mapped IPv4 forms, and DNS split configurations thoroughly. If dynamic IP range policy growth is anticipated, future extensions could improve range lookup performance with indexed data structures while preserving the current clear separation between policy configuration and IP matching.