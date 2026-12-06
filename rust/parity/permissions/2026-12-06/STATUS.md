# Permission block — takeover status, 2026-12-06T12:55Z

Lane: `.worktrees/permissions-parity`, branch `feature/permissions-parity`.
Backup ref (NOT foldable, unverified code): `origin/feature/permissions-parity-wip` = `58b2b5e8`.
The named branch itself has no remote tip yet — nothing here has been published for a fold.

## Premise corrections, measured

1. **The resolver defect in the brief is stale.** The brief and
   `rust/parity/coordinator/briefs-2026-12-06-b.md` §Brief PR say the port's `recordPermissions` resolver
   "answers ONE EMPTY LIST for every target". That was true of the tracked legs under
   `rust/parity/metadata-op-extra-2026-12-04/` (header `# re-capture 2026-12-06T04:41Z`), which predate
   `9b53137e` ("Route the recordPermissions root past the stub and prove its two refusal frames", 18:15 local).
   Measured 2026-12-06T12:29:43Z, reference token minted in the same run (`REF_PROBE_OBJECTS=38`, port
   `PORT_PROBE_OBJECTS=38`): the port's `/metadata` plane answers `rcount=1, 2, 3, 100` for 1/2/3/100 targets
   with `pkeys=canDelete,canRead,canSoftDelete,canUpdate`, and the refusal legs match the reference envelope
   (400 `BAD_USER_INPUT`, 400 `GRAPHQL_VALIDATION_FAILED`, 200 `data:null`). Captures:
   `rust/parity/permissions/2026-12-06/legs-record-permissions-contract.txt`, `...-raw.txt`.
   Consequence: 10 PR rows moved OPEN→CLOSED from that re-capture alone (PR-2, 4, 8, 10, 12, 14, 24, 26, 32, 34),
   `closed_to_open=0`, and PR-36 moved CEILING→CLOSED. None of these are published yet.

2. **`rust/crates/server/src/query/entry/selection.rs` does not exist.**
   `git ls-files 'rust/crates/server/src/query/entry/selection*'` and `git log -- <path>` both return empty.
   The file being reordered by meta-converge is `rust/crates/server/src/metadata/api/selection.rs`, which this
   lane also had to edit (+26 lines, see below). That is an ownership collision the coordinator has to rule on.

## The defect that is real: one validation error where the reference emits two

Two-sided, same run, both planes (`rust/parity/permissions/2026-12-06/legs-core-validation-breadth.txt`):

| leg | reference | port |
| --- | --- | --- |
| `query RP($targets: [RecordTargetInput!]!) { recordPermissions… }` on `/graphql` | 2 errors: `Unknown type "RecordTargetInput".` (col 21) + `Cannot query field "recordPermissions" on type "Query".` (col 45) | 1 error: the `Cannot query field` half only |
| `query Q($x: DefinitelyNotAType123!) { __typename }` on either plane | 2 errors: `Unknown type "DefinitelyNotAType123".` (col 13) + `Variable "$x" is never used in operation "Q".` | 1 error: the never-used half only |
| `__type(name:"RecordTargetInput")` | core `null`, metadata `present` | core `null`, metadata `present` (universes already agree) |

Root cause: `variable_validation_errors` in `rust/crates/server/src/metadata/api/graphql.rs:468` walks
`document.unresolved_variables` and `operation.variables` for the not-defined and never-used rules and never
looks at `definition.type_ref`. The builder for the message already exists
(`metadata/api/selection.rs:12006 unknown_type_error`) but was reachable only from fragment type conditions.

The port's type universes are already correct per plane — the gap is validation breadth, not a stale
registration. So the fix resolves the type against the plane answering the request:

* metadata plane: `selection.rs::known_type` / `known_type_names` (made `pub(super)`),
* core plane: the same expression that backs the core `__type` lookup at `query/entry/graphql.rs:5580-5583`,
  i.e. `schema_type_specs(schema)` names minus `CORE_HIDDEN_INTROSPECTION_TYPES`. Self-consistent by
  construction: a name the core plane introspects as `null` is a name the core plane refuses as a variable type.

