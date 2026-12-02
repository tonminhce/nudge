#!/usr/bin/env python3
"""Maps the reference's variable-definition rules on both planes so the port can implement the
same rule set, and stores the bodies as evidence next to the case capture.

Every query here is rejected by construction (unknown roots, unused variables, null in a non-null
slot) or reads a page the reference already refuses to execute, so nothing can persist.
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
PROBES = [
    ("non-null-null", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }", {"n": None}),
    ("non-null-missing", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }", {}),
    ("non-null-absent", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }", None),
    ("nullable-null", "metadata",
     "query($n:Int){ objects(paging:{first:$n}){ edges{ node{ id } } } }", {"n": None}),
    ("non-null-wrong-type", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }", {"n": "abc"}),
    ("two-non-null-null", "metadata",
     "query($a:Int!,$b:Int!){ objects(paging:{first:$a}){ edges{ node{ id } } } }",
     {"a": None, "b": None}),
    ("unused-with-unknown-root", "metadata", "query($unused:Int){ bogusZzz { id } }", {}),
    ("unused-under-typename-root", "metadata", "query($n:Int!){ __typename }", {}),
    ("object-type-non-null-null", "metadata",
     "query($paging:GetObjectsInput!){ objects(paging:$paging){ edges{ node{ id } } } }",
     {"paging": None}),
    ("undeclared-variable-valid-root", "metadata",
     "query{ objects(paging:{ first: $undeclaredN }){ edges{ node{ id } } } }", {}),
    ("undeclared-variable-unknown-root", "metadata",
     "query{ bogusZzz(limit: $undeclaredN){ id } }", {}),
    ("mutation-non-null-null", "metadata",
     "mutation($data:CreateObjectsInput!){ createOneObject(data:$data){ id } }", {"data": None}),
    ("unused-and-undeclared", "metadata",
     "query($n:Int!){ objects(paging:{first:$undeclaredN}){ edges{ node{ id } } } }", {}),
    ("two-typenames", "metadata", "query{ __typename __typename }", None),
    ("typename-after-data-root", "metadata", "query{ %s __typename }" % OBJ, None),
    ("typename-with-alias", "metadata", "query{ meta: __typename %s }" % OBJ, None),
    ("two-data-roots", "metadata",
     "query{ objects(paging:{first:1}){ edges{ node{ id } } } fields(paging:{first:1}){ edges{ node{ id } } } }",
     None),
    ("typename-plus-two-data-roots", "metadata",
     "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } fields(paging:{first:1}){ edges{ node{ id } } } }",
     None),
    ("typename-with-subselection", "metadata", "query{ __typename { nope } }", None),
    ("typename-with-argument", "metadata", 'query{ __typename(bogus: 1) %s }' % OBJ, None),
    ("null-in-non-null-variable", "core",
     "query($n:Int!){ findManyPeople(limit:$n){ id } }", {"n": None}),
    ("undeclared-variable-known-core-root", "core",
     "query{ currentWorkspace { id name } }", None),
    ("undeclared-variable-core", "core", "query{ findManyPeople(limit: $undeclaredN){ id } }", {}),
    ("typename-plus-core-root", "core", "query{ __typename currentWorkspace { id } }", None),
    ("unused-variable-core", "core", "query($n:Int!){ currentWorkspace { id } }", {}),
    ("non-null-null-core", "core",
     "query($n:Int!){ currentWorkspace { id } }", {"n": None}),
    ("string-var-number", "metadata",
     "query($n:String!){ isApplicationStopped(applicationUniversalIdentifier:$n) }", {"n": 5}),
    ("id-var-bool", "metadata",
     "query($n:ID!){ appConnection(id:$n){ __typename } }", {"n": True}),
    ("boolean-var-string", "metadata",
     "query($n:Boolean!){ billingPortalSession(forPaymentMethodUpdate:$n) }", {"n": "x"}),
    ("int-var-object", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
     {"n": {"a": 1, "b": "x"}}),
    ("int-var-whole-float", "metadata",
     "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }", {"n": 2.0}),
    ("argument-validation-beats-coercion", "metadata",
     "query($n:Int!){ agentRuns(limit:$n){ __typename } }", {"n": "abc"}),
]


def main():
    ref = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-errcontract.json")))
    origin, host = differ.loopback(ref["origin"])
    port_origin = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3155")
    port_token = json.load(open(os.environ.get("PORT_TOKEN_FILE",
                                              "/tmp/nudge-token-error-contract.json")))
    out = []
    for name, plane, query, variables in PROBES:
        path = "metadata" if plane == "metadata" else "graphql"
        ref_status, ref_body = differ.post(origin + "/" + path, ref["token"], host, query, variables)
        port_status, port_body = differ.post(port_origin + "/" + path, port_token["token"], None,
                                             query, variables)
        entry = {
            "name": name,
            "plane": plane,
            "query": query,
            "variables": variables,
            "reference": {"status": ref_status, "body": ref_body,
                          "envelope": differ.envelope(ref_status, ref_body)},
            "port": {"status": port_status, "body": port_body,
                     "envelope": differ.envelope(port_status, port_body)},
        }
        out.append(entry)
        ref_errs = ref_body.get("errors") or []
        port_errs = port_body.get("errors") or []
        print("---- %-38s %-8s" % (name, plane))
        print("  ref  http=%s n=%d %s" % (ref_status, len(ref_errs),
              json.dumps([e.get("message") for e in ref_errs])[:200]))
        print("  ref  ext=%s data=%s" % (json.dumps([e.get("extensions") for e in ref_errs])[:160],
                                         json.dumps(list((ref_body.get("data") or {}).keys()))))
        print("  port http=%s n=%d %s" % (port_status, len(port_errs),
              json.dumps([e.get("message") for e in port_errs])[:200]))
    json.dump(out, open(os.path.join(HERE, "variable-rules-2026-12-03.json"), "w"),
              indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
