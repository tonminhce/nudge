#!/usr/bin/env python3
"""Read-only capture of the reference dashboard page-layout provisioning.

Dumps the DASHBOARD page layouts, their tabs and widgets, the workspace
applications and the dashboard records' pageLayoutId so the port's
create-dashboard side effect can be compared without writing to the reference.
The widget position/configuration selections are derived from introspection
because both fields are unions on the reference surface.

Usage: probe-reference-dashboard-layouts.py <token.json> <out.json>
"""

import json
import sys
import urllib.error
import urllib.request

INTROSPECT_QUERY = """
query RootFieldShape {
  PageLayoutWidgetPosition: __type(name: "PageLayoutWidgetPosition") {
    kind
    possibleTypes {
      name
      fields {
        name
        type {
          kind
          name
          ofType {
            kind
            name
          }
        }
      }
    }
  }
  WidgetConfiguration: __type(name: "WidgetConfiguration") {
    kind
    possibleTypes {
      name
    }
  }
  WidgetDto: __type(name: "PageLayoutWidget") {
    fields {
      name
      type {
        kind
        name
        ofType {
          kind
          name
        }
      }
    }
  }
  LayoutDto: __type(name: "PageLayout") {
    fields {
      name
    }
  }
  TabDto: __type(name: "PageLayoutTab") {
    fields {
      name
    }
  }
}
"""

LAYOUT_QUERY = """
query Dashboards {
  getPageLayouts(pageLayoutType: DASHBOARD) {
    id
    name
    type
    applicationId
    universalIdentifier
    isFirstTabPinned
    objectMetadataId
    createdAt
    tabs {
      id
      title
      position
      layoutMode
      icon
      isActive
      universalIdentifier
      widgets {
        id
        title
        type
        position {
%s
        }
        configuration {
          __typename
        }
      }
    }
  }
  findManyApplications {
    id
    name
    universalIdentifier
  }
}
"""


def position_selection(union_type):
    lines = []
    for member in (union_type or {}).get("possibleTypes") or []:
        projected = [
            field["name"]
            for field in member.get("fields") or []
            if leaf_type(field.get("type")) in ("SCALAR", "ENUM")
        ]
        if not projected:
            continue
        lines.append("          ... on %s {" % member["name"])
        for name in projected:
            lines.append("            %s" % name)
        lines.append("          }")
    if not lines:
        lines.append("          __typename")
    return "\n".join(lines)


def leaf_type(field_type):
    node = field_type or {}
    while node.get("kind") in ("NON_NULL", "LIST") and node.get("ofType"):
        node = node["ofType"]
    return node.get("kind")


def target(origin, path):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + path, host
    return origin + path, None


