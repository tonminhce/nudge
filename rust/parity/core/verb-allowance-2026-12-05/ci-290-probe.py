import json
import sys
import urllib.error
import urllib.request

TOKEN = json.load(open("/tmp/ci-ref-token.json"))["token"]
CREDS = json.load(open("/tmp/ref-token-creds.json"))


def loopback(origin):
    rest = origin.split("://", 1)[1]
    host = rest.split("/", 1)[0].split(":", 1)[0]
    port = rest.split(":", 1)[1] if ":" in rest else ""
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
            return err.code, {"raw": raw[:400]}
    except urllib.error.URLError as err:
        return None, {"unreachable": str(err.reason)}


DISCOVER = (
    '{ __type(name:"Query") { fields { name args { name type { kind name ofType { kind name } } } } } }'
)

CASES = [
    ("address-scalar", 'people(filter: {address: "x"}) { totalCount }'),
    ("address-eq", 'people(filter: {address: {eq: "x"}}) { totalCount }'),
    ("address-city-scalar", 'people(filter: {address: {addressCity: "x"}}) { totalCount }'),
    ("fullName-scalar", 'people(filter: {fullName: "x"}) { totalCount }'),
    ("links-scalar", 'people(filter: {links: "x"}) { totalCount }'),
    ("company-scalar", 'people(filter: {company: "x"}) { totalCount }'),
    ("name-scalar", 'people(filter: {name: "x"}) { totalCount }'),
    ("id-scalar", 'people(filter: {id: "x"}) { totalCount }'),
    ("createdAt-scalar", 'people(filter: {createdAt: "x"}) { totalCount }'),
    ("bogus-scalar", 'people(filter: {bogusZz: "x"}) { totalCount }'),
    ("address-nested-scalar", 'people(filter: {address: "x"}, orderBy: [{name: "ASC"}]) { totalCount }'),
    ("and-address-scalar", 'people(filter: {and: [{address: "x"}]}) { totalCount }'),
    ("companies-domain-scalar", 'companies(filter: {domainConfig: "x"}) { totalCount }'),
]


def describe(body):
    errors = body.get("errors")
    if errors:
        return {
            "status": "error",
            "messages": [error.get("message") for error in errors],
            "codes": [(error.get("extensions") or {}).get("code") for error in errors],
            "paths": [error.get("path") for error in errors],
        }
    if body.get("data") is not None:
        return {"status": "ok", "data": body["data"]}
    return {"status": "empty", "body": body}


def main():
    base, host = loopback(CREDS["origin"])
    core = base + "/graphql"

    status, body = call(core, host, DISCOVER, TOKEN)
    roots = {}
    for field in (body.get("data") or {}).get("__type", {}).get("fields", []) or []:
        if field["name"] in ("people", "companies", "notes"):
            roots[field["name"]] = [
                (arg["name"], arg["type"]) for arg in field.get("args", [])
            ]
    print("filter arg types:", json.dumps(roots, indent=1)[:1200])

    out = {"discover": roots, "cases": {}}
    for name, sel in CASES:
        query = "query { %s }" % sel
        st, bd = call(core, host, query, TOKEN)
        out["cases"][name] = {"query": query, "http": st, "result": describe(bd)}
        result = out["cases"][name]["result"]
        label = "; ".join(str(m) for m in result.get("messages", []) or [result.get("status")])
        print("%-24s %s %s" % (name, st, label[:170]))

    with open("/tmp/ci-290-probe.json", "w") as handle:
        json.dump(out, handle, indent=2)
        handle.write("\n")


if __name__ == "__main__":
    sys.exit(main())
