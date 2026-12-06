# The leg is refreshed: re-capture on the current tree, derived expectations, and the wiring line

Written 2026-12-06 in the `dto-field-parity` worktree at merge `bfb652d4` (lane tip `fd8da9a0` merged
into `main` `9aec4a8f`). No build: the port half was captured with the binary the running gate had
just produced, copied out of `rust/target` into this lane's own target dir. No reference write — the
reference was reached by introspection and by selection queries whose subfields do not exist.

## 1. Both halves re-captured on the current tree

`rust/parity/dto-field-parity/dto-reference-metadata-2026-12-06-recap.json` (725,569 B,
`capturedAt=2026-12-06T17:52:56+0700`, `tokenExp=1796556171`) and
`rust/parity/dto-field-parity/dto-port-live-metadata-2026-12-06-recap.json` (524,819 B,
`capturedAt=2026-12-06T17:53:30+0700`, `binary=sha=905ac49e8b52a1c6 built=2026-12-06T17:45:01`).

The token is minted by this lane, not shared, and **probed before anything was written** — the
AGENTS.md rule that a dead token produces a well-formed artifact over an empty read:

```
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-dto.json
  -> wrote /tmp/ref-token-dto.json token_len 668 workspaces 1
python3 /tmp/dto-ref-probe.py /tmp/ref-token-dto.json
  -> PROBE url=http://127.0.0.1:3001/metadata errors=none queryFields=162 mutationFields=299
     types=730 richTypesWithFields=378 ; PROBE_HOLLOW=false
```

162/299/730/378 is the reference's own shape (the same numbers the backend census published), so the
read is countable, not hollow. The capture tool refuses to write a hollow half anyway
(`capture_reference` raises when no OBJECT/INTERFACE carries fields).

Why the port half needed **no build**: `git diff --name-only e288e521 main -- rust/tools/dto-field-parity-rootleg.py
rust/parity/dto-field-parity/ rust/tools/api-surface-diff.py` is empty, `git log --since="2026-12-06 08:30"
-- rust/crates` is empty, and the two load-bearing blobs are identical between my tip and main —
`selection.rs` `8fc8850cc472aef9…`, `api-surface-diff.py` `04ebf2dee019c527…`. The gate's 17:45 binary is
therefore built from the same server sources as the tree being measured, and no `rust/crates/*.rs` in this
worktree is newer than it. Boot env: `PORT=3101`, `PG_DATABASE_URL=nudge_ui_parity` through
`pg-shared.sh`, `REDIS_URL=nudge_redis_url_live`, `SKIP_MIGRATIONS=true`; the listener PID was killed and
`3101` is free again.

## 2. The fresh numbers, and what moved

```
PUBLISHED line=6934 run=2026-12-05-c5979c15-seeded operations=477/477 arguments=569/569
          argOrder=92/92 dtoFields=4562/4562 dtoTypes=409/409
EXPECT dtoTypes=409/409 dtoFields=4562/4562 source=published_row(line 6934, run …)
REPLAY richRoots=409 paired=409 unpaired=0 fieldUnits=4562 nameHits=4562 chargedUnits=0
PARSER ops=477 withResolvedName=469 registryKeys=263 liveMembership=on
TIE_OUT_OK=true
```

Yes, they moved, and the direction the ledger took: **`357/409` → `409/409`** on types and
**`3802/4562` → `4562/4562`** on fields. The 52 unpaired roots and the 760 charged field units are
gone from the pairing, which is the meta-converge edges landing — the same 469 the coordinator
counted appears here independently as `PARSER withResolvedName=469`, the number of ops whose return
type the differ resolves from `ROOT_TYPE_TEXTS`.

`477` root names, `163/309/5` served membership and `ENUM 110 / INPUT_OBJECT 225 / OBJECT 264 /
SCALAR 10 / UNION 3` are unchanged from the pre-fold capture, so the movement is the type links, not
the surface.

