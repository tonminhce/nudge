# Auth roots made real (batch AT block, 2026-12-04)

Lane `9162a9af…` / branch `feature/meta-converge-2`. Six public auth roots moved out of
`const STUB_ROOTS` into real `dispatch_public` arms. Narrative and the reference envelope table are
in `rust/UI_PARITY.md` (section "The six public auth roots answer through their auth handlers").

## Files here

| file | what it is |
| --- | --- |
| `capture-reference-auth-envelope.py` | read-only probe of the reference's `/metadata` error envelope for the six roots; prints a row census before and after so a mutation that persisted would be visible |
| `reference-auth-envelope.txt` | its output - healthz 200, eight legs, `census-before` == `census-after` |
| `flip-pins` run: `flip-auth-roots.log` | eight-leg verdict from `../metadata-errors-aa-2026-12-04/flip-pins.sh auth-roots` |
| `flip-auth-roots-run1-throttled.log` | the discarded first run, kept because it shows the throttle coupling (`FAILED_LEGS=2` on the reset-link legs) |
| `module-suite-metadata-api.log` | `cargo test -p nudge-server metadata::api` on `nudge_ui_parity`: 370 passed / 3 failed |

## The three module failures are not from this diff (static A/B, no db_test needed)

All three panic with `no encryption key matches the envelope key id` (`auth/crypto.rs:108`). The
dynamic A/B (check the four files out at the parent commit and re-run the three tests) is deferred
until the coordinator's harness is clear, so the claim is made structurally instead:

- `metadata::api::collections::collection_tests::public_auth_and_analytics_roots_answer_the_reference_shape`
  fails at `collections.rs:712`, which asserts on `getLoginTokenFromCredentials`. `collections.rs`
  has 0 diff lines against `origin/main`, and the roots opened here are none of `checkUserExists`,
  `trackAnalytics`, `getLoginTokenFromCredentials`.
- `sign_in_and_login_token_exchange_round_trip_through_the_public_dispatch` (`handlers.rs:6500`) and
  `the_renew_token_root_rotates_the_pair_and_refuses_a_bogus_app_token` (`handlers.rs:6621`) fail on
  `signIn` / `renewToken` - neither is in this block. Neither function name appears on any `+`/`-`
  line of `git diff origin/main HEAD -- metadata/api/handlers.rs`.
- `auth_config()` (`handlers.rs:6314`, `encryption_key: None`) is the shared cause and is not
  modified by the diff; the six new pins only *call* it (six added call sites).

## Redis

Zero `Connection refused` lines in `flip-auth-roots.log`, `flip-auth-roots-run1-throttled.log` and
`module-suite-metadata-api.log`. The flip script exports `TEST_REDIS_URL`-shaped db URLs on
`127.0.0.1:6379` (dbs 9 and 10) rather than starting its own server.
