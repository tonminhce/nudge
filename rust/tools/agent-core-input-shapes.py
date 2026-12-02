import json
import os
import sys
import urllib.request

REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/acs-ref-token.json")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/acs-port-token.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3012")

QUERY = """
query { __schema { inputTypes: types(includeDeprecated: true) {
  name
  kind
  inputFields(includeDeprecated: true) {
    name
    isDeprecated
    deprecationReason
    type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
  }
} } }
"""


def loopback(origin):
    host = origin.split("://", 1)[-1].split("/", 1)[0]
    bare = host.split(":", 1)[0]
    if bare.endswith(".localhost") or bare == "localhost":
        port = host.rsplit(":", 1)[-1] if ":" in host else "3001"
        return "http://127.0.0.1:" + port, host
    return origin, None


def introspect(url, token, host):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    req = urllib.request.Request(
        url, data=json.dumps({"query": QUERY}).encode(), headers=headers, method="POST"
    )
    with urllib.request.urlopen(req, timeout=120) as resp:
        return json.load(resp)


def render(ref):
    if ref is None:
        return "?"
    kind = ref.get("kind")
    name = ref.get("name")
    if kind in ("NON_NULL", "LIST"):
        inner = render(ref.get("ofType"))
        return inner + "!" if kind == "NON_NULL" else "[" + inner + "]"
    return name or "?"


def shapes(payload):
    out = {}
    reasons = {}
    for item in payload["data"]["__schema"]["inputTypes"]:
        if item.get("kind") != "INPUT_OBJECT":
            continue
        fields = {}
        for f in item.get("inputFields") or []:
            rendered = render(f["type"])
            if f.get("isDeprecated"):
                rendered += " @deprecated"
                reasons["{}.{}".format(item["name"], f["name"])] = f.get("deprecationReason")
            fields[f["name"]] = rendered
        out[item["name"]] = fields
    return out, reasons


def token_of(payload):
    return payload.get("token") or payload["accessToken"]


def main():
    ref_token = json.load(open(REF_TOKEN_FILE))
    port_token = json.load(open(PORT_TOKEN_FILE))
    base, host = loopback(ref_token["origin"])
    ref, ref_reasons = shapes(
        introspect(base + "/graphql", token_of(ref_token), host)
    )
    port, port_reasons = shapes(
        introspect(PORT_ORIGIN + "/graphql", token_of(port_token), None)
    )
    shared = sorted(set(ref) & set(port))
    exact = [n for n in shared if ref[n] == port[n]]
    drifted = [n for n in shared if ref[n] != port[n]]
    detail = {}
    for name in drifted:
        missing = sorted(set(ref[name]) - set(port[name]))
        extra = sorted(set(port[name]) - set(ref[name]))
        typed = {
            f: [ref[name][f], port[name][f]]
            for f in set(ref[name]) & set(port[name])
            if ref[name][f] != port[name][f]
        }
        detail[name] = {"missing": missing, "extra": extra, "typed": typed}
    result = {
        "referenceInputObjects": len(ref),
        "portInputObjects": len(port),
        "shared": len(shared),
        "referenceOnly": sorted(set(ref) - set(port)),
        "exact": len(exact),
        "drifted": len(drifted),
        "driftDetail": detail,
        "deprecated": sorted(set(ref_reasons) | set(port_reasons)),
        "deprecationReasonMismatch": {
            key: [ref_reasons.get(key), port_reasons.get(key)]
            for key in sorted(set(ref_reasons) | set(port_reasons))
            if ref_reasons.get(key) != port_reasons.get(key)
        },
    }
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/acs-input-shapes.json"
    fd = os.open(out, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
    print(
        "reference", len(ref), "port", len(port), "shared", len(shared),
        "exact", len(exact), "drifted", len(drifted),
        "referenceOnly", len(result["referenceOnly"]), "->", out,
    )
    for name in list(detail)[:12]:
        print(name, {k: v for k, v in detail[name].items() if v})


if __name__ == "__main__":
    main()
