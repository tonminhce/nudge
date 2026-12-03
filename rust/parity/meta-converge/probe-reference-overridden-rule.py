#!/usr/bin/env python3
"""Read-only probe of the reference's `ViewField.isOverridden` rule.

`core.viewField` has no `isOverridden` column, so the value must be derived. This
walks every view on the reference workspace and pairs `isOverridden` with
`overrides` so the derivation is measured rather than guessed. Query-only.

Usage: python3 rust/parity/meta-converge/probe-reference-overridden-rule.py \
           /tmp/mc-ref-token.json out.json
"""

import json
import sys
import urllib.error
import urllib.request

VIEWS = "query{ getViews{ id name } }"
FIELDS = 'query{ getViewFields(viewId:"%s"){ id isOverridden overrides position } }'


def main():
    token_path, out_path = sys.argv[1:3]
    auth = json.load(open(token_path))
    origin = auth["origin"].split("://", 1)[1]
    url = "http://127.0.0.1:%s/metadata" % origin.split(".localhost:")[1]
    headers = {
        "content-type": "application/json",
        "host": origin,
        "authorization": "Bearer " + auth["token"],
    }

    def ask(query):
        request = urllib.request.Request(
            url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            return json.loads(error.read().decode())

    views = (ask(VIEWS).get("data") or {}).get("getViews") or []
    rows = []
    for view in views:
        body = ask(FIELDS % view["id"])
        fields = (body.get("data") or {}).get("getViewFields")
        if fields is None:
            rows.append({"viewId": view["id"], "error": (body.get("errors") or [{}])[0].get("message")})
            continue
        for field in fields:
            rows.append({"viewId": view["id"], "viewName": view["name"], **field})

    json.dump({"viewCount": len(views), "rows": rows}, open(out_path, "w"), indent=1)

    pairs = {}
    for row in rows:
        if "isOverridden" not in row:
            continue
        shape = "null" if row["overrides"] is None else (
            "empty-object" if row["overrides"] == {} else "populated"
        )
        pairs.setdefault((row["isOverridden"], shape), 0)
        pairs[(row["isOverridden"], shape)] += 1
    print("views probed: %d, viewField rows: %d" % (len(views), sum(1 for r in rows if "isOverridden" in r)))
    for (flag, shape), count in sorted(pairs.items(), key=lambda kv: str(kv[0])):
        print("   isOverridden=%-5s overrides=%-12s %d" % (flag, shape, count))
    return 0


if __name__ == "__main__":
    sys.exit(main())
