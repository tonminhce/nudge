#!/usr/bin/env python3
"""Score every registered REST /auth path against its metadata carrier.

For each path the router actually mounts, this reports: the registration site and the verbs it
mounts, the root the instrument maps it to, whether that root has a dispatch arm (and on which line)
or only a declared SDL shape, whether the carrier reaches the same auth service as the REST handler,
which arguments each side reads, whether the REST handler is one of the port's session-cookie
vehicles (the metadata dispatch plane takes no headers, so a cookie-bound contract has no carrier
home), and how many tool legs call the path.

Read-only: it opens files, never writes them. Usage: python3 carrier-equivalence.py [--rev HEAD]
"""
import re
import subprocess
import sys
import os

_HERE = os.path.dirname(os.path.abspath(__file__))
WT = subprocess.run(["git", "-C", _HERE, "rev-parse", "--show-toplevel"],
                    capture_output=True, text=True).stdout.strip()
SERVER = "rust/crates/server/src"
ROUTERS = ["auth/routes.rs", "auth/account_tokens.rs", "auth/two_factor.rs", "auth/sso.rs",
           "auth/workspace_lifecycle.rs"]
TOOL_MAP = "rust/tools/build-rest-route-artifact.py"
COOKIES = ("issue_session_for_token_pair", "session_cookie_clear_values", "extract_session_token",
           "impersonator_cookie_clear_values")
VERB = re.compile(r"\b(post|get|put|delete)\(([A-Za-z0-9_:]+)\)")

rev = "HEAD"
if "--rev" in sys.argv:
    rev = sys.argv[sys.argv.index("--rev") + 1]


def show(path):
    return subprocess.run(["git", "-C", WT, "show", "%s:%s" % (rev, path)],
                          capture_output=True, text=True).stdout


def blob(text):
    return text.split("#[cfg(test)]")[0]


def fn_body(text, name):
    """Return (start_line, body) for `fn name(` found in text, brace-matched."""
    lines = text.splitlines()
    pat = re.compile(r"^(?:pub(?:\([a-z]+\))? )?(?:async )?fn %s\s*\(" % re.escape(name))
    start = None
    for i, line in enumerate(lines):
        if pat.search(line):
            start = i
            break
    if start is None:
        return None, ""
    depth = 0
    seen = False
    for i in range(start, len(lines)):
        depth += lines[i].count("{") - lines[i].count("}")
        if "{" in lines[i]:
            seen = True
        if seen and depth == 0:
            return start + 1, "\n".join(lines[start:i + 1])
    return start + 1, "\n".join(lines[start:])


def registrations(text):
    """(path, line_no, [(verb, handler), ...]) for every .route(...) the product region mounts."""
    product = blob(text)
    lines = product.splitlines()
    out = []
    for i, line in enumerate(lines):
        if ".route(" not in line:
            continue
        same_line = re.search(r'"(/auth[^"]*)"', lines[i])
        joined = " ".join(lines[i:i + (1 if same_line else 4)])
        pm = re.search(r'"(/auth[^"]*)"', joined)
        if not pm:
            continue
        verbs = VERB.findall(joined)
        out.append((pm.group(1), i + 1, [v for v in verbs if v[1] != "router"]))
    merged = {}
    order = []
    for path, line, verbs in out:
        if path not in merged:
            merged[path] = (line, [])
            order.append(path)
        for v in verbs:
            if v not in merged[path][1]:
                merged[path][1].append(v)
    return [(p, merged[p][0], merged[p][1]) for p in order]


GUARD = re.compile(r"\b(assert_[a-z0-9_]+)\(")


def guards(text, module):
    """The refusals a body enforces: an assert_* call or an impersonation-login-token branch.

    One hop through the router module counts, so a guard the carrier reaches via the shared service
    function is carried rather than reported as rest-only.
    """
    found = set(GUARD.findall(text))
    if "AuthProvider::Impersonation" in text:
        found.add("impersonation-login-token")
    for fname in set(re.findall(r"\b([a-z_][a-z0-9_]*)\(", text)):
        _, body = fn_body(module, fname)
        if body:
            found |= set(GUARD.findall(body))
            if "AuthProvider::Impersonation" in body:
                found.add("impersonation-login-token")
    return found


def tool_map():
    text = show(TOOL_MAP)
    body = text[text.find("OPS"):] if "OPS" in text else text
    return dict(re.findall(r'"(/auth/[^"]+)"\s*:\s*"([A-Za-z]+)"', body))


def declared_shape(root, service):
    m = re.search(r'StubRoot\s*\{[^}]*name:\s*"%s"[^}]*return_type:\s*"([^"]+)"' % re.escape(root),
                  service, re.S)
    return m.group(1) if m else None


