"""Does the reference answer each declared-public auth root anonymously, or refuse it?

`PUBLIC_AUTH_ROOT_FIELDS` (metadata/api/handlers.rs:1389) lets 20 names reach `dispatch_public`
without credentials, but only 16 have an arm, so six are answered by `anonymous_stub_answer` at
handlers.rs:1474: an unauthenticated caller receives a fabricated `data` object instead of either a
real answer (what the reference does for a genuinely public root) or the refusal an authenticated-only
root must give.

The decision per root has to come from the live reference, not from the list or from the stub table, so
this capture asks twenty-ref :3001 twice for every name:

  * signed, once, to read the reference's own argument shape and return type (so the anonymous probe
    below sends the reference's shape rather than a guessed one, and a validation failure cannot be
    mistaken for an auth refusal);
  * anonymous, with arguments that are invalid by construction (tokens that are not in any table,
    UUIDs that belong to no row), so a reference resolver that accepts the request still fails before
    writing.

`__type(name:"Query"){objectRecordCounts}` is censused before and after the campaign: equal output means
the probes were read-only in fact as well as in intent.

The same anonymous document is then sent to the port on :3097 to record the stub answer that is the
bug being fixed.

Read-only against the reference. Nothing is written to any database.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3097"
REF_TOKEN = json.load(open("/tmp/mc-av-ref-token.json"))
REF_HOST = REF_TOKEN["origin"].split("://", 1)[1].split(".localhost", 1)[0]

ROOT_NAMES = [
    "getAuthTokensFromOTP",
    "getAuthTokensFromSSOExchangeToken",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "getAuthorizationUrlForSSO",
    "signUpInWorkspace",
    "verifyEmailAndGetWorkspaceAgnosticToken",
]

BOGUS = {
    "String": "not-a-real-token-000000",
    "UUID": "00000000-0000-0000-0000-000000000000",
    "Boolean": "false",
    "Int": "0",
}

REF_URL = REF + "/metadata"

CENSUS = "query{ objectRecordCounts{ totalCount } }"


def post(url, host, body, bearer):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as res:
            raw = res.read(8388608).decode("utf-8", "replace")
            return res.status, res.headers.get("Content-Type"), raw
    except urllib.error.HTTPError as err:
        return err.code, err.headers.get("Content-Type"), err.read(8388608).decode("utf-8", "replace")
    except Exception as err:  # noqa: BLE001
        return "ERR", type(err).__name__, str(err)[:200]


def shape_of(node):
    """Flatten a GraphQL type reference to a printable form."""
    if not node:
        return "?"
    if node.get("name"):
        return node["name"]
    inner = shape_of(node.get("ofType"))
    return "%s<%s>" % (node.get("kind"), inner)


def first_error(raw):
    try:
        payload = json.loads(raw)
    except Exception:  # noqa: BLE001
        return {"non_json": raw[:120]}
    errors = payload.get("errors") or []
    data = payload.get("data")
    out = {"has_data": data is not None, "data_keys": sorted((data or {}).keys())}
    if errors:
        e = errors[0]
        ext = e.get("extensions") or {}
        out["code"] = ext.get("code") or e.get("code")
        out["message"] = (e.get("message") or "")[:180]
    return out


def type_name(node):
    while node and not node.get("name"):
        node = node.get("ofType")
    return (node or {}).get("name")


def enum_first(leaf):
    q = "query{ __type(name:\"%s\"){ enumValues{ name } } }" % leaf
    _, _, raw = post(REF_URL, REF_HOST, {"query": q}, REF_TOKEN["token"])
    try:
        values = ((json.loads(raw).get("data") or {}).get("__type") or {}).get("enumValues") or []
    except Exception:  # noqa: BLE001
        return None
    return values[0]["name"] if values else None


def literal(leaf):
    if leaf == "UUID":
        return '"00000000-0000-0000-0000-000000000000"'
    if leaf == "String":
        return '"not-a-real-token-000000"'
    if leaf == "Boolean":
        return "false"
    if leaf == "Int" or leaf == "Float":
        return "0"
    name = enum_first(leaf)
    return name if name else None


def input_object(leaf):
    q = 'query{ __type(name:"%s"){ inputFields{ name type{ kind name ofType{ kind name ofType{ name } } } } } }' % leaf
    _, _, raw = post(REF_URL, REF_HOST, {"query": q}, REF_TOKEN["token"])
    fields = ((json.loads(raw).get("data") or {}).get("__type") or {}).get("inputFields") or []
    parts = []
    for f in fields:
        t = f.get("type") or {}
        leaf = type_name(t)
        if not leaf:
            return None
        value = literal(leaf) if not leaf.endswith("Input") else input_object(leaf)
        if value is None:
            return None
        parts.append("%s: %s" % (f["name"], value))
    return "{%s}" % ", ".join(parts)


def main():
    print("REF_HOST=%s" % REF_HOST)

    _, _, census_before = post(REF_URL, REF_HOST, {"query": CENSUS}, REF_TOKEN["token"])
    print("REF_CENSUS_BEFORE=%s" % json.dumps(json.loads(census_before).get("data"))[:200])

    for name in ROOT_NAMES:
        introspect = {
            "query": 'query{ __type(name:"Mutation"){ fields{ name args{ name type{ kind name ofType{ kind name ofType{ name } } } } type{ kind name ofType{ kind name ofType{ name } } } } } }'
        }
        _, _, raw = post(REF_URL, REF_HOST, introspect, REF_TOKEN["token"])
        try:
            fields = ((json.loads(raw).get("data") or {}).get("__type") or {}).get("fields") or []
        except Exception as err:  # noqa: BLE001
            print("INTROSPECT_FAILED %s %s len=%d" % (name, type(err).__name__, len(raw)))
            fields = []
        field = next((f for f in fields if f["name"] == name), None)
        if not field:
            print("ROOT %s ref_declared=False" % name)
            continue
        declared = [(a["name"], shape_of(a.get("type"))) for a in field.get("args") or []]
        returned = shape_of(field.get("type"))
        print("ROOT %s ref_args=%s ref_returns=%s" % (name, json.dumps(declared), returned))

        parts = []
        for arg_name, arg_type in declared:
            leaf = arg_type.replace("NON_NULL<", "").replace("LIST<", "").rstrip(">")
            if leaf.endswith("Input"):
                value = input_object(leaf)
            else:
                value = literal(leaf)
            if value is None:
                parts = None
                print("  SHAPE %s unhandled arg %s:%s, document not sent" % (name, arg_name, arg_type))
                break
            parts.append("%s: %s" % (arg_name, value))
        if not parts:
            continue
        document = "mutation { %s(%s) { __typename } }" % (name, ", ".join(parts))
        status, ctype, raw = post(REF_URL, REF_HOST, {"query": document}, None)
        info = first_error(raw)
        print("  ANON ref  status=%s ct=%s %s" % (status, ctype, json.dumps(info)[:260]))
        print("  ANON ref  body=%s" % raw[:260].replace("\n", " "))

        pstatus, pctype, praw = post(PORT + "/metadata", None, {"query": document}, None)
        if str(pstatus) == "ERR":
            print("  PORT_DOWN=true body=%s" % praw[:120])
        else:
            print("  ANON port status=%s ct=%s %s" % (pstatus, pctype, json.dumps(first_error(praw))[:260]))
            print("  ANON port body=%s" % praw[:260].replace("\n", " "))

    _, _, census_after = post(REF_URL, REF_HOST, {"query": CENSUS}, REF_TOKEN["token"])
    print("REF_CENSUS_AFTER=%s" % json.dumps(json.loads(census_after).get("data"))[:200])
    print("CENSUS_UNCHANGED=%s" % (census_before == census_after))


if __name__ == "__main__":
    main()
