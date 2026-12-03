#!/usr/bin/env python3
"""Two-sided read-only probe of the WidgetConfiguration union contract.

Sends the same documents to the live reference and to the port and records,
per document, the validation messages and the answered configuration shape.
Queries only: the reference leg never issues a mutation. The layout is
resolved from each side's own data and overridden by --ref-layout /
--port-layout so both legs answer with widgets.

Usage:
  probe-union-configuration.py --ref-origin URL --ref-token FILE \
      --port-origin URL --port-token FILE --out FILE \
      [--ref-layout ID] [--port-layout ID]
"""

import json
import sys
import urllib.error
import urllib.request

TABS = 'query { getPageLayoutTabs(pageLayoutId: "%s") { id widgets { id title type configuration { %s } } } }'
LAYOUTS = "query { getPageLayouts { id name type } }"

# The reference page-layout widget fragment inlined per member: the union is
# resolved from configurationType, so a widget answers only its own member.
MEMBER_FRAGMENTS = {
    "member-fragment-bar": (
        "... on BarChartConfiguration { configurationType layout aggregateFieldMetadataId "
        "primaryAxisGroupByFieldMetadataId color }"
    ),
    "member-fragment-line": (
        "... on LineChartConfiguration { configurationType isStacked isCumulative "
        "aggregateFieldMetadataId color }"
    ),
    "member-fragment-pie": (
        "... on PieChartConfiguration { configurationType groupByFieldMetadataId "
        "showCenterMetric displayLegend }"
    ),
    "member-fragment-aggregate": (
        "... on AggregateChartConfiguration { configurationType label prefix suffix "
        "aggregateFieldMetadataId }"
    ),
    "member-fragment-record-table": (
        "... on RecordTableConfiguration { configurationType viewId recordLimit isUIEditable }"
    ),
    "member-fragment-iframe": "... on IframeConfiguration { configurationType url }",
    "member-fragment-rich-text": (
        "... on StandaloneRichTextConfiguration { configurationType body { tiptap } }"
    ),
    "member-fragment-front-component": (
        "... on FrontComponentConfiguration { configurationType frontComponentId }"
    ),
    "member-fragment-fields": (
        "... on FieldsConfiguration { configurationType viewId newFieldDefaultVisibility "
        "shouldAllowUserToSeeHiddenFields }"
    ),
    "member-fragment-form-field": (
        "... on FormFieldConfiguration { configurationType fieldMetadataId }"
    ),
}

DOCUMENTS = {
    "bare-leaf": None,  # configuration with no selection at all
    "plain-subfield": "configurationType",
    "plain-url": "url",
    "typename-only": "__typename",
    "union-self-fragment": "... on WidgetConfiguration { configurationType }",
    "mixed-members-shape": (
        "__typename ... on FieldsConfiguration { viewId newFieldDefaultVisibility "
        "shouldAllowUserToSeeHiddenFields } ... on FormFieldConfiguration { fieldMetadataId }"
    ),
    "mixed-members-no-typename": (
        "... on FieldsConfiguration { viewId } ... on BarChartConfiguration { layout }"
    ),
    "member-bad-field": "... on BarChartConfiguration { bar }",
    "unknown-type": "... on NopeConfiguration { bar }",
    "foreign-object-spread": "... on PageLayoutWidget { id }",
    "named-fragment": "...Cfg",
}

ALL_MEMBERS = (
    "__typename "
    + " ".join(MEMBER_FRAGMENTS.values())
    + " ... on CalendarConfiguration { configurationType }"
    + " ... on EmailsConfiguration { configurationType }"
    + " ... on EmailThreadConfiguration { configurationType }"
    + " ... on CallRecordingSummaryConfiguration { configurationType }"
    + " ... on CallRecordingTranscriptConfiguration { configurationType }"
    + " ... on ChatThreadsConfiguration { configurationType }"
    + " ... on ChatConfiguration { configurationType }"
    + " ... on MessageCampaignBodyConfiguration { configurationType }"
    + " ... on MessageCampaignDetailsConfiguration { configurationType }"
    + " ... on FieldConfiguration { configurationType fieldMetadataId }"
    + " ... on FieldRichTextConfiguration { configurationType }"
    + " ... on FilesConfiguration { configurationType }"
    + " ... on NotesConfiguration { configurationType }"
    + " ... on TasksConfiguration { configurationType }"
    + " ... on TimelineConfiguration { configurationType }"
    + " ... on ViewConfiguration { configurationType }"
    + " ... on WorkflowConfiguration { configurationType }"
    + " ... on WorkflowRunConfiguration { configurationType }"
    + " ... on WorkflowVersionConfiguration { configurationType }"
)


