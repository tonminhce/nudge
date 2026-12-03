#!/usr/bin/env python3
"""Prove the reference leg stayed read-only, from the captured wire artifacts.

The lane brief forbids committing any mutation to the reference database. This audit
re-reads every ref-*-wire.json and buckets EVERY GraphQL operation the reference browser
actually sent (on /graphql and on /metadata alike), then checks that nothing outside the
read / telemetry / auth-flow buckets appears, and that the drag scenario's column order is
unchanged after the Escape-cancel drag.

Run from rust/parity/app-behavior-2:  python3 _audit_reference_readonly.py
"""
import glob
import json
import os
import re
import sys

READ = re.compile(r"^(Find|Get|MyConnectedAccounts|ObjectMetadataItems|Aggregate|CheckUserExists)", re.I)
AUTH = re.compile(r"^(EmailPasswordResetLink|GetLoginTokenFromCredentials|getAuthTokensFromLoginToken)$")
STREAM = re.compile(r"^(TrackAnalytics|AddQueryToEventStream|RemoveQueryFromEventStream|OnEventSubscription)$")


def main():
    if not glob.glob("*/ref-*-wire.json"):
        print("no ref-*-wire.json found; run from rust/parity/app-behavior-2", file=sys.stderr)
        return 2
    seen = {}
    for path in sorted(glob.glob("*/ref-*-wire.json")):
        scenario = path.split(os.sep)[0]
        theme = re.search(r"ref-(light|dark)", path).group(1)
        for rep in json.load(open(path))["wire"]:
            for e in rep.get("entries") or []:
                if e.get("method") != "POST" or not e.get("ops"):
                    continue
                for op in e["ops"]:
                    seen.setdefault((op, (e.get("path") or "")[:40]), set()).add("%s/%s" % (scenario, theme))

    buckets = {"read": [], "auth-flow": [], "telemetry/stream": [], "OTHER (must be empty)": []}
    for (op, path), legs in sorted(seen.items()):
        if AUTH.match(op):
            b = "auth-flow"
        elif STREAM.match(op):
            b = "telemetry/stream"
        elif READ.match(op):
            b = "read"
        else:
            b = "OTHER (must be empty)"
        buckets[b].append("%-32s via %-18s legs=%s" % (op, path, ",".join(sorted(legs))))

    for b, items in buckets.items():
        print("%s: %d distinct ops" % (b, len(items)))
        for line in items:
            print("   " + line)

    print()
    print("drag column order (must be identical after the Escape-cancel drag):")
    ok = True
    for path in sorted(glob.glob("_raw/ref-*-capture.json")):
        reps = json.load(open(path)).get("scenarios", {}).get("drag", {}).get("reps", [])
        for rep in reps:
            before, after = rep.get("headerOrderBefore"), rep.get("headerOrderAfter")
            if before is None:
                continue
            same = before == after
            ok = ok and same
            print("  %-28s rep%s unchanged=%s" % (path, rep.get("rep"), same))
            if not same:
                print("    before:", before)
                print("    after: ", after)

    verdict = "VERDICT: clean — no op outside read/telemetry/auth-flow, column order unchanged" if (
        not buckets["OTHER (must be empty)"] and ok) else "VERDICT: investigate the entries above"
    print()
    print(verdict)
    return 0 if "clean" in verdict else 1


if __name__ == "__main__":
    sys.exit(main())
