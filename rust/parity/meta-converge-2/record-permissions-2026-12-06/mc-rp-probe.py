"""Read-only probe of the reference's /metadata recordPermissions contract.

Every leg is a `query` with either random UUIDs or ids read back from the reference, so nothing is
written to the read-only host. Bodies are kept whole (no truncation) because the ordering question
needs every entry of the response.
"""

import json
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/mc-rp-ref-token.json"))
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
A = str(uuid.uuid4())
B = str(uuid.uuid4())
C = str(uuid.uuid4())


def headers(token=True, origin=None):
    out = {"Content-Type": "application/json", "Host": urllib.parse.urlsplit(TOKEN["origin"]).netloc}
    if origin:
        out["Origin"] = origin
    if token:
        out["Authorization"] = "Bearer " + TOKEN["token"]
    return out


def ask(path, body, token=True, origin=None):
    data = json.dumps(body).encode()
    request = urllib.request.Request(
        REF + path, data=data, headers=headers(token, origin), method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as resp:
            return resp.status, resp.read(200_000).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read(200_000).decode("utf-8", "replace")


def pairs(status, text):
    try:
        doc = json.loads(text)
    except ValueError:
        return "unparseable"
    rows = (doc.get("data") or {}).get("recordPermissions") if isinstance(doc.get("data"), dict) else doc.get("data")
    if isinstance(rows, list):
        return " ".join("%s/%s:%s" % (r["objectMetadataId"][:4], r["recordId"][:4],
                                       "".join("1" if r["permissions"][k] else "0" for k in
                                               ("canRead", "canUpdate", "canDelete", "canSoftDelete")))
                        for r in rows)
    return "(no data rows)"


LEGS = (
    ("interleaved-4", {"targets": [{"objectMetadataId": A, "recordId": B},
                                   {"objectMetadataId": B, "recordId": A},
                                   {"objectMetadataId": A, "recordId": C},
                                   {"objectMetadataId": B, "recordId": C}]}),
    ("duplicate-target", {"targets": [{"objectMetadataId": A, "recordId": B}] * 3}),
    ("empty-list", {"targets": []}),
    ("bad-object-uuid", {"targets": [{"objectMetadataId": "not-a-uuid", "recordId": B}]}),
    ("bad-record-uuid", {"targets": [{"objectMetadataId": A, "recordId": "not-a-uuid"}]}),
    ("two-bad-uuids", {"targets": [{"objectMetadataId": "nope", "recordId": "nah"}]}),
    ("cap-and-bad-uuid", {"targets": [{"objectMetadataId": A, "recordId": str(uuid.uuid4())} for _ in range(100)]
                                   + [{"objectMetadataId": "not-a-uuid", "recordId": B}]}),
    ("at-limit-100", {"targets": [{"objectMetadataId": A, "recordId": str(uuid.uuid4())} for _ in range(100)]}),
    ("literal-inline", "INLINE"),
)

out = open("/tmp/mc-rp-probe.txt", "w")


def record(leg, status, text, extra=""):
    out.write("LEG %s http=%s %s\nBODY %s\n\n" % (leg, status, extra, text))


real = None
status, text = ask("/graphql", {"query": "query{ __typename }"}, origin=None)
record("core-ping", status, text[:400])
status, text = ask("/metadata", {"query": "query{ objects(filter:{}){ edges{ node{ id namePlural } } } }"})
record("objects-list", status, text[:1500])

status, text = ask("/graphql", {"query": "query{ findManyCompanies(first:2){ edges{ node{ id } } } }"})
record("find-many-companies", status, text[:1500])
try:
    doc = json.loads(text)
    edges = (((doc.get("data") or {}).get("findManyCompanies") or {}).get("edges")) or []
    if edges:
        record_id = edges[0]["node"]["id"]
        status2, text2 = ask("/metadata", {"query": "query{ objects(filter:{}){ edges{ node{ id nameSingular } } } }"})
        try:
            objs = json.loads(text2)["data"]["objects"]["edges"]
            company = next((o["node"] for o in objs if o["node"].get("nameSingular") == "company"), None)
        except Exception:
            company = None
        if company:
            real = (company["id"], record_id)
except Exception as err:
    record("real-pair-error", "ERR", repr(err))

if real:
    status, text = ask("/metadata", {"query": QUERY, "variables": {"targets": [
        {"objectMetadataId": real[0], "recordId": real[1]}]}}, origin=TOKEN["origin"])
    record("real-pair", status, text, "pair=%s/%s" % (real[0][:4], real[1][:4]))

for name, variables in LEGS:
    if variables == "INLINE":
        body = {"query": "query{ recordPermissions(targets:[{objectMetadataId:\"%s\",recordId:\"%s\"}]%s) }"
                        % (A, B, "{ " + SUBS + " }")}
    else:
        body = {"query": QUERY, "variables": variables}
    status, text = ask("/metadata", body, origin=TOKEN["origin"])
    record(name, status, text, "summary=" + pairs(status, text))

status, text = ask("/metadata", {"query": QUERY, "variables": {"targets": [{"objectMetadataId": A, "recordId": B}]}},
                   token=False, origin=TOKEN["origin"])
record("anonymous", status, text)

out.close()

marks = {}
for line in open("/tmp/mc-rp-probe.txt"):
    if line.startswith("LEG "):
        marks[line.split()[1]] = line.strip()
print("PROBE_LEGS=%s" % " ".join(sorted(marks)))
print("REAL_PAIR=%s" % (real is not None))
for line in open("/tmp/mc-rp-probe.txt"):
    if line.startswith("LEG "):
        print(line.strip())
