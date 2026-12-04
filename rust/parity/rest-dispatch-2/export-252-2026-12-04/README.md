# export-252 — the `/file/record-export` unauth leg and its envelope key order

Live two-sided capture against the reference at
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and a dedicated port instance of this worktree's own
build (`/tmp/nudge-target-rest-dispatch-2/debug/nudge-server`) on `:3057`. **GET only** — no POST, no
mutation, nothing written to the reference or its DB (`writesIssued` in `capture-252.json`).

## Why this needed a capture and not just the ledger

`api-surface-diff.py` sorts the top-level keys before comparing (`envelope_shape` at
`rust/tools/api-surface-diff.py:455`), so `{"message":…,"error":…,"statusCode":…}` and
`{"error":…,"message":…,"statusCode":…}` are the *same* ledger row. That is the right call for a
shape diff, but it means the ledger structurally cannot score the second half of #252 — the raw Nest
writer's key order. Only a byte-exact Rust pin guards it, and a byte-exact pin is only worth its flip.

## The six legs

| leg | credential | status | body length | ref key order | order agrees |
| --- | --- | --- | --- | --- | --- |
| `no-credential-no-token` | none | ref 403 / port 403 | 69 / 69 | message → error → statusCode | yes |
| `no-credential-bogus-token` | none | ref 403 / port 403 | 69 / 69 | message → error → statusCode | yes |
| `no-credential-bad-id` | none | ref 403 / port 403 | 69 / 69 | message → error → statusCode | yes |
| `session-no-token` | session | ref 403 / port 403 | 91 / 91 | message → error → statusCode | yes |
| `session-bogus-token` | session | ref 403 / port 403 | 91 / 91 | message → error → statusCode | yes |
| `session-bad-id` | session | ref 403 / port 403 | 91 / 91 | message → error → statusCode | yes |

`summary`: `legs 6, scored 6, statusAgree 6, contentTypeAgree 6, bodyAgree 6, keyOrderAgree 6`.
Both `contentType` halves are `application/json; charset=utf-8`.

The two bodies:

```
69 B  {"message":"Forbidden resource","error":"Forbidden","statusCode":403}
91 B  {"message":"Invalid or expired export download link.","error":"Forbidden","statusCode":403}
```

Two behaviours are all this rests on, and both are visible in the table: the **guard order** (an
unauthenticated request gets the 69-byte `Forbidden resource` refusal even when the link token is
missing *and* when it is bogus — i.e. credential check wins over token check), and the **raw writer**
(message first, not the alphabetical/`statusCode`-first shape a `Json::from_value` writer would emit).
The bad-identifier legs matter as the negative control: an unparsable id must NOT fall through to the
record-lookup 404 body.

## Where it is pinned

| site | what it holds |
| --- | --- |
| `rust/crates/server/src/file/mod.rs:368` | `record_export_request` — auth check at `:391-395` (`crate::app_billing::forbidden_resource()`) *before* the link-token check at `:396+` |
| `rust/crates/server/src/file/mod.rs:646` | `record_export_error` — the writer; the body format string at `:658` is `"{{\"message\":\"{}\",\"error\":\"{error}\",\"statusCode\":{}}"` through `crate::routes::provider_envelope::json_body` |
| `rust/crates/server/src/file/mod.rs:1401` | `the_export_link_refusal_is_the_reference_raw_writer_body` — asserts the 91-byte literal at `:1413` and `body.len() == 91` at `:1417` |
| `rust/crates/server/src/file/mod.rs:1421` | `the_export_credential_is_required_before_the_link_token` — the 69-byte literal, `len == 69` |
| `rust/crates/server/src/file/mod.rs:1441` | `a_rejected_export_credential_is_the_reference_forbidden_resource` — bogus token still 69 B |
| `rust/crates/server/src/file/mod.rs:1457` | `an_unparsable_export_identifier_never_answers_the_record_lookup_body` — `assert_ne!` against `{"statusCode":404,"message":"Export not found.","error":"Not Found"}` |

## Flip pair (cargo, so 101 is the meaningful number)

