#!/usr/bin/env python3
"""Prove the new PR_RLS stamps separate the coordinator's two causes, without a live port.

The module ends in a bare `sys.exit(main())`, so importing it would RUN a whole pass: the body is exec'd with
that line stripped. `_pg`/`_http` are replaced with a small deterministic emulator of the enforcement engine, so
the three scenarios differ ONLY in what the port writes and how the record path answers. Each scenario must
produce a DIFFERENT cause string - if two agree, the stamp is a constant and proves nothing.
"""
import io
import json
import re
import sys
import contextlib

SRC = ("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity"
       "/rust/parity/permissions/emit-permission-rows.py")
ALL_CAUSES = []
ALL_TOKEN_LINES = []
MARK = "PR-LEG-MARK"
UNMATCHED = "PR-LEG-NO-SUCH-VALUE"

body = open(SRC, encoding="utf-8").read().splitlines()
while body and body[-1].strip() in ("", "sys.exit(main())"):
    body.pop()
ns = {"__name__": "dt_probe", "__file__": SRC}
exec("\n".join(body), ns)
print("LOADED=%s rls_run=%s" % (bool(ns.get("_rls_run")), callable(ns.get("_rls_run"))))
ns["frame_planes"] = lambda: {}

# The token path is exercised too, so it must not reach the network: the root probe is answered from the fake,
# and the leg's mint is a stub that writes a DISTINCT token per call - that is what makes `used=minted` and a
# per-run fingerprint provable instead of assumed.
MINTS = []
open("/tmp/dt-rls-fake-creds.json", "w").write('{"email":"leg@example.invalid","password":"x"}')
import os
os.environ["NUDGE_PARITY_CREDS"] = "/tmp/dt-rls-fake-creds.json"
ns["_root_counts"] = lambda origin, token: (299, 162) if token else (None, None)


class _Rc:
    returncode, stdout, stderr = 0, "", ""


_REAL_RUN = ns["subprocess"].run


def fake_run(cmd, **kw):
    # Only the mint is stubbed. The guard's `pgrep` (:512) and the leg's `nudge_psql` (:1705) go to the real
    # subprocess.run: swallowing them returns empty stdout, which makes the leg look aborted and silently turns
    # the whole test into a run with no stamps at all.
    if isinstance(cmd, (list, tuple)) and any("mint-port-token.py" in str(part) for part in cmd):
        import base64
        MINTS.append(str(cmd[-1]))
        # The leg decodes the JWT body to find the acting role, so the fake has to be a payload it can read -
        # a placeholder string fails inside `_rls_run` and the scenario collapses into PR_RLS_RUN_FAILED.
        body = base64.b64encode(json.dumps({"workspaceId": "WS1", "role": "MEMUSER",
                                            "mint": str(cmd[-1])}).encode()).decode().rstrip("=")
        open(str(cmd[-1]), "w").write(json.dumps({"token": "eyJhbGciOiJIUzI1NiJ9.%s.sig" % body}))
        return _Rc()
    return _REAL_RUN(cmd, **kw)


ns["subprocess"].run = fake_run


