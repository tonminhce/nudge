#!/usr/bin/env python3
"""Compare the request content-type dispatch of two HTTP surfaces.

Each leg is a POST whose request body is accepted, refused, or rewritten by the
body parser before the auth guard runs, so the status, the response content-type
and the framing headers are the contract under test.
"""

import argparse
import http.client
import json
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
BODY_LIMIT = 300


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
    args = parser.parse_args()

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
