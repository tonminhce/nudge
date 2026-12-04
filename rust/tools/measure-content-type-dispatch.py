#!/usr/bin/env python3
"""Compare the request content-type dispatch of two HTTP surfaces.

Each leg is a POST whose request body is accepted, refused, or rewritten by the
body parser before the auth guard runs, so the status, the response content-type
and the framing headers are the contract under test.

With --writer-battery the same two origins are asked a second question: which writer answered. The
documents are the core-plane legs the published ledger battery posts, plus the exits that battery
cannot reach, so the split between the framework writer (charset, declared length) and the raw
transport writer (bare subtype, chunked, no length) is measured leg by leg instead of asserted. The
run is read-only: every document is invalid by construction or reads rows the workspace already owns,
and the `people totalCount` census is taken before and after the series.
"""

import argparse
import http.client
import json
import re
import urllib.parse

LEGS = [
    ("none", '{"query":"{__typename}"}'),
    ("application/json", ""),
    ("application/json", "{"),
    ("text/plain", "query={__typename}"),
    ("application/graphql-response+json", '{"query":"{__typename}"}'),
    ("application/x-www-form-urlencoded", "query={__typename}"),
]
PLANES = ["/graphql", "/metadata"]
READ = ("status", "content-type", "content-length", "transfer-encoding", "etag", "allow")
WRITER_READ = READ + ("cache-control", "vary")
BODY_LIMIT = 300
UUID_RE = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", re.I)
LONG_RE = re.compile(r"[A-Za-z0-9_\-\.]{60,}")

# (name, document, variables, auth) for the core plane. The first entry is the plain success leg, whose
# writer the ledger battery otherwise only reaches through `unknown-field-under-connection-node`.
CORE_DOCS = [
    ("success-data-only", "query{ people(first:2){ totalCount } }", None, "good"),
    ("missing-token", "query{ people(first:1){ totalCount } }", None, "none"),
    ("malformed-bearer", "query{ people(first:1){ totalCount } }", None, "malformed"),
    ("unknown-field", "query{ bogusRootZzz { id } }", None, "good"),
    ("unknown-field-under-connection-node",
     "query{ people(first:1){ edges { node { id bogusZzz } } } }", None, "good"),
    ("unknown-argument", "query{ findManyPeople(bogusZzz: 1){ id } }", None, "good"),
    ("wrong-argument-type", 'query{ findManyPeople(limit: "one"){ id } }', None, "good"),
    ("missing-required-argument", "mutation{ destroyPerson { id } }", None, "good"),
    ("undeclared-variable", "query{ findManyPeople(limit: $undeclaredN){ id } }", None, "good"),
    ("null-in-non-null-variable", "query($n:Int!){ findManyPeople(limit:$n){ id } }",
     {"n": None}, "good"),
    ("literal-in-variable-position", "query($n:Int!){ findManyPeople(limit:1){ id } }", None, "good"),
    ("selection-under-scalar", "query{ findManyPeople(limit:1){ id { bogus } } }", None, "good"),
    ("anonymous-subscription-introspection", "subscription { __schema { queryType { name } } }",
     None, "good"),
    ("typename-alongside-root-field", "query{ __typename people(first:1){ edges{ node{ id } } } }",
     None, "good"),
    ("page-layout-create-bad-payload", "mutation{ createPerson { id } }", None, "good"),
    ("page-layout-destroy-bad-payload", "mutation{ destroyPerson { id } }", None, "good"),
    ("chart-data-missing-input", "query{ barChartData{ data } }", None, "good"),
    ("control-bare-unknown-selection", "query{ bogusZzz }", None, "good"),
    # A refused document that names a root the metadata schema does have: if the reference answers these with
    # the raw writer too, the boundary is the root, not the phase.
    ("existing-root-unknown-argument", "query{ people(first:1, bogusZzz: 1){ totalCount } }", None, "good"),
    ("existing-root-wrong-argument-type", 'query{ people(first:"x"){ totalCount } }', None, "good"),
    ("existing-root-unknown-selection", "query{ people(first:1){ bogusZzz } }", None, "good"),
    ("existing-root-undeclared-variable", "query{ people(first:$undeclaredN){ totalCount } }",
     None, "good"),
    ("existing-root-declared-variable", "query($n:Int){ people(first:$n){ totalCount } }",
     {"n": 1}, "good"),
    # `data:{}` looked invalid by construction but the reference accepts it and persists a row, so this
    # battery wrote one person per run into the reference workspace. An unknown field inside the input
    # object is refused by the field validator without reaching the writer, so the leg still shows the
    # engine's own data-plus-error answer without mutating either side.
    ("existing-root-unwritable-payload",
     "mutation{ createPerson(data:{ bogusZzz: \"x\" }){ id } }", None, "good"),
    ("existing-root-record-not-found", "mutation{ updateOnePerson(data:{}, filter:{id: \"%s\"}){ id } }"
     % ("00000000-0000-0000-0000-000000000000"), None, "good"),
    ("introspection-schema", "query{ __schema { queryType { name } } }", None, "good"),
    ("introspection-type", "query{ __type(name:\"Person\"){ name } }", None, "good"),
]
CENSUS_DOC = "query{ people(first:5){ totalCount } }"

