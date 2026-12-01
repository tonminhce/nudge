# SMTP Configuration & Providers

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/email/mod.rs)
- [config.rs](file://rust/crates/server/src/email/config.rs)
- [smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [queue.rs](file://rust/crates/server/src/email/queue.rs)
- [worker.rs](file://rust/crates/server/src/email/worker.rs)
- [service.rs](file://rust/crates/server/src/email/service.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [SMTP Transport Protocol](#smtp-transport-protocol)
6. [Authentication Methods](#authentication-methods)
7. [TLS, SSL, and Certificate Security](#tls-ssl-and-certificate-security)
8. [Connection Environment Variables](#connection-environment-variables)
9. [Provider-Specific Setup](#provider-specific-setup)
10. [Queues, Backoff, and Throughput](#queues-backoff-and-throughput)
11. [Runtime Lifecycle and Lifecycle Management](#runtime-lifecycle-and-lifecycle-management)
12. [Configuration Validation](#configuration-validation)
13. [Troubleshooting Guide](#troubleshooting-guide)
14. [Security Best Practices](#security-best-practices)
15. [Performance Considerations](#performance-considerations)
16. [Conclusion](#conclusion)

## Introduction
This document explains how Nudge’s email system sends transactional messages through its SMTP transport. It covers supported authentication methods, TLS behavior, certificate handling, environment configuration, retry and queue backoff, provider guidance for common services, validation behavior, troubleshooting, and security best practices.

The implementation supports two high-level delivery modes:
- Logger driver: prints emails to logs instead of sending them; useful during development or when no external mail server is available.
- SMTP driver: connects to an SMTP server over TCP and performs the full SMTP handshake, optional STARTTLS upgrade, optional authentication, and RFC 822 message delivery.

There is also a persistent Redis-backed queue mode that can enqueue and asynchronously deliver emails if enabled at runtime; otherwise, calls fall back to direct delivery.

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [service.rs:1-100](file://rust/crates/server/src/email/service.rs#L1-L100)

## Project Structure
Nudge’s email subsystem lives under `rust/crates/server/src/email` and is composed of small, focused modules:

- `config`: Parsed configuration structures, environment variable loading, driver selection, and display/redaction helpers.
- `smtp`: The raw SMTP client with TCP connection, optional TLS upgrade, EHLO capability discovery, authentication negotiation, and message framing.
- `sender`: Driver dispatch, retry logic, exponential backoff, and conversion between module-specific errors.
- `queue`: Redis-backed queue data structures, Lua scripts, job serialization, retry delay helpers, and delivery constants.
- `worker`: Persistent worker process that owns a Redis lease, claims jobs, renews leases, delivers messages, and marks completed or failed outcomes.
- `service`: Runtime initialization, configuration storage, envelope/header construction, direct and queued delivery entry points.

```mermaid
graph TB
  Service["service.rs<br/>Init, global config, build/deliver API"]
  Sender["sender.rs<br/>Retry, backoff, driver dispatch"]
  Config["config.rs<br/>EmailSendConfig, SmtpTransportOptions"]
  SMTP["smtp.rs<br/>TCP, TLS, EHLO, AUTH, DATA"]
  Queue["queue.rs<br/>Redis jobs, Lua scripts, retries"]
  Worker["worker.rs<br/>Lease loop, renew, deliver"]

  Service --> Sender
  Sender --> Config
  Sender --> SMTP
  Service --> Worker
  Worker --> Queue
  Worker --> Sender
```

**Diagram sources**
- [service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)
- [sender.rs:1-120](file://rust/crates/server/src/email/sender.rs#L1-L120)
- [config.rs:1-100](file://rust/crates/server/src/email/config.rs#L1-L100)
- [smtp.rs:1-60](file://rust/crates/server/src/email/smtp.rs#L1-L60)
- [queue.rs:1-80](file://rust/crates/server/src/email/queue.rs#L1-L80)
- [worker.rs:1-80](file://rust/crates/server/src/email/worker.rs#L1-L80)

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)

## Core Components
| Component | Responsibility | Key Behavior |
|---|---|---|
| `EmailDriver` | Selects logger or SMTP delivery | Parses uppercase drivers, defaults to logger when unset. |
| `EmailSendConfig` | Process-wide email settings | Holds driver, `from_name`, `from_address`, and optional SMTP transport. |
| `SmtpTransportOptions` | Per-smtp connection options | Host, port, optional credentials, TLS flags, greeting name. |
| `SmtpError` | Low-level SMTP protocol/TLS/I/O errors | Separates I/O, protocol, TLS, and unsupported-auth failures. |
| `SendMailOptions` | Message payload for SMTP | From, recipients, subject, plain text, HTML. |
| `EmailSendError` | Delivery-layer failure wrapper | Wraps missing options, configuration problems, and SMTP errors. |
| `RedisEmailQueue` | Redis-backed durable queue | Enqueue, claim, renew, release, complete, fail, prune using Lua scripts. |
| `EmailWorker` | Background delivery loop | Acquires a Redis worker lease, polls due jobs, renews lease, applies retry delays. |

**Section sources**
- [config.rs:12-100](file://rust/crates/server/src/email/config.rs#L12-L100)
- [smtp.rs:14-48](file://rust/crates/server/src/email/smtp.rs#L14-L48)
- [sender.rs:12-35](file://rust/crates/server/src/email/sender.rs#L12-L35)
- [queue.rs:220-290](file://rust/crates/server/src/email/queue.rs#L220-L290)
- [worker.rs:31-60](file://rust/crates/server/src/email/worker.rs#L31-L60)

## Architecture Overview
High-level delivery flows depend on whether queues are installed.

```mermaid
sequenceDiagram
  participant App as "Application"
  participant Service as "email::service"
  participant Worker as "email::worker"
  participant Queue as "redis email queue"
  participant Sender as "email::sender"
  participant SMTP as "remote SMTP server"

  App->>Service: Build and request delivery
  alt Queue not installed or unavailable
    Service->>Sender: send_with_retry(config, message)
    Sender->>SMTP: Connect, EHLO, optional TLS/AUTH, MAIL/RCPT/DATA
    SMTP-->>Sender: Success or error
    Sender-->>Service: Result
  else Queue installed
    Service->>Worker: enqueue_transactional_email(job)
    Worker->>Queue: enqueue job
    Note over Worker,Queue: Later, worker leases and claims work
    Worker->>Sender: Deliver claimed job once per attempt
    Sender->>SMTP: Same SMTP pipeline
    SMTP-->>Worker: Success or transient failure
    Worker->>Queue: Complete or schedule retry/fail
  end
```

**Diagram sources**
- [service.rs:40-120](file://rust/crates/server/src/email/service.rs#L40-L120)
- [worker.rs:61-160](file://rust/crates/server/src/email/worker.rs#L61-L160)
- [sender.rs:120-190](file://rust/crates/server/src/email/sender.rs#L120-L190)
- [smtp.rs:340-560](file://rust/crates/server/src/email/smtp.rs#L340-L560)

**Section sources**
- [service.rs:20-160](file://rust/crates/server/src/email/service.rs#L20-L160)
- [worker.rs:61-240](file://rust/crates/server/src/email/worker.rs#L61-L240)

## SMTP Transport Protocol
The SMTP client follows these steps:

1. Resolve host and connect via async `TcpStream`.
2. If configured for implicit TLS (port 465), wrap immediately.
3. Read the `220` banner.
4. Send `EHLO`.
5. If explicit TLS was requested and the server advertises `STARTTLS`, negotiate `STARTTLS`.
6. Optionally authenticate if credentials are provided and the server advertises `AUTH`.
7. Send `MAIL FROM`, one or more `RCPT TO`, then `DATA`.
8. Encode the full RFC 822 MIME message and terminate with `.`.
9. Expect `250` success, then optionally `QUIT`.

```mermaid
flowchart TD
  Start(["Connect"]) --> ImplicitTls{"Port is 465?"}
  ImplicitTls -->|Yes| WrapTls["Wrap TcpStream with TLS"]
  ImplicitTls -->|No| PlainSocket["Keep plain TCP socket"]
  WrapTls --> Banner["Read 220"]
  PlainSocket --> Banner
  Banner --> Ehlo["Send EHLO"]
  Ehlo --> StartTls{"Need STARTTLS?"}
  StartTls -->|Yes| Upgrade["Negotiate STARTTLS"]
  StartTls -->|No| AuthCheck{"Has credentials?"}
  Upgrade --> EhloAgain["Re-send EHLO after STARTTLS"]
  EhloAgain --> AuthCheck
  AuthCheck -->|Yes| NegotiateAuth["Authenticate via LOGIN or PLAIN"]
  AuthCheck -->|No| MailFrom["MAIL FROM"]
  NegotiateAuth --> MailFrom
  MailFrom --> Recipients["RCPT TO for each recipient"]
  Recipients --> Data["DATA body"]
  Data --> Quit["Optional QUIT"]
  Quit --> Done(["Done"])
```

**Diagram sources**
- [smtp.rs:340-460](file://rust/crates/server/src/email/smtp.rs#L340-L460)

Key characteristics:

- The client sets Nagle off (`nodelay(true)`), which reduces latency but does not imply connection reuse.
- TLS uses rustls with a root certificate store extended from webPKI roots; there is no custom CA bundle configuration path.
- The greeting identity is taken from the transport `name` option, falling back to the machine hostname and then to `localhost` internally by EHLO generation behavior.
- Each successful send opens a new TCP session and closes it after the SMTP transaction. There is no connection pool in the SMTP client.

**Section sources**
- [smtp.rs:340-520](file://rust/crates/server/src/email/smtp.rs#L340-L520)

## Authentication Methods
The SMTP client supports only the authentication methods advertised and explicitly handled by its capability check:

| Method | Support | How It Works | Requirements |
|---|---:|---|---|
| LOGIN | Yes | Uses `AUTH LOGIN`, followed by base64-encoded username, then base64-encoded password. | Server must advertise both `AUTH` and `LOGIN`. |
| PLAIN | Yes | Sends a zero-byte-separated string `<null><user><null><password>` encoded in base64 via `AUTH PLAIN`. | Server must advertise `AUTH` but not necessarily `LOGIN`; falls back to PLAIN when LOGIN is absent. |
| CRAM-MD5 | No | Not implemented. | Do not configure credential-based delivery expecting CRAM-MD5 to work. |
| SCRAM, XOAUTH2, others | No | Only LOGIN and PLAIN are explicitly negotiated. | Use providers supporting LOGIN or PLAIN on the configured SMTP endpoint. |

Priority rules:

- If both `AUTH LOGIN` and another form like `AUTH PLAIN` are advertised, the code prefers LOGIN first.
- If only PLAIN is advertised, it uses PLAIN.
- If `AUTH` is not advertised, authentication cannot proceed and the call returns `AuthUnsupported`.

```mermaid
flowchart TD
  HasAuth["Credentials provided?"] -->|No| SkipAuth["Skip AUTH"]
  HasAuth -->|Yes| SupportsLogin{"Server advertises AUTH + LOGIN?"}
  SupportsLogin -->|Yes| TryLogin["Use AUTH LOGIN"]
  SupportsLogin -->|No| SupportsPlain{"Server advertises AUTH + PLAIN?"}
  SupportsPlain -->|Yes| TryPlain["Use AUTH PLAIN"]
  SupportsPlain -->|No| Error["Return AuthUnsupported"]
  SkipAuth --> Next["Continue MAIL/RCPT/DATA"]
  TryLogin --> Next
  TryPlain --> Next
  Error --> Abort["Abort send"]
```

**Diagram sources**
- [smtp.rs:360-420](file://rust/crates/server/src/email/smtp.rs#L360-L420)

**Section sources**
- [smtp.rs:360-420](file://rust/crates/server/src/email/smtp.rs#L360-L420)

## TLS, SSL, and Certificate Security
### Connection modes
| Mode | Trigger | Meaning |
|---|---|---|
| Implicit TLS / “SSL” | Port is `465` | Wrap TCP in TLS before the SMTP banner. |
| Explicit TLS / STARTTLS | Default for ports other than `465` | Connect plaintext, read banner, send `EHLO`, then negotiate `STARTTLS` when advertised. |
| Plaintext | `EMAIL_SMTP_NO_TLS` is truthy | Forces non-TLS, disables secure wrapping and ignores STARTTLS upgrades. |

### Current behavior details
- Port `465` implies `secure = true`.
- Setting `EMAIL_SMTP_NO_TLS=true` forces `secure=false` and `ignore_tls=true`.
- There is no `require_tls` setting populated from environment variables.
- TLS uses rustls with the platform webPKI roots plus additional webPKI roots added at startup.
- Client certificates and custom CA stores are not configurable.
- Certificate verification relies on rustls’ default hostname validation using the configured host.
- The implementation intentionally contains no flag for ignoring all certificate validation globally.

```mermaid
flowchart TD
  Env["Load EMAIL_SMTP_*"] --> PortCheck{"Port == 465?"}
  PortCheck -->|Yes| SecureFlag["secure=true"]
  PortCheck -->|No| InsecureDefault["secure=false<br/>ignore_tls=false"]
  SecureFlag --> UseTls["Use tls_connector() with webPKI roots"]
  InsecureDefault --> NoTlsFlag{"EMAIL_SMTP_NO_TLS=true?"}
  NoTlsFlag -->|Yes| DisableTls["secure=false<br/>ignore_tls=true"]
  NoTlsFlag -->|No| MaybeStartTls["Use STARTTLS if advertised"]
  DisableTls --> End(["Plaintext-only delivery"])
  MaybeStartTls --> StartTlsNeg["STARTTLS if server allows"]
  StartTlsNeg --> End
```

**Diagram sources**
- [config.rs:70-150](file://rust/crates/server/src/email/config.rs#L70-L150)
- [smtp.rs:140-210](file://rust/crates/server/src/email/smtp.rs#L140-L210)

**Important limitation:** The current code paths do not expose a runtime configuration to accept invalid certificates, pin a specific server certificate, or load custom CA bundles. Avoid configuring `EMAIL_SMTP_NO_TLS` in production unless you fully understand the risks.

**Section sources**
- [config.rs:70-150](file://rust/crates/server/src/email/config.rs#L70-L150)
- [smtp.rs:140-210](file://rust/crates/server/src/email/smtp.rs#L140-L210)

## Connection Environment Variables
The following environment variables control email behavior. Missing or invalid combinations are rejected during parsing where applicable.

| Variable | Type | Required | Default | Description |
|---|---|---:|---|---|
| `EMAIL_DRIVER` | `LOGGER` or `SMTP` | No | `LOGGER` | Selects logger or SMTP delivery. |
| `EMAIL_FROM_NAME` | String | Optional | `Felix from Twenty` | Display name used in SMTP `From` header. |
| `EMAIL_FROM_ADDRESS` | Email address | Optional | `noreply@yourdomain.com` | Address used in SMTP `From` header. |
| `EMAIL_SMTP_HOST` | Hostname | When driver is SMTP | None | SMTP server hostname. |
| `EMAIL_SMTP_PORT` | Number | When driver is SMTP | `587` | SMTP server port. `465` enables implicit TLS. |
| `EMAIL_SMTP_USER` | String | Optional | None | SMTP username. Must be paired with password to enable credentials. |
| `EMAIL_SMTP_PASSWORD` | Secret | Optional | None | SMTP password. Only effective together with user. |
| `EMAIL_SMTP_NO_TLS` | Boolean-like string | Optional | Not set | Disables implicit TLS and ignore STARTTLS; use with caution. |
| `EMAIL_SMTP_NAME` | String | Optional | Derived from environment/host | HELO/EHLO identity. Falls back to OS hostname, and EHLO ultimately uses a built-in fallback. |

Parsing rules:

- Values are trimmed before evaluation.
- `EMAIL_SMTP_NO_TLS` accepts `true`, `TRUE`, and `1` as truthy.
- Invalid driver strings return `InvalidDriver`.
- When driver is SMTP but host/port are absent or invalid, `MissingHostAndPort` is returned.
- Debug formatting redacts `SmtpAuth.user` and `SmtpAuth.pass`.

**Section sources**
- [config.rs:10-100](file://rust/crates/server/src/email/config.rs#L10-L100)
- [config.rs:100-200](file://rust/crates/server/src/email/config.rs#L100-L200)
- [config.rs:200-220](file://rust/crates/server/src/email/config.rs#L200-L220)
- [config.rs:240-409](file://rust/crates/server/src/email/config.rs#L240-L409)

## Provider-Specific Setup
The following tables are operational guides based directly on the supported configuration primitives: SMTP host/port, LOGIN/PLAIN authentication, and implicit TLS or STARTTLS behavior.

### Gmail SMTP
- Use Google’s app passwords when authenticating with a username/password flow.
- Typical modern Gmail SMTP endpoint:
  - Host: `smtp.gmail.com`
  - Port: `465` for implicit TLS, or `587` for STARTTLS.
- Recommended driver settings:
  - `EMAIL_DRIVER=SMTP`
  - `EMAIL_FROM_ADDRESS` should match your Google workspace policy if required.
  - Configure user and password/app password.
- Keep TLS enabled. Do not set `EMAIL_SMTP_NO_TLS=true`.
- If login fails, verify that the account allows less secure or app-password authentication according to Google’s current policies.

**Note:** Confirm the provider requirements before deployment, because provider policies change over time and may require OAuth rather than traditional SMTP credentials.

### SendGrid
- Many deployments should prefer SendGrid’s HTTP API rather than SMTP.
- If using SendGrid SMTP:
  - Host: `smtp.sendgrid.net`
  - Port: `587` for STARTTLS, or provider-specific alternative depending on account configuration.
  - Username and API-key-style password are often required by older SendGrid SMTP accounts.
- Keep TLS enabled and ensure the endpoint advertises LOGIN or PLAIN.

### Amazon SES
- Use SES SMTP endpoints in your AWS region.
- Typical settings:
  - Region endpoint such as `email-smtp.<region>.amazonaws.com`.
  - Port `465` for implicit TLS or `587` for STARTTLS.
- Credentials should come from IAM SMTP users created per SES recommendations.
- Keep TLS enabled.

### Microsoft 365
- Use Microsoft 365 SMTP endpoints according to organization policy.
- Commonly:
  - Host: `smtp.office365.com`
  - Port `587` with STARTTLS, or provider-selected secure options.
- Modern Microsoft environments frequently prefer OAuth-based integration; legacy SMTP may be disabled by administrator policy.
- Ensure LOGINS or PLAIN is supported where credentials are supplied.

### Custom Internal SMTP Server
- Provide `EMAIL_SMTP_HOST` and `EMAIL_SMTP_PORT`.
- For internal MTAs behind firewalls, use the MTA’s documented host, port, and authentication method.
- Prefer implicit TLS on `465` when supported, or STARTTLS on `587`.
- Never disable TLS unless the transport is secured by a mutually trusted internal network and compliance permits plaintext delivery.

**Section sources**
- [config.rs:60-160](file://rust/crates/server/src/email/config.rs#L60-L160)
- [smtp.rs:340-420](file://rust/crates/server/src/email/smtp.rs#L340-L420)

## Queues, Backoff, and Throughput
### Direct SMTP Delivery
Direct delivery retries up to four attempts per send call:

| Parameter | Value | Meaning |
|---|---:|---|
| `EMAIL_SEND_RETRY_LIMIT` | `3` | Number of extra attempts beyond the first. |
| `EMAIL_SEND_ATTEMPTS` | `4` | Total attempt budget consumed by `send_with_retry`. |
| `EMAIL_SEND_RETRY_BACKOFF_STRATEGY` | `exponential` | Backoff grows exponentially. |
| Initial delay | `5_000` ms | Base delay at attempt index `0`. |
| Jitter fraction | `0.5` | Random factor halves the jitter range and applies a jittered multiplier. |
| Final upper bound | `40_000` ms in tested assertions | Demonstrates capped growth under observed test jitter. |

Backoff behavior summary:

- Attempt `0`: base delay.
- Subsequent attempts double the previous base, with random jitter within the configured band.
- Delays are applied only between failures.

```mermaid
flowchart TD
  Attempt0["Attempt 0<br/>base ~5s ± jitter"] --> Decision0{"Success?"}
  Decision0 -->|Yes| Exit["Exit successfully"]
  Decision0 -->|No| Wait0["Sleep ~5s ± jitter"]
  Wait0 --> Attempt1["Attempt 1<br/>base ~10s ± jitter"]
  Attempt1 --> Decision1{"Success?"}
  Decision1 -->|Yes| Exit
  Decision1 -->|No| Wait1["Sleep ~10s ± jitter"]
  Wait1 --> Attempt2["Attempt 2<br/>base ~20s ± jitter"]
  Attempt2 --> Decision2{"Success?"}
  Decision2 -->|Yes| Exit
  Decision2 -->|No| Wait2["Sleep ~20s ± jitter"]
  Wait2 --> Attempt3["Attempt 3<br/>base ~40s ± jitter"]
  Attempt3 --> Exit
```

**Diagram sources**
- [sender.rs:25-120](file://rust/crates/server/src/email/sender.rs#L25-L120)
- [sender.rs:200-317](file://rust/crates/server/src/email/sender.rs#L200-L317)

### Redis Queue and Worker
When the email worker is installed, delivery is asynchronous and durable over Redis:

- Default poll interval: `250ms`.
- Lease length for workers: `30_000ms`.
- Lease renewal interval: `10s`.
- Queue concurrency constant exists but is not used to spawn multiple workers concurrently in the analyzed code.
- Queue pruning runs every `300s`.
- Job completion and failure histories have retention seconds/count configuration values.
- Retry scheduling inside the queue uses the same backoff helper with `5_000ms` initial delay and `0.5` jitter.

Important limits:

- `EmailQueueError::NotConfigured`, `NotRunning`, and closed/timeout states exist, meaning queue operations can fail without a running queue.
- When queuing is unavailable, service layer fallback triggers immediate background delivery.
- The worker uses a single persistent delivery configuration derived from `EmailSendConfig`.

**Section sources**
- [queue.rs:1-80](file://rust/crates/server/src/email/queue.rs#L1-L80)
- [queue.rs:220-450](file://rust/crates/server/src/email/queue.rs#L220-L450)
- [worker.rs:1-120](file://rust/crates/server/src/email/worker.rs#L1-L120)
- [worker.rs:201-320](file://rust/crates/server/src/email/worker.rs#L201-L320)

## Runtime Lifecycle and Lifecycle Management
The email subsystem exposes:

- `init_from_env()` loads configuration and records it into a process-global storage while logging driver and address information.
- `deliver(...)` and related helpers build messages and send them directly.
- `enqueue_transactional_email(...)` delegates to a Redis-backed queue if installed, otherwise spawns a background task for direct delivery.
- `install(redis, config)` installs the worker and starts a background loop holding a worker lease.
- `shutdown()` asks the worker to stop and waits up to the default drain timeout, normally `30s`.

```mermaid
stateDiagram-v2
  [*] --> Initialized
  Initialized --> Running : "install()"
  Running --> Leased : "acquire worker lease"
  Leased --> Processing : "claim job"
  Processing --> Completed : "send success"
  Processing --> RetryScheduled : "transient failure"
  Processing --> Failed : "max attempts"
  RetryScheduled --> Processing : "leased again later"
  Completed --> Running
  Failed --> Running
  Running --> ShutdownRequested : "shutdown()"
  ShutdownRequested --> Finished : "drain finishes"
  Finished --> [*]
```

**Diagram sources**
- [worker.rs:61-160](file://rust/crates/server/src/email/worker.rs#L61-L160)
- [service.rs:140-210](file://rust/crates/server/src/email/service.rs#L140-L210)

**Section sources**
- [service.rs:100-210](file://rust/crates/server/src/email/service.rs#L100-L210)
- [worker.rs:61-240](file://rust/crates/server/src/email/worker.rs#L61-L240)

## Configuration Validation
Validation occurs primarily during configuration construction:

- Invalid `EMAIL_DRIVER` raises `InvalidDriver`.
- SMTP driver requires both host and a usable port.
- Non-empty trimming prevents accidental whitespace pollution.
- `false`, `0`, and `yes` do not treat `EMAIL_SMTP_NO_TLS` as disabling TLS.
- Empty or missing credentials do not silently create empty auth pairs.
- Debug and logging output redacts sensitive fields.
- A missing SMTP section when using SMTP driver causes delivery to report `MissingSmtpOptions`.

Best practices derived from the validator behavior:

- Always supply both user and password for authenticated SMTP.
- Prefer standard ports to avoid special-case TLS inference confusion.
- Do not rely on missing values to derive credentials; validate externally.
- Treat configuration errors as startup issues so the application can fail fast.

**Section sources**
- [config.rs:240-409](file://rust/crates/server/src/email/config.rs#L240-L409)
- [sender.rs:12-35](file://rust/crates/server/src/email/sender.rs#L12-L35)

## Troubleshooting Guide
| Symptom | Likely Cause | What to Check | Resolution |
|---|---|---|---|
| `Invalid email driver` | Misconfigured `EMAIL_DRIVER` | Verify exact value is `LOGGER` or `SMTP`. | Correct the environment value. |
| `SMTP driver requires host and port to be defined` | Missing host, invalid port, or driver selected without SMTP settings | Check `EMAIL_SMTP_HOST` and `EMAIL_SMTP_PORT`. | Provide host and a valid numeric port. |
| `the smtp server does not support authentication` | No `AUTH` advertisement or unsupported mechanism | Inspect SMTP capabilities. | Use LOGIN or PLAIN-capable server or switch providers. |
| TLS handshake fails | Wrong port, wrong SNI host, unsupported cipher, outdated stack | Use `465` for implicit TLS or `587` with STARTTLS; verify hostname matches certificate. | Adjust host/port or update rust/webPKI support. |
| STARTTLS unexpectedly ignored | `EMAIL_SMTP_NO_TLS=true` set | Check TLS toggle environment variable. | Remove or disable the flag. |
| Login works but messages are refused later | MAIL/RCPT/DATA rejection, sender not allowed, rate limit | Check server reply codes after `MAIL FROM`, `RCPT TO`, and `DATA`. | Validate domain reputation, sender allowlist, and quotas. |
| Messages never appear in queue | Queue not installed, Redis unavailable, or serialization failure | Inspect worker install status and Redis connectivity. | Install worker with Redis URL and proper permissions. |
| Queued messages stall | Redis worker lost lease, network outage, long-running processing | Inspect lease renewal logs and Redis health. | Restart worker or fix Redis/network issues. |
| Emails sent too slowly | New TCP/TLS session per message; no connection pooling | Review throughput expectations. | Scale producers and backend capacity; consider provider batch APIs where supported. |

**Section sources**
- [smtp.rs:14-48](file://rust/crates/server/src/email/smtp.rs#L14-L48)
- [sender.rs:12-35](file://rust/crates/server/src/email/sender.rs#L12-L35)
- [queue.rs:80-160](file://rust/crates/server/src/email/queue.rs#L80-L160)
- [worker.rs:160-240](file://rust/crates/server/src/email/worker.rs#L160-L240)

## Security Best Practices
1. **Prefer TLS by default**
   - Use implicit TLS on port `465` or STARTTLS on `587`.
   - Do not enable `EMAIL_SMTP_NO_TLS` in production.

2. **Do not hardcode credentials**
   - Set `EMAIL_SMTP_USER` and `EMAIL_SMTP_PASSWORD` through secure secret management.
   - Avoid logging or debugging transports that render secrets; the current debug formatter redacts auth fields, which is good practice.

3. **Least privilege SMTP identities**
   - Use dedicated SMTP accounts per service.
   - Limit quota and permitted relay scope where possible.

4. **Validate endpoints**
   - Pin configuration to stable provider endpoints rather than accepting unknown hosts.
   - DNS resolution should be monitored separately for outages.

5. **Audit provider capabilities**
   - Ensure the SMTP endpoint actually supports LOGIN or PLAIN.
   - If only PLAIN is offered, understand that the entire base64 token contains identity and secret bytes across the wire, though TLS protects that transmission.

6. **Credential exposure safeguards**
   - Avoid storing credentials in application source code.
   - Avoid printing full `EmailSendConfig` or `SmtpTransportOptions` in logs.
   - The current `Debug` implementations intentionally redact passwords.

7. **Certificate trust chain**
   - Trust the system or operator-managed trust store.
   - Do not implement certificate-pinning bypasses unless there is an approved internal CA strategy.

8. **Queue credentials and Redis security**
   - Redis connection settings are managed separately from the email module but should use encryption, network isolation, access controls, and rotation.
   - Treat stored jobs and receipts as sensitive until expiration.

**Section sources**
- [config.rs:12-70](file://rust/crates/server/src/email/config.rs#L12-L70)
- [config.rs:350-409](file://rust/crates/server/src/email/config.rs#L350-L409)
- [queue.rs:220-330](file://rust/crates/server/src/email/queue.rs#L220-L330)

## Performance Considerations
- **No SMTP connection pooling**: Each message establishes a TCP connection and completes a full SMTP session. High-throughput workloads will pay TLS and TCP handshake costs per message.
- **No concurrent SMTP channel reuse**: The transport does not multiplex sessions.
- **Async I/O**: Tokio streams avoid blocking threads, improving scalability compared to synchronous I/O.
- **Retry behavior**: Up to four attempts per send call, with exponential backoff, can add several seconds for transient failures.
- **Queue mode**: The analyzed worker code does not expose a configurable concurrency multiplier in the inspected constants. A single persistent worker claims jobs sequentially.
- **Recommended tuning approaches**:
  - Increase producer-side parallelism carefully to avoid overwhelming SMTP providers.
  - Use provider APIs with batching where available instead of SMTP per-message calls.
  - Monitor Redis queue backlog, worker lease duration, and SMTP latency.
  - Avoid enabling plaintext unless it is operationally necessary and security-approved.

Current relevant constants:

| Constant | Value | Usage |
|---|---:|---|
| `EMAIL_SEND_RETRY_LIMIT` | `3` | Retries beyond first attempt. |
| `EMAIL_SEND_ATTEMPTS` | `4` | Maximum send attempts. |
| `EMAIL_QUEUE_CONCURRENCY` | `1` | Concurrency constant; not used directly to spawn workers in this code path. |
| `EMAIL_QUEUE_LEASE_MS` | `30_000` | Redis lease duration. |
| `EMAIL_QUEUE_POLL_INTERVAL` | `250` ms | Poll gap when no work. |
| `EMAIL_QUEUE_PRUNE_INTERVAL` | `300` s | History cleanup frequency. |

**Section sources**
- [sender.rs:12-120](file://rust/crates/server/src/email/sender.rs#L12-L120)
- [queue.rs:1-40](file://rust/crates/server/src/email/queue.rs#L1-L40)
- [worker.rs:1-40](file://rust/crates/server/src/email/worker.rs#L1-L40)

## Conclusion
Nudge’s email system provides a straightforward, explicit SMTP implementation covering LOGOUT-less handshakes, STARTTLS upgrades, LOGIN/PLAIN authentication, and RFC 822 delivery. Configuration is driven by environment variables with clear parsing and validation, and retries provide resilience against transient upstream failures.

For production setups:

- Use SMTP with TLS enabled.
- Configure LOGIN or PLAIN-compatible providers.
- Do not use CRAM-MD5, as it is unsupported.
- Avoid disabling TLS.
- Manage credentials securely outside source code.
- Monitor connection behavior, retry counts, and queue health.
- Recognize that SMTP transport does not pool connections, so expect per-message connect costs.
- Evaluate provider-native APIs where higher throughput or stronger authentication mechanisms are required.

[No sources needed since this section summarizes without analyzing specific files]