Order is the measured one (`Unknown type` before the unserved root, root before the variable-use checks), and
the type error carries the named token's position, not the `$` position.

## Committed here, NOT YET RUN

* `c93bb917` — the fix. `metadata/api/graphql.rs` (split into `unknown_variable_type_errors` +
  `variable_use_errors`, `VariableDefinition` gained `type_line`/`type_column`, `parse_type` returns the
  named-token offset), `metadata/api/selection.rs` (+26), `query/entry/graphql.rs` (`core_validation_errors`
  takes `schema`, `core_type_names` behind a `OnceCell` so a request with no unknown type never builds the table).
* `58b2b5e8` — formatting only. `c93bb917` was committed rustfmt-DIRTY
  (`rust/crates/server/src/metadata/api/selection.rs:4566`, the `upsertRowLevelPermissionRules` ROOT_FIELDS
  tuple), which on its own turns the gate's `cargo fmt --all --check` leg red. Control measured: the pre-fix
  revision of all three files was clean (0 hunks), so this commit touches only these regions.

Pins added (not yet executed): `query/entry/graphql.rs` —
`the_core_plane_names_the_unknown_variable_type_before_the_unserved_root`,
`the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable`,
`the_core_type_universe_covers_declared_input_types_not_only_scalars`;
`metadata/api/graphql.rs` — `an_undeclared_variable_type_is_named_before_the_unused_variable`,
`the_metadata_plane_still_declares_the_input_type_its_own_root_takes` (this last one is the guard that keeps
the 6 already-CLOSED metadata legs from re-opening). The existing `$n:Int!` pins are the scalar-acceptance net.

## Blocked: the database plane is down, fleet-wide

Measured 12:47–12:50Z, and this is why nothing above is verified:

* `docker info` exits 1 — `Error response from daemon: Docker Desktop is unable to start`;
* `lsof -nP -iTCP:5432 -sTCP:LISTEN -t` → empty, `:6379` → empty, so `infra-db-1` and `infra-redis-1` are both
  unreachable;
* nothing listens on `:3001`, so the reference app is down and no two-sided capture is possible
  (`mint-reference-token.py` dies with `[Errno 61] Connection refused`, log at `/tmp/pr-lane/ref-token-rls.log`);
* the lane's port 3074 (pid in `/tmp/pr-lane/port.pid`) still listens, but its pool points at a dead host, so
  any reading taken through it now is garbage and was not used.

Re-arming a batch before the daemon answers reproduces BM040's `DB_TRANSITION=down@2026-12-06T12:42:39Z`.
With the daemon itself refusing, every consumer of 5432 loses the database at once — that is consistent with an
environment event and does not by itself single out a lane's db test.

## What is left, in order

1. Wait for Docker + `infra-db-1` + `infra-redis-1` + the reference on `:3001`, then `pgrep -f
   'test-workspac[e].sh'` must print nothing.
2. `CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity cargo build -j 1 -p nudge-server` (never `rust/target`),
   then run ONLY the five new pins plus the neighbouring validation pins by exact name — never the whole
   `cargo test -p nudge-server`, and never while a canonical leg is live.
3. Prove the flip bites (delete the `is_known_type` continue, expect the two core pins red), restore.
4. `bash rust/parity/permissions/2026-12-06/boot-port.sh` (mints its own ref token, probes both sides),
   then `sh rust/parity/permissions/2026-12-06/capture-all.sh`.
5. `python3 rust/parity/permissions/emit-permission-rows.py --live --json rust/parity/permissions/pr-rows.json`
   → this is what recovers the 37 rows an offline pass can only score CEILING (`live|…` root-surface rows, PR-90)
   and what writes `rust/parity/permissions/ledger-rows.md`.
6. Re-run `capture-rls-schema-contract.py --out rust/parity/permissions/rls-schema-contract.json`
   (PR-98..102), and the reflection-eligibility capture (PR-115).
7. `python3 rust/tools/check-ledger-grammar.py rust/parity/permissions/ledger-rows.md rust/UI_PARITY.md`.
8. Push `feature/permissions-parity`, then report the row inventory.

## Rows this lane cannot close by capturing

