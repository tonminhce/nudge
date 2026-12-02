#!/usr/bin/env python3
"""Read-only probe of the metadata union selection contract.

Sends the same documents to one origin and records the answers: the plain
subfield on a union, the inline fragment on a member, the fragment on a type
that is not a member, and the response shape of the accepted fragment query.
The page layout id is resolved from the side's own data so both legs answer
with data. Never issues a mutation.

Usage: probe-union-selection.py <label> <origin> <token-file> <out.json>
"""

import json
import sys
import urllib.error
import urllib.request

LAYOUTS = "query { getPageLayouts { id name type } }"

WIDGET_FIELDS = "id title type"


def document(layout_id, position_selection, configuration_selection):
    widget = "%s position { %s }" % (WIDGET_FIELDS, position_selection)

    if configuration_selection:
        widget += " configuration { %s }" % configuration_selection

    return 'query { getPageLayoutTabs(pageLayoutId: "%s") { id widgets { %s } } }' % (
        layout_id,
        widget,
    )


POSITIONS = {
    "position-plain-column": "column",
    "position-plain-layout-mode": "layoutMode",
    "position-plain-row": "row",
    "position-plain-row-span": "rowSpan",
    "position-plain-column-span": "columnSpan",
    "position-plain-index": "index",
    "position-plain-height-behavior": "heightBehavior",
    "position-typename-only": "__typename",
    "position-inline-grid": (
        "... on PageLayoutWidgetGridPosition { layoutMode row column rowSpan columnSpan }"
    ),
    "position-inline-vertical-list": (
        "... on PageLayoutWidgetVerticalListPosition { layoutMode index heightBehavior }"
    ),
    "position-inline-canvas": "... on PageLayoutWidgetCanvasPosition { layoutMode }",
    "position-inline-all-members": (
        "__typename ... on PageLayoutWidgetGridPosition { layoutMode row column rowSpan columnSpan }"
        " ... on PageLayoutWidgetVerticalListPosition { layoutMode index heightBehavior }"
        " ... on PageLayoutWidgetCanvasPosition { layoutMode }"
    ),
    "position-inline-unknown-member-field": (
        "... on PageLayoutWidgetGridPosition { nope }"
    ),
    "position-inline-unknown-type": "... on Nope { column }",
    "position-inline-object-type": "... on PageLayoutWidget { id }",
    "position-inline-union-type": "... on PageLayoutWidgetPosition { column }",
    "position-inline-mixed-members": (
        "... on PageLayoutWidgetGridPosition { column }"
        " ... on PageLayoutWidgetCanvasPosition { layoutMode }"
    ),
}

UNKNOWN_TYPES = {
    "unknown-position-type": "... on Grid { column }",
    "unknown-position-long-type": "... on PageLayoutWidgetGrid { column }",
    "unknown-configuration-type": "... on NopeConfiguration { bar }",
}

CONFIGURATIONS = {
    "configuration-plain-foo": "foo",
    "configuration-inline-member": (
        "... on BarChartConfiguration { configurationType aggregateFieldMetadataId }"
    ),
    "configuration-inline-bad-field": "... on BarChartConfiguration { bar }",
}


def host_of(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata", host
    return origin.rstrip("/") + "/metadata", None


def main():
    label, origin, token_file, out = sys.argv[1:5]
    base, host = host_of(origin)
    token = json.load(open(token_file))["token"]
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host

    def call(query):
        request = urllib.request.Request(
            base, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            return {"httpStatus": error.code, "body": error.read().decode()[:800]}

    layouts = ((call(LAYOUTS).get("data") or {}).get("getPageLayouts")) or []
    dashboards = [row for row in layouts if row.get("type") == "DASHBOARD"]
    chosen = (dashboards or layouts or [{}])[0]
    layout_id = chosen.get("id") or ""

    result = {
        "side": label,
        "origin": origin,
        "pageLayout": {"id": layout_id, "name": chosen.get("name"), "type": chosen.get("type")},
        "documents": {},
    }

    def record(name, query):
        answer = call(query)
        widgets = (
            ((answer.get("data") or {}).get("getPageLayoutTabs")) or []
            if isinstance(answer, dict)
            else []
        )
        position = None
        configuration = None
        if widgets and widgets[0].get("widgets"):
            position = widgets[0]["widgets"][0].get("position")
            configuration = widgets[0]["widgets"][0].get("configuration")
        result["documents"][name] = {
            "query": query,
            "errors": [error.get("message") for error in (answer.get("errors") or [])],
            "errorCodes": [
                error.get("extensions", {}).get("code")
                for error in (answer.get("errors") or [])
            ],
            "position": position,
            "configuration": configuration,
        }

    for name, selection in POSITIONS.items():
        record(name, document(layout_id, selection, ""))

    for name, selection in UNKNOWN_TYPES.items():
        scope = "configuration" if "configuration" in name else "position"
        record(name, document(layout_id, selection if scope == "position" else "__typename", selection if scope == "configuration" else ""))

    for name, selection in CONFIGURATIONS.items():
        record(name, document(layout_id, "__typename", selection))

    record(
        "position-named-fragment",
        'query { getPageLayoutTabs(pageLayoutId: "%s") { widgets { position { ...Grid } } } }'
        " fragment Grid on PageLayoutWidgetGridPosition { column row }" % layout_id,
    )

    json.dump(result, open(out, "w"), indent=2)
    print("wrote", out, "documents", len(result["documents"]), "layout", layout_id)


if __name__ == "__main__":
    main()