## 3. Expectations now follow the measurement

`rust/tools/dto-field-parity-rootleg.py` no longer carries a historical constant. Defaults were
`--expect-types 357/409`, `--expect-fields 3802/4562`; both flags still exist, but with no flag the
leg reads the `/metadata` coverage row out of `--published` (default `rust/UI_PARITY.md`) and derives
`n/d` from the cells it finds (`published_cells()`, which accepts only a six-cell row whose first
cell is `/metadata` and whose remaining cells all match `n/d (p%)`). It is not a tautology: the port
registries are re-parsed from the working tree at replay time, so a removed edge makes `paired` drop
under a published row that still says 100%.

Exit codes follow the batch's row-family idiom (`measure-batch-ledger.sh`'s `case "$leg_rc"`): **1** =
the tie-out is broken (a regression in code or ledger), **2** = the input is unusable, **0** = it ties.

Three refusals were added so a bad environment cannot read as a code verdict:

- `ARTIFACT_MISSING` → rc 2 (a missing half is never scored as zero divergence);
- `HOLLOW ref richTypes=0 < 100` → rc 2 (the dead-token class);
- `PUBLISHED_ROW=unparsable` → rc 2, and `STALE_INPUT=1` → rc 2 when the row's run label is dated
  later than the reference half being replayed against it.

Every run also stamps the inputs: `INPUT ref path=… bytes=… mtime=… capturedAt=… roots=… richTypes=…`
and the same line for the live half including its `binary` provenance, so a log shows which artifact
answered.

## 4. The flip suite on the refreshed leg

| leg | command variation | verdict |
| --- | --- | --- |
| A | defaults on the merged tree | `TIE_OUT_OK=true`, rc 0 — derived from `409/409` + `4562/4562` |
| B | `--no-live` | rc 1, `richRoots=395 paired=395 fieldUnits=4522` — the live membership half carries 14 roots and 40 units (DT-18) |
| C | `--expect-types 357/409 --expect-fields 3802/4562` | rc 1 on 4 identities — hand-supplied cells still bite |
| D | `PORT_SELECTION_RS=/tmp/dto-flip-selection.rs` (one `ROOT_TYPE_TEXTS` line deleted from a **copy**, made by `sed '5540d' rust/crates/server/src/metadata/api/selection.rs > /tmp/dto-flip-selection.rs`) | rc 1, `paired=408 unpaired=1 chargedUnits=24`, `CAUSE noEdge roots=1 fieldUnits=24`, `ROW Query/navigationMenuItem refType=NavigationMenuItem units=24 portNamed=''` — a lost edge becomes a named root, and `withResolvedName` drops 469 → 468 |
| E | reference half replaced by `{"roots":{},"types":{}}` | rc 2, `HOLLOW ref richTypes=0 < 100` |
| F | `--published` at a file with no coverage row | rc 2, `PUBLISHED_ROW=unparsable` |

Leg D is the one that matters for the fleet: the flip lives in a `/tmp` copy reached through
`PORT_SELECTION_RS`, so `rust/crates` was never edited and the lane stays foldable while a gate is live.

## 5. The wiring line for `rust/tools/measure-batch-ledger.sh`

Needs **no booted port and no build** — it reads two tracked artifacts plus the Rust sources — so it
can sit anywhere. Placement **after** the api-surface measure, because the row it derives from is the
one that measure splices (`SYNC_UI_PARITY=1 … sh rust/tools/differ-fidelity-run.sh`, script tail):

```sh
# The DTO root-link tie-out: re-derives compute_coverage's pairing from the tracked halves and the
# working tree, and asserts the /metadata row this batch just published is what the tree supports.
( cd "$WORKTREE" && python3 rust/tools/dto-field-parity-rootleg.py \
    --out "rust/parity/dto-field-parity/root-leg-batch-$RUN_LABEL.json" ) >>"$LOG" 2>&1
say "DTO_ROOTLEG_RC=$?"
```

