#!/usr/bin/env python3
"""Two-sided capture of the field-rejection and multi-error-ordering contract.

Covers the core-plane unknown-root rejection (parent type name + `locations`) and the metadata-plane
cases where the reference emits several validation errors in one body, so the ORDER and the
per-error `locations` are compared, not just `errors[0]`.

Every query is rejected by construction: unknown roots on the core plane, a document with three
argument/type violations on the reference, and metadata reads that fail validation before execution.
A `people { totalCount }` read is taken before and after the reference leg to prove nothing wrote.
"""

import importlib.util
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DIFFER = os.path.join(REPO, "rust", "tools", "api-surface-diff.py")

spec = importlib.util.spec_from_file_location("surface_diff", DIFFER)
differ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(differ)

OBJ = "objects(paging:{first:1}){ edges{ node{ id } } }"
CASES = [
    ("mutation-unknown-root", "core", "mutation{ updateOnePerson }", None),
    ("query-unknown-root", "core", "query{ updateOnePerson }", None),
    ("named-mutation-unknown-root", "core", "mutation renameOp { updateOnePerson }", None),
    ("mutation-unknown-root-with-subselection", "core",
     "mutation{ updateOnePerson { id } }", None),
    ("mutation-workspace-root-on-core", "core", "mutation{ createPerson }", None),
    ("mutation-unknown-root-with-unused-variable", "core",
     "mutation($n:Int!){ updateOnePerson }", {}),
    ("typename-alongside-root-field", "metadata", "query{ __typename %s }" % OBJ, None),
    ("root-field-then-typename", "metadata", "query{ %s __typename }" % OBJ, None),
    ("unknown-argument-beats-undeclared-variable", "metadata",
     "query{ objects(bogusArg:1, paging:{first:$undeclaredN}){ edges{ node{ id } } } }", {}),
    ("unknown-type-only", "metadata",
     "query($paging:GetObjectsInput!){ objects(paging:$paging){ edges{ node{ id } } } }",
     {"paging": None}),
    ("argument-validation-beats-coercion", "metadata",
     "query($n:Int!){ agentRuns(limit:$n){ __typename } }", {"n": "abc"}),
    ("unknown-root-beats-unused-variable", "metadata",
     "query($unused:Int){ bogusZzz { id } }", {}),
]


def shape(body):
    errors = body.get("errors")
    if errors is None:
        return {"noErrors": True, "dataKeys": list((body.get("data") or {}).keys())}

    return {
        "noErrors": False,
        "dataKeys": list((body.get("data") or {}).keys()) if "data" in body else None,
        "errors": [
            {
                "message": error.get("message"),
                "locations": error.get("locations"),
                "extensions": error.get("extensions"),
            }
            for error in errors
        ],
    }


def compare(reference, port):
    gaps = []

    if reference["status"] != port["status"]:
        gaps.append("http %s!=%s" % (reference["status"], port["status"]))

    if reference["shape"]["noErrors"] != port["shape"]["noErrors"]:
        gaps.append("error-presence")

    if reference["shape"].get("errors") is not None and port["shape"].get("errors") is not None:
        ref_msgs = [error["message"] for error in reference["shape"]["errors"]]
        port_msgs = [error["message"] for error in port["shape"]["errors"]]

        if len(ref_msgs) != len(port_msgs):
            gaps.append("error-count %d!=%d" % (len(ref_msgs), len(port_msgs)))
        elif ref_msgs != port_msgs:
            gaps.append("error-order/text")

        ref_loc = [error["locations"] for error in reference["shape"]["errors"]]
        port_loc = [error["locations"] for error in port["shape"]["errors"]]

        if ref_loc != port_loc:
            gaps.append("locations")

        if ([error["extensions"] for error in reference["shape"]["errors"]]
                != [error["extensions"] for error in port["shape"]["errors"]]):
            gaps.append("extensions")

    if reference["shape"].get("dataKeys") != port["shape"].get("dataKeys"):
        gaps.append("data-keys")

    return gaps


