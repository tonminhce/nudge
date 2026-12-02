# REST leg — authenticated + wildcard-aware re-baseline (2026-12-03)

Instrument under test: `rust/tools/api-surface-diff.py`, the `run_rest_surface` REST leg.
Machine artifact: `rust/parity/backend/rest-leg-auth-2026-12-03.json`.

This file records measurement results and open rows only. Nothing here is a "closed" claim —
a route row closes with a two-sided capture of the response body, not with a router entry or a
status code.

## The two instrument defects this run addresses

1. **Credential-less REST leg.** `run_rest_surface` was defined without token parameters and the
   call site passed none, even though `ref_token` / `port_token` are already loaded in `main`. The
   HTTP helper `get()` already accepted headers. Every reference/port GET in the leg went out with
   no `Authorization` header, so a `reference=403 / port=403` pair was two independent auth gates
   agreeing — not identity. Measured here: the reference returns **403** for `/rest/metadata/objects`
   credential-less but **200** with a body when authenticated.
2. **Wildcard-blind route collector.** `collect_port_routes` did `if "*" in path: continue`, so the
   port's `/{*path}` catch-all (`rust/crates/server/src/query/entry/rest.rs:77`, nested at `/rest`
   in `rust/crates/server/src/routes/mod.rs`) could never enter `portDeclared`. Reference `/rest/*`
   paths were therefore reported as `route-missing` regardless of whether the port answers them.
   `normalize_route` already mapped `{*path}`/`{}`/`:id` to the `{}` placeholder, so the skip was
   the only blocker; a bare `*` segment was not mapped.

## Exact collector invocations

All runs are read-only GET against the live bases. Nothing writes the reference DB.
Before state = HEAD `64359551` (`git show HEAD:rust/tools/api-surface-diff.py` -> `/tmp/old-differ.py`).

```sh
# self-test of the route collector / normalization (server-free, runs in <1s)
REPO_ROOT=<worktree> python3 rust/tools/api-surface-diff.py --route-selftest

# before / after REST-leg capture against the live bases
# harness = /tmp/differ-rest-harness.py (imports the differ, calls run_rest_surface only)
PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> \
  python3 /tmp/differ-rest-harness.py                       # AFTER (authenticated)
DIFF_REST_UNAUTHENTICATED=1 \
PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> \
  python3 /tmp/differ-rest-harness.py                       # old credential-less behaviour

# old vs new collector comparison (no server)
git show HEAD:rust/tools/api-surface-diff.py > /tmp/old-differ.py   # then import both, diff
```

