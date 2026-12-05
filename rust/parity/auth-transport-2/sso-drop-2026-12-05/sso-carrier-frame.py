import json
import subprocess
import sys

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:" + (sys.argv[1] if len(sys.argv) > 1 else "3043")
HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
BOGUS = "a" * 64

QUERY = (
    "mutation { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: \"%s\") "
    "{ tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }" % BOGUS
)


def call(url, headers, data=None, method="POST"):
    argv = ["curl", "-sS", "-m", "25", "-D", "-", "-o", "-", "-w", "\n==HTTP=%{http_code}=", "-X", method, url]
    for h in headers:
        argv += ["-H", h]
    if data is not None:
        argv += ["--data-binary", data]
    raw = subprocess.run(argv, capture_output=True, text=True).stdout.replace("\r\n", "\n")
    marker = "\n==HTTP="
    head, _, tail = raw.rpartition(marker)
    status = tail.strip() or "000"
    body_head, sep, body = head.partition("\n\n")
    if not sep:
        body = ""
    lines = [l for l in body_head.split("\n") if l and not l.startswith("HTTP/")]
    ctype = ""
    cookies = []
    for line in lines:
        low = line.lower()
        if low.startswith("content-type:"):
            ctype = line.split(":", 1)[1].strip()
        if low.startswith("set-cookie:"):
            cookies.append(line.split(":", 1)[1].split(";")[0].strip())
    return status, ctype, cookies, body


def frame(kind, status, ctype, cookies, body):
    out = {"kind": kind, "status": status, "contentType": ctype, "setCookie": cookies, "body": body[:400]}
    try:
        parsed = json.loads(body)
        errs = parsed.get("errors") or []
        if errs:
            ext = errs[0].get("extensions") or {}
            out["code"] = ext.get("code")
            out["subCode"] = ext.get("subCode")
            out["message"] = errs[0].get("message")
    except Exception:
        pass
    return out


def show(label, f):
    print("%-34s http=%s code=%s subCode=%s setCookie=%s ctype=%s"
          % (label, f["status"], f.get("code", "-"), f.get("subCode", "-"),
             ",".join(f["setCookie"]) or "-", f["contentType"] or "-"))
    print("     body: %s" % f["body"].replace("\n", " ")[:220])


print("QUERY: %s" % QUERY[:120])
print()
print("--- the REST path the reference never served, now dropped on the port")
for side, base in (("reference", REF), ("port", PORT)):
    st, ct, ck, body = call(base + "/auth/sso/exchange-token",
                            ["content-type: application/json"], "{\"ssoExchangeToken\":\"" + BOGUS + "\"}")
    show(side + " POST /auth/sso/exchange-token", frame("rest", st, ct, ck, body))

print()
print("--- the carrier root that carries the flow now")
payload = json.dumps({"query": QUERY})
for side, base, headers in (
    ("reference", REF, ["content-type: application/json", "origin: http://" + HOST]),
    ("port", PORT, ["content-type: application/json"]),
):
    st, ct, ck, body = call(base + "/metadata", headers, payload)
    show(side + " /metadata getAuthTokensFromSSOExchangeToken", frame("carrier", st, ct, ck, body))

print()
print("NOTE the redeem-success leg cannot be captured on the reference: minting an SSO exchange")
print("     token means writing a row to core.\"appToken\" there, and twenty-ref is read-only. The")
print("     port-side success leg is therefore one-sided and is proved by the e2e battery instead.")
