#!/usr/bin/env python3
"""Reference `/metadata` introspection for the md-error lane's union fields and roots.

usage: introspect.py <token-json> [host-header] [base-url]

Read-only: it asks the published SDL questions the leaf-rule rows depend on, so a
`union-leaf` decision rests on what the reference publishes rather than on the port's table.
"""

import json
import sys
import urllib.error
import urllib.request

QUERY = """
query{
  pw: __type(name:"PageLayoutWidget"){ name kind
    fields{ name type{ name kind ofType{ name kind ofType{ name kind } } } } }
  cmi: __type(name:"CommandMenuItem"){ name kind
    fields{ name type{ name kind ofType{ name kind ofType{ name kind } } } } }
  payload: __type(name:"CommandMenuItemPayload"){ name kind possibleTypes{ name } }
  position: __type(name:"PageLayoutWidgetPosition"){ name kind possibleTypes{ name } }
  query: __type(name:"Query"){ name fields{ name args{ name type{ name kind ofType{ name kind } } }
    type{ name kind ofType{ name kind ofType{ name kind } } } } }
}
"""


def main():
    auth = json.load(open(sys.argv[1]))
    host = sys.argv[2] if len(sys.argv) > 2 else None
    base = sys.argv[3] if len(sys.argv) > 3 else "http://127.0.0.1:3001"
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + auth["token"],
    }
    if host:
        headers["host"] = host
    req = urllib.request.Request(
        base.rstrip("/") + "/metadata",
        data=json.dumps({"query": QUERY}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            body = json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        print("http %s: %s" % (error.code, error.read()[:400].decode("utf8", "replace")))
        return 1
    json.dump(body, open("rust/parity/md-error/reference-introspection.json", "w"), indent=1)
    data = body.get("data") or {}

    def type_text(node):
        if node is None:
            return "?"
        if node.get("kind") == "NON_NULL":
            return type_text(node.get("ofType")) + "!"
        if node.get("kind") == "LIST":
            return "[" + type_text(node.get("ofType")) + "]"
        return node.get("name") or node.get("kind")

    lines = []
    for key in ("pw", "cmi"):
        entry = data.get(key) or {}
        for field in entry.get("fields") or []:
            if field["name"] in ("position", "configuration", "payload"):
                lines.append("%s.%s: %s" % (entry.get("name"), field["name"], type_text(field["type"])))
    for key in ("payload", "position"):
        entry = data.get(key) or {}
        lines.append(
            "%s kind=%s possible=%s"
            % (entry.get("name"), entry.get("kind"), ",".join(t["name"] for t in (entry.get("possibleTypes") or [])))
        )
    query_fields = (data.get("query") or {}).get("fields") or []
    lines.append("Query fields mentioning commandMenu: %d" % len([f for f in query_fields if "ommandMenu" in f["name"]]))
    for field in query_fields:
        if field["name"] in ("commandMenuItems", "getPageLayoutWidget", "pageLayoutWidgetById"):
            args = ",".join("%s:%s" % (a["name"], type_text(a["type"])) for a in (field.get("args") or []))
            lines.append("  %s(%s): %s" % (field["name"], args, type_text(field["type"])))
    lines.append("errors: %s" % json.dumps(body.get("errors"))[:200])
    open("rust/parity/md-error/_introspection.txt", "w").write("\n".join(lines) + "\n")
    print("wrote")
    return 0


if __name__ == "__main__":
    sys.exit(main())