def call(origin, path, token, query, variables=None):
    url, host = target(origin, path)
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    body = {"query": query}
    if variables:
        body["variables"] = variables
    request = urllib.request.Request(
        url, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raise SystemExit(
            "http %s: %s" % (error.code, error.read()[:200].decode("utf8", "replace"))
        )


def root_names(payload):
    return [
        field["name"]
        for field in ((payload.get("data") or {}).get("roots") or {}).get("fields") or []
    ]


ROOTS_QUERY = '{ roots: __type(name: "%s") { fields { name } } }'


def main():
    creds = json.load(open(sys.argv[1]))
    out = sys.argv[2]
    origin, token = creds["origin"], creds["token"]

    shapes = call(origin, "/metadata", token, INTROSPECT_QUERY)
    shape_data = shapes.get("data") or {}
    record_shapes = call(
        origin, "/graphql", token, '{ RecordQueryRoot: __type(name: "Query") { fields { name } } }'
    )
    record_roots = [
        field["name"]
        for field in (record_shapes.get("data") or {}).get("RecordQueryRoot", {}).get("fields", [])
    ]
    dashboard_root = "dashboards" if "dashboards" in record_roots else (
        "findManyDashboards" if "findManyDashboards" in record_roots else ""
    )
    record_fields = []
    if dashboard_root:
        dto_fields = [
            field["name"]
            for field in (
                (call(origin, "/graphql", token, "{ __type(name: \"Dashboard\") { fields { name } } }").get("data") or {})
                .get("__type", {})
                .get("fields", [])
            )
        ]
        nested = ""
        if "pageLayout" in dto_fields:
            nested = "pageLayout {\n        id\n        name\n        type\n      }"
        record_fields.append(
            {
                "root": dashboard_root,
                "query": "query D { %s (first: 10) {\n"
                "  edges {\n    node {\n      id\n      name\n      position\n      pageLayoutId\n"
                "      %s\n    }\n  }\n  totalCount\n} }" % (dashboard_root, nested),
            }
        )
    layout_query = LAYOUT_QUERY % position_selection(
        shape_data.get("PageLayoutWidgetPosition")
    )
    record_mutation = call(origin, "/graphql", token, ROOTS_QUERY % "Mutation")
    metadata_mutation = call(origin, "/metadata", token, ROOTS_QUERY % "Mutation")
    record_mutation_names = root_names(record_mutation)
    metadata_mutation_names = root_names(metadata_mutation)
    result = {
        "unions": shape_data,
        "root_naming": {
            "record_api_mutation_total": len(record_mutation_names),
            "record_api_dashboard_mutations": [
                name for name in record_mutation_names if "ashboard" in name.lower()
            ],
            "record_api_legacy_roots": [
                name
                for name in record_mutation_names
                if name.startswith(("createOne", "updateOne", "destroyOne", "updateMany", "deleteMany"))
            ][:8],
            "metadata_page_layout_mutations": [
                name for name in metadata_mutation_names if "PageLayout" in name
            ],
            "metadata_mutation_total": len(metadata_mutation_names),
        },
        "record_shapes": record_shapes,
        "record_query_roots": {
            "total": len(record_roots),
            "findMany_style": [name for name in record_roots if name.startswith("findMany")][:5],
            "dashboard_roots": [name for name in record_roots if "ashboard" in name.lower()],
        },
        "layouts": call(origin, "/metadata", token, layout_query),
        "records": {
            entry["root"]: call(origin, "/graphql", token, entry["query"])
            for entry in record_fields
        },
    }
    json.dump(result, open(out, "w"), indent=1)

    layout_data = (result["layouts"].get("data") or {}).get("getPageLayouts") or []
    apps = (result["layouts"].get("data") or {}).get("findManyApplications") or []
    edges = []
    for root, payload in (result["records"] or {}).items():
        for node in (payload.get("data") or {}).values():
            if isinstance(node, dict):
                edges.extend(node.get("edges") or [])
    print("layouts=%d apps=%d dashboards=%d" % (len(layout_data), len(apps), len(edges)))
    print("record roots:", json.dumps(result["record_query_roots"]))
    print("root naming:", json.dumps(result["root_naming"], indent=1))
    for app in apps:
        print("  app %r id=%s uid=%s" % (app["name"], app["id"], app.get("universalIdentifier")))
    for layout in layout_data[:10]:
        tabs = [
            (tab["title"], tab["position"], tab["layoutMode"], len(tab.get("widgets") or []))
            for tab in layout["tabs"]
        ]
        print(
            "  layout %r type=%s app=%s pinned=%s object=%s tabs=%s"
            % (
                layout["name"],
                layout["type"],
                layout["applicationId"],
                layout["isFirstTabPinned"],
                layout["objectMetadataId"],
                tabs,
            )
        )
        for tab in layout["tabs"][:3]:
            for widget in (tab.get("widgets") or [])[:3]:
                print("    widget %r type=%s configType=%s position=%s" % (
                    widget["title"], widget["type"], widget.get("configurationType"),
                    json.dumps(widget.get("position"))))
    for edge in edges[:10]:
        print("  dashboard %r pageLayoutId=%s layout=%r" % (
            edge["node"]["name"], edge["node"]["pageLayoutId"],
            (edge["node"].get("pageLayout") or {}).get("name")))
    for key in result:
        if isinstance(result[key], dict) and result[key].get("errors"):
            print("  %s errors: %s" % (key, json.dumps(result[key]["errors"])[:400]))
    widget_fields = [
        field["name"]
        for field in (shape_data.get("WidgetDto") or {}).get("fields") or []
    ]
    print("  widget dto fields:", widget_fields)
    print("  layout dto fields:", [f["name"] for f in (shape_data.get("LayoutDto") or {}).get("fields") or []])
    print("  tab dto fields:", [f["name"] for f in (shape_data.get("TabDto") or {}).get("fields") or []])
    print("wrote", out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