def carrier_state(root, handlers):
    consts = [m.group(1) for m in re.finditer(r'(?:pub )?const ([A-Z0-9_]+): &str = "%s";'
                                              % re.escape(root), handlers)]
    arm_line = None
    arm_form = None
    lines = handlers.splitlines()
    for i, line in enumerate(lines):
        if any(re.search(r"\b%s\s*=>" % c, line) for c in consts):
            arm_form, arm_line = "const %s =>" % next(c for c in consts
                                                      if re.search(r"\b%s\s*=>" % c, line)), i + 1
            break
        if re.search(r'"%s"(?:\s+if[^=]*)?\s*=>' % re.escape(root), line):
            arm_form, arm_line = "string form", i + 1
            break
    public = False
    m = re.search(r"PUBLIC_AUTH_ROOT_FIELDS[^=]*=[^;]*;", handlers, re.S)
    if m:
        region = m.group(0)
        public = root in region or any(c in region for c in consts)
    return arm_form, arm_line, public, consts


def carrier_fn(root, handlers):
    lines = handlers.splitlines()
    consts = [m.group(1) for m in re.finditer(r'(?:pub )?const ([A-Z0-9_]+): &str = "%s";'
                                              % re.escape(root), handlers)]
    for i, line in enumerate(lines):
        keyed = any(re.search(r"\b%s\s*=>" % c, line) for c in consts) or \
            re.search(r'"%s"(?:\s+if[^=]*)?\s*=>' % re.escape(root), line)
        if keyed:
            window = " ".join(lines[i:i + 3])
            m = re.search(r"=>\s*\{?\s*(?:async\s+)?([a-z_0-9]+)\(", window)
            if m:
                return m.group(1)
    return None


def camel(name):
    head, *rest = name.split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def guess_root(handler, mapping, path, handlers, service):
    cand = camel(handler)
    known = re.search(r'(?:const [A-Z0-9_]+: &str = )?"%s"' % re.escape(cand), handlers) or \
        re.search(r'name:\s*"%s"' % re.escape(cand), service)
    if known:
        return cand
    return mapping.get(path)


def calls(text):
    return sorted(set(re.findall(r"[a-z_][a-z_0-9]{3,}\(", text)))


def services(text):
    return sorted(set(re.findall(r"(?:crate::auth::)?(?:service|session|tokens)::([a-z_0-9]+)\(",
                                 text)))


def args_read(text):
    return sorted(set(re.findall(
        r'(?:public_argument_text|public_argument_json|checked_argument_text|argument_text|argument)'
        r'\([^;]*?,\s*"([a-zA-Z][A-Za-z0-9]*)"\)', text)))


def dto_fields(text, name):
    m = re.search(r"struct %s\s*\{(.{0,900}?)\n\}" % re.escape(name), text, re.S)
    if not m:
        return []
    return sorted(set(re.findall(r"^\s*(?:pub )?([a-z_0-9]+):", m.group(1), re.M)))


def whole_token(text, path):
    """True when `path` appears as a complete path token, not as the prefix of a longer one.

    A plain substring match made `/auth/workspace` inherit every `/auth/workspace-invitations`,
    `/auth/workspace/activate` and `/auth/workspace-*` line (it reported 30 legs where the path has 6),
    which reads as "this row has heavy suite coverage" for the shortest name in a family.
    """
    for m in re.finditer(re.escape(path), text):
        before = text[:m.start()][-1:]
        after = text[m.end():m.end() + 1]
        if before in ("/", "-", "_", "{"):
            continue
        if after and re.match(r"[A-Za-z0-9_/{}.-]", after):
            continue
        return True
    return False


def legs(path):
    hits = subprocess.run(["git", "-C", WT, "grep", "-n", path, rev, "--", "rust/tools"],
                          capture_output=True, text=True).stdout
    suite = 0
    instrument = 0
    for line in hits.splitlines():
        parts = line.split(":")
        if len(parts) < 3:
            continue
        if not whole_token(":".join(parts[2:]), path):
            continue
        if "build-rest-route-artifact.py" in parts[1] or "api-surface-diff.py" in parts[1]:
            instrument += 1
        else:
            suite += 1
    return suite, instrument


handlers = show("%s/metadata/api/handlers.rs" % SERVER)
service = show("%s/metadata/api/service.rs" % SERVER)
mapping = tool_map()
short = subprocess.run(["git", "-C", WT, "rev-parse", "--short", rev],
                       capture_output=True, text=True).stdout.strip()
print("=== carrier equivalence census on %s (%s)" % (rev, short))
print("=== metadata dispatch plane header access: handlers.rs HeaderMap count = %d"
      % handlers.count("HeaderMap"))
print("=== a cookie-bound contract can only live on a REST handler; the carrier signature is"
      " (state, selection, variables) or (ctx), never (headers)")
print()

