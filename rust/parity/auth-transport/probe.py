import json
import urllib.error
import urllib.request
from datetime import date

REFERENCE_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
PROBES = [
    ('query', '{checkUserExists(email:"nobody@example.com"){exists}}'),
    ('mutation', '{checkUserExists(email:"nobody@example.com"){exists}}'),
    ('query', '{validatePasswordResetToken(token:"deadbeef"){status}}'),
    ('mutation', '{validatePasswordResetToken(token:"deadbeef"){status}}'),
    ('query', '{findWorkspaceFromInviteHash(inviteHash:"deadbeef"){id}}'),
    ('query', '{findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id}}'),
    ('mutation', '{signUp(email:"nobody@example.com"){__typename}}'),
    ('mutation', '{signUp(email:"nobody@example.com",password:"x"){__typename}}'),
]


def answer(raw):
    try:
        payload = json.loads(raw)
    except Exception:
        return "RAW  " + raw.decode("utf8", "replace")[:110]
    if "errors" in payload:
        return "ERR  " + payload["errors"][0]["message"][:120]
    return "DATA " + json.dumps(payload.get("data"))[:110]


def post(base, headers, endpoint, query):
    request = urllib.request.Request(
        base + endpoint,
        data=json.dumps({"query": query}).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        return urllib.request.urlopen(request, timeout=15).read()
    except urllib.error.HTTPError as error:
        return error.read()
    except Exception as error:
        return str(error).encode()


def main():
    lines = [
        f"# Auth root verb matrix, reference :3001 vs port :3000, captured {date.today()}",
        "# repro: python3 rust/parity/auth-transport/probe.py",
        "# reference is READ-ONLY: every probe stops at validation or auth, no resolver writes",
        "",
    ]
    for label, base, headers in [
        ("REFERENCE", "http://127.0.0.1:3001", {"Host": REFERENCE_HOST}),
        ("PORT", "http://127.0.0.1:3000", {}),
    ]:
        for endpoint in ["/metadata", "/graphql"]:
            lines.append(f"== {label} {endpoint}")
            for verb, query in PROBES:
                full = verb + query
                result = answer(post(base, headers, endpoint, full))
                lines.append(f"  {full[:74]:74s} -> {result}")
            lines.append("")
    text = "\n".join(lines)
    with open("rust/parity/auth-transport/verb-matrix.txt", "w") as handle:
        handle.write(text)
    print(text)


if __name__ == "__main__":
    main()
