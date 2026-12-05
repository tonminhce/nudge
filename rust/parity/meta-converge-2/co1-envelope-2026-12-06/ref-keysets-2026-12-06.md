# Reference `extensions` key-sets per error class, re-measured with a LIVE token (2026-12-06)

Why this file exists: the CO-1 rule ("the reference carries no `extensions.subCode`") was generalised from
one frame — `resendWorkspaceInvitation`'s INTERNAL_SERVER_ERROR refusal. This sweep measures the key set of
every error class the plane can produce, against the running reference, so the rule is per-code rather
than blanket.

* Reference: `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (Host-keyed, connected as
  `127.0.0.1:3001`; `*.localhost` subdomains do not resolve from python on this host).
* Token state was PROVEN by payload, not status: `alive-proof` answered `data.__type` (a GraphQL answer of
  HTTP 200 with an `errors` array is not "alive"). The expired legs use a token minted 2026-12-04.
* READ-ONLY: every leg is introspection or an invalid-by-construction id (`000000-dead…`, `not-a-uuid`);
  `findWorkspaceInvitations` count read before and after the two mutation legs: **1 row before, 1 row after**
  (nothing written). No token value is recorded here.
* Reproduce: `python3 mc-ref-ext-frames.py`, `python3 mc-ref-auth-frames.py`.

## Measured key-sets

| frame | `extensions` keys | `subCode` value | `userFriendlyMessage` shape |
| --- | --- | --- | --- |
| expired token (`__type`) | `code`, `subCode`, `userFriendlyMessage` | `UNAUTHENTICATED` (== `code`) | OBJECT `{id, message}` |
| expired token (`__typename`) | `code`, `subCode`, `userFriendlyMessage` | `UNAUTHENTICATED` | OBJECT `{id, message}` |
| garbage signature (`Bearer not.a.jwt`) | `code`, `subCode`, `userFriendlyMessage` | `UNAUTHENTICATED` | OBJECT `{id, message}` |
| tampered signature | `code`, `subCode`, `userFriendlyMessage` | `INVALID_INPUT` **while `code` is `BAD_USER_INPUT`** | OBJECT `{id, message}` |
| `GRAPHQL_VALIDATION_FAILED` (unknown field) | `code` only | absent | absent |
| `GRAPHQL_VALIDATION_FAILED` (missing argument) | `code` only | absent | absent |
| `GRAPHQL_VALIDATION_FAILED` (unauthenticated introspection) | `code` only | absent | absent |
| `INTERNAL_SERVER_ERROR` ("Invalid appToken") | `code`, `userFriendlyMessage` | **absent** | STRING, refusal-specific |
| `INTERNAL_SERVER_ERROR` (`invalid input syntax for type uuid`) | `code`, `userFriendlyMessage` | **absent** | STRING, the generic fallback |

## The rule this supports

1. `subCode` is stamped on the **auth-layer** classes, and its value is the auth layer's own code, which
   can differ from the GraphQL `code` (`BAD_USER_INPUT` carries `subCode: INVALID_INPUT`). A blanket
   `with_sub_code(error.code)` for every mapped arm is therefore not the reference's rule either.
2. `subCode` is **absent** on `INTERNAL_SERVER_ERROR` refusals and on every `GRAPHQL_VALIDATION_FAILED`
   frame, including the introspection-disabled refusal a credential-less request gets.
3. `userFriendlyMessage` is an OBJECT `{id, message}` on the auth classes and a plain STRING on the
   INTERNAL_SERVER_ERROR refusals — so the slot's *type* is part of the contract, not just its presence.

`metadata/api.rs:99-107` matches class 1 for `UNAUTHENTICATED` (subCode plus the object friendly message);
`metadata/api.rs:114` reproduces `INVALID_INPUT`; the fallthrough at `metadata/api.rs:119` produces the
`INTERNAL_SERVER_ERROR` key set with no `subCode`. So the CO-1 shape is per-arm, not a blanket removal —
the arms keep their own stamp and only the unconditional `mapped.with_sub_code(error.code)` was dropped.
