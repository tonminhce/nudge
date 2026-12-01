import json
import subprocess

creds = json.load(open("/tmp/nudge-roles-members-ref-token.json"))
origin = creds["origin"].rstrip("/")


def gql(path, query):
    body = json.dumps({"query": query}).encode()
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "40", origin + path,
         "-H", "content-type: application/json", "-H", "origin: " + origin,
         "-H", "authorization: Bearer " + creds["accessToken"],
         "-d", body],
        capture_output=True, text=True, check=True,
    )
    try:
        return json.loads(proc.stdout)
    except Exception:
        return {"raw": proc.stdout[:300]}


for path in ("/metadata", "/api/graphQL", "/graphql"):
    res = gql(path, "{ __schema { queryType { fields { name } } } }")
    fields = [f["name"] for f in (res.get("data") or {}).get("__schema", {}).get("queryType", {}).get("fields", [])]
    hits = [f for f in fields if "ember" in f.lower() or f.lower().startswith("role")]
    print(path, "->", "FIELDS" if fields else json.dumps(res)[:200], "| member/role roots:", hits)
