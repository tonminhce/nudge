# REST leg — authenticated + wildcard-aware + cfg(test)-clean re-baseline (2026-12-03)

Instrument under test: `rust/tools/api-surface-diff.py`, the `run_rest_surface` REST leg and the
`collect_port_routes` declaration collector.
Machine artifact: `rust/parity/backend/rest-leg-auth-2026-12-03.json`.

This file records measurement results and open rows only. Nothing here is a "closed" claim —
a route row closes with a two-sided capture of the response body, not with a router entry or a
status code.

## The three instrument defects this run addresses

1. **Credential-less REST leg.** `run_rest_surface` was defined without token parameters and the
   call site passed none, even though `ref_token` / `port_token` are already loaded in `main`. The
   HTTP helper `get()` already accepted headers. Every reference/port GET in the leg went out with
   no `Authorization` header, so a `reference=403 / port=403` pair was two independent auth gates
   agreeing — not identity. Measured here: the reference returns **403** for `/rest/metadata/objects`
   credential-less but **200 [authenticated]** with a body when the token is sent; the port returns
   **403** credential-less but **401** with the token (the credential reached the auth layer and was
   rejected as stale — proof of arrival, not of a missing route).
2. **Wildcard-blind route collector.** `collect_port_routes` did `if "*" in path: continue`, so the
   port's `/{*path}` catch-all (`rust/crates/server/src/query/entry/rest.rs:77`, nested at `/rest`
   in `rust/crates/server/src/routes/mod.rs`) could never enter `portDeclared`. Reference `/rest/*`
   paths were therefore reported as `route-missing` regardless of whether the port answers them.
   `normalize_route` already mapped `{*path}`/`{}`/`:id` to the `{}` placeholder, so the skip was
   the only blocker; a bare `*` segment was not mapped.
3. **The collector never stopped at the `#[cfg(test)]` boundary.** `collect_port_routes` scanned
   every `.rs` under the server crate for `.route("…")` and harvested in-module test routers as
   production surface. That inflated `portDeclared` and the `route-extra` plane with phantom keys,
   and `ROUTE_SCAN_MISSES` (the `.route(` sites count vs the parsed count) reported test-module
   sites as parse misses. The cut is at the first **`#[cfg(test)] mod` block**, not at the first
   `#[cfg(test)]` attribute: `rest.rs:22` carries an item-level `#[cfg(test)] use …` above the
   production router at `rest.rs:77`, so a naive first-attribute cut would silently drop the
   `/rest/{*path}` catch-all — which defect 2 exists to harvest.

## Exact collector invocations

All runs are read-only GET against the live bases. Nothing writes the reference DB. The four
captures below share one tree (`.rs` source at `64359551`) and one port binary (the running `:3000`
process); only the differ variant changes.

```sh
# self-test of the route collector / normalization (server-free, runs in <1s)
REPO_ROOT=<worktree> python3 rust/tools/api-surface-diff.py --route-selftest

# one capture per differ variant, same tree + same binary
# harness = /tmp/differ-rest-harness.py (imports the differ, calls run_rest_surface only)
DIFFER_PATH=/tmp/pristine-differ.py PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> python3 /tmp/differ-rest-harness.py   # all 3 defects
DIFFER_PATH=/tmp/mid-differ.py      PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> python3 /tmp/differ-rest-harness.py   # token + wildcard only
                                        PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> python3 /tmp/differ-rest-harness.py   # all 3 fixed
DIFF_REST_UNAUTHENTICATED=1         PORT_ORIGIN=http://127.0.0.1:3000 REPO_ROOT=<worktree> python3 /tmp/differ-rest-harness.py   # wildcard+cfg-test, token off

# differ variants are exact revisions, not hand edits
git show 64359551:rust/tools/api-surface-diff.py > /tmp/pristine-differ.py
git show e538f6e5:rust/tools/api-surface-diff.py > /tmp/mid-differ.py   # token + wildcard, before cfg(test)
```

