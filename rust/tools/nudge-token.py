import json
import os
import re
import urllib.error
import urllib.request

env = dict(l.strip().split("=", 1) for l in open("/tmp/nudge-server.env") if "=" in l)
creds = json.load(open("/tmp/nudge-parity-creds.json"))
origin = (os.environ.get("NUDGE_ORIGIN") or creds["origin"]).rstrip("/")


def post(path, payload):
    req = urllib.request.Request(
        origin + path,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"_http": e.code, "_body": e.read()[:300].decode("utf8", "replace")}


first = post(
    "/auth/login-token",
    {
        "email": creds["email"],
        "password": creds["password"],
        "workspaceId": "aa77ebe9-93b9-421f-9b26-90f16b9043af",
    },
)
login_token = first.get("loginToken")
if not login_token:
    print("login-token failed:", json.dumps(first)[:200])
    raise SystemExit(1)
second = post(
    "/auth/tokens",
    {"loginToken": login_token, "workspaceId": "aa77ebe9-93b9-421f-9b26-90f16b9043af"},
)
access = second.get("accessToken")
if not access:
    print("token exchange failed:", json.dumps(second)[:200])
    raise SystemExit(1)
out = {"origin": origin, "token": access, "workspaceId": "aa77ebe9-93b9-421f-9b26-90f16b9043af"}
target = os.environ.get("NUDGE_TOKEN_OUT", "/tmp/nudge-token-mine.json")
json.dump(out, open(target, "w"))
print("nudge token ok, len:", len(access), "written to", target)
