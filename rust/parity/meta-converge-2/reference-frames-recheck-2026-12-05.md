# Reference refusal frames re-verified — 2026-12-05

Re-probed the reference `/metadata` plane read-only with invalid-by-construction payloads and no
bearer (`Host: ws-17jjf9u2w16ju9hkk0noxopgi`, `POST http://127.0.0.1:3001/metadata`). Every answer
is HTTP 200 with `set-cookie` absent, which is the same shape
`reference-frames.json` records for these roots; the bodies below are byte-identical to the tracked
capture, so the pin expectations were not derived from a schema dump.

| root | status | set-cookie | reference body |
| --- | --- | --- | --- |
| `getAuthTokensFromOTP` | 200 | none | `{"errors":[{"message":"Token invalid.","extensions":{"userFriendlyMessage":"You must be authenticated to perform this action.","subCode":"UNAUTHENTICATED","code":"UNAUTHENTICATED"}}],"data":null}` |
| `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | 200 | none | identical body to `getAuthTokensFromOTP` |
| `initiateOTPProvisioning` | 200 | none | identical body to `getAuthTokensFromOTP` |
| `getAuthTokensFromSSOExchangeToken` | 200 | none | `{"errors":[{"message":"Invalid SSO exchange token","extensions":{"subCode":"INVALID_INPUT","userFriendlyMessage":"Authentication failed, please sign in again.","code":"BAD_USER_INPUT"}}],"data":null}` |

The port side of each pair is asserted in the lane's own tests rather than captured from a live
server, because a lane may not start the canonical port on the gate's port/DB:

| reference frame | port answer pinned at |
| --- | --- |
| `getAuthTokensFromOTP` / recovery / provisioning | `rust/crates/server/src/metadata/api/handlers.rs:7311` |
| `getAuthTokensFromSSOExchangeToken` | `rust/crates/server/src/metadata/api/handlers.rs:7748` |
| public listing (all four) | `rust/crates/server/src/metadata/api/handlers.rs:6295` |
| no session cookie on the success path | `rust/crates/server/src/metadata/api.rs:1759` |
| disallowed-Origin refusal | `rust/crates/server/src/metadata/api.rs:1792` |
