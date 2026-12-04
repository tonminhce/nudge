# Batch AA canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AA` (wrapper launched in background, marker vocabulary from the tracked script).
Tip under gate: `d6e57e35` (fold of core-introspection `473d11c8`). Gate window 2026-12-04T07:33:24Z to 07:38:03Z.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 (1 checking line) |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 (1 checking line) |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 (1 checking line) |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally from `harness-markers.txt`: 11 `test result:` lines, 3436 passed, 0 failed, 0 `FAILED` test lines, 0 `no space left` lines. Disk precheck `free_kib=49142208`.

`chain-final.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `commits.txt` is the mechanical list of commits carried by this push.

## Components folded in batch AA

- `12b29ff3` core-introspection `71a1cfd1` (closes #288: float literal refused in an `Int!` argument position on the core plane).
- `d6e57e35` core-introspection `473d11c8` (#304b: `__Type.possibleTypes` resolver arm, four flip-proven legs, evidence under `rust/parity/possible-types-304b-2026-12-04/`).
- `6ee28d28` #310 four `type-absent` rows recorded with the live reference contract.
- `540d9f37` #219 reference-token chronicle in the differ (8 new selftest legs).
- `bdafd5af` batch AA dispatch census: 69 rows mapped to one exclusive owner each.
- `82e73fdf` the four static legs staged while the harness leg was still in flight.

## Ledger state at verdict time

No post-AA ledger number is published in this commit: `sh rust/tools/measure-batch-ledger.sh` runs after the push, because the differ measures a build of the tip it is run from. #219 becomes decidable only at the re-measure after the chronicle has aged past the reference token TTL.
