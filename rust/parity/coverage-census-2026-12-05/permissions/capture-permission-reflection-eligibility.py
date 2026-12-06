"""Can a caller enumerate the label set of a permission enum through the aggregate `__schema` walk?

Four of the PR tier's CEILING rows said the instrument could not name the label sets, and the reason was never
written down: `api-surface-diff.py` requests `__type(name:)` per enum (`:605`) while `measure-batch-ledger.sh`
gates `--live` behind a `cargo build` + `createdb` (`:138-166`), so the label-bearing shape had no tracked
evidence at all. This capture replaces that inference with numbers, one per side, from the same window:

  walk   the aggregate `__schema { types { kind name enumValues { name } } }` - the projection the batch
         measure actually sends, so its label count is what a ledger row can score today,
  named  the per-type `__type(name: "<Enum>") { enumValues { name } }` for each permission enum the ledger
         calls the closure condition, i.e. the label set the row compares.

Reads only: no mutation is constructed, so the read-only reference is not written by this script. Two shapes
this capture had to learn the hard way, both recorded in the artifact so a later run does not repeat them:

* Both sides need the token's own `origin` mirrored into `Host`. Without it the port answers
  `__schema { types: [] }` with http 200 and no errors, which reads as "the walk is empty" rather than "my
  request was not routed" - so a side with zero walked types is recorded as degraded and the exit is non-zero.
* The `variableForm` leg is a control, not a finding: `__type(name: $n)` with `variables: {"n": ...}` ANSWERS
  on both planes. An earlier ad-hoc probe of mine reported `GRAPHQL_PARSE_FAILED` there and it was the shell
  mangling the quotes around the name, so the control is kept to catch that class again rather than to claim
  a divergence.

Names differ per side by suffix (`...Enum` on the port core plane), so each name is tried as given and with
the `Enum` suffix; the artifact records which spelling answered and the labels it carried.
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3079")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/ref-token-cc.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/ccs-port-token.json")
OUT = os.environ.get(
    "OUT_JSON",
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "workflow", "reflection-eligibility.json"),
)
# The enums the permission tier's closure conditions name: the flag catalog, the group operator, the predicate
# operand (metadata plane), and the three workflow status/action names whose labels the workflow legs need. Two
# of the workflow names are core-plane only, which is why both planes are walked.
ENUMS = os.environ.get(
    "ENUMS",
    "PermissionFlagType,RowLevelPermissionPredicateGroupLogicalOperator,RowLevelPermissionPredicateOperand,"
    "WorkflowActionType,WorkflowRunStatus,WorkflowStepStatus",
).split(",")

WALK = "query { __schema { types { kind name enumValues { name } } } }"
VARIABLE_FORM = 'query ($n: String!) { __type(name: $n) { name kind enumValues { name } } }'


def ask(base, path, query, token, variables=None):
    """POST a query with the token's own `Host`; return the parsed frame, never the token."""
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    head = {
        "Content-Type": "application/json",
        "Origin": base,
        "Authorization": "Bearer " + token["token"],
    }
    if token.get("origin"):
        head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
    req = urllib.request.Request(base + path, data=body, headers=head, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return resp.status, json.loads(resp.read().decode("utf8", "replace") or "{}")
    except urllib.error.HTTPError as err:
        return err.code, json.loads(err.read().decode("utf8", "replace") or "{}")
    except Exception as exc:  # noqa: BLE001 - an unreachable side is a recorded fact, not a crash
        return None, {"exception": str(exc)[:200]}


def labels(node):
    return sorted(v.get("name") for v in ((node or {}).get("enumValues") or []) if v.get("name"))


def shape(base, token, plane="/metadata"):
    """One plane's walk projection and per-type label sets.

    Both planes are asked because two of the six names (`WorkflowRunStatus`, `WorkflowStepStatus`) answer
    `__type: null` with no errors on the metadata plane on BOTH sides - they are core-plane names - so a
    metadata-only capture would file "the port does not expose the run status labels" against a reference that
    does not expose them there either.
    """
    out = {
        "http": None,
        "plane": plane,
        "walkTypes": 0,
        "walkEnums": 0,
        "walkEnumsWithLabels": 0,
        "walkLabels": 0,
        "walkEnumLabels": {},
        "named": {},
    }
    status, doc = ask(base, plane, WALK, token)
    out["http"] = status
    types = ((doc.get("data") or {}).get("__schema") or {}).get("types")
    if not isinstance(types, list):
        out["errorCodes"] = sorted({(e.get("extensions") or {}).get("code") or "" for e in (doc.get("errors") or [])})
        out["exception"] = doc.get("exception")
        return out
    out["walkTypes"] = len(types)
    for t in types:
        if (t.get("kind") or "") != "ENUM":
            continue
        out["walkEnums"] += 1
        got = labels(t)
        if got:
            out["walkEnumsWithLabels"] += 1
            out["walkLabels"] += len(got)
        out["walkEnumLabels"][t.get("name")] = got
    for want in ENUMS:
        entry = {"present": False, "labels": [], "source": None, "tried": []}
        for spelling in (want, want + "Enum"):
            query = 'query { __type(name: "%s") { name kind enumValues { name } } }' % spelling
            status, frame = ask(base, plane, query, token)
            node = (frame.get("data") or {}).get("__type")
            entry["tried"].append(spelling)
            if node:
                entry.update(
                    {"present": True, "name": node.get("name"), "kind": node.get("kind"),
                     "labels": labels(node), "source": "per-type", "http": status}
                )
                break
            if node is None and not (frame.get("errors") or []):
                entry["source"] = "answered null __type"
            elif frame.get("errors"):
                entry["lastErrorCode"] = (frame["errors"][0].get("extensions") or {}).get("code")
        if not entry["present"]:
            for name, got in out["walkEnumLabels"].items():
                if name and (name == want or name.rstrip("Enum") == want.rstrip("Enum")):
                    entry["walkName"] = name
                    entry["walkLabelsForName"] = len(got)
                    break
        out["named"][want] = entry
    # Control: prove the refusal is about the variable, not the name. Both planes answer the literal form and
    # both refuse this one, so a later run that sees nulls here knows the query shape is at fault.
    status, frame = ask(base, plane, VARIABLE_FORM, token, {"n": ENUMS[0]})
    out["variableForm"] = {
        "http": status,
        "answered": bool((frame.get("data") or {}).get("__type")),
        "codes": sorted({(e.get("extensions") or {}).get("code") or "" for e in (frame.get("errors") or [])}),
    }
    return out


def main():
    sides = {}
    for label, base, key, plane in (
        ("reference", REF, REF_TOKEN, "/metadata"),
        ("port", PORT, PORT_TOKEN, "/metadata"),
        ("reference-core", REF, REF_TOKEN, "/graphql"),
        ("port-core", PORT, PORT_TOKEN, "/graphql"),
    ):
        try:
            token = json.load(open(key))
        except Exception as exc:  # noqa: BLE001
            print("%s_TOKEN_UNREADABLE=%s" % (label.upper(), str(exc)[:80]))
            return 4
        sides[label] = shape(base, token, plane)
    # A metadata side that walked zero types was not routed or not authenticated; recording that as "0 enums
    # expose labels" is the exact false-divergence class this family exists to close. A CORE side walking zero
    # types is not a failure of the capture: the reference's `/graphql` walk is the same shape, so it is
    # reported but the exit stays 0 as long as the metadata halves held.
    degraded = [lbl for lbl, v in sides.items() if v.get("plane") == "/metadata" and not v.get("walkTypes")]
    core_empty = [lbl for lbl, v in sides.items() if v.get("plane") != "/metadata" and not v.get("walkTypes")]
    payload = {
        "at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "sides": sides,
        "degradedSides": degraded,
        "coreSidesEmpty": core_empty,
        "note": (
            "walk = `__schema { types { kind name enumValues { name } } }` (the projection the batch measure "
            "sends); named = literal-name `__type(name:)`, the projection the differ sends per enum"
        ),
    }
    with open(OUT, "w") as fh:
        json.dump(payload, fh, indent=1, sort_keys=True)
        fh.write("\n")
    for lbl, v in sides.items():
        named = " ".join(
            "%s:%s(%d)" % (name, "yes" if entry["present"] else "no", len(entry["labels"]))
            for name, entry in sorted(v["named"].items())
        )
        print(
            "%s plane=%s http=%s walkTypes=%s walkEnums=%s withLabels=%s labels=%s named=%s"
            % (
                lbl.upper(),
                v.get("plane"),
                v["http"],
                v["walkTypes"],
                v["walkEnums"],
                v["walkEnumsWithLabels"],
                v["walkLabels"],
                named,
            )
        )
    print("ARTIFACT=%s" % OUT)
    if degraded:
        print("DEGRADED_SIDES=%s" % ",".join(degraded))
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
