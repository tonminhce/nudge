"""Settles the failing pin's expectation with a two-sided live frame, not a guess.

Runs the pin's own document on both core planes, and adds the nonsense-type control so the
reader can tell "the reference never flags unknown types on core" from "FilterIs is declared".
"""
import json
import urllib.request

DOCS = {
    "pin-doc": 'query($f:FilterIs!){ findManyPeople(limit:1){ id } }',
    "nonsense-unserved": 'query($f:DefinitelyNotAType123!){ findManyPeople(limit:1){ id } }',
    "filteris-used": 'query($f:FilterIs!){ findManyPeople(filter:$f, limit:1){ id } }',
}


def token(path):
    doc = json.load(open(path))
    for key in ("token", "accessToken"):
        if key in doc:
            return doc[key]
    raise SystemExit(f"NO_TOKEN {list(doc)}")


def gql(url, tok, query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(url, data=body, headers={
        "content-type": "application/json", "authorization": f"Bearer {tok}"})
    with urllib.request.urlopen(req, timeout=30) as res:
        return json.loads(res.read().decode())


for plane, path, origin in (("ref", "/tmp/pr-lane/ref-token.json", "http://127.0.0.1:3001"),
                            ("port", "/tmp/pr-lane/port-token.json", "http://127.0.0.1:3112")):
    tok = token(path)
    for url_path in ("/graphql", "/metadata"):
        for name, doc in DOCS.items():
            try:
                out = gql(origin + url_path, tok, doc)
            except Exception as exc:  # noqa: BLE001
                print(f"LEG leg={name} side={plane} plane={url_path} EXC={exc!r}")
                continue
            msgs = sorted(e.get("message", "") for e in (out.get("errors") or []))
            print(f"LEG leg={name} side={plane} plane={url_path} msgs={msgs}")