def make_fakes(scenario):
    st = {"live": 1, "marked": 0, "perm_rows": 0, "rules": 0, "rule_value": None,
          "broken": scenario == "runtime_admits", "refused": scenario == "setup_refused",
          "sterile": scenario == "no_material", "persons": []}

    def _pg(db, sql):
        s = " ".join(sql.split())
        if '"databaseSchema" from core.workspace' in s:
            return "ws_schema", ""
        if 'from core."userWorkspace"' in s:
            return "UW1", ""
        if "from core.role r" in s:
            return "ROLE1", ""
        if 'from core."objectMetadata"' in s:
            return "OBJ1", ""
        if 'from core."fieldMetadata"' in s:
            return "FLD1", ""
        if s.startswith("delete") and '"ws_schema".person' in s:
            ids = st["persons"][:]
            return "\n".join("%s@t" % i for i in ids), ""
        if s.startswith("delete") and 'core."objectPermission"' in s:
            n = st["perm_rows"]
            st["perm_rows"] = 0
            return "\n".join("PERM%d" % i for i in range(n)), ""
        if s.startswith("delete") and 'core."rowLevelPermission' in s:
            st["rules"] = 0
            st["pred"] = 0
            return "", ""
        if 'select "value"::text like' in s or "string_agg" in s:
            return "-", ""
        if 'count(*) from "ws_schema".person' in s and "jobTitle" in s:
            return str(st["marked"]), ""
        if 'count(*) from "ws_schema".person' in s:
            return str(st["live"]), ""
        if 'count(*) from core."objectPermission"' in s:
            return str(st["perm_rows"]), ""
        if 'count(*) from core."rowLevelPermissionPredicate"' in s:
            want = MARK if MARK in s else UNMATCHED
            return str(1 if st["rules"] and st["rule_value"] == want else 0), ""
        if 'count(*) from core."rowLevelPermissionRule"' in s:
            return str(st["rules"]), ""
        if 'core."roleTarget"' in s:
            return "1", ""
        raise AssertionError("unmatched SQL in fake: " + s[:120])

    def _http(origin, path, token, method="POST", payload=None):
        if path.startswith("/rest/people?limit"):
            if st["perm_rows"] == 0 or st["broken"]:
                return 200, {"data": {"people": [{}] * st["live"]}}
            if st["rules"] == 0:
                return 403, {"code": "PERMISSION_DENIED", "data": None}
            served = st["marked"] if st["rule_value"] == MARK else 0
            return 200, {"data": {"people": [{}] * served}}
        if path.startswith("/rest/people/") and method == "DELETE":
            pid = path.rsplit("/", 1)[1]
            if pid in st["persons"]:
                st["persons"].remove(pid)
                st["live"] -= 1
                st["marked"] -= 1
            return 200, {"data": {"deletedCount": 1}}
        if path == "/rest/people" and method == "POST":
            pid = "P%d" % (len(st["persons"]) + 1)
            if st["sterile"]:
                # The write answers but no row shows in the census: this is the shape the coordinator called
                # "measured against a set that does not exist", and the leg must not answer it with a verdict.
                return 201, {"data": {"createPerson": {"id": pid}}}
            st["persons"].append(pid)
            st["live"] += 1
            st["marked"] += 1
            return 201, {"data": {"createPerson": {"id": pid}}}
        if path == "/metadata":
            q = ((payload or {}).get("query") or "")
            v = json.dumps(((payload or {}).get("variables") or {}))
            if "upsertObjectPermissions" in q:
                if st["refused"]:
                    return 200, {"errors": [{"message": 'Cannot query field "id" on type "ObjectPermission".',
                                             "extensions": {"code": "GRAPHQL_VALIDATION_FAILED"}}]}
                st["perm_rows"] = 1
                return 200, {"data": {"upsertObjectPermissions":
                                      [{"objectMetadataId": "OBJ1", "canReadObjectRecords": False}]}}
            if "upsertRowLevelPermissionRules" in q:
                if '"rules": []' in v or '"rules":[]' in v:
                    st["rules"] = 0
                    st["rule_value"] = None
                    return 200, {"data": {"upsertRowLevelPermissionRules": {"rules": []}}}
                st["rules"] = 1
                m = re.search(r'"value": "([^"]+)"', v)
                st["rule_value"] = m.group(1) if m else None
                return 200, {"data": {"upsertRowLevelPermissionRules":
                                      {"rules": [{"id": "R1", "canReadRecords": True}]}}}
        raise AssertionError("unmatched http in fake: " + method + " " + path[:80])

    return _pg, _http