* PR-99 is emitted as CEILING unconditionally: it needs the reference engine's RLS feature-gate state, which a
  read-only reference never exposes. Reason is named in the row.
* PR-106's suggestion wording: the reference's metadata plane answers `Unknown type "WorkspaceWhereInput". Did
  you mean "WorkspaceNameAndId"?` and `WorkspaceNameAndId` exists in the port only inside
  `routes/rest_app/assets/twenty-client-sdk-metadata.mjs:6388` — it is not in any Rust registry
  (`TYPE_REGISTRY`/`INPUT_TYPES`/`ENUM_VALUES`). So the port can match the envelope and the quoted type name but
  not the suggestion, which is OPEN-WORDING rather than CLOSED. The type-absence half belongs to the
  `type-absent-310-2026-12-04` family, not to this block.

## Added while the environment stayed down (12:54Z)

**The six shape CEILINGS were a wiring bug in my own pass, not a ceiling.** `emit-permission-rows.py:470`
pairs a shape artifact with a SIBLING file named `<stem>-port.txt`; the :3074 pass only ever wrote
`legs-record-permissions-dto.txt` and `legs-record-permissions-typerefs.txt`, so `port_t` was empty and the
row fell to the CEILING branch at :471. `capture-all.sh` now also runs
`rust/parity/coverage-census-2026-12-05/permissions/capture-port-permission-shapes.py` with
`SECTION=dto` → `legs-record-permissions-dto-port.txt`, `SECTION=shape` + `SECTION=planeprobe` →
`legs-record-permissions-typerefs-port.txt`, and `SECTION=leaf` APPENDED to
`legs-record-permissions-leaf-selection.txt` (the leaf legs pair by leg name inside one file, so a sibling
would score as a port-only CEILING instead). The contract and nesting scripts already take both sides —
`capture-record-permissions-contract.py:73` has a `SIDES` tuple, `capture-record-permissions-nesting.py:233`
prints `side=%s plane=metadata` — so they needed nothing.

**Static checks that stand in for a compiler, all clean.** `git log origin/main ^HEAD --` the three edited
`.rs` files is empty (main never touched them since my base, so no lane collision);
`git merge-tree --write-tree origin/main HEAD` rc=0 with 0 CONFLICT; each of `core_type_names`,
`core_validation_errors`, `unknown_variable_type_errors`, `variable_use_errors`, `unknown_type_error_on` has
exactly one `fn` definition in the crate; all five new pin names appear exactly once and none exist on
`origin/main` (0 hits), so the pins are new work rather than a duplicate symbol. `sh -n capture-all.sh` is
clean.

**`/tmp/pr-lane/verify-and-flip.sh`** holds the whole unattended chain for when the ports answer: an abort
if a canonical leg is in play — the `test-workspace.sh` wrapper, a live `gate-batch.sh`, or a test binary
running out of the main tree's `rust/target/debug/deps/nudge_server-*` (the last one catches the orphan case
measured at 20:09: pid 39874, PPID 1, 31:54 elapsed, still appending `... ok` lines to
`/tmp/gate-BM040-harness.log` with nothing listening on 5432/6379/3001. A bare `pgrep -x cargo` condition was
deliberately NOT used: sibling lanes build continuously, so a guard that can never open starves the chain.
The `-j 1` build goes into `/tmp/nudge-target-permissions-parity`, with the five pins by `--exact` full path
(both `mod tests` are at file
top level, so the paths are `metadata::api::graphql::tests::*` and `query::entry::graphql::tests::*`), then
the neighbour legs filtered by the `::tests` module prefixes — deliberately NOT by the loose word
`variable`, which also matches `db_tests` legs and those want the gate's shared database. Two flips follow:
core-side `type_errors` replaced by an empty Vec (both core pins must go 101) and the metadata-side call
wrapped in `if false` (the ordering pin must go 101), each restored with `git checkout HEAD -- <that one
file>` — safe because the fix is committed, so HEAD is the version to return to.

