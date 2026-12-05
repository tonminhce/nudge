#!/usr/bin/env python3
"""Sabotage proof for diff-shapes.py.

Each mutation removes or distorts exactly one property the instrument claims to read, against a copy
of the registry source. A mutation that leaves the instrument green means the check is decorative,
so this is the artifact that makes the "11/11 MATCH" line worth anything.

Prints one line per leg with the marker the instrument is expected to name, then SABOTAGE_FAILED=<n>.
"""

import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = os.environ.get("MC_SELECTION_RS", os.path.join(HERE, "selection.rs.base"))
SRC = os.environ.get("MC_SELECTION_REAL") or os.path.normpath(
    os.path.join(
        HERE, "..", "..", "..", "crates", "server", "src", "metadata", "api", "selection.rs"
    )
)
if not os.path.exists(BASE):
    BASE = SRC

TEXT = open(BASE).read()


def mutate(name, fn):
    """Apply fn to a copy, run the instrument against it, and report whether the check fired."""
    out = f"/tmp/mc-sel-{name}.rs"
    new = fn(TEXT)
    if new == TEXT:
        return -1, "MUTATION-DID-NOT-APPLY: the anchor is stale so this leg proves nothing"
    open(out, "w").write(new)
    env = dict(os.environ, MC_SELECTION_RS=out)
    proc = subprocess.run(
        [sys.executable, os.path.join(HERE, "diff-shapes.py")],
        capture_output=True,
        text=True,
        env=env,
    )
    os.unlink(out)
    body = proc.stdout + proc.stderr
    return proc.returncode, body


def expect(label, rc, body, needles):
    if rc == -1:
        print(f"{label}: {body}")
        return 1
    hit = [n for n in needles if n in body]
    missing = [n for n in needles if n not in body]
    if hit and not missing:
        print(f"{label}: BITES rc={rc} named {hit}")
        return 0
    print(f"{label}: NO-BITE rc={rc} named={hit} wanted={needles}")
    print("   tail: " + " | ".join(body.strip().splitlines()[-3:]))
    return 1


def counts(body):
    """The instrument's own reachability columns, read back rather than hardcoded.

    Pinning a literal like `ROOT_REACHABLE=1/11` made this suite go NO-BITE for the wrong reason the
    moment the carrier rows landed: the expectation had drifted, not the instrument.
    """
    reach = re.search(r"ROOT_REACHABLE=(\d+)/11", body)
    carrier = re.search(r"CARRIERLESS=(\d+)", body)
    if not reach or not carrier:
        return -1, -1
    return int(reach.group(1)), int(carrier.group(1))


def expect_carrier_drop(label, rc, body, reach0, carrier0):
    """A carrier mutation must move the reachability columns and leave the shape column alone.

    rc is reported but not required: the instrument exits on shape divergence only, because the carrier
    claim is gated by the Rust pin rather than by this script's exit code. Demanding rc==1 here made
    four genuine bites read as NO-BITE.
    """
    if rc == -1:
        print(f"{label}: {body}")
        return 1
    reach, carrier = counts(body)
    ok = "SHAPE_DIVERGENT=0" in body and reach < reach0 and carrier > carrier0
    print(
        f"{label}: {'BITES' if ok else 'NO-BITE'} rc={rc} reach={reach}/{reach0} "
        f"carrierless={carrier}/{carrier0} shape_held={'SHAPE_DIVERGENT=0' in body}"
    )
    if not ok:
        print("   tail: " + " | ".join(body.strip().splitlines()[-3:]))
    return 0 if ok else 1


fails = 0

# control: the shipped tree must be clean on shape and report the reachability split
ctrl = subprocess.run(
    [sys.executable, os.path.join(HERE, "diff-shapes.py")], capture_output=True, text=True
)
shape_rows = len(re.findall(r": MATCH ", ctrl.stdout))
REACH0, CARRIER0 = counts(ctrl.stdout)
print(
    f"CONTROL: rc={ctrl.returncode} match_rows={shape_rows} root_reach={REACH0}/11 "
    f"carrierless={CARRIER0} "
    + ("divergent0 " if "SHAPE_DIVERGENT=0" in ctrl.stdout else "DIVERGENT!=0")
)
fails += 0 if ctrl.returncode == 0 and shape_rows == 11 else 1

