#!/usr/bin/env python3
"""Two-sided capture of the error-contract cluster (reference read-only, port from a lane build).

Mirrors the case list that `rust/tools/api-surface-diff.py` sends in its error battery, for the
cases whose envelopes diverge, and stores every request body plus the derived envelope on both
sides under `reference/` and `port/`.

Env: REF_TOKEN_FILE (default /tmp/ref-token-errcontract.json), REF_CREDS_FILE,
PORT_ORIGIN, PORT_TOKEN_FILE, NUDGE_SERVER_ENV, REF_EXPIRED_TOKEN (optional override for the
expired-token case, used to re-measure once a freshly minted reference token ages past its exp).
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DIFFER = os.path.join(REPO, "rust", "tools", "api-surface-diff.py")

os.environ.setdefault("REF_TOKEN_FILE", "/tmp/ref-token-errcontract.json")
os.environ.setdefault("PORT_TOKEN_FILE", "/tmp/nudge-token-error-contract.json")
os.environ.setdefault("PORT_ORIGIN", "http://127.0.0.1:3155")

spec = importlib.util.spec_from_file_location("surface_diff", DIFFER)
differ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(differ)

META_QUERY = differ.CASE_FIELDS["metadata"][1]
CORE_QUERY = differ.CASE_FIELDS["core"][1]

CASES = [
    {
        "case": "expired-token:metadata",
        "plane": "metadata",
        "query": META_QUERY,
        "auth": "expired",
    },
    {
        "case": "null-in-non-null-variable:metadata",
        "plane": "metadata",
        "query": "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
        "variables": {"n": None},
        "auth": "good",
    },
    {
        "case": "literal-in-variable-position:metadata",
        "plane": "metadata",
        "query": "query($n:Int!){ objects(paging:{first:1}){ edges{ node{ id } } } }",
        "auth": "good",
    },
    {
        "case": "typename-alongside-root-field:metadata",
        "plane": "metadata",
        "query": "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
        "auth": "good",
    },
    {
        "case": "expired-token:core",
        "plane": "core",
        "query": CORE_QUERY,
        "auth": "expired",
    },
    {
        "case": "unknown-field-under-connection-node:core",
        "plane": "core",
        "query": "query{ people(first:1){ edges { node { id bogusZzz } } } }",
        "auth": "good",
    },
    {
        "case": "missing-required-argument:core",
        "plane": "core",
        "query": "mutation{ destroyPerson { id } }",
        "auth": "good",
    },
    {
        "case": "page-layout-create-bad-payload:core",
        "plane": "core",
        "query": "mutation{ createPerson { id } }",
        "auth": "good",
    },
    {
        "case": "undeclared-variable:core",
        "plane": "core",
        "query": "query{ findManyPeople(limit: $undeclaredN){ id } }",
        "auth": "good",
    },
    {
        "case": "typename-alongside-root-field:core",
        "plane": "core",
        "query": "query{ __typename people(first:1){ edges{ node{ id } } } }",
        "auth": "good",
    },
]

CONTROL_CASES = [
    {
        "case": "unknown-field:core",
        "plane": "core",
        "query": "query{ bogusRootZzz { id } }",
        "auth": "good",
    },
    {
        "case": "unknown-field:metadata",
        "plane": "metadata",
        "query": "{ objects(paging: { first: 1 }) { edges { node { id bogusZzz } } } }",
        "auth": "good",
    },
    {
        "case": "unknown-field-under-connection-node:metadata",
        "plane": "metadata",
        "query": "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }",
        "auth": "good",
    },
    {
        "case": "wrong-argument-type:core",
        "plane": "core",
        "query": 'query{ findManyPeople(limit: "one"){ id } }',
        "auth": "good",
    },
    {
        "case": "literal-in-variable-position:core",
        "plane": "core",
        "query": "query($n:Int!){ findManyPeople(limit:1){ id } }",
        "auth": "good",
    },
    {
        "case": "null-in-non-null-variable:core",
        "plane": "core",
        "query": "query($n:Int!){ findManyPeople(limit:$n){ id } }",
        "variables": {"n": None},
        "auth": "good",
    },
    {
        "case": "missing-required-argument:metadata",
        "plane": "metadata",
        "query": "query{ getPageLayoutWidget { id } }",
        "auth": "good",
    },
]

FIELDS = ("http", "code", "subCode", "extensionKeys", "userFriendlyMessage",
          "httpExtension", "hasData", "message", "path", "keys")


def main():
    only = sys.argv[1] if len(sys.argv) > 1 else None
    ref_token = json.load(open(os.environ["REF_TOKEN_FILE"]))
    port_token = json.load(open(os.environ["PORT_TOKEN_FILE"]))
    ref_creds = json.load(open(os.environ.get("REF_CREDS_FILE", "/tmp/nudge-ref-creds.json")))
    ref_origin, ref_host = differ.loopback(ref_token["origin"])
    ref_meta, ref_core = ref_origin + "/metadata", ref_origin + "/graphql"
    port_meta = os.environ["PORT_ORIGIN"] + "/metadata"
    port_core = os.environ["PORT_ORIGIN"] + "/graphql"

    expired_ref = os.environ.get("REF_EXPIRED_TOKEN") or ref_creds.get("accessToken")
    expired_port = differ.mint_expired_token()

    results = []
    for case in CASES + CONTROL_CASES:
        if only and not case["case"].startswith(only):
            continue
        if differ.mutation_could_persist(case["query"]):
            raise SystemExit("refusing to send %s: a mutation carrying arguments could persist"
                             % case["case"])
        plane = case["plane"]
        ref_url, port_url = (ref_meta, port_meta) if plane == "metadata" else (ref_core, port_core)
        if case["auth"] == "expired":
            ref_auth, port_auth = expired_ref, expired_port
        else:
            ref_auth, port_auth = ref_token["token"], port_token["token"]

        ref_status, ref_body = differ.post(ref_url, ref_auth, ref_host, case["query"],
                                           case.get("variables"))
        port_status, port_body = differ.post(port_url, port_auth, None, case["query"],
                                             case.get("variables"))
        ref_env = differ.envelope(ref_status, ref_body)
        port_env = differ.envelope(port_status, port_body)
        diffs = [f for f in FIELDS if ref_env[f] != port_env[f]]

        name = case["case"].replace(":", "__")
        for side, status, body in (("reference", ref_status, ref_body), ("port", port_status, port_body)):
            out = os.path.join(HERE, side)
            os.makedirs(out, exist_ok=True)
            json.dump({"status": status, "body": body},
                      open(os.path.join(out, name + ".json"), "w"), indent=1, sort_keys=True)

        results.append({
            "case": case["case"],
            "plane": plane,
            "query": case["query"],
            "variables": case.get("variables"),
            "auth": case["auth"],
            "control": case in CONTROL_CASES,
            "reference": ref_env,
            "port": port_env,
            "diffFields": diffs,
        })
        print("%-52s %s" % (case["case"], ",".join(diffs) or "PARITY"), flush=True)

    json.dump({"refOrigin": ref_token["origin"], "portOrigin": os.environ["PORT_ORIGIN"],
               "expiredRefSource": "REF_EXPIRED_TOKEN env" if os.environ.get("REF_EXPIRED_TOKEN")
                                   else "REF_CREDS_FILE accessToken",
               "cases": results},
              open(os.path.join(HERE, "capture.json"), "w"), indent=1, sort_keys=True)
    differing = [r["case"] for r in results if r["diffFields"] and not r["control"]]
    print("cases with any difference: %d/%d -> %s"
          % (len(differing), len(CASES), ", ".join(differing)))


if __name__ == "__main__":
    main()
