# `initiateOTPProvisioning` — the `loginToken` carrier's missing refusals

Two artifacts in this directory:

| file | what it is |
| --- | --- |
| `reference-frame.json` | the reference's answer for a **bogus** `loginToken` (read-only capture, `capture-reference-frames.py`) — `UNAUTHENTICATED` / `"Token invalid."`, `data: null` |
| `carrier-gap-origin-frames.json` | the reference's answer for the **`origin` argument** across three roots (11 legs, `capture-carrier-gap-frames.py`) — this is the gap (c) evidence |

## What was measured on the reference

`capture-carrier-gap-frames.py` is read-only and re-runnable. It carries the workspace label in the
`Host` header (the reference resolves tenants there) and prints a row census around the run;
`WRITES_OCCURRED false`, censuses identical (`1` method row for this workspace, `4` total,
`0` recovery tokens) before and after. No token or secret value is written into the artifact.

- The reference's `initiateOTPProvisioning` declares **`loginToken!` and `origin!`** — no `workspaceId`
  argument, so the REST route's `workspaceId`-vs-token comparison has no metadata-plane counterpart.
- `initiateOTPProvisioning` answers a `uri` for **all four** origins: own label, a foreign workspace
  label, an unlabelled IP, and a label with no port.
- `getAuthTokensFromLoginToken` **mints** an access token for a foreign label and for an unlabelled IP.
- `getAuthTokensFromOTP` answers the same `BAD_USER_INPUT` / `INVALID_OTP` for all four origins, so its
  `origin` argument is inert on the refusal path.

## What changed in the carrier

`rust/crates/server/src/metadata/api/handlers.rs`, `initiate_otp_provisioning_root` (`:2501`):

- `:2515`–`:2521` refuses an impersonation login token (`AuthProvider::Impersonation`, the message const
  at `:1803`);
- `:2542` / `:2550` wrap the write in the recovery reservation, reusing `enrollment_reserved_for_recovery`
  (`:1762`) and `recovery_enrollment_refusal()` (`:1792`).

The pin is `the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold`
(`:9229`). Its recovery leg seeds a hold with **no** enrollment row so the row census — not the frame,
which the pre- and post-write guards answer identically — decides whether the pre-write check ran.

## Still open

- **Gap (c) has no code change.** The port refuses a foreign labelled origin
  (`assert_origin_serves_workspace`, `handlers.rs:3125`) where the measured reference does not, so the
  divergence is an over-refusal, not a missing one. Relaxing a live auth guard is not this lane's call;
  the frames above are the evidence for whoever decides.
- Both new refusals are **source-derived**, not reference-measured: an impersonation login token and a
  recovery-held enrollment can only be produced on `twenty_ref` by running its `impersonate` / recovery
  redeem writes, and that database is read-only. They stay labelled the way the five bearer-guarded
  CEILINGS are.
- Flip rcs and the wide-run counts live in `../CENSUS.md` §"Carrier gaps on the `initiateOTPProvisioning`
  loginToken carrier" (e).