for scenario, want in (("setup_refused", "setup_write_did_not_persist"),
                       ("no_material", "nothing_to_measure"),
                       ("runtime_admits", "runtime_admits_what_the_rule_excludes"),
                       ("enforcement_ok", "enforcement_answers")):
    # Each scenario starts from no mint at all, so the fingerprints below prove per-mint identity, not that the
    # process happened to cache one token across four runs (that cache has its own probe further down).
    ns["_LEG_MINTED_TOKENS"].clear()
    MINTS.clear()
    import base64
    tok = "eyJhbGciOiJIUzI1NiJ9." + base64.b64encode(
        json.dumps({"workspaceId": "WS1"}).encode()).decode().rstrip("=") + ".sig"
    tf = "/tmp/dt-rls-fake-token-%s.json" % scenario
    open(tf, "w").write(json.dumps({"token": tok}))
    ns["_pg"], ns["_http"] = make_fakes(scenario)
    err = io.StringIO()
    with contextlib.redirect_stderr(err):
        rows = ns["rls_legs"](True, "http://127.0.0.1:1", tf)
    lines = [l for l in err.getvalue().splitlines()
             if l.startswith(("PR_RLS legs", "PR_RLS_PERSISTED", "PR_RLS_EXCLUDED", "PR_RLS_CAUSE",
                              "PR_RLS_MATERIAL", "PR_RLS_LEGS", "PR_LIVE_TOKEN", "PR_RLS_RUN_FAILED"))]
    if not lines:
        # An empty capture means the leg returned before its stamps, so dump what it DID print rather than
        # reporting a silent MISMATCH that looks like a cause-string problem.
        print("   RAW_STDERR=%s" % (err.getvalue().strip()[:400] or "(nothing printed at all)"))
    causes = [l for l in lines if l.startswith("PR_RLS_CAUSE")]
    ALL_CAUSES.extend(causes)
    ALL_TOKEN_LINES.extend(l for l in lines if l.startswith("PR_LIVE_TOKEN"))
    states = {r["key"].split("|")[-1]: r["state"] for r in rows}
    print("## %s" % scenario)
    for l in lines:
        print("   %s" % l[:200])
    print("   states=%s" % states)
    print("   WANT=%s -> %s" % (want, "OK" if causes and want in causes[0] else "MISMATCH"))
    if scenario == "setup_refused":
        assert all(v == "CEILING" for k, v in states.items() if k in ("deny", "control", "narrow", "restore")), states
    if scenario == "no_material":
        # The regression the publish keys on is CLOSED -> OPEN, so an empty fixture must produce no OPEN row here.
        empty = [k for k, v in states.items() if v == "OPEN" and k in ("deny", "control", "narrow", "restore")]
        assert not empty, ("nothing-to-measure still emitted OPEN for %s" % empty)
        assert all(v == "CEILING" for k, v in states.items() if k in ("deny", "control", "narrow", "restore")), states
        legs = [l for l in lines if l.startswith("PR_RLS_LEGS")]
        assert legs and "judged=0" in legs[0], lines
        assert any(l.startswith("PR_RLS_MATERIAL") and "has_material=no" in l for l in lines), lines
    if scenario == "runtime_admits":
        assert states.get("control") == "OPEN" and states.get("narrow") == "OPEN", states
    if scenario == "enforcement_ok":
        assert states.get("control") == "CLOSED" and states.get("narrow") == "CLOSED", states

print("DISTINCT_CAUSES=%s" % len(set(ALL_CAUSES)))
print("ALL=%s" % [c.split("=",1)[1].split(":")[0] for c in ALL_CAUSES])
toks = [l for l in ALL_TOKEN_LINES]
print("TOKEN_LINES=%s MINTED_YES=%s USED_MINTED=%s DISTINCT_FP=%s" % (
    len(toks), sum(1 for l in toks if " minted=yes " in l), sum(1 for l in toks if " used=minted " in l),
    len({re.search(r"token_fp=([0-9a-f]+)", l).group(1) for l in toks if re.search(r"token_fp=([0-9a-f]+)", l)})))
assert len(toks) == 4 and all(" minted=yes " in l and " used=minted " in l for l in toks), toks
assert len({re.search(r"token_fp=([0-9a-f]+)", l).group(1) for l in toks if "token_fp=" in l}) == 4, toks

# One mint per origin per run, and no sibling-name chaining: live_legs and rls_legs both ask, and before this
# guard the second call minted again and named its file after the FIRST sibling (`port-token-pr-pr.json`).
ns["_LEG_MINTED_TOKENS"].clear()
MINTS.clear()
probe_tok = "/tmp/dt-rls-fake-token-probe.json"
open(probe_tok, "w").write(json.dumps({"token": "eyJhbGciOiJIUzI1NiJ9.probe.sig"}))
err = io.StringIO()
with contextlib.redirect_stderr(err):
    first = ns["_ensure_live_token"]("http://127.0.0.1:1", probe_tok)
    second = ns["_ensure_live_token"]("http://127.0.0.1:1", first)
pl = [l for l in err.getvalue().splitlines() if l.startswith("PR_LIVE_TOKEN")]
print("MEMO probes=%s mints=%s paths=%s" % (len(pl), len(MINTS), [first.split("/")[-1], second.split("/")[-1]]))
assert len(MINTS) == 1, ("the second call minted again: %s" % MINTS)
assert first == second and first.endswith("-pr.json") and "-pr-pr" not in first, (first, second)
assert "reuses_this_runs_own_mint" in pl[-1], pl
