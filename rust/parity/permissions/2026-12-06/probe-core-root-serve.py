#!/usr/bin/env python3
"""Does the reference's core plane serve `findManyPeople`, and does the port's?

The red base pin `the_core_type_universe_covers_declared_input_types_not_only_scalars` sends a document whose
root is `findManyPeople`, and the port answers `Cannot query field "findManyPeople" on type "Query".` on top
of the expectation. Either the pin's root is wrong or the port's core root list is, and the reference answers
that question. Per the differ's own rule, only `Cannot query field "<op>"` means absence - a guard or a server
body means the root exists and something else refused.

Read-only: a query with a filter that matches nothing, so no row is written to the reference.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3112")


def read_token(path):
    with open(path, encoding="utf8") as handle:
        doc = json.load(handle)
    return doc["token"], doc.get("origin") or ""


def ask(origin, token, host, plane, document):
    head = {"Content-Type": "application/json", "Origin": origin, "Authorization": "Bearer " + token}
    if host:
        head["Host"] = urllib.parse.urlsplit(host).netloc
    body = json.dumps({"query": document}).encode()
    try:
        raw = urllib.request.urlopen(
            urllib.request.Request(origin + plane, data=body, headers=head, method="POST"), timeout=45
        ).read().decode("utf8", "replace")
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf8", "replace")
    except Exception as err:
        return "ERROR %s" % err, []
    try:
        msgs = [e.get("message", "") for e in (json.loads(raw).get("errors") or [])]
    except ValueError:
        return "NONJSON", []
    return "bytes=%d" % len(raw), msgs


RT, RH = read_token(os.environ.get("LANE_REF_TOKEN", "/tmp/pr-lane/ref-token-probe.json"))
PT, PH = read_token(os.environ.get("LANE_PORT_TOKEN", "/tmp/pr-lane/port-token.json"))

for op, document in (
    ("findManyPeople", 'query Q($f: PersonFilterInput) { findManyPeople(filter: {name: {eq: "zz"}}) { edges { node { id } } } }'),
    ("people", 'query Q($f: PersonFilterInput) { people(filter: {name: {eq: "zz"}}) { edges { node { id } } } }'),
):
    for plane in ("/graphql", "/metadata"):
        for side, origin, token, host in (("ref", REF, RT, RH), ("port", PORT, PT, PH)):
            size, msgs = ask(origin, token, host, plane, document)
            absent = any(m.startswith('Cannot query field "%s"' % op) for m in msgs)
            joined = " ".join(msgs).lower()
            # A dead token also lacks the absence marker, so it must not read as SERVED: that is the exact
            # false green the reference-token rule exists to stop.
            verdict = (
                "UNAUTH"
                if ("unauthenticated" in joined or "invalid token" in joined or "forbidden" in joined)
                else ("ABSENT" if absent else "SERVED")
            )
            print(
                "ROOT leg=%s plane=%s side=%s %s errors=%d verdict=%s detail=%s"
                % (
                    op,
                    plane.strip("/"),
                    side,
                    size,
                    len(msgs),
                    verdict,
                    (msgs[0][:110] if msgs else "-"),
                )
            )
print("ROOT_PROBE_DONE")
