#!/usr/bin/env python3
"""Read-only probe of the page-layout widget position contract.

Runs the reference fragment shape, a direct-field select on the union and a
__typename-only select against one origin, then records the layouts, tabs and
widgets each leg answers. Never issues a mutation.

Usage: probe-widget-position-contract.py <label> <origin> <token-file> <out.json>
"""

import json
import sys
import urllib.request

FRAGMENT = """
query WidgetPositions($pageLayoutId: String!) {
  getPageLayoutTabs(pageLayoutId: $pageLayoutId) {
    id
    title
    position
    layoutMode
    isActive
    widgets {
      id
      title
      type
      gridPosition { row column rowSpan columnSpan }
      position {
        __typename
        ... on PageLayoutWidgetGridPosition { layoutMode row column rowSpan columnSpan }
        ... on PageLayoutWidgetVerticalListPosition { layoutMode index heightBehavior }
        ... on PageLayoutWidgetCanvasPosition { layoutMode }
      }
    }
  }
}
"""

DIRECT = """
query WidgetPositionDirect($pageLayoutId: String!) {
  getPageLayoutTabs(pageLayoutId: $pageLayoutId) {
    id
    widgets { id position { layoutMode } }
  }
}
"""

TYPENAME = """
query WidgetPositionTypename($pageLayoutId: String!) {
  getPageLayoutTabs(pageLayoutId: $pageLayoutId) {
    id
    widgets { id position { __typename } gridPosition { row } }
  }
}
"""

LAYOUTS = "query PageLayouts { getPageLayouts { id name type } }"


def host_of(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host
    return origin, None


def main():
    label, origin, token_file, out = sys.argv[1:5]
    base, host = host_of(origin.rstrip("/") + "/metadata")
    token = json.load(open(token_file))["token"]
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host

    def call(query, variables=None):
        body = {"query": query}
        if variables:
            body["variables"] = variables
        request = urllib.request.Request(
            base, data=json.dumps(body).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            return {"httpStatus": error.code, "body": error.read().decode()[:800]}

    layouts = call(LAYOUTS)
    rows = (((layouts.get("data") or {}).get("getPageLayouts")) or []) if isinstance(layouts, dict) else []
    chosen = []
    for layout in rows:
        if layout.get("type") in ("DASHBOARD", "RECORD_PAGE"):
            chosen.append(layout)
    result = {
        "side": label,
        "origin": origin,
        "layouts": layouts,
        "candidates": [c.get("id") for c in chosen],
        "legs": {},
    }
    for layout in chosen:
        for name, query in (("fragment", FRAGMENT), ("direct", DIRECT), ("typename", TYPENAME)):
            key = f"{layout.get('type')}:{layout.get('name')}:{name}"
            answer = call(query, {"pageLayoutId": layout["id"]})
            tabs = (((answer.get("data") or {}).get("getPageLayoutTabs")) or []) if isinstance(answer, dict) else []
            widget_count = sum(len(tab.get("widgets") or []) for tab in tabs)
            if widget_count == 0 and name == "fragment":
                result["legs"][key] = {"emptyWidgets": True, "data": answer.get("data"), "errors": answer.get("errors")}
                continue
            result["legs"][key] = {
                "pageLayoutId": layout["id"],
                "widgetCount": widget_count,
                "data": answer.get("data") if widget_count else None,
                "errors": answer.get("errors"),
            }
    json.dump(result, open(out, "w"), indent=2)
    print("wrote", out, "legs", len(result["legs"]))


if __name__ == "__main__":
    main()