Both guards were exercised rather than assumed, while the environment was still down: running
`verify-and-flip.sh` exits **9** with `LIVE_HARNESS=none GATE_WRAPPER=969 73711 CANONICAL_TEST_BINARY=39874`
and later `GATE_WRAPPER=none CANONICAL_TEST_BINARY=39874` — i.e. it refused on the orphaned binary alone,
which is the case a `test-workspace.sh`-only check misses (the wrappers died at ~20:10 and the log kept
growing). Two stamps in that script were also wrong and are fixed: the `vm_stat` parser dropped every value
because macOS terminates each count with a period (it printed `USABLE_GIB=` empty, then `0.0`), and the real
reading is **4.16 GiB usable** on a 16 GiB box with 5.4 GiB of swap used, computed as
(free 4034 + inactive 252867 + speculative 16248) × 16384. A sibling poller reporting `avail_gib=33` is
reading disk, not RAM — the two must not be confused when deciding whether a cold `-j 1` build is safe.

**Fleet observation, not mine to fix:** two `gate-batch.sh BM040` processes ran concurrently (pid 969 →
harness 27409 at 25:35 elapsed, pid 27390 → harness 34110) while `docker info` returned rc=1 and
nothing listened on 5432/6379/3001. Two legs of the same batch, both with no database — reported to the
coordinator as environment events that must not be published from.

## The rows file's column count is six, not seven (measured)

`AGENTS.md` gives the canonical shape as `| id | state | divergence | reference | port | file:line | rows |`
(seven cells), and that header does exist in `rust/UI_PARITY.md:9958`. But the published `PR-*` rows sit in a
later sub-table headed `| id | state | divergence | reference | port | anchor |` — `UI_PARITY.md:10545`, 7
pipes / 6 cells, with `PR-2` at :10548 confirming it. A seven-cell row in that region disagrees with its own
region width, which is the silent-drop failure the ledger rules are about. So `render-rows-md.py` emits six
cells, refuses to invent a seventh, and prints the state of every row it writes.

