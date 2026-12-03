# HANDOFF — meta-converge → other owners, 2026-12-03

Everything here is a hunk or a follow-up that this lane **cannot** make because the file is outside
`rust/crates/server/src/metadata/api/**`.

## 1. `rust/crates/server/src/rest_metadata/entities.rs` — the bulk of the #168 REST rows

The REST facade builds its rows by asking the port's own `/metadata` for a fixed key list. Several of
those keys **do not exist on the reference** — measured this session against
`http://127.0.0.1:3001/metadata` (see `reference-captures-2026-12-03/mc-ref-view-graphql-keys.json`,
`mc-ref-viewfield-graphql-keys.json`, `mc-ref-overrides-probe.json`):

| selection list | line | key the reference rejects | reference's own error |
| --- | --- | --- | --- |
| `VIEW_SEL` | `entities.rs:261` `overrides` | `View.overrides` | `Cannot query field "overrides" on type "View".` |
| `VIEW_SEL` | `entities.rs:264` `objectMetadataUniversalIdentifier` | same | `Cannot query field … Did you mean …` variant |
| `VIEW_SEL` | `entities.rs:269`(approx) `universalOverrides` | `View.universalOverrides` | `Cannot query field …` |
| `VIEW_FIELD_SEL` | `entities.rs:62-66` | `applicationUniversalIdentifier`, `fieldMetadataUniversalIdentifier`, `viewUniversalIdentifier`, `viewFieldGroupUniversalIdentifier`, `relationTargetFieldMetadataUniversalIdentifier` | all five rejected on `ViewField` |
| `VIEW_FIELD_SEL` | `entities.rs:67` `universalOverrides` | `ViewField.universalOverrides` | rejected; the reference suggests `isOverridden` |
| `PAGE_LAYOUT_WIDGET_SEL` | `entities.rs:149-154` | `overrides`, `applicationUniversalIdentifier`, `pageLayoutTabUniversalIdentifier`, `objectMetadataUniversalIdentifier`, `universalConfiguration`, `universalOverrides` | same family |

Each of these asks lands as a port-only key (or a null) in the REST row, which is what the differ
counts as the "#168 17 view / 10 viewField" rows. **The fix is to stop asking, not to make the node
answer.** Do not add these keys to the GraphQL node builders to satisfy the facade — the reference
proves they are not part of the contract.

Two caveats for whoever takes this:
- `VIEW_FIELD_SEL:47-72` also asks for `workspaceId`, `applicationId`, `universalIdentifier`,
  `isSystemSideEffect`, `isOverridden`, `createdAt`, `updatedAt`, `deletedAt`. Before this branch the
  port's `view_field_dto` did **not** emit those, so the facade got nulls for real contract keys. That
  half is fixed here (`metadata/api/service.rs:1534`, `metadata/api/views.rs:105`), so a REST
  re-measure after merging will move in the good direction.
- `VIEW_SEL:235` similarly asks `workspaceId` / `isSystemSideEffect`, fixed by `views.rs:75`/`:178`.

## 2. `rest_metadata` — the `position` / `configuration` asymmetry is real, not a leak

`entities.rs:144-145` selects `position` and `configuration` as **leaf** fields. After this branch the
GraphQL node answers:

- `position` → `position_node` injects `__typename` (`page_layout_position.rs:12-14`), so a REST row
  carries `position.__typename`. Main pins that shape at `collections.rs:1163-1167`.
- `configuration` → the stored JSONB **verbatim**, no `__typename` (`service.rs:1723`). The member name
  is only produced when a selection asks for it, inside `project()`
  (`service.rs:2219-2231`), so REST rows are unaffected.

