import json
import sys
import time
import urllib.error
import urllib.request

TOKEN = json.load(open("/tmp/ci-ref-token.json"))["token"]
CREDS = json.load(open("/tmp/ref-token-creds.json"))
RECORD = '{"query":"query{ people { totalCount } }"}'
TYPENAME = '{"query":"query{ __typename }"}'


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
        target,
        data=body.encode() if body is not None else b"",
        headers=headers,
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read()
            return {
                "status": resp.status,
                "bytes": len(raw),
                "contentType": resp.headers.get("content-type"),
                "allow": resp.headers.get("allow"),
                "body": raw.decode("utf-8", "replace")[:260],
            }
    except urllib.error.HTTPError as err:
        raw = err.read()
        return {
            "status": err.code,
            "bytes": len(raw),
            "contentType": err.headers.get("content-type"),
            "allow": err.headers.get("allow"),
            "body": raw.decode("utf-8", "replace")[:260],
        }
    except urllib.error.URLError as err:
        return {"unreachable": str(err.reason)}


CASES = [
    ("core-PUT-empty-json", "PUT", "/graphql", "{}", True),
    ("core-PUT-no-body", "PUT", "/graphql", "", True),
    ("core-PUT-bad-json", "PUT", "/graphql", "not-json", True),
    ("core-PUT-typename", "PUT", "/graphql", TYPENAME, True),
    ("core-PUT-record", "PUT", "/graphql", RECORD, True),
    ("core-PUT-search-string", "PUT", "/graphql?query=query{+people+{+totalCount++}}", "", True),
    ("core-PUT-anon-record", "PUT", "/graphql", RECORD, False),
    ("core-HEAD-record", "HEAD", "/graphql", RECORD, True),
    ("core-OPTIONS-record", "OPTIONS", "/graphql", RECORD, True),
    ("core-TRACE-record", "TRACE", "/graphql", RECORD, True),
    ("core-FROB-record", "FROB", "/graphql", RECORD, True),
    ("meta-PUT-empty-json", "PUT", "/metadata", "{}", True),
    ("meta-HEAD-record", "HEAD", "/metadata", RECORD, True),
]


def main():
    base, host = loopback(CREDS["origin"])
    out = {"capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "legs": {}}
    for name, method, path, body, signed in CASES:
        first = send(base + path, host, method, body, TOKEN if signed else None)
        second = send(base + path, host, method, body, TOKEN if signed else None)
        out["legs"][name] = {
            "method": method,
            "path": path,
            "body": body,
            "signed": signed,
            "first": first,
            "stable": first == second,
        }
        print(
            "%-24s %s %s ct=%s allow=%s stable=%s %s"
            % (
                name,
                method,
                first.get("status"),
                (first.get("contentType") or "-")[:34],
                first.get("allow"),
                first.get("status") is not None and first == second,
                (first.get("body") or "")[:80].replace("\n", " "),
            )
        )
    unstable = [n for n, e in out["legs"].items() if not e["stable"]]
    print("unstable legs:", json.dumps(unstable))
    with open("/tmp/ci-verb-extra.json", "w") as handle:
        json.dump(out, handle, indent=2)
        handle.write("\n")


if __name__ == "__main__":
    sys.exit(main())
