import json
import subprocess
import sys
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
TOKEN_FILE = "/tmp/mc-core-ct-token.json"
subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True, capture_output=True)
data = json.load(open(TOKEN_FILE))
token, origin = data["token"], data["origin"].split("://", 1)[1]

# Same documents the differ's core-plane error battery sends (api-surface-diff.py:5199-5247).
CASES = [
    ("unknown-field", "query{ bogusRootZzz { id } }", None),
    ("unknown-field-under-connection-node",
     "query{ people(first:1){ edges { node { id bogusZzz } } } }", None),
    ("unknown-argument", "query{ findManyPeople(bogusZzz: 1){ id } }", None),
    ("wrong-argument-type", 'query{ findManyPeople(limit: "one"){ id } }', None),
    ("missing-required-argument", "mutation{ destroyPerson { id } }", None),
    ("undeclared-variable", "query{ findManyPeople(limit: $undeclaredN){ id } }", None),
    ("null-in-non-null-variable", "query($n:Int!){ findManyPeople(limit:$n){ id } }", {"n": None}),
    ("literal-in-variable-position", "query($n:Int!){ findManyPeople(limit:1){ id } }", None),
    ("selection-under-scalar", "query{ findManyPeople(limit:1){ id { bogus } } }", None),
    ("anonymous-subscription-introspection", "subscription { __schema { queryType { name } } }", None),
    ("typename-alongside-root-field", "query{ __typename people(first:1){ edges{ node{ id } } } }", None),
    ("page-layout-create-bad-payload", "mutation{ createPerson { id } }", None),
    ("page-layout-destroy-bad-payload", "mutation{ destroyPerson { id } }", None),
    ("chart-data-missing-input", "query{ barChartData{ data } }", None),
    ("chart-data-non-numeric-aggregate",
     'query{ barChartData(filter:{}, groupBy:[{field:"name",function:COUNT}]) { data } }', None),
]

bare, charset, other = [], [], []
for name, query, variables in CASES:
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    req = urllib.request.Request("http://127.0.0.1:3001/graphql",
                                 data=json.dumps(body).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    req.add_header("Host", origin)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            status, raw, ctype = resp.status, resp.read().decode(), resp.headers.get("Content-Type")
    except urllib.error.HTTPError as err:
        status, raw, ctype = err.code, err.read().decode("utf-8", "replace"), err.headers.get("Content-Type")
    except Exception as exc:
        print("%-40s TRANSPORT %s" % (name, exc))
        other.append(name)
        continue
    cls = "BARE" if ctype == "application/json" else ("CHARSET" if "charset" in (ctype or "") else "OTHER")
    (bare if cls == "BARE" else charset if cls == "CHARSET" else other).append(name)
    try:
        parsed = json.loads(raw)
        first = (parsed.get("errors") or [{}])[0]
        code = (first.get("extensions") or {}).get("code")
        message = (first.get("message") or "")[:60].replace(" ", "_")
    except ValueError:
        code, message = "-", "non-json"
    print("%-40s status=%-3s ctype=%-38s %s code=%s msg=%s" % (name, status, ctype, cls, code, message))

print("BARE=%d %s" % (len(bare), sorted(bare)))
print("CHARSET=%d %s" % (len(charset), sorted(charset)))
print("OTHER=%d %s" % (len(other), sorted(other)))
