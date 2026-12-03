#!/usr/bin/env python3
"""Replay the coreWorkflows validation battery against one or more GraphQL origins.

Every case is a read-only document. The battery is deliberately split into a literal half
(arguments written inline, where the reference validates with graphql-js before execution) and a
variable half (arguments sent as JSON, where coercion happens at request level and the reference
answers HTTP 400). Both halves are recorded so the wording can be compared per case.

Two sides are compared on three axes, because the message text alone hides divergences: the rendered
messages, the `extensions.code` of each error, and the HTTP status.

Usage:
  python3 rust/parity/workflow-roots/probe-wording.py <out.json> \
      <label> <token-file> <origin> [<label> <token-file> <origin> ...]
"""

import json
import os
import sys
import urllib.error
import urllib.request

SELECTION = "{ totalCount edges { cursor node { id name } } pageInfo { endCursor hasNextPage } }"

LITERAL_CASES = [
    ("lit-unknown-arg", 'bogusArg: 1, first: 1'),
    ("lit-bad-enum", 'orderBy: NOT_A_FIELD, first: 1'),
    ("lit-nonstring-enum", 'orderBy: 5, first: 1'),
    ("lit-bad-direction", 'orderByDirection: SIDEWAYS, first: 1'),
    ("lit-float-first", 'first: 1.5'),
    ("lit-string-first", 'first: "60"'),
    ("lit-zero-first", 'first: 0'),
    ("lit-over-max-first", 'first: 201'),
    ("lit-filter-scalar", 'filter: "nope"'),
    ("lit-filter-missing-logical", 'filter: {rules: []}'),
    ("lit-filter-missing-rules", 'filter: {logicalOperator: AND}'),
    ("lit-filter-bad-logical", 'filter: {logicalOperator: NOT_A_LOGIC, rules: []}'),
    ("lit-filter-unknown-key", 'filter: {logicalOperator: AND, rules: [], bogusKey: 1}'),
    ("lit-rule-missing-fieldkey", 'filter: {logicalOperator: AND, rules: [{}]}'),
    ("lit-rule-null", 'filter: {logicalOperator: AND, rules: [null]}'),
    ("lit-rule-scalar", 'filter: {logicalOperator: AND, rules: ["nope"]}'),
    (
        "lit-rule-value-nonstring",
        'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: IS, value: {a: 1}}]}',
    ),
    (
        "lit-rule-unknown-key",
        'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: IS, value: "x", bogus: 1}]}',
    ),
    (
        "lit-name-is-novalue",
        'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: IS}]}',
    ),
    (
        "lit-name-contains-blank",
        'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: CONTAINS, value: "   "}]}',
    ),
    (
        "lit-name-unsupported-operand",
        'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: IS_BEFORE, value: "2024-01-01"}]}',
    ),
    (
        "lit-updated-at-is-relative",
        'filter: {logicalOperator: AND, rules: [{fieldKey: UPDATED_AT, operand: IS_RELATIVE}]}',
    ),
    (
        "lit-updated-at-is-relative-value",
        'filter: {logicalOperator: AND, rules: [{fieldKey: UPDATED_AT, operand: IS_RELATIVE, value: "LAST_7_DAYS"}]}',
    ),
    (
        "lit-updated-at-is-before-novalue",
        'filter: {logicalOperator: AND, rules: [{fieldKey: UPDATED_AT, operand: IS_BEFORE}]}',
    ),
    (
        "lit-statuses-contains-novalue",
        'filter: {logicalOperator: AND, rules: [{fieldKey: STATUSES, operand: CONTAINS}]}',
    ),
    (
        "lit-statuses-contains-badstatus",
        'filter: {logicalOperator: AND, rules: [{fieldKey: STATUSES, operand: CONTAINS, value: "BOGUS"}]}',
    ),
    (
        "lit-is-system-nothing",
        'filter: {logicalOperator: AND, rules: [{fieldKey: IS_SYSTEM, operand: IS}]}',
    ),
    (
        "lit-is-system-nonbool",
        'filter: {logicalOperator: AND, rules: [{fieldKey: IS_SYSTEM, operand: IS, value: "maybe"}]}',
    ),
    ("lit-unknown-field-key", 'filter: {logicalOperator: AND, rules: [{fieldKey: NOPE, operand: IS}]}'),
    ("lit-unknown-operand", 'filter: {logicalOperator: AND, rules: [{fieldKey: NAME, operand: NOPE}]}'),
]

