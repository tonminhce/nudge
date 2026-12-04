"""Read-only two-sided probe for the `includeDeprecated` residual.

Usage: python3 probe-include-deprecated.py <ref-token-json> <port-token-json> <port-base>

For each side and view it lists which of the seven names the schema declares, then compares the
default introspection view (`includeDeprecated` omitted / false) with the explicit `includeDeprecated:
true` view for a type that carries a deprecated member. The spec default is `false`, so a conforming
responder hides the deprecated member in the first view.

`__Field.isDeprecated` / `__InputValue.isDeprecated` are the field names; selecting `deprecated`
fails validation and every leg then reads `__type: null` on both sides.
"""
import json
import sys
import urllib.request

NAMES = ("RichText", "RichTextFilterInput", "RichTextBody", "IndexFilter",
         "DateFilter", "MultiSelectFilter", "RatingFilter")
TYPE_DOC = ('query { __type(name: "%s") { name kind '
            "fields(includeDeprecated:%s){ name isDeprecated } "
            "inputFields(includeDeprecated:%s){ name isDeprecated } "
            "enumValues(includeDeprecated:%s){ name isDeprecated } } }")
SCHEMA_DOC = "query { __schema { types { name } } }"


def post(url, token, doc):
    req = urllib.request.Request(url, data=json.dumps({"query": doc}).encode(),
                                 headers={"content-type": "application/json",
                                          "authorization": "Bearer " + token,
                                          "cookie": "token=%s" % token})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.load(resp)


def view(url, token, type_name):
    legs = {}
    for flag in ("false", "true"):
        out = post(url, token, TYPE_DOC % (type_name, flag, flag, flag))
        node = (out.get("data") or {}).get("__type")
        if not node:
            legs[flag] = {"error": str(out.get("errors") or out)[:120]}
            continue
        members = [(m["name"], m.get("isDeprecated"))
                   for slot in ("fields", "inputFields", "enumValues")
                   for m in (node.get(slot) or [])]
        legs[flag] = {"count": len(members),
                      "names": [n for n, _ in members],
                      "deprecated": [n for n, d in members if d]}
    return legs


def main():
    ref_token = json.load(open(sys.argv[1]))["token"]
    port_token = json.load(open(sys.argv[2]))["token"]
    port_base = sys.argv[3]
    sides = (("REFERENCE-CORE", "http://127.0.0.1:3001/graphql", ref_token),
             ("REFERENCE-META", "http://127.0.0.1:3001/metadata", ref_token),
             ("PORT-CORE", port_base + "/graphql", port_token),
             ("PORT-META", port_base + "/metadata", port_token))
    records = {}
    for label, url, token in sides:
        try:
            out = post(url, token, SCHEMA_DOC)
            names = {t["name"] for t in out["data"]["__schema"]["types"]}
            records[label] = {"types": len(names), "declares": [n for n in NAMES if n in names]}
            print("%s types=%d declares=%s" % (label, len(names),
                                               ",".join(records[label]["declares"]) or "(none)"))
        except Exception as exc:  # a view that answers no __schema is itself the finding
            records[label] = {"error": str(exc)[:90]}
            print("%s types=ERR %s" % (label, str(exc)[:90]))
            continue
        views = {}
        for type_name in ("RichText", "RichTextFilterInput", "RichTextBody", "IndexFilter"):
            if type_name not in names:
                continue
            legs = view(url, token, type_name)
            default, explicit = legs["false"], legs["true"]
            if "count" not in default:
                views[type_name] = {"error": default.get("error", "")}
                print("  %s NULL %s" % (type_name, default.get("error", "")))
                continue
            hidden = sorted(set(explicit.get("names", [])) - set(default.get("names", [])))
            views[type_name] = {"default": default, "explicit": explicit, "hidden_in_default": hidden}
            print("  %s default=%d explicit=%d deprecated=%s hidden_in_default=%s" % (
                type_name, default["count"], explicit["count"],
                ",".join(explicit.get("deprecated", [])) or "none", ",".join(hidden) or "none"))
        records[label]["views"] = views
    if "--json" in sys.argv:
        print(json.dumps({"readOnly": True, "sides": records}, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
