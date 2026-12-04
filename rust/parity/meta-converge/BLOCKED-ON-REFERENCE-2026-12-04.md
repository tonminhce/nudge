# Blocked on the reference — exact legs, ready to run (2026-12-04)

Every leg here needs the live reference, which is **down**: `127.0.0.1:3001` has no listener
(`http=000`, `curl` rc 7) and the Docker VM socket times out (rc 28), measured by the coordinator at
03:0xZ on 2026-12-04. Nothing in this file is a parity claim; each row is a probe that has **not run**,
written so it can be fired the moment `:3001` answers.

Shared conditions for all legs:

- base `http://127.0.0.1:3001`, header
  `Host: ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001` (the parity workspace);
- the reference and its database are **read-only** — no mutation may be sent except a payload that is
  invalid by construction, and no `:3001` row may be written;
- tokens are origin-bound and last ~30 min, so re-mint at probe time
  (`POST /auth/login-token`, then `POST /auth/tokens` with the `workspaceId`); never put a token, and
  never commit a file containing `Bearer`/`eyJ`, into any artifact;
- port-side comparator runs on this lane's second server (`sh rust/parity/meta-converge/run-port-server.sh
  /tmp/nudge-target-meta-converge <port> <log>`), never on `:3001`'s stack.

## 1. #155 — argument default VALUES vs the reference

Closed half: the table's shape (parse + declared-type agreement), pinned at
`selection.rs:13481` (`every_argument_default_parses_and_agrees_with_its_declared_type`), flip-proven
f1–f5, landed `85eadf79`.

Open half — for each of the 10 roots / 17 argument entries declared in
`rust/crates/server/src/metadata/api/selection.rs:7784` (`const ARG_DEFAULTS`):

```
POST http://127.0.0.1:3001/metadata      (authenticated)
{"query":"{ __type(name: \"Query\") { fields { name args { name defaultValue type { kind name ofType { kind name } } } } } }"}
```
plus the `Mutation` variant for the mutation roots. Expected field: `args[].defaultValue` per
(root, argument). Compare literally against the port's second tuple element. Roots and args to check:
`objects.filter "{}"`, `objects.paging {"first": 10}`, `fields.filter`, `fields.paging`,
`agentRuns.limit "100"`, `appKeyValue.scope "WORKSPACE"`, `deleteAppKeyValue.scope`,
`exportApplication.shouldIncludeDependencies/shouldIncludeLogicFunctionSources/shouldIncludePublicAssets/shouldIncludeSourceDependencies/shouldIncludeSourceFiles` (all `false`),
`checkoutSession.requirePaymentMethod "true"`, `createSubscriptionPaymentIntent.requirePaymentMethod`,
`completeBookCallOnboardingStep.hasBookedCall/isAutoSkipped` (both `false`),
`skipSyncEmailOnboardingStep.isAutoSkipped`.

Note: `/metadata` refuses introspection to a credential-less caller, so this leg needs the minted
token; a token holder is answered (measured in #267).

## 2. #27 — anonymous-auth table pins

Re-derive the port's anonymous auth rows from what the reference actually answers to a
**credential-less** caller. For each root, send the document without any Authorization header:

```
POST http://127.0.0.1:3001/metadata      (no token)
{"query":"query { getPublicWorkspaceDataByDomain(domain: \"x.invalid\") { workspaceInfo { id displayName } } }"}
```
and the same shape for `checkUserExists(email: "x@x.invalid")`,
`signUp(email: "x@x.invalid", password: "impossible-by-construction")`,
`signIn(email: "x@x.invalid", password: "impossible-by-construction")`,
`getAuthTokensFromLoginToken(loginToken: "not-a-jwt", origin: "http://localhost:3001")`,
`findApplicationRegistrationByClientId(clientId: "nope")`, `currentUser { id }`,
`gettingStartedProgress { taskId status }`.

Expected per root: `errors[0].message`, `errors[0].extensions.code`, whether `data` is present and
whether it is `null` or omitted, and whether the refusal is an auth refusal or an unknown-root refusal.
The port rows to re-derive live in `selection.rs` `const ROOT_FIELDS` (:4006), `const ROOT_TYPE_TEXTS`
(:4579) and the name-keyed stub answer tables from #154; `ANONYMOUS_SUBSCRIPTION_INTROSPECTION`
(:12722) is the existing anonymous-subscription wording these pins must not contradict.

## 3. #249 — the 17-leg `locations` capture

Script (now tracked): `rust/parity/meta-converge/probe-249-loc-ledger17.py`
usage `python3 probe-249-loc-ledger17.py <ref-token.json> <port-token.json> <out-json>`. It mirrors
`rust/tools/api-surface-diff.py`'s metadata-plane error battery (CASE_FIELDS["metadata"], the `mk()`
documents, `metadata_union_cases()`) and every document is read-only by construction. Expected per
leg: `errors[0].locations[0].{line,column}`, the presence/absence of top-level `data`, and the message
string — the ledger cases that currently carry no two-sided location evidence.

## 4. The five port-only `/metadata` extra roots

For `currentWorkspace`, `recordPermissions`, `completeFileUpload`, `createFileUpload`, `search`:

```
POST http://127.0.0.1:3001/metadata      (authenticated)
{"query":"query { search { __typename } }"}
```
one root per request. Expected: the reference's refusal wording (unknown root) versus the port's
answer. These are the 5 rows behind the differ's port-only count and the remaining half of #297's
scope; they cannot be published as parity deltas until the reference answers.

## 5. #287 — the `/rest/ai/generate-text` reference half

```
POST http://127.0.0.1:3001/rest/ai/generate-text      (authenticated)
{"prompt": 1}
```
Invalid by construction (the field is a string), so nothing can execute. Expected: a status that
separates "route missing" (404) from "dispatcher rejected the UUID/payload" (400 with a code) from a
real AI handler answer. The coordinator needs this for the differ's dispatcher-clearing rule; my
captures so far are `/metadata`-only, so no artifact of mine touches `/rest/ai/*`.

## Not blocked, deliberately left open

`getRoles` bypasses `validate`, and seven roots (`signIn`, `destroyViewFilter`,
`createViewFilterGroup`, `validationRules`, `createValidationRule`, `updateValidationRule`,
`deleteValidationRule`) have no `ROOT_FIELDS` row, so their invented subfields go unreported. That is
port-side and needs no reference — see
`rust/parity/front-queries-26-2026-12-04/FRONTEND-QUERIES-PIN-2026-12-04.md`.