VARIABLE_CASES = [
    (
        "var-bad-enum",
        {"orderBy": "NOT_A_FIELD", "first": 1},
    ),
    ("var-nonstring-enum", {"orderBy": 5, "first": 1}),
    ("var-bad-direction", {"orderByDirection": "SIDEWAYS", "first": 1}),
    ("var-string-first", {"first": "60"}),
    ("var-float-first", {"first": 1.5}),
    ("var-zero-first", {"first": 0}),
    ("var-over-max-first", {"first": 201}),
    ("var-filter-scalar", {"filter": "nope"}),
    ("var-filter-missing-logical", {"filter": {"rules": []}}),
    ("var-filter-missing-rules", {"filter": {"logicalOperator": "AND"}}),
    ("var-filter-bad-logical", {"filter": {"logicalOperator": "NOT_A_LOGIC", "rules": []}}),
    ("var-filter-unknown-key", {"filter": {"logicalOperator": "AND", "rules": [], "bogusKey": 1}}),
    ("var-rule-missing-fieldkey", {"filter": {"logicalOperator": "AND", "rules": [{}]}}),
    ("var-rule-null", {"filter": {"logicalOperator": "AND", "rules": [None]}}),
    ("var-rule-scalar", {"filter": {"logicalOperator": "AND", "rules": ["nope"]}}),
    (
        "var-rule-value-nonstring",
        {"filter": {"logicalOperator": "AND", "rules": [{"fieldKey": "NAME", "operand": "IS", "value": {"a": 1}}]}},
    ),
    (
        "var-name-is-novalue",
        {"filter": {"logicalOperator": "AND", "rules": [{"fieldKey": "NAME", "operand": "IS"}]}},
    ),
    (
        "var-statuses-contains-novalue",
        {"filter": {"logicalOperator": "AND", "rules": [{"fieldKey": "STATUSES", "operand": "CONTAINS"}]}},
    ),
    (
        "var-is-system-nothing",
        {"filter": {"logicalOperator": "AND", "rules": [{"fieldKey": "IS_SYSTEM", "operand": "IS"}]}},
    ),
    (
        "var-updated-at-is-relative-value",
        {
            "filter": {
                "logicalOperator": "AND",
                "rules": [{"fieldKey": "UPDATED_AT", "operand": "IS_RELATIVE", "value": "LAST_7_DAYS"}],
            }
        },
    ),
    (
        "var-rules-single-object",
        {
            "filter": {
                "logicalOperator": "AND",
                "rules": {"fieldKey": "NAME", "operand": "CONTAINS", "value": "a"},
            }
        },
    ),
]

VARIABLE_DECL = (
    "query CoreWorkflowsProbes($first: Int, $orderBy: CoreWorkflowOrderByField, "
    "$orderByDirection: CoreWorkflowOrderByDirection, $filter: CoreWorkflowFilterInput)"
)


def request_target(origin, plane):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        port = host.split(":", 1)[1] if ":" in host else "80"
        return f"http://127.0.0.1:{port}{plane}", host
    return f"{origin}{plane}", None


def post(url, vhost, token, body):
    headers = {
        "Content-Type": "application/json",
        "Accept": "application/graphql-response+json, application/json",
        "Authorization": f"Bearer {token}",
    }
    if vhost:
        headers["host"] = vhost
    request = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode(errors="replace")
        try:
            return error.code, json.loads(raw)
        except json.JSONDecodeError:
            return error.code, {"raw": raw}