def stored(name):
    """Reuses the bodies already captured in `variable-rules-2026-12-03.json` for the one case whose
    mutation carries arguments, so this script never sends a potentially-persisting document."""
    path = os.path.join(HERE, "variable-rules-2026-12-03.json")
    for row in json.load(open(path)):
        if row["name"] == name:
            reference = dict(row["reference"], shape=shape(row["reference"]["body"]))
            port = dict(row["port"], shape=shape(row["port"]["body"]))
            meta = {"plane": row["plane"], "query": row["query"], "variables": row["variables"]}
            return meta, reference, port
    raise SystemExit("case %s is not in the stored capture" % name)


def main():
    differ.assert_cases_cannot_persist(
        [{"name": name, "query": query} for name, _, query, _ in CASES]
    )
    ref = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-verify-1203.json")))
    origin, host = differ.loopback(ref["origin"])
    port_origin = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3155")
    port_token = json.load(open(os.environ.get("PORT_TOKEN_FILE",
                                              "/tmp/nudge-token-3155.json")))
    out_dir = os.path.join(HERE, "field-locations")

    for side in ("reference", "port"):
        os.makedirs(os.path.join(out_dir, side), exist_ok=True)

    ref_before = differ.people_total(origin + "/graphql", ref["token"], host)
    port_before = differ.people_total(port_origin + "/graphql", port_token["token"], None)
    rows = []

    for name, plane, query, variables in CASES:
        path = "metadata" if plane == "metadata" else "graphql"
        ref_status, ref_body = differ.post(origin + "/" + path, ref["token"], host, query, variables)
        port_status, port_body = differ.post(port_origin + "/" + path, port_token["token"], None,
                                            query, variables)
        reference = {"plane": plane, "query": query, "variables": variables,
                     "status": ref_status, "body": ref_body, "shape": shape(ref_body)}
        port = {"plane": plane, "query": query, "variables": variables,
                "status": port_status, "body": port_body, "shape": shape(port_body)}
        gaps = compare(reference, port)

        for side, payload in (("reference", reference), ("port", port)):
            with open(os.path.join(out_dir, side, "%s.json" % name), "w") as handle:
                json.dump(payload, handle, indent=1, sort_keys=True)

        rows.append({"name": name, "plane": plane, "query": query, "variables": variables,
                     "reference": reference, "port": port, "gaps": gaps,
                     "parity": not gaps})
        print("---- %-42s %-8s %s" % (name, plane, "PARITY" if not gaps else "gaps=" + ",".join(gaps)))
        print("  ref  http=%s %s" % (ref_status, json.dumps(reference["shape"])[:420]))
        print("  port http=%s %s" % (port_status, json.dumps(port["shape"])[:420]))

    for name in ("mutation-non-null-null",):
        meta, reference, port = stored(name)
        gaps = compare(reference, port)
        rows.append(dict(meta, name=name, reference=reference, port=port, gaps=gaps,
                         parity=not gaps, source="variable-rules-2026-12-03.json"))
        print("---- %-42s %-8s %s (stored bodies)" % (name, meta["plane"],
              "PARITY" if not gaps else "gaps=" + ",".join(gaps)))
        print("  ref  http=%s %s" % (reference["status"], json.dumps(reference["shape"])[:420]))
        print("  port http=%s %s" % (port["status"], json.dumps(port["shape"])[:420]))

    ref_after = differ.people_total(origin + "/graphql", ref["token"], host)
    port_after = differ.people_total(port_origin + "/graphql", port_token["token"], None)
    write_guard = {
        "reference": {"before": ref_before, "after": ref_after},
        "port": {"before": port_before, "after": port_after},
    }
    print("---- write guard", json.dumps(write_guard))
    with open(os.path.join(out_dir, "field-locations-2026-12-03.json"), "w") as handle:
        json.dump({"cases": rows, "writeGuard": write_guard}, handle, indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