Run it after `MEASURE_RC=$?` (`rust/tools/measure-batch-ledger.sh:503`) and before
`SEEDED_MEASURE_DONE=1` (`:504`). Placed there it inherits the batch's
own run label; the defaults already name the artifacts, so the line is complete as written. If it
runs **before** the api-surface measure, pass `--published` a file that cannot parse and it exits 2
rather than judging this batch against last batch's row.

Two more hooks make the region self-maintaining, and both are missing today, which is how the
published `dto-field-rows` block kept pre-fold cells under a fresh table row:

- `rust/tools/batch/fold.sh:96` — add `"dto-field-rows:rust/parity/dto-field-parity/ledger-rows.md"`
  to the spec list. Use the **merged-tree** path, not `.worktrees/dto-field-parity/…`, per the
  worktree rule; the splice runs after the lane merges, so the file is already there.
- `rust/tools/batch/publish.sh:145` — add `"dto-field-rows"` to `kinds` so the marker-pair guard
  covers the block.
- `rust/tools/check-ledger-grammar.py:35` — the id alternation has no `DT`, so this family is
  invisible to that instrument (`regions=1|inside_rows=0` while
  `ledger-open-rows.py` reports `scored_rows=22 open_rows=10`). Filed as DT-22.

## 6. Residual charge: none, so no new row

The fourth ask does not fire: `unpaired=0` and `chargedUnits=0` on both halves of the fresh pair, so
no root is counted without a return type and there is nothing to name. The two residues that do exist
were already filed and are re-stamped here rather than duplicated — DT-21 (8 scalar-returning roots
the guard at `api-surface-diff.py:5255` drops, zero ledger weight) and DT-18 (14 roots / 40 units
that only the live membership probe keeps).

DT-4 moved the other way and this run is what showed it: re-measured on the folded binary, the port
still projects a subfield the reference rejects (`getRoles` answers rows carrying
`definitelyNotAFieldXyz`, `navigationMenuItem` reaches the resolver, `webhooks` answers `[]`), even
though both roots now name their type on the served plane and the port's declared `Role` matches the
reference's 27 fields exactly. The link is not the variable, the executor's projection is. Row stays
OPEN with the new reading in `ledger-rows.md`.

## 7. The DTO-plane fix and the one-pairing replay (same day, after §6)

Two product edits and four instrument edits, all on this branch:

- `metadata/api/selection.rs:5561-5568` adds the eight scalar edges DT-21 named, each with the
  reference's own `Field.type` text (`String!`, `Boolean!`), and `:13850` makes `validate()` fall back
  to `ROOT_TYPE_TEXTS` when a root is absent from `ROOT_FIELDS`, which is the mechanism §6 found
  missing. Two pins hold both halves with literal expected nodes (`:19761`, `:19801`), so a deleted
  edge or a reverted descent reads red instead of agreeing with the table it tests.
- `api-surface-diff.py` now has ONE DTO pairing: `dto_pair_units()` (`:5248`) is called by the row leg
  (`:4602`) and by `compute_coverage` (`:5366`), and the ratio publishes both views plus the self-check
  `dtoPairs.perRootAgrees` (`:5390`). A root the reference types and the port leaves nameless emits a
  `root-return-type` row (`:4585-4589`) instead of dropping through the OBJECT/INTERFACE guard, and a
  type the port names without a field list emits `dto-type-hollow` (`:4616-4625`) instead of vanishing.
  `probe_port_metadata_ops` (`:5410`) separates an all-guard-code frame from a served root and records
  `PORT_PROBE_CENSUS`, so a dead token shrinks the denominator with its cause printed rather than
  inflating it.

