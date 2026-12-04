"""Census the metadata root tables against the live reference declaration list.

Reads reference-metadata-all-roots.txt (the read-only __type census produced by
enumerate-reference-roots.py) and the two port tables, then prints one line per family:
real (ROOT_KINDS), stub (STUB_ROOTS only), undeclared, and port-only.
"""

import json
import re
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
REF = WT + "/rust/parity/auth-roots-2026-12-04/reference-metadata-all-roots.txt"
OPERATION_KINDS = WT + "/rust/crates/server/src/metadata/api/operation_kind.rs"
SERVICE = WT + "/rust/crates/server/src/metadata/api/service.rs"
LEDGER = sys.argv[1] if len(sys.argv) > 1 else None

ref_names = set()
for line in open(REF):
    match = re.match(r"^\w+ (\w+)\(", line)
    if match:
        ref_names.add(match.group(1))

real = set(re.findall(r'\(\s*"(\w+)",\s*OperationKind::', open(OPERATION_KINDS).read()))
stub = set(re.findall(r'StubRoot\s*\{\s*\n?\s*name:\s*"(\w+)"', open(SERVICE).read()))
if not stub:
    stub = set(re.findall(r'name:\s*"(\w+)",\s*kind:', open(SERVICE).read()))

print("REFERENCE_METADATA_ROOTS=%d" % len(ref_names))
print("PORT_ROOT_KINDS=%d" % len(real))
print("PORT_STUB_ROOTS=%d" % len(stub))
print("IN_BOTH_TABLES=%s" % sorted(real & stub))
print("REF_ONLY_MISSING_FROM_PORT=%d %s" % (
    len(ref_names - real - stub), sorted(ref_names - real - stub)))
print("PORT_ONLY_NOT_DECLARED_BY_REFERENCE=%d %s" % (
    len((real | stub) - ref_names), sorted((real | stub) - ref_names)))
print("STUB_ROOTS_NOT_DECLARED_BY_REFERENCE=%d %s" % (
    len(stub - ref_names), sorted(stub - ref_names)))

if LEDGER:
    rows = json.load(open(LEDGER))["rows"]
    route_cases = [r for r in rows if r.get("kind") == "route-extra"]
    print("LEDGER_ROUTE_EXTRA=%d" % len(route_cases))
    auth_roots = sorted(set(
        name
        for name in (real | stub)
        if re.search(r"token|auth|sign|api.?key|otp|two.?factor|password|email|impersonat|invit|sso|renew|verif", name, re.I)
    ))
    print("PORT_AUTHISH_ROOTS=%d" % len(auth_roots))
    print("PORT_AUTHISH_STUB_ONLY=%s" % sorted(set(auth_roots) & (stub - real)))
