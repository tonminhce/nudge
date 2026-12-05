import json
import sys
import time
import urllib.error
import urllib.request

TOKEN = json.load(open("/tmp/ci-ref-token.json"))["token"]
CREDS = json.load(open("/tmp/ref-token-creds.json"))


def loopback(origin):
    rest = origin.split("://", 1)[1]
    host = rest.split("/", 1)[0].split(":", 1)[0]
    return origin.replace(host, "127.0.0.1"), host


def send(target, host, method, body, token):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        target, data=body.encode() if body else b"", headers=headers, method=method
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read()
            return {"status": resp.status, "bytes": len(raw),
                    "contentType": resp.headers.get("content-type"),
                    "allow": resp.headers.get("allow"),
                    "body": raw.decode("utf-8", "replace")[:240]}
    except urllib.error.HTTPError as err:
        raw = err.read()
        return {"status": err.code, "bytes": len(raw),
                "contentType": err.headers.get("content-type"),
                "allow": err.headers.get("allow"),
                "body": raw.decode("utf-8", "replace")[:240]}
    except urllib.error.URLError as err:
        return {"unreachable": str(err.reason)}


CASES = [
    ("core-PUT-syntax-error", "PUT", '{"query":"{"}', True),
    ("core-PUT-variables-shape", "PUT", '{"query":"query{ people { totalCount } }","variables":5}', True),
    ("core-PUT-subscription", "PUT", '{"query":"subscription{ __typename }"}', True),
    ("core-PUT-typename-anon", "PUT", '{"query":"query{ __typename }"}', False),
    ("core-PUT-unknown-root-anon", "PUT", '{"query":"query{ bogusZz { id } }"}', False),
    ("core-PUT-empty-json-anon", "PUT", "{}", False),
    ("core-PUT-media-type", "PUT", '{"query":"query{ people { totalCount } }"}', True),
    ("core-PATCH-record", "PATCH", '{"query":"query{ people { totalCount } }"}', True),
    ("core-PUT-mutation-shape", "PUT", '{"query":"mutation{ updateOnePerson(data:{}){ id } }"}', True),
]


def main():
    base, host = loopback(CREDS["origin"])
    out = {"capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "legs": {}}
    for name, method, body, signed in CASES:
        headers_extra = name.endswith("media-type")
        token = TOKEN if signed else None
        first = send(base + "/graphql", host, method, body, token)
        if headers_extra:
            first = send_media(base + "/graphql", host, method, body, token)
        out["legs"][name] = {"method": method, "body": body, "signed": signed, "result": first}
        print("%-26s %s ct=%s allow=%s %s" % (
            name, first.get("status"), (first.get("contentType") or "-")[:32],
            first.get("allow"), (first.get("body") or "").replace("\n", " ")[:110]))
    with open("/tmp/ci-verb-order.json", "w") as handle:
        json.dump(out, handle, indent=2)
        handle.write("\n")


def send_media(target, host, method, body, token):
    headers = {"Content-Type": "text/plain"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(target, data=body.encode(), headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read()
            return {"status": resp.status, "bytes": len(raw),
                    "contentType": resp.headers.get("content-type"),
                    "allow": resp.headers.get("allow"),
                    "body": raw.decode("utf-8", "replace")[:240]}
    except urllib.error.HTTPError as err:
        raw = err.read()
        return {"status": err.code, "bytes": len(raw),
                "contentType": err.headers.get("content-type"),
                "allow": err.headers.get("allow"),
                "body": raw.decode("utf-8", "replace")[:240]}


if __name__ == "__main__":
    sys.exit(main())