Format-tested offline against the 19:30 preview artifact (an OFFLINE pass, so its 40 CEILINGS are the expected
offline reading rather than a verdict): `ROWS=114 PIPE_FIXUPS=6 BAD_STATE=0 WIDTHS=[8]`, and
`check-ledger-grammar.py` on the rendered file returns `rows=114 bad_state=0 bad_cells=0` with
`LEDGER_GRAMMAR_TOTAL|violations=0`. Six notes (PR-110..PR-114, PR-116) carry a literal pipe from their
`file|leg` keys; the renderer replaces it with a middle dot and names each row on stderr rather than
`\|`-escaping, because these files are grepped. `PR-1` is the tier row and is not in `pr-rows.json` (the
emitter's ids start at `PR-2`), so it is written by hand beside the rendered block.

## Merged main at 20:00 — the guard is now in this lane, and its self-test has a sharp edge

`334da0e2` merges `origin/main` (`61f96aca`): `git diff --name-only HEAD^1 HEAD -- '*.rs'` is **0**, so the
verification chain is unaffected, and all my literals survived (re-grepped after the merge:
`unknown_variable_type_errors` 2+2, `core_validation_errors` 6, five pins 1 each). `rust/tools/pg-shared.sh`
now has `nudge_harness_db_name` as a constant plus `nudge_pg_assert_writable`, and
`rust/tools/test-harness-db-guard.sh` landed.

**Do not run that self-test bare while any harness is live.** Cases 4 and 5 do
`: >"$nudge_harness_live_marker"` … `rm -f "$nudge_harness_live_marker"` (test-harness-db-guard.sh:65-79), so
a bare run deletes the marker the live leg relies on — the exact disarmament the AGENTS.md section is about.
The variable is overridable (`pg-shared.sh:19`, `${NUDGE_HARNESS_LIVE_MARKER:-/tmp/nudge-harness-live}`), so
`NUDGE_HARNESS_LIVE_MARKER=/tmp/pr-lane/harness-live-marker bash rust/tools/test-harness-db-guard.sh`
confines the create/remove to a scratch path while still proving all seven cases (case 3 reads the live
harness pid, which the override does not touch). It was not run in this window: two `test-workspace.sh` legs
were live and the marker path did not exist yet because that gate started on the pre-guard tip.

**The peer session published the rows from an OFFLINE pass while I was merging.** `afb70c5d` (19:59:47, this
same worktree) committed `rust/parity/permissions/ledger-rows.md` plus their edits to my renderer and to
`emit-permission-rows.py`. Their renderer version is the one now on disk and it is better — it wraps the rows
in `<!-- BEGIN census-pr-rows -->` markers so the fold can splice them and the checker can see them, and it
prints a tally. Measured against the committed artifact: `regions=1 inside_rows=114 bad_state=0 bad_cells=0`,
`violations=0`, and their `PR-98` anchor `metadata/api/selection.rs:4330` is the CORRECT current line (my
scratch re-render from the 19:30 preview json still said `:4323`, i.e. seven lines stale — the published file
re-derives anchors, so it wins).

What that file is NOT: a verdict. Its `TALLY CEILING=40 CLOSED=52 OPEN=9 OPEN-PLANE=13` is the offline
reading, and the 13 `OPEN-PLANE` rows are exactly the family my `.rs` fix targets. The live pass must
re-render it; `pr-rows.json` was never committed, so the live artifact has to be produced from the
re-captured window rather than reused.

## What actually accounts for the 22 open rows (read off the scored json, not guessed)

Eighteen of them are ONE root cause — the missing `Unknown type "<T>".` diagnostic:

* `PR-103`..`PR-107` state it directly (reference 2 validation errors, port 1, and the missing message is
  named);
* the thirteen `OPEN-PLANE` rows (`PR-3`, `-5`, `-7`, `-9`, `-11`, `-13`, `-15`, `-23`, `-25`, `-27`, `-29`,
  `-31`, `-33`) carry the identical signature on the CORE plane: reference `errors=2` vs port `errors=1`, and
  where the quoted words survived the 420-char slice the extra reference word is exactly `RecordTargetInput`
  (`PR-23`/`PR-25`: ref `words=['Query','RecordTargetInput','recordPermissions']`, port
  `words=['Query','recordPermissions']`). Their note text calls it "the stub-root plane split, not a behaviour
  gap" — that attribution was written while the stub was the suspect and is now wrong: the plane pairing is
  fixed, the residue is the validator.

The other four are a different family and no capture closes them: `PR-98` (a root accepting an undeclared
payload subfield), `PR-100` (66 roots missing from `ROOT_FIELDS`), `PR-101` (`fields: null` on all 272
introspected OBJECT types), `PR-102` (`objectRecordCounts` return type declared by name only). Those need
product work in `metadata/api/selection.rs`, which is not this block's file.

Expected live reading after the fix, stated in advance so it can be falsified rather than narrated: the 13
`OPEN-PLANE` and `PR-103`/`104`/`105`/`107` go CLOSED (17), `PR-106` goes OPEN-WORDING at best — re-verified
on this tip: `grep -rn WorkspaceNameAndId rust/crates --include='*.rs'` is **0 hits**, so the port can match
the envelope and the quoted type name but not the reference's `Did you mean "WorkspaceNameAndId"?` clause. If
the live pass leaves any `OPEN-PLANE` row still at `errors=1`, the fix did not reach that plane and that is a
code verdict, not a capture miss.

Spot-checked the published file's anchors rather than trusting them: `selection.rs:4330` is
`const ROOT_FIELDS: &[(&str, &str)] = &[` and `:13795` is `pub fn is_validated_root(field: &str)` — both
correct on this tip, and no row still cites the stale `:4323`.

## Parked at 13:15Z — the block is tidied, the fix is still unbuilt

The coordinator asked for a pause, so this section records the state rather than starting another measurement.

**What the fix's status actually is.** `stat -f %m` on `/tmp/nudge-target-permissions-parity/debug/nudge-server`
is `19:27:23` local (12:27:23Z) and `c93bb917` is authored `19:45:41` (12:45:41Z): **the binary predates the
fix by 18 minutes, so `c93bb917` has never been compiled.** Every capture in this window — including
`legs-pr-frames.txt` at 12:38:36Z — is a PRE-fix reading, which is what the OPEN rows claim, and the tracked
files are byte-clean against HEAD so nothing post-fix overwrote them. Two servers were still listening on the
lane's own ports running that old binary (`:3074` pid 26340, `:3112` pid 26605), and the detached driver
(pid 70564) was still alive even though its wrapper had reported exit 0 hours earlier; all three stopped by
PID. The lane holds no port and no builder now (`pgrep -x cargo` for this target dir is empty).

**Counted what the four-side artifact settles** (needs no server, so it landed during the outage). The two
properties are now rows in their own right, emitted from `legs-pr-frames.txt` by `frame_plane_legs()` wired
into the emitter's `main()`:

* `PR-117` OPEN — **26 legs across both planes differ from the reference by exactly one validation message,
  the `Unknown type "<X>".` the variable-type rule would emit, and nothing else** (metadata 5, core 21), over
  the named types DefinitelyNotAType123, ObjectRecordFilterInput, RecordTargetInput,
  UpsertRowLevelPermissionRulesInput, WorkspaceWhereInpu, WorkspaceWhereInput. This is the counted version of
  "one rule site accounts for the family", and it is the row that flips CLOSED on the live re-capture.
* `PR-118` OPEN-WORDING — 1 leg (`metadata/unvalidated-views`) where the port answers the same refusal stem
  and drops only the `Did you mean …?` suffix. `roles-root` shows the reference suggesting where the port
  prints no message at all, so it stays inside the validator family rather than this one.

Region now `ROWS=116` (`TALLY CEILING=40 CLOSED=52 OPEN=10 OPEN-PLANE=13 OPEN-WORDING=1`), grammar
`inside_rows=116 bad_state=0 bad_cells=0 dups=0`, `violations=0`.

**Two traps closed in the driver, which is now tracked** at `rust/parity/permissions/2026-12-06/verify-fix.sh`
(was `/tmp/pr-verify-and-capture.sh`, so it died with the scratch dir): a non-zero `BUILD_RC` aborts with rc 5
instead of falling through to `boot-port.sh`, and a new stamp `BINARY_CONTAINS_FIX=` compares the binary epoch
against `c93bb917`'s and aborts when the binary is older. Without those two, a failed build boots the
pre-fix binary and the whole re-capture reads as post-fix — the exact false verdict this section exists to
prevent.

The two earlier drafts of that chain, `verify-and-flip.sh` (build, pins, flips) and `post-recovery.sh` (boot,
capture, live score, render), are deleted by this commit: `verify-fix.sh` is their union plus the window wait
and the two aborts, and three drivers for one sequence is how a later run executes the wrong one. Their
content stays readable in `59e3a22b`. One guard they had and `verify-fix.sh` did not is now moved over: the
window also refuses while a canonical test binary is live (`pgrep -f 'debug/deps/nudge_server'`), which is the
case that caught this lane at ~13:10Z (line 155: `LIVE_HARNESS=none`, an orphan outliving its wrapper). `run-rls.sh` survives because it regenerates a different artifact (`rls-schema-contract.json`);
the refusal quoted at line 155 stays a valid reading of what happened, only the script that produced it is
gone.

**A published anchor pointed outside the repo.** `rust/UI_PARITY.md` and the census `ledger-rows.md` each cite
`rust/parity/permissions/unvalidated-roots.json` while the file existed only in this worktree (untracked). It
is tracked now; before this commit a fold that spliced those rows published an anchor to a path the
repository does not have.

**Environment reading at park time, for the record:** at 13:12:30Z `docker info` still failed
(socket `500`/`EOF`) and `:5432`, `:6379`, `:3001` had no listener; at 13:14:48Z the daemon was back
(`twenty-ref` Up 48s, `infra-db-1` Up 45s health `starting`, `infra-redis-1` Up 43s, all three ports answered
by the docker forwarder pid 81733) and disk read `avail_gib=100` after the coordinator's reclaim. A
`gate-batch.sh BM04` leg started at 13:14:33Z, so the build window was not open when the lane parked.
The 51 minutes between those two probes are also why the first BM04 attempt ran with no database: per
AGENTS.md its harness leg is an environment event, not a code verdict. Ninety seconds after the new leg
started the same probe read `gate=2 harness=2 canonical_binary=1 live_marker=present docker_rc=0` (13:19Z), so
the canonical harness was mid-leg at park time and this lane deliberately holds no port, no builder and no
database write.

**To resume**, in this order, only when `gate-batch`/`test-workspace` are both absent, the live marker file is
gone, and `:5432`/`:3001` answer:

```sh
LANE_PORT=3112 bash rust/parity/permissions/2026-12-06/verify-fix.sh   # build → boot → capture → pins → 2 flips → re-score
```

Expected, stated in advance: `PR-117` CLOSED, the 13 `OPEN-PLANE` rows and `PR-103`/`-104`/`-105`/`-107`
CLOSED, `PR-106`/`PR-118` at OPEN-WORDING, and the pins red under both flips. If any `OPEN-PLANE` row still
reads `errors=1` there, the fix did not reach that plane — a code verdict, not a capture miss.

**Push state:** `feature/permissions-parity` still has no remote ref, deliberately — its tip contains the
unrun `.rs` fix. The tree is backed up forward-only to `origin/feature/permissions-parity-wip` so it survives
session death without becoming foldable.


## Re-captured on the fixed binary (13:29Z) — the block moved, and the shared .rs is contested

`BIN_MTIME=20:28:02` (=13:28:02Z) is **after** the fix commit `c93bb917`, so the earlier line here
("the binary predates the fix by 18 minutes, so `c93bb917` has never been compiled") is superseded:
the fix is built, booted on :3112, and re-measured four-sided.

Narrowing applied on top of `c93bb917`: `core_validation_errors` now returns `variable_use_errors`
alone for any classification that is not `Core`, because the live core plane answers a served
workspace root with **no type diagnostic at all** (`probe-core-universe.py`, three ctrl legs,
`errors=0` on both sides). The old shape applied the *metadata* type map to served core roots and
invented `Unknown type "ObjectRecordFilterInput"`.

Frames battery re-run (52 legs): metadata `shape_equal` 32→44, core 27→50, and the
`unknown_type_only` family is **gone from both planes**. Ledger re-scored offline from these
artifacts: rows=116 CLOSED 52→76, OPEN 10→5, OPEN-PLANE 13→0, CEILING 40→34.

Two flips, both red and both restored by byte snapshot (`run-type-flips.sh`, `AFTER_HASH==BASE_HASH`):
forcing the metadata `known_type` closure to always-known reddens the metadata pins; disabling the
non-`Core` gate reddens `a_served_workspace_root_reports_no_unknown_variable_type`.

New measured divergences, neither of them the unknown-type rule:
- metadata `/metadata`: the reference suggests for a served root field (`Cannot query field
  "findManyPeople" on type "Query". Did you mean "findManyAgents"?`) and for `WorkspaceWhereInput`
  (`Did you mean "WorkspaceNameAndId"?`); the port emits the bare sentence — the root/type candidate
  sets, not the rule (`probe-pin-doc.py`).
- core `/graphql`: the reference's `__type(name:)` answers null for **every** name tested including
  `Workspace`, so the core type universe that decides which variable types it flags is not
  enumerable from the reference; the port matches the reference's verdict on every leg captured, and
  the residual is its `Did you mean` candidate list. That is a CEILING with this reason, not an open row.

Write collision: another session is live in this worktree on
`rust/crates/server/src/query/entry/graphql.rs` and `.../metadata/api/graphql.rs` (file mtimes moved
under me; `HEAD` gained `3199ffb4`/`69cd5453` while I was capturing). It reverted my corrected
expectation in `the_core_type_universe_covers_declared_input_types_not_only_scalars` back to
`["Variable \"$f\" is never used."]`, which is **red** against both the port and the reference frame:
the measured pair is `["Cannot query field \"findManyPeople\" on type \"Query\".", "Variable \"$f\" is never used."]`.
I stopped editing that file rather than race it. The other five pins are green on
`303cf919973e`; on the current tree content the count is 5 passed / 1 failed, and the failure is that
stale expectation alone.
