#!/usr/bin/env python3
"""Per-row carrier readiness for the published `rest-route-extra` rows.

For each registered /auth path this answers the three questions that decide whether the row can be
dropped today, in the shape the fleet already requires (auth/routes.rs:268-388 — a drop pin asserts the
registration is gone, the handler is gone, AND the metadata dispatch arm exists):

  1. which metadata root carries it (`build-rest-route-artifact.py`'s OPS map),
  2. is that root ARMED in `metadata/api/handlers.rs` (a real dispatch arm, not a schema declaration),
  3. does the REST handler emit a Set-Cookie (the session family, which the plane cannot do today).

Read-only: it greps tracked files, never builds, never touches the reference.
"""
import os
import re
import subprocess

WT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True,
                    text=True).stdout.strip()
AUTH = os.path.join(WT, "rust/crates/server/src/auth")
HANDLERS = os.path.join(WT, "rust/crates/server/src/metadata/api/handlers.rs")


def read(path):
    with open(path, errors="replace") as handle:
        return handle.read()


def product(source):
    return source.split("#[cfg(test)]")[0]


handlers = {name: product(read(os.path.join(AUTH, name)))
            for name in sorted(os.listdir(AUTH)) if name.endswith(".rs")}
carrier = read(HANDLERS)

artifact = read(os.path.join(WT, "rust/tools/build-rest-route-artifact.py"))
ops_block = artifact[artifact.index("OPS = {"):artifact.index("NO_EQUIVALENT = {")]
ops = dict(re.findall(r'"(/auth/[^"]+)": "([^"]+)"', ops_block))
no_equiv = dict(re.findall(r'"(/auth/[^"]+)": "([^"]+)"',
                           artifact[artifact.index("NO_EQUIVALENT = {"):]))

# A dispatch arm looks like `NAME_FIELD => handler(`, `"root" => handler(`, `"root" if ctx.is_query =>`
# or `NAME_FIELD => {`. Only the PRODUCT region counts: a name inside a test's assertion string is a
# claim about the carrier, not the carrier. A name sitting in PUBLIC_AUTH_ROOT_FIELDS or in the schema
# tables is a declaration, not an arm.
carrier_product = product(carrier)
arms = {}
for m in re.finditer(r'^\s*\(?"?([A-Za-z][A-Za-z0-9_]*)"?\s*(?:if [^=]+?)?=>\s*(?:\{|\w)',
                     carrier_product, re.M):
    arms.setdefault(m.group(1), carrier_product[:m.start()].count("\n") + 1)
consts = dict(re.findall(r'pub const ([A-Z0-9_]+): &str = "([A-Za-z0-9_]+)";', carrier_product))
for const, line in list(arms.items()):
    if const in consts:
        arms.setdefault(consts[const], line)

mounted = {}
for name, body in handlers.items():
    for m in re.finditer(r"\.route\(", body):
        tail = body[m.end():m.end() + 320].split(".route(")[0]
        pm = re.match(r'\s*"(/auth/[^"]+)",', tail)
        if not pm:
            continue
        verbs = re.findall(r"\b(get|post|put|delete|patch)\(([\w:]+)\)", tail[pm.end():])
        mounted[pm.group(1)] = (name, ",".join(v for v, _ in verbs),
                                verbs[0][1].split("::")[-1] if verbs else "?")

LEDGER = os.environ.get("LEDGER_MD", "/tmp/main-UI_PARITY.md")
ledger_rows = re.findall(r"reference cannot route (/auth/\S+)", read(LEDGER))
mounted = {p: v for p, v in mounted.items() if p in ledger_rows}

print("=== carrier readiness for the %d published `rest-route-extra` rows (%s) ==="
      % (len(mounted), os.path.basename(LEDGER)))
print("%-34s %-52s %-22s %-8s %s" % ("path", "carrier root", "arm?", "cookie?", "rest handler"))
cookie_paths = []
unarmed_paths = []
armed_paths = []
for path, (fname, verb, handler) in sorted(mounted.items()):
    root = ops.get(path, "(no root in OPS)")
    if path in no_equiv:
        armed = "NO ROOT"
        unarmed_paths.append(path)
    elif path not in ops:
        armed = "-"
        unarmed_paths.append(path)
    elif root in arms:
        armed = "ARMED@handlers.rs:%d" % arms[root]
        armed_paths.append(path)
    else:
        armed = "unarmed"
        unarmed_paths.append(path)
    body = handlers[fname]
    fn_at = re.search(r"async fn %s\(" % re.escape(handler), body)
    region = body[fn_at.start():] if fn_at else ""
    nxt = re.search(r"\n(?:pub )?async fn |\nfn ", region[1:])
    region = region[: nxt.start() + 1] if nxt else region
    emits = bool(re.search(r"session_cookie_value|issue_session_for_token_pair|"
                           r"session_cookie_clear_values|impersonator_cookie_value", region))
    cookie = "COOKIE" if emits else "-"
    if emits:
        cookie_paths.append(path)
    print("%-34s %-52s %-10s %-8s %s:%s(%s)"
          % (path, root, armed, cookie, fname, verb, handler))

print()
print("cookie-emitting paths (%d): %s" % (len(cookie_paths), ", ".join(cookie_paths)))
print("unarmed carrier root (%d): %s" % (len(unarmed_paths), ", ".join(unarmed_paths)))
print("armed carrier root (%d): %s" % (len(armed_paths), ", ".join(armed_paths)))
print()
ready = [p for p in armed_paths if p not in cookie_paths]
blocked_cookie = [p for p in armed_paths if p in cookie_paths]
print("DROPPABLE TODAY (carrier armed, no Set-Cookie surface) %d: %s" % (len(ready), ", ".join(sorted(ready))))
print("BLOCKED ON THE PLANE'S Set-Cookie %d: %s" % (len(blocked_cookie), ", ".join(sorted(blocked_cookie))))
print("BLOCKED ON AN UNARMED ROOT %d: %s" % (len(unarmed_paths), ", ".join(sorted(unarmed_paths))))
print()
print("=== the reference's REST /auth surface (upstream controllers) ===")
print("only the SSO callbacks: google / microsoft / google-apis / microsoft-apis / oidc / saml /"
      " oauth-propagator / apps connection-providers (twenty-2610 packages/twenty-server/src/"
      "engine/core-modules/auth/controllers/*.controller.ts) — no POST sign-up, tokens, token,"
      " sign-out, workspace, impersonate, otp or api-keys route.")
