import json, urllib.request, urllib.error, uuid

c = json.load(open("/tmp/ref-token-creds.json"))
tok, origin = c["token"], c["origin"]
host = origin.split("//", 1)[1].split(":3001")[0]


def gq(query):
    body = json.dumps({"query": query, "variables": {}}).encode()
    req = urllib.request.Request(
        "http://127.0.0.1:3001/metadata",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Host": host + ":3001",
            "Authorization": "Bearer " + tok,
            "Origin": origin,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", "replace")
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, raw[:900]


rnd = str(uuid.uuid4())
rows = []
for root in [
    "getPageLayout",
    "getPageLayoutTab",
    "getPageLayoutTabs",
    "getPageLayoutWidget",
    "getPageLayoutWidgets",
    "getView",
    "getViewField",
]:
    st_nosel, js_nosel = gq('query { %s(id: "%s") }' % (root, rnd))
    st_data, js_data = gq('query { %s(id: "%s") { id } }' % (root, rnd))
    rows.append(
        {
            "root": root,
            "noSelectionStatus": st_nosel,
            "noSelectionMessages": [e.get("message") for e in (js_nosel.get("errors") or [])],
            "notFoundStatus": st_data,
            "hasDataKey": "data" in js_data,
            "data": js_data.get("data"),
            "errorCodes": [(e.get("extensions") or {}).get("code") for e in (js_data.get("errors") or [])],
            "errorKeys": [list(e.keys()) for e in (js_data.get("errors") or [])],
            "errorMessages": [e.get("message") for e in (js_data.get("errors") or [])],
        }
    )
    print(
        "%-22s nosel=%s | keyed=%s data=%s codes=%s"
        % (
            root,
            json.dumps([m[:70] for m in rows[-1]["noSelectionMessages"]]),
            rows[-1]["hasDataKey"],
            json.dumps(rows[-1]["data"]),
            rows[-1]["errorCodes"],
        )
    )

json.dump({"randomId": rnd, "rows": rows}, open("/tmp/bR-refnull.json", "w"), indent=1)