That means the REST projection now differs from the reference for `position` only, and this lane
cannot say which way the reference answers a *leaf* `position` over REST — no two-sided capture exists
for that path (the reference's fixture workspace has no dashboards). If the rest-metadata owner finds
the reference omitting `position.__typename` on the REST row, the fix is in the REST projection, not
in `position_node`, because `position_node` is what main's GraphQL tests pin.

Also note for the differ: a `Source::Metadata` row for a page-layout widget can contain a nested
`__typename` inside `position` and none inside `configuration`. If the ledger treats those two the same
way it will report a false row.

## 3. `metadata/api.rs` (not in this lane's enumerated set, no change needed)

#136 was already satisfied on main: `graphql.rs:275` `select_metadata_root` discounts
`is_meta_typename` when counting roots and returns the type name; `metadata/api.rs:254-306` uses it for
the `__typename`-alone case and `:415-425` merges the sibling key into `data`. Recorded so nobody
re-implements it. The only thing owed is the two-sided capture (`#136` in `LEDGER-ROWS.md`).

## 4. `metadata/page_layouts.rs` — deliberately untouched

The md-error-convergence lane's footprint includes this file. `page_layout_nodes` is reached through
`service.rs::project()` and is exercised by `page_layout_nodes_returns_typed_layouts`
(`service.rs:9383`), which is where the #207 assertions live instead — no page_layouts.rs edit was
required.

## 5. Coordinator notes

- **The brief's reference origin is wrong.** It says `ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost`; the live
  read-only app origin is `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with workspace
  `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`. Any lane that follows the brief's value gets a DNS failure or
  a workspace-claim mismatch.
- **`8618cab7` (the salvaged #227 commit) compiles.** `cargo check --all-targets` returned
  `CHECK_RC=0` on this worktree. The batch notes list it as "compiled-untested"; the compiled half is
  now true.
- **`rust/tools/api-surface-diff.py` has no stub logic at all.** `grep -c stub` returns 0. The only
  place it sends `{ root { __typename } }` is `probe_port_metadata_ops` (`:3415`), which discovers
  roots and then hits `/rest/<plural>`. So the differ cannot be the judge of what the stub responder
  answers — that is what `reference-captures-2026-12-03/mc-ref-argless.json` and
  `mc-score.txt` are for.
- **Disk is the binding constraint**, not CPU: `/System/Volumes/Data` at 99%, ~5 GiB free with ~16 live
  worktrees. This lane removed only its own `debug/incremental` (5.3 GiB) after checking `pgrep` showed
  no user for it.
- **Merge note:** `git diff --stat 1441a87b..main -- rust/crates/server/src/metadata/api/` is empty, so
  main has not touched this lane's file set since the branch point. The batch plan says take **my**
  `handlers.rs` in the `handlers.rs` collision — my edit there is the `VIEW_FIELD_COLUMNS` extension at
  `:2432` plus the exhaustive `ViewFieldRow` literal in `record_view_projection_matches_the_frontend_node_shapes`
  at `:5037`; both must survive the resolution or the crate stops compiling.

## 6. The response-level legs (third draft) and the env they needed

`#136` and `#168` were blocked on one thing: a `nudge-server` built **from this worktree**, so the binary
carries the `view_field_dto` / `project()` edits. Reproduce with:

```
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge
cargo build -j 2 --bin nudge-server            # BUILD_RC=0, 110,677,344-byte debug binary
bash rust/parity/meta-converge/serve-port.sh 3051   # sources /tmp/nudge-server.env
```

`serve-port.sh` overrides `NODE_PORT`/`SERVER_URL` only for that process, writes
`/tmp/mc-port-server.pid`, logs to `/tmp/mc-port-server.log`, and prints `PORT_READY=1` once
`POST /metadata {"query":"query{ __typename }"}` answers. It is a **second** server: the canonical
`:3000` instance and the harness port `:3040` mutex were left alone, and no lane ran
`test-workspace.sh`.

Then the three legs:

```
python3 rust/tools/mint-port-token.py http://127.0.0.1:3051 /tmp/mc-port-token.json
python3 rust/parity/meta-converge/probe-typename-alongside-root.py \
    rust/parity/meta-converge/reference-captures-2026-12-03/mc-136-typename-two-sided.json \
    reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
    port /tmp/mc-port-token.json http://127.0.0.1:3051
python3 rust/parity/meta-converge/probe-168-view-viewfield-keys.py \
    rust/parity/meta-converge/reference-captures-2026-12-03/mc-168-keysets-two-sided.json \
    reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
    port /tmp/mc-port-token.json http://127.0.0.1:3051
python3 rust/tools/capture-rest-metadata-port.py http://127.0.0.1:3051 /tmp/mc-port-token.json \
    rust/parity/meta-converge/rest-captures-2026-12-03/port
python3 rust/tools/diff-rest-metadata-captures.py \
    rust/parity/backend/rest-metadata-crud-2026-12-03/reference \
    rust/parity/meta-converge/rest-captures-2026-12-03/port \
    rust/parity/meta-converge/rest-captures-2026-12-03/dto-diff-vs-batchN-reference.txt
```

Both probes take the reference token file's `origin` (a `.localhost:` host) and replay it as `Host:`
against `127.0.0.1`; a port token file whose origin is a plain IP is used verbatim. Reference tokens
expire in roughly half an hour — `rust/tools/mint-reference-token.py /tmp/mc-ref-creds.json
/tmp/mc-ref-token.json` re-mints and prints only lengths.

Everything was read-only on the reference: the nine `#136` documents are queries, the three `#168`
documents are queries, and `capture-rest-metadata-port.py` issues GETs only (and only against the port).
The `#160` residual-2 leg is the one that could **not** be closed this way — proving the outbox behaviour
needs a write on the reference, so it stays open by rule, not by oversight.

Left behind when the lane stopped: the `:3051` server is killed (`/tmp/mc-port-server.pid`),
`/tmp/nudge-target-meta-converge` (a warm ~5 GiB cache — the next batch may want it, so it was not
deleted), the lane test DB `nudge_mc_lane_test` on postgres `:5444`, and the token files
`/tmp/mc-{ref,port}-token.json` (0600, mode set by the minting tools).

## 7. What to take, and why the worktree is still here

`feature/meta-converge-2` tip as of this writing is `13e5c0a9`, plus the docs commit that records it.
Batch O merged the branch at `2b0d5f47` as `f6b70383`, so
these commits are unlanded and **all of them are evidence, probes, or docs** — no `rust/crates/**` file:

```
196f0573  ce76b892  db9dff41  a109abfc  7fe7a2c4  c3ff5035  13e5c0a9
```

`a109abfc` is the only one with a source line in it, and that line is the `cargo fmt` collapse main
already made in `4996db01`; the cherry-pick lands its docs half and the source half resolves empty.
Taking the tip as one diff (`git diff 2b0d5f47..13e5c0a9 -- rust/parity/meta-converge`) is equivalent.

The worktree stays until that lands, per the standing clean-up rule: removing it now would strand the
unmerged artefacts, and a batch gate is in flight. After the docs commit is on main, the worktree, the
`feature/meta-converge-2` branch, and `/tmp/nudge-target-meta-converge` can all go.

## 8. H2 breaks the differ's fidelity selftest — the exact fixture edit (file is not mine)

Measured, not inferred: `--differ-fidelity-selftest` exits **0 on main's tree** and **1 on this
branch's tree** with exactly one new failure —

```
FAIL fidelity: message of a constructed error cites the shared envelope writer instead of the
line that wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:170'
```

`rust/tools/api-surface-diff.py:2358-2364` builds a synthetic not-found envelope whose literals the
resolver looks up by whole-string match (`value_line`, `:982`). Two of those literals were page-layout
error strings that `bff1124b` replaced with the reference's wording, so the lookup now misses and the
row falls back to `errors.rs` — which is precisely what that check forbids. The anchor table itself is
safe: `ANCHORS` resolves `errors.rs` by text (`:878-880`, resolved by `text_line(..., "fn to_json")`), and no anchor points into
`page_layouts.rs`, so inserting the not-found family did not move anything.

Paste-ready replacement for `:2358-2367` (verified with
`rust/parity/meta-converge/probe-h1-fixture-anchors.py`, which imports the differ and asks the
resolver where each candidate anchors — see §8.1):

```python
    not_found = {"http": 200, "code": "NOT_FOUND", "subCode": None,
                 "extensionKeys": ["code", "userFriendlyMessage"],
                 "userFriendlyMessage": "An error occurred.",
                 "httpExtension": None, "hasData": True,
                 "message": "Page layout to update not found"}
    for field in ("message", "userFriendlyMessage", "extensionKeys"):
        anchor = error_field_anchor(field, not_found, "metadata")
        if not anchor or anchor == ANCHORS["error_envelope"]:
            failures.append("%s of a constructed error cites the shared envelope writer instead of the "
                            "line that wrote the value: %r" % (field, anchor))
    if not_found["extensionKeys"] and error_field_anchor(
            "extensionKeys", not_found, "metadata") != value_line(not_found["userFriendlyMessage"]):
        failures.append("the key-set row no longer cites the constructor that added the extra keys")
```

Why each piece, measured against main:

* `subCode` must leave the checked-field tuple. The post-H2 GraphQL envelope has no `subCode` at all
  (`rest-after.txt` shows the REST body still carries `"code":"PAGE_LAYOUT_NOT_FOUND"`), and
  `value_line(None)` returns `None`, so `error_field_anchor("subCode", …)` legitimately resolves to
  `ANCHORS["error_envelope"]` — the check would fail on a fixture that is otherwise correct.
* the key-set comparison has to target `userFriendlyMessage`: on main it already resolves
  (`keyset==value_line(userFriendlyMessage)? True`) while `value_line(subCode)` is `None` once the
  field is dropped, so the old comparison would report a false failure.
* the `message` literal must be one the port writes as a whole string. The read roots now answer a
  `format!` (`page_layouts.rs:221`), which no whole-literal match can find, so the fixture takes
  a write-root literal that is a plain string (`page_layouts.rs:259` `layout_to_update_not_found`).

### 8.1 What is NOT proven here

I could not run the selftest to completion inside this lane: `fidelity_selftest()` first demands
`$OUT_DIR/differ-fidelity-probe-2026-12-03.json` and `differ-fidelity-dispatch-fixture.rs` (the
differ-fidelity lane's artefacts). Copying them into a scratch `OUT_DIR` made the run reach the
fixture checks, which is where the one failure above came from — the rest of the checks were green
on both trees. Applying §8 therefore still needs a full `bash rust/tools/differ-fidelity-run.sh` by
whoever owns that file.

## 9. Overlap with `feature/md-error-envelope` — land one copy

That branch (`6d7ba4e7`, `17c93cc7`) carries its own `page_layouts.rs` / `selection.rs` /
`handlers.rs` / `api.rs` hunks for the same H2/H5 rows. They are **not** the same code:

* its read-root gate keeps the UUID parse and only re-labels the error; mine removes the parse so a
  non-UUID id behaves like the reference's opaque string (`before-two-sided.txt` row
  `layout-malformed` vs `after-two-sided.txt`).
* its handlers-side partial-data arm is keyed on a literal root-name list; mine derives it from
  `ROOT_TYPE_TEXTS` (`selection.rs:12541`), so the 33 nullable roots listed in
  `h2-envelope-2026-12-03/nullable-roots.txt` follow the SDL instead of a second table.
* its write roots echo the message it was fixing; mine use upstream's `to update` / `to destroy`
  literals (table in `NOT-FOUND-ENVELOPE.md`), which is the row the parked lane left open.

Take this branch's copies, then re-run §8 — the parked branch's fixture would need the same edit for
different reasons.

## 10. Task #227 — the three things this lane could not do inside `metadata/api/**`

1. `metadata/api.rs:351` calls `handlers::dispatch_public(&state, &field, &variables)` with no
   request parts. `signOut` (and any future cookie-consuming public root) therefore revokes nothing
   even though the node now answers `true` like the reference. Owner: whoever holds `metadata/api.rs`.
2. `metadata/api.rs:76-105` (`GraphQlError::from_auth_error`) publishes `userFriendlyMessage` as the
   lingui object for the `UNAUTHENTICATED` arm (`:93-96`) while the reference's `/metadata` renders a
   string, and its arm list has no `SIGNUP_DISABLED` case so a sign-up rejection would serialise as
   `INTERNAL_SERVER_ERROR` instead of upstream's 403 → `FORBIDDEN`
   (`auth.exception.ts:104-125`). This lane worked around the first half at its own call site
   (`handlers.rs:1605 auth_graphql_error`, `handlers.rs:1568 auth_friendly_message`); the shared fix
   belongs in `api.rs` so the authed metadata path gets it too.
3. `auth/account_tokens.rs` already implements the password-reset flow for the REST plane —
   `find_live_password_reset_token` `:929`, `invalid_password_reset_token_error` `:945`
   (= `AuthError::forbidden("Token is invalid")`, the reference's exact envelope),
   `validate_password_reset_token` `:949`, `update_password_via_reset_token` `:982`,
   `email_password_reset_link` `:859`. Three `/metadata` roots
   (`validatePasswordResetToken`, `updatePasswordViaResetToken`, `emailPasswordResetLink`) should
   reuse them rather than the stub, but `hash_token` `:101` and those functions are private. Making
   them `pub(crate)` is a change in `auth/**`, outside this lane's set.

## 11. Two holes the command-menu slice (`def539ff`) found but did not close

1. **The shared `/metadata` test helper never runs the validator.**
   `metadata/api/test_support.rs:160 run()` goes `parse_request` → `select_operation` →
   `is_public_metadata_root_field ? dispatch_public : dispatch`. `selection::validate` is called
   only from production (`metadata/api.rs:308`), so every test that drives a document through
   `run()` — including all the page-layout and collection legs — passes whether or not the root is
   a validated one. That is why the command-menu caller could stay invisible across the whole
   batch history: `front-app/src/records.rs:43` sends `FindManyCommandMenuItems`, the root was
   never in `ROOT_FIELDS`/`ARG_SPECS`, and no harness leg reached the code path that would have
   rejected it. Converting `run()` to call `validate` for `is_validated_root` fields is the fix,
   but it changes the contract of every existing `run()` assertion in `metadata/api/**`, so it is
   a deliberate lane of its own rather than a by-product. Owner: whoever holds `metadata/api/**`
   next (this lane can do it if the coordinator wants it in the same batch).
2. **The `wants_connection` branch has no two-sided evidence.** `handlers.rs:3373` keeps answering
   the legacy connection shape (`edges`/`totalCount`) for a caller that selects it, because the
   reference cannot be probed with that document without first making the root *accept* the
   arguments — and the reference's own contract rejects them (`Unknown argument "paging" …`,
   captured in `cmd-menu-233/ref-command-menu.json`). So the branch is defended only by "no
   reference counterpart exists", not by a measurement. If the frontend is ever found to still send
   the connection document, the honest answer is to delete the branch and let the argument
   validation reject it, matching the reference. Affects `metadata/api/**` only.
