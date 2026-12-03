#!/usr/bin/env python3
"""H2 two-sided probe: the not-found envelope on the page-layout read roots.

Read-only on both sides — every document is a query. Unlike the parked md-error lane's
probe this records the raw `data` value rather than `bool(data)`, because the reference
answers `data: {"getPageLayout": null}` for the nullable root and `data: null` for the
non-null ones, and that difference is the whole sub-question.

Usage:
  python3 rust/parity/meta-converge/probe-h2-layout-tab-envelope.py OUT.json \
      reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
      port /tmp/mc-port-token.json http://127.0.0.1:3051
"""

import json
import sys
import urllib.error
import urllib.request

NIL = "00000000-0000-4000-8000-000000000001"

FIXED = [
    ("layout-malformed", 'query{ getPageLayout(id:"not-a-uuid"){ id } }'),
    ("layout-short", 'query{ getPageLayout(id:"abc"){ id } }'),
    ("layout-absent-uuid", 'query{ getPageLayout(id:"%s"){ id } }' % NIL),
    ("tab-malformed", 'query{ getPageLayoutTab(id:"not-a-uuid"){ id } }'),
    ("tab-absent-uuid", 'query{ getPageLayoutTab(id:"%s"){ id } }' % NIL),
    ("widget-malformed", 'query{ getPageLayoutWidget(id:"not-a-uuid"){ id } }'),
    ("tabs-by-layout", 'query{ getPageLayoutTabs(pageLayoutId:"not-a-uuid"){ id } }'),
    ("widgets-by-tab", 'query{ getPageLayoutWidgets(pageLayoutTabId:"not-a-uuid"){ id } }'),
    (
        "tabs-by-absent-uuid",
        'query{ getPageLayoutTabs(pageLayoutId:"%s"){ id } }' % NIL,
    ),
    (
        "widgets-by-absent-uuid",
        'query{ getPageLayoutWidgets(pageLayoutTabId:"%s"){ id } }' % NIL,
    ),
    ("layout-missing-arg", "query{ getPageLayout{ id } }"),
    ("tab-missing-arg", "query{ getPageLayoutTab{ id } }"),
    # the alias tells whether the error-path data key is the field name or the response key.
    ("layout-alias", 'query{ a: getPageLayout(id:"not-a-uuid"){ id } }'),
    # a good root beside a failing nullable root shows whether the writer keeps sibling data.
    (
        "layout-beside-good",
        'query{ getPageLayouts{ id } getPageLayout(id:"not-a-uuid"){ id } }',
    ),
    # a failing non-null root beside a good one: null propagation must drop the whole data map.
    (
        "tab-beside-good",
        'query{ getPageLayouts{ id } getPageLayoutTab(id:"not-a-uuid"){ id } }',
    ),
]

LIST_ROOTS = [
    ("existing-layout", "query{ getPageLayouts{ id } }", "getPageLayouts", "getPageLayout"),
    ("existing-tab", "query{ getPageLayoutTabs(pageLayoutId:null){ id } }", "getPageLayoutTabs", None),
]


def post(url, headers, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:400]}


def row(side, case, query, status, body):
    errors = body.get("errors") or []
    first = errors[0] if errors else {}
    ext = first.get("extensions") or {}
    friendly = ext.get("userFriendlyMessage")
    data = body.get("data")
    return {
        "side": side,
        "case": case,
        "query": query,
        "http": status,
        "keys": sorted(body.keys()),
        "data": data,
        "dataIsNull": data is None,
        "dataKeys": sorted(data.keys()) if isinstance(data, dict) else None,
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "extensionKeys": sorted(ext.keys()),
        "message": first.get("message") or "",
        "userFriendlyMessage": friendly.get("message") if isinstance(friendly, dict) else friendly,
    }


def side(label, token_path, base_url):
    auth = json.load(open(token_path))
    headers = {"content-type": "application/json", "authorization": "Bearer " + auth["token"]}
    origin = auth.get("origin") or ""
    if ".localhost:" in origin:
        host = origin.split("://", 1)[1]
        headers["host"] = host
        base_url = "http://127.0.0.1:%s" % host.split(".localhost:")[1]
    url = base_url + "/metadata"

    rows = [row(label, case, query, *post(url, headers, query)) for case, query in FIXED]

    status, listed = post(url, headers, "query{ getPageLayouts{ id } }")
    layout_ids = [
        node.get("id")
        for node in (listed.get("data") or {}).get("getPageLayouts") or []
        if isinstance(node, dict)
    ]
    if layout_ids:
        query = 'query{ getPageLayout(id:"%s"){ id name } }' % layout_ids[0]
        rows.append(row(label, "existing-layout", query, *post(url, headers, query)))

    status, tabs = post(
        url, headers, 'query{ getPageLayoutTabs(pageLayoutId:"%s"){ id } }' % (layout_ids[0] if layout_ids else NIL)
    )
    tab_ids = [
        node.get("id")
        for node in (tabs.get("data") or {}).get("getPageLayoutTabs") or []
        if isinstance(node, dict)
    ]
    if tab_ids:
        query = 'query{ getPageLayoutTab(id:"%s"){ id title } }' % tab_ids[0]
        rows.append(row(label, "existing-tab", query, *post(url, headers, query)))

    return rows


def verdict(r):
    return "code=%s sub=%s keys=%s data=%s msg=%s friendly=%s" % (
        r["code"],
        r["subCode"],
        ",".join(r["extensionKeys"]) or "-",
        "null" if r["dataIsNull"] else json.dumps(r["data"], separators=(",", ":"))[:60],
        r["message"][:64],
        r["userFriendlyMessage"],
    )


def main():
    args = sys.argv[1:]
    out_path, sides = args[0], args[1:]
    rows = []
    for i in range(0, len(sides), 3):
        rows.extend(side(sides[i], sides[i + 1], sides[i + 2]))
    json.dump(rows, open(out_path, "w"), indent=1)

    by_case = {}
    for r in rows:
        by_case.setdefault(r["case"], {})[r["side"]] = r
    same = 0
    for case, sides_seen in sorted(by_case.items()):
        if len(sides_seen) == 2:
            a, b = sides_seen.values()
            comparable = ["code", "subCode", "extensionKeys", "message", "userFriendlyMessage", "dataIsNull", "http"]
            agree = all(a[k] == b[k] for k in comparable)
            same += agree
            print("%-20s %s" % (case, "MATCH" if agree else "DIFF"))
        else:
            print("%-20s one-sided" % case)
        for label, r in sides_seen.items():
            print("    %-10s %s" % (label, verdict(r)))
    print("cases=%d matched=%d" % (len(by_case), same))
    return 0


if __name__ == "__main__":
    sys.exit(main())