Bases: reference `http://127.0.0.1:3001` (Host `ws-17jjf9u2w16ju9hkk0noxopgi.localhost`), token
`/tmp/ref-token-creds.json` (valid, authenticated). Port `http://127.0.0.1:3000` (running
nudge-server, envelope-lane binary), token file `/tmp/nudge-token-mine.json` — **expired against
:3000** (the file's own origin is :3041), so the port side was measured at the auth-gate layer only
(see "What still cannot be measured", R1).

## Credential state, per leg

| leg | before (HEAD `64359551`) | after (this branch) | after with `DIFF_REST_UNAUTHENTICATED=1` |
|-----|--------------------------|---------------------|------------------------------------------|
| reference | no header, no label stored | `referenceAuth: token` (file `/tmp/ref-token-creds.json`) | `referenceAuth: none` |
| port | no header, no label stored | `portAuth: token` (file `/tmp/nudge-token-mine.json`, rejected 401 = expired) | `portAuth: none` |

Only the token file *path* is written to the artifact, never a token value.

## Self-comparable census (the plane all three fixes act on)

The `before` column is the original instrument (all three defects), `after` is this branch
(all three fixed). `mid` and `after_unauth` are the isolating runs used below to attribute movement.

| | before (`pristine`) | mid (token+wildcard) | after (`all 3`) | after_unauth (wildcard+cfg-test) |
|--|---------------------|----------------------|-----------------|----------------------------------|
| `portDeclared` keys | 104 | 105 | **94** | 94 |
| raw-`*` keys kept | 0 | 1 (`/{}` from `/{*path}`) | 1 | 1 |
| catch-alls harvested | 0 (attr absent) | 1 (`rest.rs:77`, mount `/rest`) | 1 | 1 |
| `probed` literal paths | 67 | 67 | **56** | 56 |
| `route-missing` rows | 39 | 39 | 39 | 39 |
| …of which a measurement gap | 0 | **38** | **38** | 38 |
| `route-extra` rows | 44 | 45 | **39** | 39 |
| test-region `.route(` sites excluded | — | — | **60** | 60 |
| `referenceServesOutsideControllers` | 5 | 5 | **0** | 0 |
| reference / port auth | none / none | token / token | token / token | none / none |

The `after` column is now **comparable to itself across bases**: with the phantoms removed the
REST leg reads `portDeclared 94 / probed 56 / route-extra 39 / route-missing 39 (38 gaps + 1 real)`
regardless of which fidelity instance is probed. This supersedes the earlier 44-vs-39 disagreement
between the `bfb4a5e2@:3062` capture (`pd 104 / probed 67 / route-extra 44`) and the
`canvas@:3024` capture (`pd 95 / probed 58 / route-extra 39`): the whole `route-extra` delta was
defect 3, not a contract change.

## Which rows moved because of which change

- **Defect 1 — token pass-through: 0 census rows moved.** The REST census is declaration-set based,
  so a status change adds and removes no row. Its contribution is evidence quality: all **56** probed
  reference rows relabel `[unauthenticated]`→`[authenticated]`; **14** reference rows flip
  **403→200 [authenticated]** (the reference route is real, it was hidden behind an auth gate);
  **17** port rows flip **403→401** (the Bearer reached the port's auth layer). A `403/403` pair is
  no longer read as agreement-by-coincidence.
- **Defect 2 — wildcard `*` fix: 38 rows reclassified, +1 key, +1 row.** The `/rest/{*path}` catch-all
  enters `portDeclared` (`104→105`, key `/{}`), mounts resolve to `["/rest"]`, and **38** of the 39
  `route-missing` rows move from `apiDivergences` to `totals.measurementGaps` because the port reaches
  them through the catch-all. The `route-extra` plane gains one honest-but-noisy row,
  `extra-route:/{*path}` (R4). Breakdown of the 38: `/rest/metadata` 26, `/rest/ai-front-components` 2,
  `/rest/apiKeys` 2, `/rest/sdk-client` 2, `/rest/webhooks` 2, `/rest/ai` 1, `/rest/dashboards` 1,
  `/rest/front-component-shared-dependencies` 1, `/rest/front-components` 1.
- **Defect 3 — cfg(test) fix: −11 keys, −11 probes, −6 rows.** `portDeclared 105→94`, `probed 67→56`,
  `route-extra 45→39`. The **6** phantom `route-extra` rows removed are
  `/metadata/nope`, `/nope`, `/people`, `/rest`, `/rest/`, `/shell`; the other 5 removed keys
  (`/`, `/graphql/nope`, `/rest`, `/rest/companies`, `/rest/people`) collided with paired
  reference routes so their removal did not move the `route-extra` count. The fix also empties the
  false `referenceServesOutsideControllers` list (those 5 were downstream of the phantoms being
  GET-probed) and resolves `ROUTE_SCAN_MISSES`: `routes/provider_webhooks.rs` **17/18 disappears**
  (it was a test region — 9 sites / 8 parsed inside its `#[cfg(test)] mod`), while
  `rest_metadata/mod.rs` **0/6 stays** as a genuine production multi-line parse miss (its
  `#[cfg(test)] mod` sits past the `.route()` block). Pristine also listed each miss file twice; the
  deduplicated artifact now lists each once.

Interaction the three together resolve: `/nope`, `/people`, `/shell` read "reference serves 200" only
because a credential-less GET hit the SPA shell. Under defect 3 they are not declared surface at all;
under defect 1 the shell-vs-API distinction is made against an authenticated probe, so the false
`referenceServesOutsideControllers` signal cannot recur.

## The 1 surviving real `route-missing`

`/application-registration-claim/github/callback` — reference **200 [authenticated]** (a real route,
outside any catch-all the port mounts), port answered with the **SPA shell** (200 HTML), not a
handler. It is not under `/rest`, so it stays a genuine port gap. This is the non-vacuity anchor: the
same predicate that cleared 38 rows leaves this one standing.

## Non-vacuity evidence

`--route-selftest` PASSES on this branch and FAILS on `HEAD`:

```
normalize_route('/rest/metadata/*')   old -> '/rest/metadata/*'   new -> '/rest/metadata/{}'
collect_port_routes: /{*path} kept?    old -> dropped (skipped)    new -> '/{}' (rest.rs:77)
CATCH_ALL_ROUTES                       old -> attribute absent     new -> 1 entry, mount /rest
TEST_REGION_EXCLUDED                   old -> attribute absent     new -> 60 sites across 10 files
phantom keys /nope,/people,/shell,…     old -> present              new -> absent
portDeclared                           old -> 104                   new -> 94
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
- **R2 — `route-extra` is GET-probed only.** `/auth/sign-up`, `/auth/token`,
  `/webhooks/cloudflare` etc. return **404 [authenticated]** on the reference because the reference
  declares them POST-only (or the reference-declaration harvest misses them); adding auth to a GET
  probe does not resolve them. The reference-side extra probe needs to be method-aware
  (HEAD/OPTIONS, or trust the harvested methods) before these can be closed. Evidence:
  `afterRows` where `kind == route-extra`, `reference` contains `404 [authenticated]`.
- **R4 — the harvested catch-all appears as `extra-route:/{*path}`** (all 8 methods). Honest but
  noisy: it is the `/rest` mount, not a divergence. A follow-up could fold catch-all keys out of
  the route-extra set and into `catchAllMounts`.
- **R5 — `ROUTE_SCAN_MISSES` still reports one production unparsed `.route()` site set**
  (`rest_metadata/mod.rs` 6 sites / 0 parsed, a multi-line `.route()` the regex does not match).
  `routes/provider_webhooks.rs` no longer appears (defect 3 showed its miss was test-region). Any
  `portDeclared` is an undercount by these sites; carried in `rest.unparsedRouteCalls`.

## Files changed (instrument only)

`rust/tools/api-surface-diff.py` — no `.rs` touched, no cargo run.
`rust/parity/backend/rest-leg-auth-2026-12-03.{json,md}` — re-baselined to the self-comparable
census and the three-change attribution above.

A fourth instrument change on this same branch lives in the enum leg, not the REST leg:
see `rust/parity/backend/enum-deprecation-2026-12-03.{json,md}` (deprecation-aware `enumValues`,
new `enum-value-deprecated` / `enum-value-deprecation-reason` kinds, name/order rows byte-identical).
