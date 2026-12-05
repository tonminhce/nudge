import json
import os
import subprocess
import sys

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3061"
ORIGIN = "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
D = os.path.dirname(os.path.abspath(__file__))

PATHS = [
    ("/auth/impersonate", ["POST"]),
    ("/auth/impersonation/tokens", ["POST"]),
    ("/auth/otp/backup-codes", ["POST"]),
    ("/auth/otp/provision", ["POST"]),
    ("/auth/otp/recovery/generate", ["POST"]),
    ("/auth/otp/recovery/tokens", ["POST"]),
    ("/auth/otp/tokens", ["POST"]),
    ("/auth/otp/verify", ["POST"]),
    ("/auth/sign-out", ["POST"]),
    ("/auth/sign-up", ["POST"]),
    ("/auth/sso/exchange-token", ["POST"]),
    ("/auth/stop-impersonation", ["POST"]),
    ("/auth/token", ["POST"]),
    ("/auth/tokens", ["POST"]),
    ("/auth/workspace", ["POST"]),
    ("/auth/workspace-invitations", ["POST", "GET"]),
    ("/auth/workspace-invitations/accept", ["POST"]),
    ("/auth/workspace/activate", ["POST"]),
]

# Every payload is invalid by construction: an empty object cannot satisfy any of these handlers'
# required fields, so neither side persists anything. The reference is read-only and stays untouched.
BODY = "{}"


def call(base, method, path, opt_in):
    args = ["curl", "-sS", "-m", "20", "-X", method, base + path,
            "-H", "content-type: application/json", "-H", "origin: " + ORIGIN, "-D", "-"]
    if opt_in:
        args += ["-H", "x-twenty-session-cookie: true"]
    if method == "POST":
        args += ["-d", BODY]
    out = subprocess.run(args, capture_output=True, text=True)
    # curl's header dump arrives with CRLF endings, which subprocess' universal-newline decoding
    # rewrites to LF before we see it: split on LF, otherwise every leg reads as status 000.
    raw = out.stdout.replace("\r\n", "\n")
    head, _, payload = raw.partition("\n\n")
    lines = [l for l in head.split("\n") if l]
    status = lines[0].split(" ", 2)[1] if lines and lines[0].startswith("HTTP/") else "000"
    names = sorted({l.split(":")[0].lower() for l in lines[1:] if ":" in l})
    cookies = [l.split(":", 1)[1].strip().split("=")[0] for l in lines[1:]
               if l.lower().startswith("set-cookie")]
    return {"status": status, "content_type": next((l.split(":", 1)[1].strip()
            for l in lines[1:] if l.lower().startswith("content-type")), ""),
            "set_cookie_names": cookies, "body": " ".join(payload.split())[:170]}


rows = []
for path, verbs in PATHS:
    for verb in verbs:
        for opt_in in (False, True):
            rows.append({"path": path, "method": verb, "opt_in": opt_in,
                         "ref": call(REF, verb, path, opt_in),
                         "port": call(PORT, verb, path, opt_in)})

with open(os.path.join(D, "two-sided-capture.json"), "w") as handle:
    json.dump(rows, handle, indent=1, sort_keys=True)

# A parser that silently loses the header block reads every leg as 000, which then compares equal on
# both sides and reports a perfectly green run. Refuse to score anything in that state.
if all(r[side]["status"] == "000" for r in rows for side in ("ref", "port")):
    print("INSTRUMENT_ERROR: no leg parsed a status, the capture is not a measurement")
    sys.exit(3)

equal = []
diverge = []
print("%-34s %-5s %-6s %-9s %-9s %-16s %-16s %s" % (
    "path", "verb", "optin", "ref", "port", "ref cookie", "port cookie", "verdict"))
for r in rows:
    same = (r["ref"]["status"] == r["port"]["status"]
            and r["ref"]["content_type"] == r["port"]["content_type"]
            and r["ref"]["set_cookie_names"] == r["port"]["set_cookie_names"]
            and r["ref"]["body"] == r["port"]["body"])
    verdict = "EQUAL" if same else "DIVERGES"
    (equal if same else diverge).append(r)
    print("%-34s %-5s %-6s %-9s %-9s %-16s %-16s %s" % (
        r["path"], r["method"], "yes" if r["opt_in"] else "no", r["ref"]["status"],
        r["port"]["status"], ",".join(r["ref"]["set_cookie_names"]) or "-",
        ",".join(r["port"]["set_cookie_names"]) or "-", verdict))

print()
print("legs=%d equal=%d diverges=%d" % (len(rows), len(equal), len(diverge)))
paths_equal = {r["path"] for r in equal}
paths_all_equal = {p for p, _v in PATHS} - {r["path"] for r in diverge}
print("paths where every leg already matches the reference: %d -> %s"
      % (len(paths_all_equal), ", ".join(sorted(paths_all_equal))))
cookie_rows = sorted({r["path"] for r in rows if r["port"]["set_cookie_names"]})
print("paths where the PORT sets a cookie on any leg: %d -> %s"
      % (len(cookie_rows), ", ".join(cookie_rows)))
ref_cookie = sorted({r["path"] for r in rows if r["ref"]["set_cookie_names"]})
print("paths where the REFERENCE sets a cookie on any leg: %d -> %s"
      % (len(ref_cookie), ", ".join(ref_cookie)))
