#!/usr/bin/env python3
"""Capture the reference metadata API's validation responses for the
page-layout create/destroy surface. Every payload sent is rejected at the
GraphQL validation layer, so the reference database is never written."""

import json
import sys
import urllib.error
import urllib.request

CREDS = "/tmp/nudge-ref-creds.json"
URL = "http://127.0.0.1:3001/metadata"
CASES = [
    ("createPageLayout missing input", "mutation{ createPageLayout{ id } }", {}),
    (
        "createPageLayout empty input",
        'mutation{ createPageLayout(input: {}){ id name type isFirstTabPinned } }',
        {},
    ),
    (
        "createPageLayout bad enum",
        'mutation{ createPageLayout(input: {name: "x", type: NOT_A_TYPE}){ id } }',
        {},
    ),
    ("destroyPageLayout missing id", "mutation{ destroyPageLayout }", {}),
    (
        "destroyPageLayout bad uuid",
        'mutation{ destroyPageLayout(id: "nope") }',
        {},
    ),
    ("createPageLayoutTab empty input", 'mutation{ createPageLayoutTab(input: {}){ id } }', {}),
    (
        "createPageLayoutWidget empty input",
        'mutation{ createPageLayoutWidget(input: {}){ id } }',
        {},
    ),
    (
        "createPageLayoutWidget bad type",
        'mutation{ createPageLayoutWidget(input: {pageLayoutTabId: '
        '"00000000-0000-4000-8000-000000000001", title: "t", type: NOT_A_TYPE, '
        'configuration: {}}){ id } }',
        {},
    ),
    (
        "destroyPageLayoutWidget selection",
        "mutation{ destroyPageLayoutWidget(id: \"00000000-0000-4000-8000-000000000000\"){ id } }",
        {},
    ),
    ("updatePageLayoutWithTabsAndWidgets missing args", 'mutation{ updatePageLayoutWithTabsAndWidgets{ id } }', {}),
    ("createPageLayout unknown field", 'mutation{ createPageLayout(input: {name: "x", bogusZzz: 1}){ id } }', {}),
    ("createPageLayout bad selection", 'mutation{ createPageLayout(input: {name: "x"}){ bogusZzz } }', {}),
    ("createPageLayout scalar selection", 'mutation{ destroyPageLayout(id: "00000000-0000-4000-8000-000000000000"){ bogus } }', {}),
]


def post(url, query, variables):
    body = json.dumps({"query": query, "variables": variables}).encode()
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("content-type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=60) as res:
            return res.status, json.loads(res.read())
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read())


def main():
    url = sys.argv[2] if len(sys.argv) > 2 else URL
    out = []
    for name, query, variables in CASES:
        status, payload = post(url, query, variables)
        errors = payload.get("errors") or []
        entry = {
            "case": name,
            "query": query,
            "status": status,
            "errors": [
                {
                    "message": e.get("message"),
                    "code": (e.get("extensions") or {}).get("code"),
                    "path": e.get("path"),
                }
                for e in errors
            ],
            "hasData": "data" in payload,
        }
        out.append(entry)
        print(f"[{status}] {name}")
        for e in entry["errors"]:
            print(f"    {e['code']}: {e['message']}")
    destination = sys.argv[1] if len(sys.argv) > 1 else "parity/dashboards/reference-pagelayout-validation.json"
    json.dump({"source": url, "cases": out}, open(destination, "w"), indent=1)
    print("wrote", destination)


if __name__ == "__main__":
    main()