rows = []
for rel in ROUTERS:
    text = show("%s/%s" % (SERVER, rel))
    regs = registrations(text)
    if not regs:
        continue
    print("--- %s" % rel)
    for path, line, verbs in regs:
        handlers_list = [h for _, h in verbs]
        rest_body = "\n".join(fn_body(blob(text), h)[1] for h in handlers_list)
        cookie = [c for c in COOKIES if c in rest_body]
        suite_legs, inst_legs = legs(path)
        root = mapping.get(path)
        verb_rows = []
        for verb, h in verbs:
            vr = guess_root(h, mapping, path, handlers, service)
            va, vline, vpublic, _ = carrier_state(vr, handlers) if vr else (None, None, False, [])
            vcfn = carrier_fn(vr, handlers) if vr else None
            verb_rows.append((verb, h, vr, va, vline, vcfn))
        print("  %-34s :%-5s verbs=%s" % (path, line,
                                          ",".join("%s(%s)" % (v, h) for v, h in verbs) or "?"))
        print("      suite_legs=%d instrument_legs=%d rest_cookie_surface=%s"
              % (suite_legs, inst_legs, ",".join(cookie) or "none"))
        if not root:
            print("      verdict=CARRY  no root in the instrument's OPS map, so no carrier exists")
            rows.append((path, "CARRY", "no mapped root"))
            continue
        arm_form, arm_line, public, consts = carrier_state(root, handlers)
        shape = declared_shape(root, service)
        cfn = carrier_fn(root, handlers)
        cbody = fn_body(handlers, cfn)[1] if cfn else ""
        shared = sorted(set(services(rest_body)) & set(services(cbody)))
        gap = sorted(set(services(rest_body)) - set(services(cbody)))
        dto = []
        for dname in re.findall(r"Json\((?:input|body|[a-z_]+)\): Json<([A-Za-z0-9_.]+)>", rest_body):
            dto += dto_fields(text, dname.split(".")[-1])
            dto += dto_fields(show("%s/auth/service.rs" % SERVER), dname.split(".")[-1])
        print("      carrier=%s arm=%s line=%s public_auth_root=%s declared_return=%s"
              % (root, arm_form or "NONE", arm_line or "-", public, shape or "-"))
        print("      carrier_fn=%s shared_service=%s rest_only_service=%s"
              % (cfn or "-", ",".join(shared) or "NONE", ",".join(gap) or "NONE"))
        print("      rest_dto_fields=%s carrier_args=%s"
              % (",".join(sorted(set(dto))) or "-", ",".join(args_read(cbody)) or "-"))
        rest_guards = guards(rest_body, blob(text))
        carrier_guards = guards(cbody, blob(text)) if cbody else set()
        guard_gap = sorted(rest_guards - carrier_guards)
        print("      rest_guards=%s carrier_guards=%s"
              % (",".join(sorted(rest_guards)) or "none",
                 ",".join(sorted(carrier_guards)) or "none"))
        reason = []
        if not arm_form:
            reason.append("root has no dispatch arm (%s), only the declared shape %s"
                          % ("public" if public else "private", shape or "undeclared"))
        if not cbody:
            reason.append("carrier function not resolvable")
        if gap:
            reason.append("rest-only behaviour %s" % ",".join(gap))
        if dto:
            missing = sorted(set(dto) - set(args_read(cbody)))
            if missing:
                reason.append("carrier reads no %s argument" % ",".join(missing))
        if not arm_form or not cbody:
            print("      verdict=CARRY  %s" % "; ".join(reason))
            rows.append((path, "CARRY", "; ".join(reason)))
            continue
        uncarried_pre = ["%s %s->%s" % (v, h, r or "no root") for v, h, r, a, l, f in verb_rows
                         if r is None or a is None]
        if uncarried_pre:
            print("      verdict=CARRY  %d of %d mounted verbs have no armed root: %s"
                  % (len(uncarried_pre), len(verb_rows), "; ".join(uncarried_pre)))
            rows.append((path, "CARRY", "verb without an armed carrier"))
            continue
        if cookie:
            print("      verdict=CARRY-COOKIE  armed carrier for the token contract, but the rest"
                  " handler is the sole vehicle for %s" % ",".join(cookie))
            rows.append((path, "CARRY-COOKIE", "no header access on the metadata plane"))
            continue
        if guard_gap:
            print("      verdict=CARRY-GUARD  the carrier never enforces %s, so the rest handler is"
                  " still the only place the refusal happens" % ",".join(guard_gap))
            rows.append((path, "CARRY-GUARD", "carrier enforces none of %s" % ",".join(guard_gap)))
            continue
        uncarried = ["%s %s->%s" % (v, h, r or "no root") for v, h, r, a, l, f in verb_rows
                     if r is None or a is None]
        if uncarried:
            print("      verdict=CARRY  %d of %d mounted verbs have no armed root: %s"
                  % (len(uncarried), len(verb_rows), "; ".join(uncarried)))
            rows.append((path, "CARRY", "verb without an armed carrier: %s" % "; ".join(uncarried)))
            continue
        print("      carrier_calls=%s" % ",".join(calls(cbody)[:12]))
        print("      verdict=DROP  every mounted verb has an armed carrier reaching the behaviour")
        rows.append((path, "DROP", ""))
    print()

print("=== scored paths: %d" % len(rows))
for state in ("DROP", "CARRY-COOKIE", "CARRY-GUARD", "CARRY"):
    n = sum(1 for r in rows if r[1] == state)
    print("    %-13s %d" % (state, n))