# (name, method, content-type, raw body, uri suffix, auth) for the exits the ledger battery does not post.
CORE_TRANSPORT = [
    ("put-method", "PUT", "application/json", '{"query":"query{ people(first:1){ totalCount } }"}',
     "", "good"),
    ("form-body-unknown-param", "POST", "application/x-www-form-urlencoded", "foo=1", "", "good"),
    ("form-body-document", "POST", "application/x-www-form-urlencoded", "query=%7B__typename%7D",
     "", "good"),
    ("query-less-get", "GET", "none", "", "", "good"),
    ("get-with-document", "GET", "none", "", "?query=%7B__typename%7D", "good"),
    ("bad-json-body", "POST", "application/json", '{"query": 5', "", "good"),
    ("empty-json-body", "POST", "application/json", "{}", "", "good"),
    ("text-plain-body", "POST", "text/plain", "hi", "", "good"),
    ("multi-operation-no-name", "POST", "application/json",
     '{"query":"query A{ __typename } query B{ __typename }"}', "", "good"),
    # The isolating pair: the same executed document through a JSON body and through a search string, and
    # an execution-phase refusal on each, so the writer can be attributed to the phase or to the encoding.
    ("post-json-typename", "POST", "application/json", '{"query":"query{ __typename }"}', "", "good"),
    ("post-json-missing-argument", "POST", "application/json",
     '{"query":"mutation{ destroyPerson { id } }"}', "", "good"),
    ("post-json-unknown-field", "POST", "application/json",
     '{"query":"query{ bogusRootZzz { id } }"}', "", "good"),
    ("get-typename", "GET", "none", "", "?query=query%7B+__typename+%7D", "good"),
    ("get-missing-argument", "GET", "none", "",
     "?query=mutation%7B+destroyPerson+%7B+id+%7D+%7D", "good"),
    ("get-unknown-field", "GET", "none", "", "?query=query%7B+bogusRootZzz+%7B+id+%7D+%7D", "good"),
    ("form-missing-argument", "POST", "application/x-www-form-urlencoded",
     "query=mutation%7B+destroyPerson+%7B+id+%7D+%7D", "", "good"),
    ("graphql-media-typename", "POST", "application/graphql", "query{ __typename }", "", "good"),
    ("graphql-media-missing-argument", "POST", "application/graphql",
     "mutation{ destroyPerson { id } }", "", "good"),
    # A served root reached without a JSON body: if the reference still answers this bare, the writer is
    # the root alone; if it answers with the charset, the request encoding is part of the rule.
    ("get-people-success", "GET", "none", "",
     "?query=query%7B+people(first%3A1)%7B+totalCount+%7D%7D", "good"),
    ("form-people-success", "POST", "application/x-www-form-urlencoded",
     "query=query%7B+people(first%3A1)%7B+totalCount+%7D%7D", "", "good"),
    ("graphql-media-people", "POST", "application/graphql",
     "query{ people(first:1){ totalCount } }", "", "good"),
]


def scrub(text):
    text = UUID_RE.sub("<uuid>", text or "")
    return LONG_RE.sub("<long>", text)[:300]


def split_origin(origin):
    parsed = urllib.parse.urlsplit(origin if "//" in origin else "//" + origin)
    return parsed.hostname, parsed.port or (443 if parsed.scheme == "https" else 80)


def leg(origin, plane, content_type, body):
    host, port = split_origin(origin)
    headers = {"accept": "*/*"}
    if content_type != "none":
        headers["content-type"] = content_type
    connection = http.client.HTTPConnection(host, port, timeout=15)
    connection.request("POST", plane, body=body.encode(), headers=headers)
    response = connection.getresponse()
    payload = response.read().decode("utf-8", "replace")
    given = {k.lower(): v for k, v in response.getheaders()}
    connection.close()
    return {
        "plane": plane,
        "request_content_type": content_type,
        "request_body": body,
        "status": response.status,
        "headers": {name: given.get(name) for name in READ},
        "header_order": [k.lower() for k, _ in response.getheaders()],
        "body_bytes": len(payload.encode()),
        "response": payload[:BODY_LIMIT],
    }


