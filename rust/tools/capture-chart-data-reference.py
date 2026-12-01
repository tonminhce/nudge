#!/usr/bin/env python3
"""Read-only capture of the reference chart-data GraphQL contract.

Introspects the three chart-data operations (input + output types and the
enums they use), resolves real people metadata ids, then issues authenticated
barChartData / pieChartData / lineChartData queries and argument-validation
probes. Tokens are read from the creds file and never printed.

Usage: capture-chart-data-reference.py <token.json> <out.json>
"""

import json
import sys
import urllib.error
import urllib.request


def target(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host
    return origin, None


def call(base, host, path, token, query, variables=None):
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host
    body = {"query": query}
    if variables:
        body["variables"] = variables
    request = urllib.request.Request(
        base + path,
        data=json.dumps(body).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        return {
            "httpStatus": error.code,
            "body": json.loads(error.read().decode("utf8", "replace"))
            if "json" in error.headers.get("content-type", "")
            else error.read()[:400].decode("utf8", "replace"),
        }


TYPE = '{ T: __type(name: "%s") { name kind inputFields { name type { name kind ofType { name kind ofType { name kind } } } } fields { name type { name kind ofType { name kind ofType { name kind } } } } enumValues { name } } }'


def shape(base, host, token, name):
    return call(base, host, "/metadata", token, TYPE % name)["data"]["T"]


def main():
    creds = json.load(open(sys.argv[1]))
    out = sys.argv[2]
    origin = creds["origin"]
    token = creds["accessToken"]
    base, host = target(origin)

    result = {"capturedAtUtc": __import__("datetime").datetime.utcnow().isoformat() + "Z"}

    for name in (
        "BarChartDataInput",
        "PieChartDataInput",
        "LineChartDataInput",
        "BarChartData",
        "BarChartSeries",
        "PieChartData",
        "PieChartDataItem",
        "LineChartData",
        "LineChartSeries",
        "LineChartDataPoint",
        "AggregateOperations",
        "GraphOrderBy",
        "BarChartLayout",
        "BarChartGroupMode",
        "ObjectRecordGroupByDateGranularity",
        "WidgetConfigurationType",
    ):
        result.setdefault("types", {})[name] = shape(base, host, token, name)

    objects = call(
        base, host, "/metadata", token,
        "{ objects(filter: {}, paging: {first: 300}) { edges { node { id nameSingular } } } }",
    )
    nodes = (objects.get("data") or {}).get("objects", {}).get("edges", [])
    by_singular = {n["node"]["nameSingular"]: n["node"]["id"] for n in nodes}
    person_id = by_singular.get("person")
    result["personObjectId"] = person_id

    fields = call(
        base, host, "/metadata", token,
        "{ fields(filter: {objectMetadataId: {eq: \"%s\"}}, paging: {first: 300}) { edges { node { id name type label } } } }" % person_id,
    ) if person_id else {}
    field_nodes = (fields.get("data") or {}).get("fields", {}).get("edges", [])
    result["personFields"] = [f["node"] for f in field_nodes]
    fbyname = {f["node"]["name"]: f["node"] for f in field_nodes}
    created = fbyname.get("createdAt", {}).get("id")
    job = fbyname.get("jobTitle", {}).get("id")
    name_f = fbyname.get("name", {}).get("id")
    result["aggregateIdCandidates"] = {n: f.get("id") for n, f in fbyname.items()}

    def chart(op, dto, config):
        query = "query C($input: %s!) { %s(input: $input) { %s } }" % (dto, op, FIELDS[op])
        return call(base, host, "/metadata", token, query, {"input": {"objectMetadataId": person_id, "configuration": config}})

    FIELDS = {
        "barChartData": "data indexBy keys series { key label } xAxisLabel yAxisLabel showLegend showDataLabels layout groupMode hasTooManyGroups formattedToRawLookup",
        "pieChartData": "data { key value } showLegend showDataLabels showCenterMetric hasTooManyGroups formattedToRawLookup",
        "lineChartData": "series { key label data { x y } } xAxisLabel yAxisLabel showLegend showDataLabels hasTooManyGroups formattedToRawLookup",
    }

    pie_by_job = {
        "configurationType": "PIE_CHART",
        "aggregateFieldMetadataId": name_f,
        "aggregateOperation": "COUNT",
        "groupByFieldMetadataId": job,
    }
    bar_by_job = {
        "configurationType": "BAR_CHART",
        "aggregateFieldMetadataId": name_f,
        "aggregateOperation": "COUNT",
        "primaryAxisGroupByFieldMetadataId": job,
        "layout": "VERTICAL",
    }
    line_by_date = {
        "configurationType": "LINE_CHART",
        "aggregateFieldMetadataId": name_f,
        "aggregateOperation": "COUNT",
        "primaryAxisGroupByFieldMetadataId": created,
        "primaryAxisDateGranularity": "MONTH",
    }
    result["real"] = {
        "pie_by_job": chart("pieChartData", "PieChartDataInput", pie_by_job),
        "bar_by_job": chart("barChartData", "BarChartDataInput", bar_by_job),
        "line_by_date": chart("lineChartData", "LineChartDataInput", line_by_date),
    }

    bad_uuid = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": "not-a-uuid", "configuration": pie_by_job}},
    )
    missing_config = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id}},
    )
    unknown_object = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": "00000000-0000-0000-0000-000000000000", "configuration": pie_by_job}},
    )
    wrong_type = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id, "configuration": dict(pie_by_job, configurationType="BAR_CHART")}},
    )
    missing_field_id = "3f2a1b0c-4d5e-4f60-8a9b-0c1d2e3f4050"
    field_not_found = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id, "configuration": dict(pie_by_job, groupByFieldMetadataId=missing_field_id)}},
    )
    null_field_ids = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id, "configuration": {"configurationType": "PIE_CHART", "aggregateOperation": "COUNT"}}},
    )
    bad_enum = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id, "configuration": dict(pie_by_job, aggregateOperation="BOGUS")}},
    )
    config_string = call(
        base, host, "/metadata", token,
        "query C($input: PieChartDataInput!) { pieChartData(input: $input) { data { key value } } }",
        {"input": {"objectMetadataId": person_id, "configuration": "x"}},
    )
    result["errors"] = {
        "bad_uuid": bad_uuid,
        "missing_config": missing_config,
        "unknown_object": unknown_object,
        "wrong_config_type": wrong_type,
        "field_metadata_not_found": field_not_found,
        "null_field_ids": null_field_ids,
        "bad_aggregate_enum": bad_enum,
        "configuration_not_object": config_string,
    }

    json.dump(result, open(out, "w"), indent=1)
    print("personObjectId", person_id)
    print("types:", list(result["types"].keys()))
    for k, v in result["real"].items():
        print("REAL", k, "keys", list((v.get("data") or {}).get(k, {}).keys()) if v.get("data") else v.get("errors"))
    for k, v in result["errors"].items():
        errs = v.get("errors") or (v.get("body") or {}).get("errors") if isinstance(v.get("body"), dict) else v.get("errors")
        print("ERR", k, json.dumps((errs or [])[:1])[:220])
    return 0


if __name__ == "__main__":
    sys.exit(main())
