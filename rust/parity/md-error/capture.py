#!/usr/bin/env python3
"""Two-sided `/metadata` envelope capture for the md-error lane.

usage: capture.py <label> <base-url> <token-json> [host-header]

Runs the union battery's own queries plus the not-found probes and writes the raw
bodies and the differ's envelope summary to rust/parity/md-error/<label>.json.
"""

import json
import sys
import urllib.error
import urllib.request

NULL_ID = "11111111-1111-1111-1111-111111111111"

PROBES = [
    (
        "union-name-condition:PageLayoutWidgetPosition",
        'query{ getPageLayoutWidget(id:"%s"){ position { __typename } } }' % NULL_ID,
    ),
    (
        "union-name-condition:WidgetConfiguration",
        'query{ getPageLayoutWidget(id:"%s"){ configuration { __typename } } }' % NULL_ID,
    ),
    (
        "union-unknown-type-condition:PageLayoutWidgetPosition",
        'query{ getPageLayoutWidget(id:"%s"){ position { ... on Nope { x } } } }' % NULL_ID,
    ),
    (
        "union-real-member-condition:PageLayoutWidgetPosition",
        'query{ getPageLayoutWidget(id:"%s"){ position { ... on PageLayoutWidgetGridPosition { x } } } }'
        % NULL_ID,
    ),
    (
        "widget-only",
        'query{ getPageLayoutWidget(id:"%s"){ id } }' % NULL_ID,
    ),
    (
        "union-unknown-type-condition:CommandMenuItemPayload",
        "query{ commandMenuItems{ payload { ... on Nope { x } } } }",
    ),
    (
        "union-real-member-condition:CommandMenuItemPayload",
        "query{ commandMenuItems{ payload { ... on PathCommandMenuItemPayload { x } } } }",
    ),
    (
        "union-name-condition:CommandMenuItemPayload",
        "query{ commandMenuItems{ payload { __typename } } }",
    ),
    ("command-menu-root", "query{ commandMenuItems{ id label } }"),
    ("command-menu-bare", "query{ commandMenuItems }"),
    (
        "command-menu-field-on-union",
        "query{ commandMenuItems{ payload { path } } }",
    ),
    (
        "command-menu-edges",
        "query{ commandMenuItems(paging:{first:500}, filter:{}){ edges{ node{ id } } totalCount } }",
    ),
    (
        "command-menu-inline-fragment",
        "query{ commandMenuItems(paging:{first:500}, filter:{}){ ... on CommandMenuItem{ id } } }",
    ),
    ("command-menu-args", 'query{ commandMenuItem(id:"%s"){ id label } }' % NULL_ID),
    (
        "leaf-bare-position",
        'query{ getPageLayoutTabs(pageLayoutId:"%s"){ widgets{ position } } }' % NULL_ID,
    ),
    (
        "leaf-bare-configuration",
        'query{ getPageLayoutTabs(pageLayoutId:"%s"){ widgets{ configuration } } }' % NULL_ID,
    ),
]


def envelope(status, body):
    errors = body.get("errors") or []
    first = errors[0] if errors else {}
    ext = first.get("extensions") or {}
    friendly = ext.get("userFriendlyMessage")
    return {
        "http": status,
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "message": first.get("message") or "",
        "extensionKeys": sorted(ext.keys()),
        "userFriendlyMessage":
            friendly.get("message") if isinstance(friendly, dict) else friendly,
        "path": "/".join(str(x) for x in (first.get("path") or [])),
        "hasData": bool(body.get("data")),
        "keys": sorted(body.keys()),
    }


def main():
    label, base, token_file = sys.argv[1], sys.argv[2], sys.argv[3]
    host = sys.argv[4] if len(sys.argv) > 4 else None
    auth = json.load(open(token_file))
    token = auth["token"]
    url = base.rstrip("/") + "/metadata"

    results = {}
    for name, query in PROBES:
        headers = {
            "content-type": "application/json",
            "authorization": "Bearer " + token,
        }
        if host:
            headers["host"] = host
        req = urllib.request.Request(
            url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as response:
                status = response.status
                body = json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            status = error.code
            raw = error.read().decode("utf8", "replace")
            try:
                body = json.loads(raw)
            except ValueError:
                body = {"raw": raw[:400]}
        except Exception as exc:  # connection refused, timeout
            results[name] = {"error": "%s: %s" % (type(exc).__name__, exc)}
            continue
        results[name] = {
            "query": query,
            "envelope": envelope(status, body),
            "body": body,
        }

    out = "rust/parity/md-error/%s.json" % label
    json.dump(results, open(out, "w"), indent=1, sort_keys=True)
    summary = "%s -> %s\n" % (label, out)
    for name, item in results.items():
        if "error" in item:
            summary += "%-52s transport %s\n" % (name, item["error"])
            continue
        env = item["envelope"]
        summary += "%-52s http=%s code=%s sub=%s keys=%s hasData=%s\n" % (
            name,
            env["http"],
            env["code"],
            env["subCode"],
            ",".join(env["extensionKeys"]),
            env["hasData"],
        )
        summary += "%-52s msg=%s | friendly=%s | path=%s\n" % (
            "",
            env["message"][:120],
            env["userFriendlyMessage"],
            env["path"],
        )
    open("%s-summary.txt" % out, "w").write(summary)
    print(summary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