def writer_shape(origin, plane, name, host=None, token=None, doc=None, variables=None, auth="good",
                 method="POST", content_type="application/json", body=None, suffix=""):
    host_name, port = split_origin(origin)
    headers = {"accept": "*/*"}
    if content_type and content_type != "none":
        headers["content-type"] = content_type
    if host:
        headers["host"] = host
    if auth == "good" and token:
        headers["authorization"] = "Bearer " + token
        headers["cookie"] = "token=%s" % token
    elif auth == "malformed":
        headers["authorization"] = "Bearer not-a-jwt"
    payload = body
    if payload is None and doc is not None:
        request = {"query": doc}
        if variables is not None:
            request["variables"] = variables
        payload = json.dumps(request)
    connection = http.client.HTTPConnection(host_name, port, timeout=45)
    connection.request(method, plane + suffix, body=payload.encode() if payload else None, headers=headers)
    response = connection.getresponse()
    text = response.read().decode("utf-8", "replace")
    given = {k.lower(): v for k, v in response.getheaders()}
    connection.close()
    try:
        parsed = json.loads(text)
    except ValueError:
        parsed = None
    data = parsed.get("data") if isinstance(parsed, dict) else None
    errors = parsed.get("errors") if isinstance(parsed, dict) else None
    return {
        "leg": name,
        "method": method,
        "status": response.status,
        "headers": {header: given.get(header) for header in WRITER_READ},
        "hasData": isinstance(parsed, dict) and "data" in parsed,
        "dataKeys": sorted(data) if isinstance(data, dict) else None,
        "dataNulls": {key: value is None for key, value in data.items()} if isinstance(data, dict) else None,
        "errorCount": len(errors) if isinstance(errors, list) else 0,
        "errorCodes": [[entry.get("extensions", {}).get("code"), entry.get("extensions", {}).get("subCode"),
                        scrub(entry.get("message"))] for entry in (errors or [])][:3],
        "bodyScrub": scrub(json.dumps(parsed, sort_keys=True)) if parsed is not None else scrub(text),
    }


WRITER_DIMS = [
    ("status", lambda leg: leg["status"]),
    ("ct", lambda leg: leg["headers"]["content-type"]),
    ("te", lambda leg: leg["headers"]["transfer-encoding"]),
    ("cl", lambda leg: leg["headers"]["content-length"]),
    ("etag", lambda leg: leg["headers"]["etag"] is not None),
    ("data", lambda leg: leg["hasData"]),
    ("keys", lambda leg: leg["dataKeys"]),
    ("body", lambda leg: leg["bodyScrub"]),
]


def compare_writer(reference, port):
    return [tag for tag, read in WRITER_DIMS if read(reference) != read(port)]


def run_writer_battery(args, plane="/graphql"):
    ref = json.load(open(args.ref_token_file))
    ref_token = ref["token"]
    port_token = json.load(open(args.port_token_file))["token"]
    ref_host = args.ref_host or urllib.parse.urlsplit(ref.get("origin") or "").netloc or None
    sides = (("reference", args.reference, ref_token, ref_host),
             ("port", args.port, port_token, None))
    shapes = {}
    census = {}
    for label, origin, token, host in sides:
        census[label] = {"before": writer_shape(origin, plane, "census-before", host, token, CENSUS_DOC)}
        rows = {}
        for name, doc, variables, auth in CORE_DOCS:
            rows[name] = writer_shape(origin, plane, name, host, token, doc, variables, auth)
        for name, method, content_type, body, suffix, auth in CORE_TRANSPORT:
            rows[name] = writer_shape(origin, plane, name, host, token, None, None, auth,
                                      method, content_type, body, suffix)
        census[label]["after"] = writer_shape(origin, plane, "census-after", host, token, CENSUS_DOC)
        shapes[label] = rows
    leg_rows = {}
    report = {"census": {label: {phase: {key: value for key, value in entry.items() if key != "method"}
                                 for phase, entry in phases.items()}
                        for label, phases in census.items()}}
    print("--- census (read-only proof) ---")
    for label in ("reference", "port"):
        before, after = census[label]["before"], census[label]["after"]
        print("census %-9s before=%s after=%s unchanged=%s ct=%s te=%s" % (
            label, before["bodyScrub"], after["bodyScrub"],
            before["bodyScrub"] == after["bodyScrub"], before["headers"]["content-type"],
            before["headers"]["transfer-encoding"]))
    read_only = all(census[label]["before"]["bodyScrub"] == census[label]["after"]["bodyScrub"]
                    for label in ("reference", "port"))
    print("census_brackets_battery=1 read_only=%s" % read_only)
    diverging = 0
    print("--- core-plane writer legs ---")
    for name in [entry[0] for entry in CORE_DOCS] + [entry[0] for entry in CORE_TRANSPORT]:
        reference, port = shapes["reference"][name], shapes["port"][name]
        diffs = compare_writer(reference, port)
        diverging += bool(diffs)
        leg_rows[name] = {"reference": reference, "port": port, "differs": diffs}
        print("%-36s st ref=%-4s port=%-4s ct ref=%-32s port=%-32s te ref=%-8s port=%-8s "
              "cl ref=%-5s port=%-5s etag ref=%-5s port=%-5s data ref=%-5s port=%-5s %s%s" % (
                  name, reference["status"], port["status"], reference["headers"]["content-type"],
                  port["headers"]["content-type"], reference["headers"]["transfer-encoding"],
                  port["headers"]["transfer-encoding"], reference["headers"]["content-length"],
                  port["headers"]["content-length"], reference["headers"]["etag"] is not None,
                  port["headers"]["etag"] is not None, reference["hasData"], port["hasData"],
                  "AGREE" if not diffs else "DIFFER", "" if not diffs else " " + ",".join(diffs)))
    totals = {"legs": len(shapes["reference"]), "diverging": diverging,
              "matching": len(shapes["reference"]) - diverging}
    for tag, read in WRITER_DIMS[1:]:
        totals["agree_" + tag] = sum(1 for name in shapes["reference"]
                                     if read(shapes["reference"][name]) == read(shapes["port"][name]))
    print("writer_legs=%(legs)d matching=%(matching)d diverging=%(diverging)d "
          "agree_ct=%(agree_ct)d agree_te=%(agree_te)d agree_cl=%(agree_cl)d agree_etag=%(agree_etag)d "
          "agree_data=%(agree_data)d agree_keys=%(agree_keys)d agree_body=%(agree_body)d" % totals)
    report["totals"] = totals
    report["legs"] = leg_rows
    if args.json_out:
        with open(args.json_out, "w") as handle:
            json.dump({"instrument": "rust/tools/measure-content-type-dispatch.py",
                       "mode": "writer-battery", "reference": args.reference, "port": args.port,
                       "readOnly": read_only, "census": report["census"], "legs": leg_rows,
                       "totals": totals}, handle, indent=1, sort_keys=True)
            handle.write("\n")
        print("WROTE=%s" % args.json_out)
    return totals