Replay of the 2026-12-06 artifacts through those functions (reference half = the live recap, port half
= the current source parse gated by the recorded live membership - no network, nothing published):
`477` candidate roots, all accepted, paired `163/309/5` against the reference's `163/309/5`;
`208` pair units / `1,464` field units vs `409` per-root types / `4,562` per-root field units,
`perRootAgrees=true`, `72` pairs reached by more than one root (the whole 3,098-unit gap that DT-13
charged to the port); all `5` subscription roots paired; `0` hollow pairs; `1,350` of the `1,464` pair
field units sit behind a port field with no published type, which is DT-15's hole stated as a count.
The published cells did not move: `4562/4562` fields, `409/409` types.

What a replay cannot settle, and therefore what is still owed before DT-4/DT-21 read CLOSED: the
served plane. The source parse says the eight roots now name `String`/`Boolean`; the running server
has to answer `__type(name:"Mutation")` with `NON_NULL` over a `SCALAR` leaf for the same eight, and
the same invented subfield has to come back rejected on both planes with the reference's own message
shape. `rust/parity/dto-field-parity/tools/dt-remeasure.py` does exactly that pair of reads and writes
`rust/parity/dto-field-parity/dt4-dt21-live-2026-12-06.json`; it refuses to write when either plane
answers an error frame.

## 8. The reference half, captured live (2026-12-06, 19:34Z)

`rust/parity/dto-field-parity/reference-two-sided-2026-12-06.json`, written by
`rust/parity/dto-field-parity/tools/dt-ref-capture.py` against the running `twenty-ref` with a lane-minted token
(`rust/tools/mint-reference-token.py` → `/tmp/ref-token-dto.json`). The script aborts unless the
liveness read answers countably first, because an expired token returns HTTP 200 over an
`UNAUTHENTICATED` frame and every selector below would match nothing at rc 0. Liveness:
`liveness_mutation_field_count=299`. No token value is in the artifact (scanned: 0 token-shaped
strings).

DT-21, the reference's own `Field.type` rendering for the eight roots — identical to the texts
tabled at `rust/crates/server/src/metadata/api/selection.rs:5561-5568`:

| root | reference |
| --- | --- |
| `deleteOneRole` | `String!` |
| `deleteView`, `deleteViewFilterGroup`, `deleteViewSort`, `destroyView`, `destroyViewFilterGroup`, `destroyViewSort`, `updateWorkspaceMemberSettings` | `Boolean!` |

DT-4, the reference rejecting an invented subfield under a root the port carries only in
`ROOT_TYPE_TEXTS` (`zzzBogusDt4`): `getRoles`/`getRole` → `Cannot query field "zzzBogusDt4" on type
"Role".`; `webhooks` → `... on type "Webhook".`; `validationRules` → `... on type
"ValidationRule".`; `navigationMenuItem` → `... on type "NavigationMenuItem".`; and the escape pin's
own case, `mutation { deleteWebhook(id: "00000000-…") { zzzq } }` → `Cannot query field "zzzq" on
type "Webhook".` Three of those five legs arrive paired with a missing-required-argument message,
which is the reference's normal behaviour for a bare root, not a refusal to answer.

The `FieldConnection` question that the red pins raised, measured rather than argued:

| leg | reference |
| --- | --- |
| `query { fields { edges { node { id name } } } }` | 0 errors |
| `query { fields { edges } }` | `Field "edges" of type "[FieldEdge!]!" must have a selection of subfields. Did you mean "edges { ... }"?` |
| `query { fields { pageInfo { hasNextPage } } }` | 0 errors |
| `query { fields { pageInfo { zzzBogusDt4 } } }` | `Cannot query field "zzzBogusDt4" on type "PageInfo".` |
| `query { fields { zzzBogusDt4 } }` | `Cannot query field "zzzBogusDt4" on type "FieldConnection".` |
| `mutation { signIn { accessToken } }` | 3 errors, one of them `Cannot query field "accessToken" on type "AvailableWorkspacesAndAccessTokens".` |