legs = []
legs.append(
    expect(
        "S1-field-dropped",
        *mutate(
            "s1",
            lambda t: t.replace('("EnqueuedJob", &["jobId", "sizeBytes"], &[])',
                                '("EnqueuedJob", &["jobId"], &[])', 1),
        ),
        ["EnqueuedJob: DECLARED", "missing=['sizeBytes']", "SHAPE_DIVERGENT=1"],
    )
)
legs.append(
    expect(
        "S2-nonnull-lost",
        *mutate(
            "s2",
            lambda t: t.replace('("EventLogPageInfo", "hasNextPage", "Boolean!")',
                                '("EventLogPageInfo", "hasNextPage", "Boolean")', 1),
        ),
        ["EventLogPageInfo: DECLARED", "type-mismatch", "hasNextPage: ref Boolean! vs port Boolean"],
    )
)
legs.append(
    expect(
        "S3-type-untabled",
        *mutate(
            "s3",
            lambda t: re.sub(
                r'\(\s*"MarketplaceAppRoleObjectPermission",\s*&\[[^\]]*\],\s*&\[[^\]]*\],?\s*\),',
                "",
                t,
                count=1,
            ),
        ),
        ["MarketplaceAppRoleObjectPermission: NOT DECLARED", "SHAPE_DIVERGENT=1"],
    )
)
legs.append(
    expect(
        "S4-relation-target-untabled",
        *mutate(
            "s4", lambda t: t.replace('&[("role", "Role")]', '&[("role", "RoleNotTabledAnywhere")]', 1)
        ),
        ["Webhook: DECLARED", "untabled-ref=['RoleNotTabledAnywhere']"],
    )
)
legs.append(
    expect(
        "S5-enum-deleted",
        *mutate(
            "s5",
            lambda t: re.sub(
                r'\(\s*"MetadataEventAction"\s*,\s*&\[[^\]]*\]\s*,?\s*\),', "", t, count=1
            ),
        ),
        ["unknown-field-type", "type:MetadataEventAction"],
    )
)
legs.append(
    expect_carrier_drop(
        "S6-parent-field-row-deleted",
        *mutate(
            "s6",
            lambda t: re.sub(
                r'\(\s*"EnqueueJobsResult",\s*"jobs",\s*"[^"]*",?\s*\),', "", t, count=1
            ),
        ),
        REACH0,
        CARRIER0,
    )
)
fails += sum(legs)

# delete every Webhook-returning root row at once: the type is still shape-perfect, so only the
# reachability column may move.
def drop_all_webhook_roots(t):
    return re.sub(
        r'\(\s*"(?:createWebhook|updateWebhook|deleteWebhook|webhooks)",\s*"[^"]*",?\s*\),',
        "",
        t,
    )


legs2 = [
    expect_carrier_drop(
        "S7-all-webhook-roots-deleted",
        *mutate("s7", drop_all_webhook_roots),
        REACH0,
        CARRIER0,
    ),
    expect_carrier_drop(
        "S8-new-root-rows-deleted",
        *mutate(
            "s8",
            lambda t: re.sub(
                r'\(\s*"(?:webhooks|getPermissionFlags|upsertRowLevelPermissionRules)",\s*"[^"]*",?\s*\),',
                "",
                t,
            ),
        ),
        REACH0,
        CARRIER0,
    ),
    expect_carrier_drop(
        "S9-all-new-carrier-rows-deleted",
        *mutate(
            "s9",
            lambda t: re.sub(
                r'\(\s*"(?:EnqueueJobsResult|EventLogQueryResult|EventSubscription)",\s*'
                r'"(?:jobs|pageInfo|metadataEvents|objectRecordEventsWithQueryIds)",\s*"[^"]*",?\s*\),',
                "",
                t,
            ),
        ),
        REACH0,
        CARRIER0,
    ),
]
fails += sum(legs2)

print(f"SABOTAGE_FAILED={fails}")
sys.exit(1 if fails else 0)