Bases: reference `http://127.0.0.1:3001` (Host `ws-17jjf9u2w16ju9hkk0noxopgi.localhost`), token
`/tmp/ref-token-creds.json` (valid, authenticated). Port `http://127.0.0.1:3000` (running
nudge-server, envelope-lane binary `/tmp/nudge-target-envelope`), token file
`/tmp/nudge-token-mine.json` — **expired against :3000** (the file's own origin is :3041), so the
port side was measured at the auth-gate layer only (see "What still cannot be measured").

## Credential state, per leg

| leg | before (HEAD) | after (this branch) | after with `DIFF_REST_UNAUTHENTICATED=1` |
|-----|---------------|---------------------|------------------------------------------|
| reference | no header, no label stored | `referenceAuth: token` (file `/tmp/ref-token-creds.json`) | `referenceAuth: none` |
| port | no header, no label stored | `portAuth: token` (file `/tmp/nudge-token-mine.json`, rejected 401 = expired) | `portAuth: none` |

Only the token file *path* is written to the artifact, never a token value.

## Re-baselined census (route-missing plane)

Measured on this worktree basis (port source at `64359551`), against `:3000`:

| | before | after |
|--|--------|-------|
| `portDeclared` keys | 104 | 105 |
| raw-`*` keys kept | 0 | 1 (`/{}` from `/{*path}`) |
| catch-alls harvested | 0 (attr absent) | 1 (`rest.rs:77`, mount `/rest`) |
| `route-missing` rows | 39 | 39 |
| …of which now a measurement gap | 0 | **38** |
| `route-extra` rows | 44 | 45 (the `+1` is the harvested `/{*path}` catch-all) |

The canonical full-surface baseline `api-surface-diff-2026-12-03-canvas.json` reports
`route-missing 39 / route-extra 39` with `portDeclared 95`. The `route-extra` figure differs
(44/45 here vs 39 on canvas) because that artifact was measured against its own fidelity instance
and a smaller route harvest; the `route-missing = 39` plane is identical across both bases and is
the plane the credential + wildcard fix acts on. See open row R3 for the `95 vs 104` harvest gap.

### Where the 38 reclassified rows go

- **17 literal** `/rest/*` route-missing rows: the authenticated/attempted port GET answered
  **401** (`UNAUTHENTICATED`, not 404, not the SPA shell). The reference answered **200 [authenticated]**
  (it was 403 credential-less). So the reference genuinely serves the alias and the port reaches a
  handler through its `/rest/{*path}` catch-all.
- **21 templated** `/rest/.../{}` rows: under the same `/rest` mount, not probed (a template needs
  an invented identifier). Marked unproven measurement gaps, not claims.

All 38 now carry a `note` starting `measurement gap:`, so the differ's `totals.measurementGaps`
count moves and they no longer sit in `apiDivergences` as hard gaps.

### The 1 surviving real `route-missing`

`/application-registration-claim/github/callback` — reference **200 [authenticated]** (a real route,
outside any catch-all the port mounts), port answered with the **SPA shell** (200 HTML), not a
handler. It is not under `/rest`, so it stays a genuine port gap. This is the non-vacuity anchor:
the same predicate that cleared 38 rows leaves this one standing.

## Non-vacuity evidence

`--route-selftest` PASSES on this branch and FAILS on `HEAD`:

```
normalize_route('/rest/metadata/*')   old -> '/rest/metadata/*'   new -> '/rest/metadata/{}'
collect_port_routes: /{*path} kept?    old -> dropped (skipped)    new -> '/{}' (rest.rs:77)
CATCH_ALL_ROUTES                       old -> attribute absent     new -> 1 entry, mount /rest
portDeclared                           old -> 104                   new -> 105
```

Control probe against `:3000` (proves `port_reaches` is not a blanket-401 artifact):
`/rest/no-such-thing` -> 403 unauth / 401 auth (catch-all gate) while
`/totally-absent-xyz` -> 200 SPA shell. The 401 is specific to the mounted `/rest` catch-all.

## Open rows (tasks, not fixes)

- **R1 — port side measured at the auth gate only.** The port token was expired against `:3000`, so
  each `/rest/*` row records the gate response (401), not a `200` alias body. The classification
  (served-through-catch-all vs missing) is settled by the gate, but the *alias contract* still
  needs a two-sided REST capture. Integrator command to close it:
  `sh rust/tools/differ-fidelity-run.sh` with a free `NUDGE_PORT` (it starts a dedicated instance
  from an existing binary and mints its own token via `rust/tools/mint-port-token.py`) — note it
  shares `/tmp/nudge-server.env` (DB `:5444`) and writes a workspace on sign-up, so run it while no
  other lane needs that DB exclusive.
- **R2 — `route-extra` is GET-probed only.** `/auth/sign-up`, `/auth/token`, `/rest`,
  `/webhooks/cloudflare` etc. return **404 [authenticated]** on the reference because the reference
  declares them POST-only (or the reference-declaration harvest misses them); adding auth to a GET
  probe does not resolve them. The reference-side extra probe needs to be method-aware
  (HEAD/OPTIONS, or trust the harvested methods) before these can be closed. Evidence:
  `afterRows` where `kind == route-extra`, `reference` contains `404 [authenticated]`.
- **R3 — `collect_port_routes` counts `#[cfg(test)]` routers.** This worktree harvests
  `portDeclared 105` vs the canvas artifact's `95`. The extra keys are in-module test routers with
  `.route(...)` strings, inflating both `portDeclared` and the `route-extra` plane. Scope of this
  slice was the credential + wildcard fix, so the test-module filter was not added; it is a
  separate open task affecting `route-extra` attribution.
- **R4 — the harvested catch-all appears as `extra-route:/{*path}`** (all 8 methods). Honest but
  noisy: it is the `/rest` mount, not a divergence. A follow-up could fold catch-all keys out of
  the route-extra set and into `catchAllMounts`.
- **R5 — `ROUTE_SCAN_MISSES` still reports unparsed `.route()` sites** (`rest_metadata/mod.rs`
  6 sites / 0 parsed, `routes/provider_webhooks.rs` 18 / 17 on the current run). Any `portDeclared`
  is an undercount by these sites; carried in `rest.unparsedRouteCalls`.

## Files changed (instrument only)

`rust/tools/api-surface-diff.py` — no `.rs` touched, no cargo run.