def compare(reference, port):
    diffs = []
    for name in READ:
        if reference["headers"][name] != port["headers"][name]:
            diffs.append(f"{name}\t{reference['headers'][name]}\t{port['headers'][name]}")
    if reference["status"] != port["status"]:
        diffs.append(f"status\t{reference['status']}\t{port['status']}")
    if reference["response"] != port["response"]:
        diffs.append(f"body\t{reference['response'][:120]}\t{port['response'][:120]}")
    return diffs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="http://127.0.0.1:3001")
    parser.add_argument("--port", default="http://127.0.0.1:3000")
    parser.add_argument("--json", dest="json_out")
    parser.add_argument("--plan", default="both", choices=["both", "graphql", "metadata"])
    parser.add_argument("--writer-battery", action="store_true",
                        help="answer the writer question on one plane instead of the request-dispatch legs")
    parser.add_argument("--writer-plane", default="/graphql")
    parser.add_argument("--ref-token-file", default="/tmp/nudge-ref-token.json")
    parser.add_argument("--port-token-file", default="/tmp/nudge-token-mine.json")
    parser.add_argument("--ref-host", default=None)
    args = parser.parse_args()

    if args.writer_battery:
        run_writer_battery(args, args.writer_plane)
        return

    planes = PLANES if args.plan == "both" else [f"/{args.plan}"]
    rows = []
    errors = []
    for plane in planes:
        for content_type, body in LEGS:
            try:
                reference = leg(args.reference, plane, content_type, body)
                port = leg(args.port, plane, content_type, body)
            except Exception as failure:
                errors.append(f"{plane} {content_type}: {type(failure).__name__}: {failure}")
                continue
            rows.append({
                "leg": f"POST {plane} ct={content_type}",
                "reference": reference,
                "port": port,
                "diffs": compare(reference, port),
            })

    diverging = sum(1 for row in rows if row["diffs"])
    print(f"legs: {len(rows)}  matching: {len(rows) - diverging}  diverging: {diverging}")
    for row in rows:
        print(f"\n{row['leg']}")
        for entry in row["diffs"]:
            field, ref, mine = entry.split("\t")
            print(f"  {field}: reference={ref!r} port={mine!r}")
    if errors:
        print("\nerrors:")
        for entry in errors:
            print("  " + entry)

    if args.json_out:
        with open(args.json_out, "w") as handle:
            json.dump({
                "instrument": "rust/tools/measure-content-type-dispatch.py",
                "reference": args.reference,
                "port": args.port,
                "legs": rows,
                "summary": {"total": len(rows), "matching": len(rows) - diverging,
                            "diverging": diverging},
                "errors": errors,
            }, handle, indent=1, sort_keys=True)
            handle.write("\n")


if __name__ == "__main__":
    main()
