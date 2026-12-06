#!/usr/bin/env python3
"""Decide, by asking the reference, whether the two suggestion-list divergences are universe membership.

The captures show the reference emitting `Did you mean` on /metadata but not on /graphql for the same
near-name, and the port's /metadata list missing `WorkspaceNameAndId`. A suggestion list is an indirect
witness. The direct one is declaring the type itself as a variable type against an unserved root: the
reference then either names it unknown (not in that plane's universe) or stays silent (it is in the universe).

Read-only: queries only, no ids that resolve, no mutation roots. Both planes, both sides, same document.
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3112")
REF_TOKEN = os.environ.get("LANE_REF_TOKEN", "/tmp/pr-lane/ref-token-probe.json")
PORT_TOKEN = os.environ.get("LANE_PORT_TOKEN", "/tmp/pr-lane/port-token.json")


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
    except Exception as err:  # a dead host answers as a well-formed empty read, so say so loudly
        return "ERROR %s" % err, [], 0
    try:
        doc = json.loads(raw)
    except ValueError:
        return "NONJSON bytes=%d" % len(raw), [], 0
    msgs = [e.get("message", "") for e in (doc.get("errors") or [])]
    return "bytes=%d" % len(raw), msgs, len(msgs)


RT, RH = read_token(REF_TOKEN)
PT, PH = read_token(PORT_TOKEN)

# An unserved root is required: measured on the live core plane, a served root answers an undeclared
# variable type with no diagnostic at all, so a silent answer there would prove nothing.
DOCS = {
    "unknown-WorkspaceMember": 'query Q($x: WorkspaceMember) { definitelyNotARoot { id } }',
    "unknown-WorkspaceNameAndId": 'query Q($x: WorkspaceNameAndId) { definitelyNotARoot { id } }',
    "unknown-WorkspaceUrls": 'query Q($x: WorkspaceUrls) { definitelyNotARoot { id } }',
    # What the core plane's universe is MADE of decides the fix, so these three legs name the candidate
    # classes: a declared INPUT object, a framework OBJECT the port's universe definitely contains, and a
    # scalar. If the reference names the input object unknown on core too, the core universe is
    # scalars-only and the port's input-type widening is wrong on this plane.
    "class-PersonFilterInput": 'query Q($x: PersonFilterInput) { definitelyNotARoot { id } }',
    "class-PageInfo": 'query Q($x: PageInfo) { definitelyNotARoot { id } }',
    "class-JSONObject": 'query Q($x: JSONObject) { definitelyNotARoot { id } }',
    # The control that decides whether the reference's core path validates against an EMPTY type map or
    # merely a narrow one: `String` cannot be missing from a real schema. If it is named unknown here too,
    # the rule on that path is "every declared variable type is unknown", and a universe built from the
    # workspace schema is the wrong model for it.
    "control-String": 'query Q($x: String) { definitelyNotARoot { id } }',
    "control-ID": 'query Q($x: ID) { definitelyNotARoot { id } }',
    "control-String-on-served-root": 'query Q($x: String) { people(filter: {name: {eq: "z"}}) { edges { node { id } } } }',
}

for leg, document in DOCS.items():
    for plane in ("/graphql", "/metadata"):
        for side, origin, token, host in (("ref", REF, RT, RH), ("port", PORT, PT, PH)):
            size, msgs, count = ask(origin, token, host, plane, document)
            named = [m for m in msgs if m.startswith("Unknown type")]
            print(
                "PROBE leg=%s plane=%s side=%s %s errors=%d unknown_type=%s detail=%s"
                % (
                    leg,
                    plane.strip("/"),
                    side,
                    size,
                    count,
                    "yes" if named else "no",
                    (named[0][:120] if named else (msgs[0][:80] if msgs else "-")),
                )
            )
print("PROBE_DONE %s" % os.environ.get("LANE_REF_TOKEN", ""))