def run_case(url, vhost, token, label, query, variables):
    body = {"operationName": None, "query": query}
    if variables is not None:
        body["variables"] = variables
    status, payload = post(url, vhost, token, body)
    errors = payload.get("errors") or []
    return {
        "case": label,
        "httpStatus": status,
        "errors": [[err.get("message"), (err.get("extensions") or {}).get("code")] for err in errors],
        "data": payload.get("data"),
    }


def main():
    out_path = sys.argv[1]
    rest = sys.argv[2:]
    if len(rest) % 3:
        raise SystemExit("each side needs <label> <token-file> <origin>")
    sides = {}
    for index in range(0, len(rest), 3):
        label, token_file, origin = rest[index : index + 3]
        token = json.load(open(token_file, encoding="utf-8"))["token"]
        url, vhost = request_target(origin, "/graphql")
        results = {}
        for case, args in LITERAL_CASES:
            query = f"query {{ coreWorkflows({args}) {SELECTION} }}"
            results[case] = run_case(url, vhost, token, case, query, None)
        for case, variables in VARIABLE_CASES:
            query = f"{VARIABLE_DECL} {{ coreWorkflows(first: $first, orderBy: $orderBy, " \
                    "orderByDirection: $orderByDirection, filter: $filter) " + SELECTION + " }"
            results[case] = run_case(url, vhost, token, case, query, variables)
        sides[label] = {"origin": origin, "results": results}

    report = {"sides": sides}
    labels = list(sides)
    if len(labels) == 2:
        left, right = labels
        comparison = {}
        for case in sides[left]["results"]:
            left_errors = sorted(sides[left]["results"][case]["errors"])
            right_errors = sorted(sides[right]["results"][case]["errors"])
            a = [message for message, _ in left_errors]
            b = [message for message, _ in right_errors]
            ca = [code for _, code in left_errors]
            cb = [code for _, code in right_errors]
            comparison[case] = {
                "messagesMatch": a == b,
                "codesMatch": ca == cb,
                "statusMatch": sides[left]["results"][case]["httpStatus"]
                == sides[right]["results"][case]["httpStatus"],
                "errorCount": [len(a), len(b)],
                "left": a,
                "right": b,
                "leftCodes": ca,
                "rightCodes": cb,
            }
        matching = [case for case, verdict in comparison.items() if verdict["messagesMatch"]]
        report["wordingComparison"] = {
            "left": left,
            "right": right,
            "cases": comparison,
            "messagesMatch": len(matching),
            "messagesDiffer": len(comparison) - len(matching),
            "differingCases": [case for case in comparison if case not in matching],
            "codeDifferingCases": [
                case for case, verdict in comparison.items() if not verdict["codesMatch"]
            ],
            "statusDifferingCases": [
                case for case, verdict in comparison.items() if not verdict["statusMatch"]
            ],
        }

    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=False)

    for label, side in sides.items():
        print(f"{label} ({side['origin']}):")
        for case, result in side["results"].items():
            first = result["errors"][0][0] if result["errors"] else "no errors"
            print(f"  {case}: http {result['httpStatus']} -> {first}")
    if "wordingComparison" in report:
        verdict = report["wordingComparison"]
        print(
            f"wording: {verdict['messagesMatch']}/{len(verdict['cases'])} cases match "
            f"({verdict['messagesDiffer']} differ)"
        )
        for case in verdict["differingCases"]:
            print(f"  DIFFERS {case}: {verdict['cases'][case]['left']} vs {verdict['cases'][case]['right']}")
        if verdict["codeDifferingCases"]:
            print("  extensions code differs on " + ", ".join(verdict["codeDifferingCases"]))
            for case in verdict["codeDifferingCases"]:
                entry = verdict["cases"][case]
                print(f"  CODE {case}: {entry['leftCodes']} vs {entry['rightCodes']}")
        if verdict["statusDifferingCases"]:
            print("  http status differs on: " + ", ".join(verdict["statusDifferingCases"]))


if __name__ == "__main__":
    main()