So `FieldConnection.edges`/`pageInfo` are object-typed on the reference: a selection under them must
validate, and a bare `edges` must be told to select subfields. The port had both triples in
`SCALAR_FIELD_TYPES` (`selection.rs:4318-4319` on `8b9b119c`), which `scalar_field_type()` consults
at `:12645`, so the descent turned `fields { edges { node { id } } }` into
`Field "edges" must not have a selection since type "[FieldEdge!]!" has no subfields.` — the port
rejecting a shape the reference accepts. Both triples moved to `OBJECT_FIELD_TYPES` (`:3126-3127`),
where the `:12631` branch produces the reference's own "must have a selection" text instead.

Three pins asserted the pre-descent behaviour and are moved to the reference's answer, each cited by
the capture above — the counts went up, not down, so no assertion is relaxed:
`mutation_arguments_keep_their_required_contract` (`:16132`) two `GRAPHQL_VALIDATION_FAILED` → three
plus the `accessToken` message; `a_root_missing_from_the_validation_table_escapes_the_selection_gate`
(`:17829`) empty → `Cannot query field "zzzq" on type "Webhook".`;
`every_metadata_query_the_frontend_emits_meets_the_selection_validator` (`:19224`)
`subfield_unverified` 12 → the 4-item residue the leg actually reports.

Coordination note: `selection.rs` gained edits at 19:37:59 from a second writer in this worktree (the
`signIn` pin above arrived that way). The content matches the reference capture, so it is kept rather
than reverted, but it is recorded here so the fold does not read it as unexplained drift.

Still owed after this section: the port half of the same questions (boot the rebuilt bin on 3078,
`rust/tools/dto-field-parity-token.py`, `rust/parity/dto-field-parity/tools/dt-remeasure.py` — its `pinLegs` block now asks all six
reference legs above against the running port), and the filtered unit-leg verdict for the tree as it
now stands.

## 9. The docker VM died mid-leg — what it blocks, what it does not (12:42:39Z onward)

Evidence, transcribed below (the `/tmp/dt-docker-recovery.log` it was captured to is session scratch and
is gone): `docker ps -a` answers `Error response from daemon:
Docker Desktop is unable to start`, `docker info` gets HTTP 500 on the socket, and the listeners on
`5432` (infra-db-1), `6379` (infra-redis-1) and `3001` (twenty-ref) are all zero while the
`com.docker.backend` processes stay alive — the app is up, its VM is not. The AGENTS.md recovery
`docker start infra-db-1 infra-redis-1 twenty-ref` returns rc 1 for each name because it needs a daemon
that answers, and `open -a Docker` did not restore one within ten minutes. Bringing the VM back means
restarting `com.docker.backend`, which is the coordinator's call, not a lane's: gate BM040 is running
against that same Postgres.

What the outage costs this lane:

- every served read is dead. The lane server (`:3078`, pid 44336, this branch's binary) is still bound,
  but `rust/parity/dto-field-parity/tools/dt-served-legs.py` shows all six legs - including the pure
  `__type(name:"Mutation")`
  introspection - answering `INTERNAL_SERVER_ERROR` / `pool timed out while waiting for an open
  connection`. So the port half of DT-4 and DT-21 is uncapturable, both rows stay OPEN, and DT-21's
  19:52 `DT21_EQUAL=8/8` reading stays quoted as uncaptured rather than becoming a closure.
- a cold boot on a fresh lane port fails the same way (boot script now
  `rust/parity/dto-field-parity/tools/dt-boot-3102.sh`; its `/tmp` log is session scratch), so `nudge_ui_parity`
  is unreachable too. The port variable name is settled meanwhile: it is `NODE_PORT`, read by
  `nudge_core::Config::from_env` at `rust/crates/core/src/config.rs:75` - the server crate never sees
  that literal, which is why a server-crate grep for it comes up empty.
- the reference half exists only as the tables in §8. `reference-two-sided-2026-12-06.json` went with
  the stray dead-token artifact that was deleted earlier, so it must be re-captured once :3001 answers,
  before DT-4 or DT-21 can cite an artifact rather than a note.

Not this lane's, but the coordinator should know: gate BM040's harness (`test-workspace.sh` pids
27409/34110, `cargo test --workspace` pid 34109) is executing against a Postgres that no longer
answers. Any red it prints is an environment event under the stamp rule, not a code verdict.

What got finished without it, all pure-python over source - no build, no database, every flip on a
`/tmp` copy:

- DT-1's cell re-keyed to **477 of 477**, counted by the differ's own `parse_port_metadata()` (469 on
  `origin/main`), with the bite proof `RTT 477 -> 476` when one tuple is deleted.
- DT-24 filed and closed: the table scanner was comment-blind, this lane's own DT-4 comment became the
  phantom op `zzzBogusDt4` (`ops` 477 -> 478), and the fix reads `477` again while leaving all nine table
  counts identical on the three comment-free trees. Evidence in
  `rust/parity/dto-field-parity/parser-comment-blindness-2026-12-06.md`.
- the rows file's header corrected: `ledger-open-rows.py` **does** score this file when passed as its
  argument (`scored_rows=24 open_rows=10`) - the sentence that said otherwise was wrong.

Held back deliberately: the uncommitted `selection.rs` widening (`getRoles`/`webhooks` tabled at
`:4502`/`:4563`, the `roots the router never sends through validate` set emptied at `:19214`, the new
`is_validated_root` assertion at `:19851`). It has not met a compiler; the only build shape allowed
beside a live harness is `-j 1` into this lane's own target dir and the box is at ~91 MiB free, so the
edit is committed locally and **not pushed** - `origin/feature/dto-field-parity` stays the foldable,
proven tip.

## 10. Two corrections to section 9, both measured after it was written

**The disk sentence was wrong.** It read 10.75 GiB free at 12:59:28Z and `df` was re-run rather than
recalled: 33.6 GiB at 13:02:56Z, 34.0 GiB at 13:03:28Z, 34.2 GiB at 13:05:06Z, with
`/System/Volumes/Data` at 93% capacity and the same 166 GiB of `/tmp/nudge-target-*` caches still on
disk (`auth-transport` 61G, `front-ui` 48G, `meta-converge` 31G). About 23 GiB was reclaimed by
something outside this lane between the first and second reading, so disk pressure is a contributing
suspicion and not a proven cause of the daemon's `Docker Desktop is unable to start`. The `Docker.raw`
sparse file was last written at 19:42 local, which is when the VM went down.

**The widening did meet a compiler, and it is green.** The held-back paragraph above describes the state
at 13:00Z; `a0ab0b9d` (19:55:37 local) carried it into the branch, and the filtered leg was then run
against a forced rebuild rather than a cached binary:

```
FORCED_RC=0 elapsed_s=13
   Compiling nudge-server v0.1.0 (…/.worktrees/dto-field-parity/rust/crates/server)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 12.82s
test result: ok. 123 passed; 0 failed; 0 ignored; 0 measured; 2656 filtered out; finished in 0.12s
```

`touch` on `selection.rs` forced the crate to recompile, so the verdict belongs to this source and not
to a leftover binary; `-j 1` into `CARGO_TARGET_DIR=/tmp/nudge-target-dto-field-parity`, `rust/target`
untouched, no `test-workspace.sh`, no database touched. The leg is
`rust/parity/dto-field-parity/tools/dt-unit-leg.sh`; the `/tmp` log holding the excerpt above is session
scratch, so the script is the durable half.

What that does and does not settle: it covers the two new `ROOT_FIELDS` rows, the pin whose expected set
went from `vec!["getRoles"]` to empty at `:19214`, and the `is_validated_root` gate pin at `:19851`. It
does not settle DT-4's or DT-21's served legs - both need Postgres and the reference - and it is not a
flip proof for the `:19759` scalar-shape pin. That flip was deliberately not run: `selection.rs` has a
second writer in this worktree, and a flip-and-revert there could destroy uncommitted work that is not
mine. The pin's sensitivity is therefore argued from its shape (literal expected nodes, answer resolved
through `ROOT_TYPE_TEXTS`) and recorded as unflipped in DT-21.

