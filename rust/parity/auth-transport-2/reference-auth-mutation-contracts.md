# Reference auth mutation contracts, measured 2026-12-05 19:18Z

Measured live against the running reference `/metadata` (read-only introspection, bearer token from
`/tmp/ref-token-creds.json`) with `__type(name:"Mutation"){fields(includeDeprecated:true){name args{
name type{kind name ofType{...}}}}}`. One `__type` per query: the port's `/metadata` rejects
multi-root documents, and the reference is queried the same way for comparability.

| reference mutation | arguments (measured) |
| --- | --- |
| `signUp` | `email:String, password:String, captchaToken:String, locale:String, verifyEmailRedirectPath:String, affiliatePartnerName:String` |
| `signIn` | `email:String, password:String, captchaToken:String, locale:String, verifyEmailRedirectPath:String` |
| `getAuthTokensFromLoginToken` | `loginToken:String, origin:String` |
| `signOut` | `refreshToken:String` |
| `updateWorkspace` | `data:UpdateWorkspaceInput` |
| `activateWorkspace` | `data:ActivateWorkspaceInput` |
| `authenticate` | ABSENT from the `/metadata` Mutation root |

All printed argument types are the unwrapped name after stripping `NON_NULL` (and list-normalising),
so `email:String` means the reference declares `email: String!`.

Use for the auth-transport migration: the frontend's single REST caller at
`rust/crates/front-app/src/auth.rs:396` (`/auth/sign-up`) must move to `signUp` with exactly the six
arguments above — a REST-shaped body or an invented seventh argument will not match the reference.
`signOut` takes a `refreshToken`, so a sign-out that passes nothing diverges. `authenticate` is not a
`/metadata` root, so any port code that treats it as one needs the core-plane root checked first.
