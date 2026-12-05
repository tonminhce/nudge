import json
import sys
import urllib.error
import urllib.request

TOKEN = json.load(open("/tmp/ci-ref-token.json"))["token"]
CREDS = json.load(open("/tmp/ref-token-creds.json"))


def loopback(origin):
    rest = origin.split("://", 1)[1]
    host = rest.split("/", 1)[0].split(":", 1)[0]
    return origin.replace(host, "127.0.0.1"), host


def call(target, host, query, token):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        target,
        data=json.dumps({"query": query, "variables": {}}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.load(resp)
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"raw": raw[:300]}
    except urllib.error.URLError as err:
        return None, {"unreachable": str(err.reason)}


CASES = [
    ("core-first-float", "/graphql", "query { people(first: 1.5) { totalCount } }"),
    ("core-first-float-225", "/graphql", "query { people(first: 2.25) { totalCount } }"),
    ("core-first-string", "/graphql", 'query { people(first: "60") { totalCount } }'),
    ("core-first-bool", "/graphql", "query { people(first: true) { totalCount } }"),
    ("core-first-neg", "/graphql", "query { people(first: -1) { totalCount } }"),
    ("core-first-float-10", "/graphql", "query { people(first: 1.0) { totalCount } }"),
    ("core-first-array", "/graphql", "query { people(first: [1]) { totalCount } }"),
    ("core-limit-float", "/graphql", 'query { people(first: 1) { edges { node { id } } } }'),
    ("meta-first-float", "/metadata", "query { people(first: 1.5) { totalCount } }"),
    ("meta-schema-float", "/metadata", "query { objects(paging: {first: 1.5}) { totalCount } }"),
]


def describe(status, body):
    errors = body.get("errors") if isinstance(body, dict) else None
    if errors:
        return {
            "http": status,
            "status": "error",
            "messages": [error.get("message") for error in errors],
            "codes": [(error.get("extensions") or {}).get("code") for error in errors],
            "locations": [error.get("locations") for error in errors],
        }
    if isinstance(body, dict) and body.get("data") is not None:
        return {"http": status, "status": "ok", "data": body["data"]}
    return {"http": status, "status": "empty", "body": body}


def main():
    base, host = loopback(CREDS["origin"])
    out = {}
    for name, path, query in CASES:
        status, body = call(base + path, host, query, TOKEN)
        out[name] = {"query": query, "result": describe(status, body)}
        result = out[name]["result"]
        label = "; ".join(str(m) for m in result.get("messages", []) or [result.get("status")])
        print("%-22s %s %s %s" % (name, result.get("codes"), status, label[:120]))
    with open("/tmp/ci-288-probe.json", "w") as handle:
        json.dump(out, handle, indent=2)
        handle.write("\n")


if __name__ == "__main__":
    sys.exit(main())