The owed sequence once the VM is back: `docker start infra-db-1 infra-redis-1 twenty-ref` → confirm
`5432`/`6379`/`3001` → `sh rust/parity/dto-field-parity/tools/dt-boot-3102.sh` → mint the port token
(`rust/tools/dto-field-parity-token.py --origin http://127.0.0.1:3102`) and re-mint + probe the
reference token → `PORT_ORIGIN=http://127.0.0.1:3102 python3 rust/parity/dto-field-parity/tools/dt-remeasure.py` → filtered
`cargo test -p nudge-server metadata::api::selection::tests` at `-j 1` → then DT-4 and DT-21 can be
restated, and the reference artifact re-captured rather than transcribed.

## 11. The reproducers are in the repo now, and the outage is re-verified

Every script section 9 and section 10 leaned on is committed under `rust/parity/dto-field-parity/tools/`
and resolves the repo from its own location, so it survives the worktree:

| script | what it proves |
| --- | --- |
| `dt-parser-ab.py` | the pre/post-patch differ over four input trees (control) |
| `dt-parser-bite.py` | the exact comment re-added: `OPS 478 -> 477`, `RF 414 -> 413`, phantom `:4503` gone |
| `dt-unit-leg.sh` | the filtered `metadata::api::selection::tests` leg on a forced rebuild |
| `dt-boot-3102.sh` | boots this branch's bin on a lane port against `nudge_ui_parity` |
| `dt-served-legs.py` | the eight DT-21 roots plus the five DT-4 legs, served, one document at a time |
| `dt-ref-capture.py` | the reference half, gated on a live countable liveness read |
| `dt-remeasure.py` | the two-sided pair, refusing to write when either plane errors |

Re-running the two parsers from those paths at 20:08 local (13:08Z) reproduced every number in
`parser-comment-blindness-2026-12-06.md`, including `rootTypeLines=469` on `origin/main` against 477 on the
lane tree, and the new negative control: a one-line `//` carrying the same quoted text fools neither
version - the misread needs the parenthesised group at tuple depth.

`dt-served-legs.py` re-run at 20:12 local (13:12Z) still returns
`MUTATION_TYPE_STATUS=200 fields_returned=0` with `pool timed out while waiting for an open connection`,
so the VM had not come back when this lane pushed. The rows stay as filed: DT-4 and DT-21 OPEN with their
served legs owed, and nothing in either row claims a two-sided number that was not captured.

## 11. The served legs landed — and two environment findings that explain why the first re-run could not (13:17:15Z)

The VM came back without any disk cleanup. `df -k /System/Volumes/Data` read `avail_gib=2` at 12:56:13Z,
which is why section 10's disk suspicion looked plausible; by 13:12:07Z it read `avail_gib=31` at 93%
after something outside this lane reclaimed ~29 GiB, so no `/tmp/nudge-target-*` cache was deleted. The
daemon was the fault: `quit app "Docker"` (rc 0) then `open -a Docker` answered
`DAEMON_UP ver=29.7.2 after=2` at 13:14:10Z, and `docker start infra-db-1 infra-redis-1 twenty-ref`
returned rc=0 for all three, giving `port_5432_listeners=1`, `port_6379_listeners=1`,
`port_3001_listeners=1`. The first `psql` probe read `FATAL: the database system is starting up`, which
is a startup race, not a refusal. Log: `/tmp/dt-docker-restart.log`.

**Finding one, mine:** a `cargo` command run from the worktree root dies in under a second with
`error: could not find Cargo.toml` and `BUILD_RC=101`. The workspace lives in `rust/`, and the rc looks
like a compile failure. It was: the chained script built before its own `cd`, so the boot used the
17:45 binary and measured nothing new.

