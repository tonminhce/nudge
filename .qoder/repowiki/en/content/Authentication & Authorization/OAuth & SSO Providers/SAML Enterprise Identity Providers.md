# SAML Enterprise Identity Providers

<cite>
**Referenced Files in This Document**
- [SAML module](file://rust/crates/server/src/auth/sso/saml.rs)
- [SSO router](file://rust/crates/server/src/auth/sso.rs)
- [SSO flow](file://rust/crates/server/src/auth/sso/flow.rs)
- [SSO state store](file://rust/crates/server/src/auth/sso/state_store.rs)
- [Authentication configuration](file://rust/crates/server/src/auth/sso/config.rs)
- [Server application state](file://rust/crates/server/src/state.rs)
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
This document explains Nudge’s SAML-based enterprise identity provider integration. It covers how the server generates service provider metadata, issues signed SAML `AuthnRequest` objects, processes HTTP-POST SAML Responses from an IdP, validates XML and assertion signatures against a configured X.509 certificate, maps authenticated identity to email attributes or NameID values, and delegates session creation to Nudge’s shared SSO exchange flow.

The current implementation is production-oriented but scoped:
- SP metadata identifies the SAML endpoint for a stored identity provider row.
- Login issues an SAML request via HTTP-Redirect with Deflate-encoded XML.
- The callback requires base64-decoded SAML Response text.
- XML documents are validated before parsing by rejecting DTDs, internal entities, external entities, and undeclared entity references.
- Assertion signature verification uses RSA-SHA256 with exclusive canonicalization, SHA-256 digest algorithm, envelope signature transform, exactly one reference pointing back to the assertion ID, and the X.509 certificate loaded from the database.
- Audience, SAML response status, destination, and recipient values are enforced against the expected service provider entity ID and callback URL.
- Email resolution prefers `email` and `mail` attribute values, then falls back to NameID text.
- Assertion replay protection is Redis-backed using assertion ID plus identity provider ID.
- Group propagation, entitlement handling, SAML Single Logout, transient vs persistent session toggling, and advanced user provisioning patterns are not implemented.

## Project Structure
The SAML implementation lives under the Rust server crate’s authentication subsystem:

```mermaid
graph TB
  subgraph "Nudge Server"
    Routes["auth/routes.rs<br/>mounts auth routes"]
    Router["auth/sso.rs<br/>SSO route registry"]
    Saml["auth/sso/saml.rs<br/>SAML handlers, XML, signing, and validation"]
    Flow["auth/sso/flow.rs<br/>shared SSO redirect and token exchange"]
    StateStore["auth/sso/state_store.rs<br/>Redis RelayState"]
    Config["auth/sso/config.rs<br/>environment flags"]
    AppState["state.rs<br/>PostgreSQL and Redis clients"]
  end

  subgraph "External Systems"
    Postgres["PostgreSQL<br/>workspaceSSOIdentityProvider"]
    Redis["Redis<br/>relay state + assertion dedup"]
    IdP["Enterprise SAML IdP"]
  end

  Router --> Saml
  Saml --> Flow
  Saml --> StateStore
  Saml --> Config
  Saml --> AppState
  AppState --> Postgres
  AppState --> Redis
  Saml --> IdP
```

The important SAML-related HTTP routes exposed through `/auth/` are:

| Route | Method | Purpose |
|---|---:|---|
| `/auth/saml/metadata/{identityProviderId}` | GET | Returns service provider metadata for a configured SAML identity provider. |
| `/auth/saml/login/{identityProviderId}` | GET | Loads the IdP record, builds an SAML request, and redirects the browser. |
| `/auth/saml/callback/{identityProviderId}` | POST | Accepts a base64-encoded SAML Response and performs XML, cryptographic, and policy validation. |
| `/auth/sso/exchange-token` | POST | Completes server-to-client token exchange after successful SAML authentication. |

## Core Components

### SAML Identity Provider Lookup
Each SAML integration is represented by a stored identity provider row rather than a raw metadata URL. On both login and callback, the handler:
1. Parses `{identityProviderId}` as a UUID.
2. Queries `core.workspaceSSOIdentityProvider`.
3. Requires the row type to be exactly `SAML`.
4. Reads the stored SSO URL and X.509 certificate.
5. Rejects a missing, empty, malformed, or unimportable certificate when signature verification reaches the callback path.

Certificate trust is backed by this database column; there is no runtime metadata ingestion from an IdP URL, no dynamic discovery, and no per-request certificate rotation.

**Section sources**
- [SAML module:881-901](file://rust/crates/server/src/auth/sso/saml.rs#L881-L901)

### XML Security Validation Before DOM Parsing
Before any DOM build occurs, each incoming SAML response string passes through `reject_unsafe_xml`. This rejects:
- `DOCTYPE` declarations.
- Internal entity declarations (previously accepted as a form of unsafe XML behavior).
- External entity declarations.
- Undeclared general entity references.
- Predefined XML names that are not standard XML predefined entities.

If quick_xml raises an unrecognized-entity error, it is normalized to “the entity `<name>` is not declared.” Only after pre-scan success does the code parse the document into an `oxixml_dom::Document`.

This prevents basic XXE-style abuse vectors without relying solely on parser defaults.

**Section sources**
- [SAML module:75-120](file://rust/crates/server/src/auth/sso/saml.rs#L75-L120)
- [SAML module:122-141](file://rust/crates/server/src/auth/sso/saml.rs#L122-L141)

### Assertion Signature Verification
Assertion signature verification follows a narrow, explicit policy:

| Policy | Requirement |
|---|---|
| Algorithm | `SignatureAlgorithm::RsaSha256` |
| Canonicalization | `CanonicalizationAlgorithm::Exclusive1_0` |
| Reference count | Exactly one |
| Reference target | `#{assertion_id}` |
| Digest algorithm | `DigestAlgorithm::Sha256` |
| Transforms | Enveloped signature followed by exclusive canonicalization |
| Certificate source | `certificate` column from `core.workspaceSSOIdentityProvider` |
| Certificate format | Base64-encoded PEM body with `-----BEGIN CERTIFICATE-----` and `-----END CERTIFICATE-----` whitespace removed |

The verifier requires `core_valid()` to be true and translates any mismatch, malformed signature structure, missing public key, bad certificate encoding, or invalid signature into `SSO_AUTH_FAILED` with “Invalid signature”.

```mermaid
flowchart TD
  Start(["Callback receives SAML Response"]) --> Decode["Base64 decode SAMLResponse"]
  Decode --> Scan["Reject DOCTYPE and undeclared entities"]
  Scan --> ParseDOM["Build oxixml DOM"]
  ParseDOM --> FindOne["Find Response and exactly one Assertion"]
  FindOne --> ExtractSig["Locate Signature child of Assertion"]
  ExtractSig --> CheckPolicy["Validate algorithm, canonicalization, transforms"]
  CheckPolicy --> CheckRef["Validate single SHA-256 reference to #{id}"]
  CheckRef --> LoadCert["Load X.509 PEM certificate from IdP row"]
  LoadCert --> Der["Decode Base64 DER and extract public key"]
  Der --> Verify["Verify core validity"]
  Verify --> Status["Validate SAML response status"]
  Status --> Audience["Validate AudienceRestriction"]
  Audience --> Destination["Validate response Destination and SubjectConfirmation Recipient"]
  Destination --> Time["Extract assertion time window"]
```

**Diagram sources**
- [SAML module:473-571](file://rust/crates/server/src/auth/sso/saml.rs#L473-L571)
- [SAML module:574-653](file://rust/crates/server/src/auth/sso/saml.rs#L574-L653)
- [SAML module:655-762](file://rust/crates/server/src/auth/sso/saml.rs#L655-L762)

**Section sources**
- [SAML module:473-571](file://rust/crates/server/src/auth/sso/saml.rs#L473-L571)
- [SAML module:574-653](file://rust/crates/server/src/auth/sso/saml.rs#L574-L653)

### Service Provider Metadata Generation
The metadata endpoint builds a minimal SAML 2.0 SP description:

- Entity ID: `<server_url>/auth/saml/login/{identityProviderId}`.
- Supported protocol: SAML 2.0 protocol.
- NameID format preference: email address (`urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress`).
- Assertion consumer service binding: HTTP-POST.
- ACS location: `<server_url>/auth/saml/callback/{identityProviderId}`.
- `WantAssertionsSigned`: `true`.
- Content type: `application/samlmetadata+xml`.

Because assertions are expected to be signed, some enterprise IdPs will reject unsigned responses even if other parts of the deployment allow unsigned input elsewhere. Administrators must configure the IdP to sign assertions with an RSA-SHA256 certificate matching the value in Nudge’s storage.

**Section sources**
- [SAML module:765-791](file://rust/crates/server/src/auth/sso/saml.rs#L765-L791)
- [SAML module:809-819](file://rust/crates/server/src/auth/sso/saml.rs#L809-L819)

### SAML Request Construction
Login builds an `AuthnRequest` with:
- A random `ID` prefixed with `_` and rendered using hexadecimal randomness.
- `Version=2.0`.
- RFC 3339 `IssueInstant` including milliseconds.
- `Destination` taken directly from the stored SSO URL.
- `Issuer` set to the generated entity ID.

The XML is Deflate-compressed and base64-encoded per the SAML HTTP-Redirect binding, percent-encoded, and appended to the IdP’s SSO URL. The handler returns an HTTP 302 redirect.

Optional invitation parameters can be carried through Redis-backed RelayState; otherwise the redirect contains only the `SAMLRequest`.

**Section sources**
- [SAML module:843-875](file://rust/crates/server/src/auth/sso/saml.rs#L843-L875)
- [SAML module:821-878](file://rust/crates/server/src/auth/sso/saml.rs#L821-L878)

### SAML Response Processing and Validation Pipeline
The callback expects standard form fields:
- `SAMLResponse` — required base64-encoded SAML Response.
- `RelayState` — optional Redis state key containing invitation context.

Processing order:
1. Require nonempty `SAMLResponse`.
2. Load the stored SAML identity provider row by UUID.
3. Base64-decode the response and validate UTF-8 text.
4. Run `reject_unsafe_xml` before DOM parsing.
5. Validate that the document root is a SAML Protocol `Response`.
6. Require exactly one SAML Assertion descendant.
7. Verify RSA-SHA256 signature against the configured certificate.
8. Validate assertion audience equals the generated entity ID.
9. Validate SAML response status is success.
10. Validate response `Destination` equals the expected callback URL.
11. Validate bearer `SubjectConfirmationData` `Recipient` equals the same callback URL.
12. Extract assertion ID, bearer `NotOnOrAfter`, Conditions window, and email.
13. Require the current UTC time to be before `valid_until`.
14. Reserve first-use in Redis with TTL derived from `valid_until`.
15. Resolve email, normalize it, and forward to the shared SSO flow.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Router as "SSO router"
  participant Callback as "SAML callback"
  participant DB as "PostgreSQL"
  participant Redis as "Redis"
  participant Flow as "Shared SSO flow"

  Browser->>Router: POST /auth/saml/callback/{idp}
  Router->>Callback: saml::callback(identity_provider_id, form)
  Callback->>DB: Load SAML IdP row
  DB-->>Callback: SSO URL + certificate
  Callback->>Callback: Decode + reject_unsafe_xml
  Callback->>Callback: Validate Response/Assertion shape
  Callback->>Callback: RSA-SHA256 signature verification
  Callback->>Callback: Audit, status, destination, recipient checks
  Callback->>Redis: SET NX assertion consumed (TTL = valid_until - now)
  Callback->>Flow: sso_idp_callback_redirect_url(normalized_email)
  Flow-->>Callback: Exchange redirect URL
  Callback-->>Browser: 302 redirect
```

**Diagram sources**
- [SAML module:930-1020](file://rust/crates/server/src/auth/sso/saml.rs#L930-L1020)

**Section sources**
- [SAML module:903-1020](file://rust/crates/server/src/auth/sso/saml.rs#L903-L1020)

### NameID Handling and Attribute Mapping
NameID and attribute handling follow a fixed priority:

1. First matching `Attribute` named `email` inside the assertion.
2. If absent, first matching `Attribute` named `mail`.
3. If neither attribute exists, text content of any `NameID` element found anywhere within the assertion namespace.

There is no generic attribute-to-user-property mapping. Names like `userPrincipalName`, `displayName`, or `department` are ignored at this layer. Other profile attributes would require additional mapping logic after email resolution.

```mermaid
flowchart TD
  Input["Assertion AttributeStatement and NameID"] --> HasEmail{"Has <Attribute Name='email'>?"}
  HasEmail -->|Yes| EmailAttr["Use attribute value"]
  HasEmail -->|No| HasMail{"Has <Attribute Name='mail'>?"}
  HasMail -->|Yes| MailAttr["Use mail attribute value"]
  HasMail -->|No| NameIdNode["Find first NameID element"]
  NameIdNode --> NameIdText["Trim NameID text as fallback email"]
  EmailAttr --> Normalize["Normalize email"]
  MailAttr --> Normalize
  NameIdText --> Normalize
```

**Diagram sources**
- [SAML module:273-309](file://rust/crates/server/src/auth/sso/saml.rs#L273-L309)

**Section sources**
- [SAML module:273-309](file://rust/crates/server/src/auth/sso/saml.rs#L273-L309)

### Assertion Consumer Service and RelayState
The ACS is the SAML endpoint constructed as `/auth/saml/callback/{identityProviderId}`. Its responsibilities include:
- Validating base64 text.
- Preventing XML injection vectors before DOM parsing.
- Restricting allowed signature algorithms and canonicalization.
- Binding assertions to the expected service provider entity ID, response destination, and confirmation recipient.
- Deduplicating assertions.
- Passing validated claims into the common SSO redirect.

During login, optional workspace invitation data may be forwarded through Redis:
- `workspaceInviteHash`
- `workspacePersonalInviteToken`

When either parameter is present, the payload is saved under the shared SSO relay state key and attached to the redirect as `RelayState`. The callback takes the state by key, verifies that its `identity_provider_id` matches the callback path, and forwards those invitation fields to `flow::sso_idp_callback_redirect_url`.

**Section sources**
- [SAML module:821-878](file://rust/crates/server/src/auth/sso/saml.rs#L821-L878)
- [SAML module:964-1019](file://rust/crates/server/src/auth/sso/saml.rs#L964-L1019)
- [SSO state store:60-137](file://rust/crates/server/src/auth/sso/state_store.rs#L60-L137)

### Post-SAML Token Exchange
After successful SAML processing, the handler redirects the frontend to the common SSO callback URL. That exchange endpoint:
1. Receives a short-lived plain token.
2. Hashes it with SHA-256.
3. Validates expiration and revocation in the app token table.
4. Resolves the associated user and provider label.
5. Removes the one-time token atomically.
6. Issues workspace-agnostic access and refresh tokens.
7. Establishes the client session.

The SAML layer stops after producing a secure redirect; workspace selection, welcome flows, and invitation handling are handled by the shared SSO flow.

**Section sources**
- [SSO router:22-117](file://rust/crates/server/src/auth/sso.rs#L22-L117)
- [SSO flow:29-52](file://rust/crates/server/src/auth/sso/flow.rs#L29-L52)
- [SSO flow:105-191](file://rust/crates/server/src/auth/sso/flow.rs#L105-L191)

### What Is NOT Implemented
Advanced enterprise features requested here do not exist in the analyzed SAML implementation:

| Topic | Current status |
|---|---|
| X.509 certificate management beyond database storage | Only the certificate column is read; there is no admin API for uploading, rotating, or enumerating certificates. |
| SAML SL/logout | No Single Logout handler, logout request builder, or SLO metadata entry. |
| Persistent vs transient session mode | Session persistence is not selected at the SAML boundary. |
| Group membership propagation | No group or role attribute processing exists. |
| Entitlement processing | No license, role, or entitlement mapping exists. |
| Just-In-Time provisioning | No automatic user creation logic is present in the SAML module. |
| Generic attribute-to-user profile mapping | Only `email`, `mail`, and `NameID` text are used. |
| Per-IdP metadata ingestion from URL | IdPs come from database rows. |
| Encryption of Assertions | The handler validates signature but does not decrypt XML-Encrypted responses. |

## Architecture Overview

```mermaid
graph LR
  subgraph "Client"
    WebUI["Web UI"]
  end

  subgraph "Nudge Server"
    AuthRouter["/auth/* router"]
    SamlMetadata["/auth/saml/metadata/{id}"]
    SamlLogin["/auth/saml/login/{id}"]
    SamlCallback["/auth/saml/callback/{id}"]
    SsoExchange["/auth/sso/exchange-token"]
    Persistence["PostgreSQL + Redis"]
  end

  subgraph "IdP"
    IdpSso["IdP SSO endpoint"]
  end

  WebUI --> SamlMetadata
  WebUI --> SamlLogin
  SamlLogin --> IdpSso
  IdpSso --> SamlCallback
  SamlCallback --> SsoExchange
  SamlLogin -.-> Persistence
  SamlCallback -.-> Persistence
```

**Diagram sources**
- [SSO router:118-136](file://rust/crates/server/src/auth/sso.rs#L118-L136)
- [SAML module:765-1020](file://rust/crates/server/src/auth/sso/saml.rs#L765-L1020)

## Detailed Component Analysis

### SAML Data Model and Types
The SAML module defines types around local data extraction and HTTP deserialization:

| Type | Role |
|---|---|
| `ParsedAssertion` | Contains assertion ID, computed expiration, and extracted email. |
| `SamlCallbackForm` | Deserialized SAML HTTP-POST form fields. |
| `SamlIdentityProviderRow` | Internal loader result holding IdP SSO URL and certificate. |
| `SamlRelayStatePayload` | Serialized RelayState carrying provider identity and invitation fields. |

Complexity notes:
- XML traversal uses recursive node helpers.
- Attribute search walks descendants looking for exact `Name` matches.
- Email fallback scans all `NameID` nodes.
- First-use deduplication uses a `SET ... NX EX` command keyed by identity provider ID, assertion ID, and computed TTL.

```mermaid
classDiagram
  class ParsedAssertion {
    +String assertion_id
    +DateTime<Utc> valid_until
    +Option~String~ email
  }

  class SamlCallbackForm {
    +Option~String~ saml_response
    +Option~String~ relay_state
  }

  class SamlIdentityProviderRow {
    +String sso_url
    +String certificate
  }

  class SamlRelayStatePayload {
    +String identity_provider_id
    +Option~String~ workspace_invite_hash
    +Option~String~ workspace_personal_invite_token
  }

  SamlCallbackForm --> SamlRelayStatePayload : "carries RelayState"
  SamlIdentityProviderRow --> SamlRelayStatePayload : "loaded by handlers"
  ParsedAssertion : "produced by extract_assertion"
```

**Diagram sources**
- [SAML module:61-68](file://rust/crates/server/src/auth/sso/saml.rs#L61-L68)
- [SAML module:903-910](file://rust/crates/server/src/auth/sso/saml.rs#L903-L910)
- [SAML module:881-901](file://rust/crates/server/src/auth/sso/saml.rs#L881-L901)
- [SSO state store:60-137](file://rust/crates/server/src/auth/sso/state_store.rs#L60-L137)

**Section sources**
- [SAML module:61-68](file://rust/crates/server/src/auth/sso/saml.rs#L61-L68)
- [SAML module:881-1020](file://rust/crates/server/src/auth/sso/saml.rs#L881-L1020)
- [SSO state store:60-137](file://rust/crates/server/src/auth/sso/state_store.rs#L60-L137)

### XML Parser Behavior and Security Boundary
The document parser distinguishes two phases:

1. **Pre-parse scan:** Walks quick_xml events and rejects DTDs, unknown general entity references, and undefined entities.
2. **DOM build:** Uses `oxixml_dom::build::parse_str` to construct a namespace-aware DOM.

After parsing, helper functions walk namespaces using:
- `is_element` matching namespace URI and local name.
- `child_elements` selecting direct children.
- `descendants_including` searching parent and descendants.
- `first_child` selecting one element in namespace scope.

Because the security scan runs before DOM parsing, many traditional XXE attack paths are blocked earlier than they would be if XML were parsed blindly.

**Section sources**
- [SAML module:75-141](file://rust/crates/server/src/auth/sso/saml.rs#L75-L141)

### Configuration and Safety Settings
Relevant environment-driven settings:

| Setting | Default interpretation | Effect on SAML |
|---|---:|---|
| `IS_EMAIL_VERIFICATION_REQUIRED` | Truthy if set to `true` or `1` | Applies more broadly to account flows. |
| `IS_MULTIWORKSPACE_ENABLED` | Truthy if set to `true` or `1` | Affects multi-workspace behaviors upstream. |
| `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` | Not supported in the current SAML file | The old callback-gate behavior was replaced by mandatory RSA-SHA256 signature verification against a database certificate. |
| `server_url` | Application configuration field | Determines generated entity ID, ACS URL, audience restriction, and request destination. |

Note: the referenced README previously described SAML signature verification as feature-gated or unavailable. The analyzed implementation instead enforces signature verification using the configured IdP certificate and rejects callbacks when the certificate is absent or invalid. Documentation should therefore not claim that unsigned assertions are accepted by default unless an outdated configuration flag is still applied at the surrounding routing layer.

**Section sources**
- [Authentication configuration:1-67](file://rust/crates/server/src/auth/sso/config.rs#L1-L67)
- [SAML module:881-901](file://rust/crates/server/src/auth/sso/saml.rs#L881-L901)
- [SAML module:903-1020](file://rust/crates/server/src/auth/sso/saml.rs#L903-L1020)

## Dependency Analysis

```mermaid
graph TD
  SamlRs["auth/sso/saml.rs"]
  Router["auth/sso.rs"]
  FlowRs["auth/sso/flow.rs"]
  StateRs["auth/sso/state_store.rs"]
  ConfigRs["auth/sso/config.rs"]
  StateApp["state.rs<br/>AppState"]
  PostgreSQL["PostgreSQL<br/>core.workspaceSSOIdentityProvider"]
  Redis["Redis"]

  Router --> SamlRs
  SamlRs --> FlowRs
  SamlRs --> StateRs
  SamlRs --> ConfigRs
  SamlRs --> StateApp
  StateApp --> PostgreSQL
  StateApp --> Redis
```

Key relationships:
- The SAML module owns XML scanning, DOM validation, SAML message construction, and cryptographic signature checks.
- Routing and shared SSO redirect construction live outside this module.
- State isolation keeps RelayState and assertion replay counters separate from the domain model.
- Authentication outcomes integrate with Nudge’s broader token lifecycle through the shared flow and persisted token infrastructure.

**Diagram sources**
- [SSO router:118-136](file://rust/crates/server/src/auth/sso.rs#L118-L136)
- [SAML module:765-1020](file://rust/crates/server/src/auth/sso/saml.rs#L765-L1020)

**Section sources**
- [SSO router:118-136](file://rust/crates/server/src/auth/sso.rs#L118-L136)
- [SAML module:765-1020](file://rust/crates/server/src/auth/sso/saml.rs#L765-L1020)

## Performance Considerations
- **XML pre-scan:** A full event loop over SAML text adds CPU overhead proportional to document length before DOM parsing.
- **DOM traversal:** Namespace lookups are linear in the relevant subtree; large assertions or deeply nested structures increase memory use.
- **Signature verification:** RSA-SHA256 validation involves canonicalization, digest computation, transform evaluation, and public-key cryptography. It is heavier than pure text parsing.
- **Base64 and Deflate:** Request encoding and response decoding add CPU work but reduce URL size for redirection payloads.
- **Redis latency:** Both RelayState reads/writes and `SET NX EX` assertion consumption occur during high-latency-sensitive callback handling. Ensure low-latency, resilient Redis.
- **PostgreSQL lookup:** Each login and callback performs one identity provider query; concurrent SSO traffic benefits from connection pool sizing and stable query plans.

[No sources needed since this section provides operational guidance]

## Troubleshooting Guide

### Common Errors and Diagnostics

| Symptom | Likely cause | Recommended action |
|---|---:|---|
| “document types are not allowed” | SAML Response contains a `<!DOCTYPE>` declaration. | Configure the IdP to omit DTDs and rely on embedded assertion schema. |
| “the entity `<name>` is not declared” | An internal or custom entity reference is unresolved. | Inspect the SAML response for custom entities; remove them or encode their content directly. |
| “no SAML response found” | Root document is not a SAML Protocol Response. | Verify the IdP responds with standard HTTP-POST SAML Response wrapping. |
| “the response must contain one assertion” | Zero or multiple assertions are present. | Confirm IdP sends exactly one signed assertion. |
| “Authentication error: Invalid signature” | Algorithm, canonicalization, transforms, reference target, certificate, or signature value does not match. | Verify IdP uses RSA-SHA256, Exclusive1_0 canonicalization, envelope+canonicalization transforms, SHA-256 digest, and the correct certificate. |
| “Authentication error: SAML assertion audience mismatch” | Assertion `AudienceRestriction` does not contain the expected entity ID. | Confirm the IdP audience matches `<server_url>/auth/saml/login/{identityProviderId}`. |
| “SAML response status is not success” | IdP returned a failure status. | Check IdP logs and user directory connectivity. |
| “Authentication error: SAML response destination mismatch” | Response `Destination` differs from callback URL. | Confirm HTTPS base URL, proxy path rewriting, and port configuration. |
| “Authentication error: SAML assertion recipient mismatch” | Bearer `SubjectConfirmationData Recipient` does not equal callback URL. | Validate reverse-proxy forwarding and IdP outbound hostname configuration. |
| “SAML assertion has already been used” | Same assertion was posted again within its validity TTL. | Remove browser navigation retries or investigate proxies resending the POST. |
| “Invalid email” | No usable `email`, `mail`, or NameID value. | Check IdP attribute mapping and NameID format settings. |
| “Invalid state” | Missing, expired, or mismatched RelayState key. | Confirm Redis is reachable and the same identity provider was used end-to-end. |
| 403 “Identity provider not found” | Invalid UUID, non-SAML row type, missing SSO URL, or missing certificate. | Inspect `core.workspaceSSOIdentityProvider`. |

### Packet Capture Checklist
For SAML troubleshooting, capture both outbound and inbound traffic:

1. **Login redirect:**
   - Browser requests `/auth/saml/login/{identityProviderId}`.
   - Response 302 targets the IdP’s SSO URL.
   - `SAMLRequest` contains Deflate-encoded SAML 2.0 `AuthnRequest`.

2. **IdP interaction:**
   - IdP should accept the SP metadata at `/auth/saml/metadata/{identityProviderId}`.
   - IdP must generate a signed Assertion with RSA-SHA256 and Exact1_0 canonicalization.
   - IdP should populate `email`, `mail`, or `NameID` depending on organizational policy.

3. **Callback POST:**
   - Content-Type is application-form-urlencoded.
   - Form contains `SAMLResponse`; optionally `RelayState`.
   - Intermediaries must preserve exact bytes and avoid double base64 encoding.

4. **Token exchange:**
   - Frontend calls `/auth/sso/exchange-token`.
   - Plain token is within SSO exchange lifetime.

**Section sources**
- [SAML module:765-1020](file://rust/crates/server/src/auth/sso/saml.rs#L765-L1020)
- [SSO router:22-117](file://rust/crates/server/src/auth/sso.rs#L22-L117)

### Enterprise Network Compatibility Issues
- Reverse proxies can alter long redirect URLs. The current implementation uses HTTP-Redirect for the outgoing request; verify truncation limits and TLS termination behavior.
- Corporate gateways may modify base64 strings or form encodings. Ensure POST bodies are forwarded unchanged.
- Clock skew breaks timing checks immediately. Synchronize servers against NTP.
- Some cloud firewalls restrict large headers or POST bodies. Keep SAML metadata and assertions reasonably sized.
- Signed assertions require IdP trust material to match Nudge’s stored certificate exactly. Do not assume metadata-only negotiation replaces the explicit RSA-SHA256 validation check.

### Advanced Enterprise Feature Guidance

#### Group Membership Propagation
Add callback-level mapping after email resolution:
- Map group-like attributes to Nudge access groups.
- Normalize case and strip prefixes.
- Deduplicate across multiple attribute values.
- Scope mappings by workspace or domain.

#### Entitlement Processing
Extend attribute mapping into a rule engine:
- Define entitlement attributes and target roles.
- Apply least privilege defaults.
- Log changes for auditability.
- Re-evaluate during token refresh rather than on every assertion.

#### Just-In-Time Provisioning
Implement guarded user creation:
- Allowlist identities or domains.
- Populate required fields from trusted attributes only.
- Preserve existing users unless explicitly permitted.
- Tie provisioning decisions to access-control policies.

#### Persistent vs Transient Sessions
Define policy around `valid_until`:
- Transient: session ends no later than SAML validity.
- Persistent: bound by server session policy while still honoring `valid_until`.
- Refresh behavior: update profile attributes without changing identity when safe.

#### Single Logout (SL/logout)
Add:
- SLO route handling logout responses and requests.
- HTTP-Redirect and/or HTTP-POST bindings.
- Local session and cache invalidation.
- Cleanup of RelayState and cached records.

## Conclusion
Nudge’s SAML implementation has moved from the earlier “signature verification disabled by default” stage to a stricter model:
- XML is validated defensively before DOM parsing.
- SAML Assertions are verified using RSA-SHA256 and Exclusive1_0 canonicalization against a database-trusted X.509 certificate.
- Audience, destination, and recipient values bind responses to the configured service provider.
- Identity resolution prefers `email` and `mail` attributes, with NameID text as a fallback.
- Replay protection relies on Redis with TTL derived from assertion validity.
- Session creation continues through the shared SSO flow rather than custom SAML session logic.

Administrators integrating major providers such as Active Directory FS, PingFederate, ADFS, OneLogin, or SailPoint must ensure:
- IdP entity ID and callback expectations align with Nudge-generated metadata.
- Assertions are signed with RSA-SHA256 and Exclusive1_0 canonicalization.
- Certificate upload to `core.workspaceSSOIdentityProvider` is accurate and current.
- Network intermediaries preserve encoding and timestamps.
- Required subject identifiers are emitted as `email`, `mail`, or `NameID`.

Advanced capabilities such as group propagation, entitlement handling, JIT provisioning, SL/logout, and configurable persistent versus transient sessions remain future enhancements rather than present behavior.

**Section sources**
- [SAML module:75-141](file://rust/crates/server/src/auth/sso/saml.rs#L75-L141)
- [SAML module:473-762](file://rust/crates/server/src/auth/sso/saml.rs#L473-L762)
- [SAML module:765-1020](file://rust/crates/server/src/auth/sso/saml.rs#L765-L1020)