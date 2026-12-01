#!/usr/bin/env python3
"""Recount credential-probe matches on the verdict basis and on a strict basis.

usage: credential-verdict.py REFERENCE_JSON PORT_JSON

verdict basis (the one auth-probe-verdict-2026-12-01.json used): HTTP status plus,
for a GraphQL payload, the error code/subCode/message/userFriendlyMessage shape and
whether the response carried a data key; REST rows compare the status only.

strict basis: the same, but userFriendlyMessage compares its id AND text, and a REST
body compares as a parsed object so JSON key order cannot create a false diff.
"""

import json
import sys


def friendly_shape(friendly):
    if isinstance(friendly, dict):
        return "id:%s" % friendly.get("id")
    if isinstance(friendly, str):
        return "bare-string"
    return "none"


def graphql_view(case):
    errors = []
    for err in case.get("errors", []):
        ext = err.get("extensions") or {}
        errors.append(
            (
                ext.get("code"),
                ext.get("subCode"),
                err.get("message"),
                friendly_shape(ext.get("userFriendlyMessage")),
            )
        )
    return (case.get("http"), case.get("dataKeyPresent"), tuple(errors))


def graphql_strict(case):
    errors = []
    for err in case.get("errors", []):
        ext = err.get("extensions") or {}
        friendly = ext.get("userFriendlyMessage")
        if isinstance(friendly, dict):
            friendly = (friendly.get("id"), friendly.get("message"))
        errors.append((ext.get("code"), ext.get("subCode"), err.get("message"), friendly))
    return (case.get("http"), case.get("dataKeyPresent"), tuple(errors))


def view(case, strict):
    if not isinstance(case, dict):
        return ("shape", str(case))
    if case.get("skipped"):
        return ("skipped", case["skipped"])
    if "errors" in case:
        return graphql_strict(case) if strict else graphql_view(case)
    if "body" in case:
        if strict:
            return (case.get("http"), json.loads(case["body"]))
        return (case.get("http"),)
    if "raw" in case:
        return (case.get("http"), case["raw"])
    return (case.get("http"), case.get("dataKeyPresent"), case.get("hasData"))


def main():
    reference = json.load(open(sys.argv[1]))["cases"]
    port = json.load(open(sys.argv[2]))["cases"]
    for strict in (False, True):
        basis = "strict" if strict else "verdict"
        diffs = [name for name in reference if view(reference[name], strict) != view(port[name], strict)]
        print("%s basis: matched %d / %d, differing %d" % (basis, len(reference) - len(diffs), len(reference), len(diffs)))
        for name in diffs:
            print("  -", name)
            print("      ref :", view(reference[name], strict))
            print("      port:", view(port[name], strict))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