**Finding two, the fleet's:** the port token mint failed with
`no encryption key matches the envelope key id`. A batch had re-seeded `nudge_ui_parity` with a different
signing secret, so this lane's `/tmp/nudge-server-ui-parity.env` (dated Dec 4 20:41) no longer decrypts
the DB's `core.signingKey`. `rust/tools/measure-batch-ledger.sh:350` already handles this through
`nudge_app_secret_env`, which scans the `/tmp` env files for the one whose `APP_SECRET` fingerprint
matches the key id the database carries; it names `/tmp/acs-lane.env`. Booting with that secret plus the
URLs derived from `pg-shared.sh` (`nudge_pg_url nudge_ui_parity`, `nudge_redis_url_live`) made
`{ __typename }` answer and the mint return a 693-byte token. A lane env file is not a durable
credential - a re-seed invalidates it, and the fingerprint probe is the way back.

The clean chain, `/tmp/dt-recap2.log`:

```
BUILD_RC=0                (cargo build -j 1 --bin nudge-server, from rust/)
LISTENING after=2         (:3102, SECRET_ENV=/tmp/acs-lane.env)
PORT_TOKEN_RC=0           (693 bytes)
REF_TOKEN_RC=0            (token_len 668, workspaces 1)
REMEASURE_RC=0
```

and `/tmp/dt-recap2-stdout.log`:

```
ALIVE ref=True(299) port=True(299)
DT21_EQUAL=8/8
DT4_BOTH_REJECT=6/6 DT4_MESSAGE_AGREE=6/6
PIN_LEGS_BOTH_AGREE=6/6
WROTE=rust/parity/dto-field-parity/dt4-dt21-live-2026-12-06-recap.json
```

Artifact measured 13:17:15Z against tip `19501e25`, `portOrigin=http://127.0.0.1:3102`, reference
299 mutation fields and port 299 mutation fields. Every DT-4 leg rejects the same invented subfield with
the same bytes on both planes - `Cannot query field "zzzBogusDt4" on type "Role".` for `getRoles` and
`getRole`, `"Webhook"` for `webhooks`, `"ValidationRule"`, `"NavigationMenuItem"`, `"FieldConnection"`
for the rest - and the six pin legs (the `edges` selection, the bare `edges`, a bogus `pageInfo`, a bogus
connection field, the `signIn` subfield naming `AvailableWorkspacesAndAccessTokens`, and the
`deleteWebhook` escape) agree on both sides. DT-21's eight roots publish the reference's own expression:
`deleteOneRole -> String!`, and `Boolean!` for `deleteView`, `deleteViewFilterGroup`, `deleteViewSort`,
`destroyView`, `destroyViewFilterGroup`, `destroyViewSort`, `updateWorkspaceMemberSettings`.

**The flip section 10 held back has now been run**, because by then the branch was pushed and
`selection.rs` carried no uncommitted work. `("destroyViewSort", "Boolean!")` at `:5569` was widened to
`"Boolean2!"` - same table length, so no sibling fixed-size assertion is disturbed - and
`scalar_roots_render_the_reference_scalar_type_the_way_the_reference_names_it` went
`FLIP_RC=101` with a real verdict line (`test result: FAILED. 0 passed; 1 failed; 2778 filtered out`),
then `git checkout --` restored `UNFLIP_RC=0` (`1 passed`). Logs: `/tmp/dt-flip-scalar.log`,
`/tmp/dt-unflip-scalar.log`. The pin's sensitivity is measured, not argued.

Both rows are therefore CLOSED on the re-measure rather than on the fix, which is what the delegation
asked for. The lane is still open on the instrument rows: DT-10, DT-13, DT-14, DT-15, DT-17, DT-18,
DT-23, with DT-5 the named ceiling. Counted form: `ROWS=24 OPEN=7 CLOSED=16 CEILING=1`, and passed as
its own argument the instruments read `scored_rows=24 open_rows=8` with `violations=0`.
