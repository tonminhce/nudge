# Reference authority for the 10 remaining rest-route-extra paths (takeover, 2026-12-06)

Minted my own token (`mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-auth.json`,
token_len 668, 1 workspace) and PROBED it with a countable read before any capture:
`POST /metadata {currentUser{id}}` -> `{"data":{"currentUser":{"id":"af0aa949-a253-4280-be73-20b9b655161c"}}}`
(exit 0, a real id). A dead token yields an empty read; this one returned countable data, so the
capture below is not a dead-token artifact.

For each path the reference, on the SAME run, answers the cannot-route frame on GET and POST
(ref-frames.json, 20 entries, all status 404):
`{"message":"Cannot POST /auth/tokens","error":"Not Found","statusCode":404}`

The same operations are served by the reference ONLY over GraphQL. Read-only introspection of the
live reference confirmed each carrier root exists on the current schema:

| REST path (reference 404s) | reference GraphQL carrier (introspected YES this run) |
| --- | --- |
| /auth/tokens | Mutation.getAuthTokensFromLoginToken |
| /auth/token | Mutation.renewToken |
| /auth/sign-out | Mutation.signOut |
| /auth/workspace-invitations | Mutation.sendInvitations (GET twin: findWorkspaceInvitations) |
| /auth/workspace-invitations/accept | Query.checkWorkspaceInviteHashIsValid |
| /auth/workspace | Mutation.signUpInNewWorkspace |
| /auth/workspace/activate | Mutation.activateWorkspace |
| /auth/impersonate | Mutation.impersonate |
| /auth/impersonation/tokens | Mutation.impersonate |
| /auth/stop-impersonation | Mutation.stopImpersonation |

Reference is http://127.0.0.1:3001, read-only (no writes, no seeding).