`logs/flip-252.log`, per-leg bodies in `logs/flip-252-{red-order,red-name,green}.log`. Each mutant is
applied to the **writer**, then the whole `file::tests::` module runs, then the pristine copy is
restored and diff-verified.

```
=== FLIP swap_key_order
MUTANT_APPLIED=swap_key_order
LEG=red-order RC=101
RESULTS=1
MARK test file::tests::the_export_link_refusal_is_the_reference_raw_writer_body ... FAILED
RESTORED_IDENTICAL=swap_key_order
=== FLIP error_name_changed
MUTANT_APPLIED=error_name_changed
LEG=red-name RC=101
MARK test file::tests::the_export_link_refusal_is_the_reference_raw_writer_body ... FAILED
RESTORED_IDENTICAL=error_name_changed
=== FINAL GREEN
LEG=green RC=0
test result: ok. 10 passed; 0 failed; 0 ignored; 2596 filtered out
RESTORED_IDENTICAL=final
FLIP_DONE=2026-12-04T08:19:23Z
```

`git diff --stat -- rust/crates/server/src/file/mod.rs` after the battery: empty.

What the panic text actually shows, verbatim (`logs/flip-252-red-order.log`):

```
thread 'file::tests::the_export_link_refusal_is_the_reference_raw_writer_body' panicked at
crates/server/src/file/mod.rs:1413:9:
assertion `left == right` failed
  left:  "{\"error\":\"Forbidden\",\"message\":\"Invalid or expired export download link.\",\"statusCode\":403}"
  right: "{\"message\":\"Invalid or expired export download link.\",\"error\":\"Forbidden\",\"statusCode\":403}"
```

The second mutant renames the `error` slot (`Forbidden` → `ForbiddenException`) and produces the same
shape of failure with only the value differing.

## Two honest limits on that flip

- **Both mutants killed the same one pin.** The other three export pins stayed `ok` under both
  mutants, which is correct — they assert a *different* body (the 69-byte `Forbidden resource`) and a
  different constraint (guard order, no-404 fallthrough), none of which an order or name change touches.
  So the key-order guard is exactly `file/mod.rs:1413`, and the claim "four pins hold #252" would be
  wrong. Three pins hold the guard order and the refusal-body choice; one pin holds the byte order.
- **The failure text is the byte literal, not prose.** `assert_eq!(body, r#"{…}"#)` prints left/right,
  so the order difference is visible but the message does not say *why* order is pinned (the differ
  sorts keys). Adding that as an explicit assert message means a Rust edit plus a fresh red/green pair,
  and the disk guard bit before I could run it: `df -k /Users/tonminh-mac` read **6,352,356 KiB** free
  at `2026-12-04T08:20:12Z` against the 8,000,000 KiB floor, with four other lanes' cargo/rustc still
  active and `/tmp/nudge-target-rest-dispatch-2` at 8.0 GiB. No target dir or artifact was deleted.
  Follow-up: add the message to the `:1413` and `:1417` asserts and re-run this battery when headroom
  returns — the pin itself needs no change.

## Reproduce

```sh
cd .worktrees/rest-dispatch-2
python3 rust/parity/rest-dispatch-2/export-252-2026-12-04/scripts/export252.py
sh -c 'cd rust && CARGO_TARGET_DIR=/tmp/nudge-target-rest-dispatch-2 \
       cargo test -j 2 -p nudge-server --lib file::tests::; echo RC=$?'
sh rust/parity/rest-dispatch-2/export-252-2026-12-04/scripts/flip-252.sh   # RED/GREEN pair
```

Both drivers are committed under `scripts/`; `flip-252.sh` restores a pristine copy of `file/mod.rs`
after every leg and diff-verifies it, so a run cannot leave a mutant behind. `export252.py` reads
credentials from `/tmp/nudge-ref-creds.json` and `/tmp/nudge-server.env` by path (no value is stored in
this directory — `tokenFiles` names paths only) and starts/stops its own port instance on `:3057`. A
re-capture needs `:3001` up plus that port free.
