# The six declared-public auth roots that had no arm

Ledger family: `op-extra` / `route-extra` on the metadata plane. Repo rule under test: an
unauthenticated caller must never receive a fabricated `data` object.

## What the instrument found before any edit

`PUBLIC_AUTH_ROOT_FIELDS` (`metadata/api/handlers.rs:1401`) named 20 roots an unauthenticated caller
may hit. `dispatch_public` (`:1429`) armed 16 of them. The remaining four lines of the match were

```rust
name => match anonymous_stub_answer(name) {
    Some(node) => Ok(node),
    None => Err(GraphQlError::validation(format!("Cannot query field \"{name}\" on type."))),
},
```

so every declared-public, unarmed name answered `stub_root_value(root.return_type)` — a synthesized
object of the right shape — to a caller with no credential at all. Six names were in that state:
`getAuthTokensFromOTP`, `getAuthTokensFromSSOExchangeToken`,
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`, `getAuthorizationUrlForSSO`,
`signUpInWorkspace`, `verifyEmailAndGetWorkspaceAgnosticToken`.

## How the decision was made

`capture-public-six-anonymous.py` asks the live reference (`twenty-ref :3001`, read-only) twice per
root. First signed, through `__type(name:"Mutation")`, to take the reference's own argument names,
their types, and the return type — the probe document is then built from that shape (input objects are
walked through `__type(name:...){inputFields}`), so a validation failure can never be mistaken for an
auth refusal. Then anonymous, with every argument filled by a value that cannot exist in any table.
`query{ objectRecordCounts{ totalCount } }` is censused before and after the campaign:
`CENSUS_UNCHANGED=True` in `legs-public-six-anonymous.txt`, so the probes wrote nothing.

The discriminator is the error identity, not the status: every /metadata answer arrives as HTTP 200.

| root | reference's anonymous answer | reading | action |
| --- | --- | --- | --- |
| getAuthTokensFromOTP | `UNAUTHENTICATED` / `Token invalid.` | refused | dropped from the public list |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | `UNAUTHENTICATED` / `Token invalid.` | refused | dropped from the public list |
| getAuthTokensFromSSOExchangeToken | `BAD_USER_INPUT` / `Invalid SSO exchange token` | the resolver ran | needs a real arm |
| getAuthorizationUrlForSSO | `NOT_FOUND` / `Identity Provider not found` | the resolver ran | needs a real arm |
| signUpInWorkspace | `BAD_USER_INPUT` / `email must be an email` | past the guard, into DTO validation | needs a real arm |
| verifyEmailAndGetWorkspaceAgnosticToken | `FORBIDDEN` / `Invalid email verification token` | the resolver ran | needs a real arm |

A control probe says the `Token invalid.` on the first two rows is not the reference's ordinary
credential-less frame:

```
ANON query{ currentUser { id } }        -> 200 Missing authentication token / UNAUTHENTICATED
ANON query{ objects { edges { node { id-> 200 Missing authentication token / UNAUTHENTICATED
ANON query{ currentWorkspace { id } }  -> 200 Missing authentication token / UNAUTHENTICATED
```

Those roots answer `Missing authentication token`, which is exactly the frame the port already builds
(`GraphQlError::from_auth_error(&AuthError::missing_authentication_token())` plus a null data node).
The two OTP roots differ because their guard takes the `loginToken` argument as the app token, so a
header-less caller is refused as holding an invalid token. They are still guarded roots, so they leave
the public list; the port's refusal text for them is the header-less frame, and the pin records that
difference instead of hiding it.

No caller depends on the old fabricated answer: `getAuthTokensFromOTP` and
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode` appear in `crates/front-*` zero times, and the
four kept names appear only in `tools/build-rest-route-artifact.py` (the differ's own carrier table).
All six stay declared in `STUB_ROOTS` (`metadata/api/service.rs:14236`, `:14241`, `:14246`, `:14251`,
`:14526`, `:14841`) — removing a row there would shrink the declared census and file new
`op-missing`/`type-missing` rows.

## The change

`dispatch_public` no longer fabricates. The fallthrough answers the reference's credential-less
refusal with a null data node, and `anonymous_stub_answer` is deleted so the fabrication has no other
call site. `PUBLIC_AUTH_ROOT_FIELDS` loses the two roots the reference guards.

Pins:

- `the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them` (pure) carries the measured
  frames for all six names, so a future addition to the list without a matching reference answer goes
  red here.
- `a_root_the_reference_guards_is_refused_anonymously_not_answered_with_a_stub` (db) dispatches both
  dropped roots through `dispatch_public` and asserts `data` is null (not a stub object), code
  `UNAUTHENTICATED`, `subCode: UNAUTHENTICATED`, and the reference's friendly text verbatim.
- `the_public_workspace_and_sign_in_roots_are_the_unauthenticated_ones` was re-read, not edited:
  `signIn`, `getAuthTokensFromLoginToken`, `currentUser`, `objects` all still land where the pin says.

## Open legs

- Port-side anonymous answers for the four kept roots are deferred: the lane server on `:3097` was
  stopped by the resource pause, so `PORT_DOWN=true` is recorded in the log rather than guessed.
- The four real arms (`getAuthTokensFromSSOExchangeToken`, `getAuthorizationUrlForSSO`,
  `signUpInWorkspace`, `verifyEmailAndGetWorkspaceAgnosticToken`) are the next commits. Once the last
  lands, the public list and the arm table agree exactly, and the fallthrough becomes the safety net
  rather than a live answer path.
- Flip proof for this change needs a group of its own: re-adding a dropped name to the list, and
  re-introducing a stub answer in the fallthrough, are the two mechanisms the pins must bite on.
- File-ownership collision to settle with the coordinator: `feature/stub-root-arming` was dispatched
  owning only `metadata/api/handlers.rs`, which is the same file this change edits.