def host_of(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata", host
    return origin.rstrip("/") + "/metadata", None


def caller(origin, token_file):
    base, host = host_of(origin)
    token = json.load(open(token_file))["token"]
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host

    def call(query):
        request = urllib.request.Request(
            base,
            data=json.dumps({"query": query}).encode(),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            return {"httpStatus": error.code, "body": error.read().decode()[:800]}

    return call


def pick_layout(call):
    layouts = ((call(LAYOUTS).get("data") or {}).get("getPageLayouts")) or []
    for row in layouts:
        if row.get("type") in ("RECORD_PAGE", "DASHBOARD"):
            return row.get("id", "")
    return (layouts or [{}])[0].get("id", "")


def probe(call, layout_id):
    def named_fragment(document):
        return document + " fragment Cfg on BarChartConfiguration { configurationType layout }"

    out = {}

    def record(name, selection):
        if name == "bare-leaf":
            query = (
                'query { getPageLayoutTabs(pageLayoutId: "%s") { widgets { id type '
                "configuration } } }" % layout_id
            )
        elif name == "named-fragment":
            query = named_fragment(TABS % (layout_id, selection))
        else:
            query = TABS % (layout_id, selection)
        answer = call(query)
        tabs = ((answer.get("data") or {}).get("getPageLayoutTabs")) or []
        shapes = []
        for tab in tabs:
            for widget in tab.get("widgets") or []:
                shapes.append(
                    {"widgetType": widget.get("type"), "configuration": widget.get("configuration")}
                )
        out[name] = {
            "query": query,
            "messages": [error.get("message") for error in (answer.get("errors") or [])],
            "errorCodes": sorted(
                {
                    error.get("extensions", {}).get("code")
                    for error in (answer.get("errors") or [])
                }
            ),
            "shapes": shapes,
        }

    for name, selection in DOCUMENTS.items():
        record(name, selection if selection is not None else "")
    for name, selection in MEMBER_FRAGMENTS.items():
        record(name, selection)
    record("all-members-typename", ALL_MEMBERS)
    return out


def main():
    args = dict(zip(sys.argv[1::2], sys.argv[2::2]))
    ref_call = caller(args["--ref-origin"], args["--ref-token"])
    port_call = caller(args["--port-origin"], args["--port-token"])
    ref_layout = args.get("--ref-layout") or pick_layout(ref_call)
    port_layout = args.get("--port-layout") or pick_layout(port_call)

    reference = probe(ref_call, ref_layout)
    port = probe(port_call, port_layout)
    documents = sorted(set(reference) | set(port))
    mismatches = [name for name in documents if reference.get(name, {}).get("messages") != port.get(name, {}).get("messages")]
    shape_mismatches = [
        name
        for name in documents
        if reference.get(name, {}).get("shapes") != port.get(name, {}).get("shapes")
    ]

    capture = {
        "tool": "rust/tools/probe-union-configuration.py",
        "capturedAt": "2026-12-03",
        "reference": {
            "origin": args["--ref-origin"],
            "pageLayoutId": ref_layout,
            "documents": reference,
        },
        "port": {
            "origin": args["--port-origin"],
            "pageLayoutId": port_layout,
            "documents": port,
        },
        "verdict": {
            "documents": len(documents),
            "messageMismatches": mismatches,
            "shapeMismatches": shape_mismatches,
        },
    }
    with open(args["--out"], "w") as handle:
        json.dump(capture, handle, indent=1, sort_keys=True)
    print(
        "wrote",
        args["--out"],
        "documents",
        len(documents),
        "message mismatches",
        mismatches,
        "shape mismatches",
        shape_mismatches,
    )


if __name__ == "__main__":
    main()
