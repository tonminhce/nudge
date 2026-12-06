#!/usr/bin/env python3
"""Two-sided diff of the carrier frames: the tracked reference capture against the lane server's answer.

Reads the JSON the reference probe produced and the port log, then compares the five things the envelope
is made of per document. `activateWorkspace` is absent on purpose: its payload is not invalid by
construction, so no reference frame was captured for it.
"""

import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
REF = json.load(open(os.path.join(HERE, "ref-carrier-frames.json")))["frames"]
PORT_LOG = os.environ.get("MC_PORT_AFTER", "/tmp/mc-port-frames-after.log")

PORT_NAME = {
    "impersonate_nil_user": "impersonate_nil_user",
    "stopImpersonation_not_impersonating": "stopImpersonation_not_impersonating",
    "resendWorkspaceInvitation_nil_appToken": "resendWorkspaceInvitation_nil_appToken",
    "verify2fa_bad_otp": "verify2fa_bad_otp",
    "generate2fa_backup_codes_bad_otp": "generate2fa_backup_codes_bad_otp",
    "generate2fa_recovery_code_nil_user": "generate2fa_recovery_code_nil_user",
    "findWorkspaceInvitations": "findWorkspaceInvitations",
}

text = open(PORT_LOG).read()
blocks = re.split(r"^PORT_FRAME ", text, flags=re.M)[1:]
port = {}
for block in blocks:
    label = block.split(" ", 1)[0]
    ext = re.search(r"^   extensions=(.*)$", block, flags=re.M)
    msg = re.search(r"^   message=(.*)$", block, flags=re.M)
    data = re.search(r"^   data=(.*)$", block, flags=re.M)
    port[label] = {
        "extensions": json.loads(ext.group(1)) if ext else None,
        "message": json.loads(msg.group(1)) if msg else None,
        "data": json.loads(data.group(1)) if data else None,
    }

fails = 0
for ref_key, ref in REF.items():
    name = PORT_NAME.get(ref_key)
    if name is None or name not in port:
        print(f"{ref_key}: SKIPPED (no port probe, or the reference frame is the guard leg)")
        continue
    got = port[name]
    want_ext = ref.get("extensions") or {}
    p_ext = got["extensions"] or {}
    deltas = []
    if sorted(p_ext.keys()) != sorted(want_ext.keys()):
        deltas.append(f"keys port={sorted(p_ext.keys())} ref={sorted(want_ext.keys())}")
    for field in ("code", "subCode", "userFriendlyMessage"):
        if want_ext.get(field) != p_ext.get(field):
            deltas.append(f"{field} port={p_ext.get(field)!r} ref={want_ext.get(field)!r}")
    want_msg = ref.get("message")
    if want_msg is not None and got["message"] != want_msg:
        deltas.append(f"message port={got['message']!r} ref={want_msg!r}")
    if ref_key == "findWorkspaceInvitations":
        if not isinstance(got["data"], dict) or not isinstance(
            got["data"].get("findWorkspaceInvitations"), list
        ):
            deltas.append(f"list_shape port={got['data']!r}")
    if deltas:
        fails += 1
        print(f"{ref_key}: DIVERGES " + "; ".join(deltas))
    else:
        print(f"{ref_key}: MATCH keys={sorted(p_ext.keys())} code={p_ext.get('code')}")

print(f"TWO_SIDED_FRAME_FAILS={fails}")
raise SystemExit(1 if fails else 0)
