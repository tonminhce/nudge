import re
import subprocess

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
RUST = WT + "/rust"

handlers = open(RUST + "/crates/server/src/metadata/api/handlers.rs").read()
consts = dict(re.findall(r"pub const (\w+): &str = \"([^\"]+)\"", handlers))

pub_start = handlers.index("pub async fn dispatch_public(")
pub_block = handlers[pub_start: handlers.index("match result {", pub_start)]
public_arms = set()
for m in re.finditer(r"^\s{8}([A-Z_][A-Z0-9_]*|\"([a-zA-Z][\w]*)\") =>", pub_block, re.M):
    public_arms.add(m.group(2) or consts.get(m.group(1), m.group(1)))

auth_arms = set()
for m in re.finditer(r"\"([a-zA-Z][\w]*)\" if ctx\.is_(?:query|mutation)", handlers):
    auth_arms.add(m.group(1))
for m in re.finditer(r"^\s{8}([A-Z_][A-Z0-9_]*)(?: if [^=]+)? =>", handlers, re.M):
    if m.group(1) in consts:
        auth_arms.add(consts[m.group(1)])

service = open(RUST + "/crates/server/src/metadata/api/service.rs").read()
stub_at = {}
for m in re.finditer(r"name: \"([a-zA-Z][\w]*)\",", service):
    stub_at.setdefault(m.group(1), service[: m.start()].count("\n") + 1)

builder = open(RUST + "/tools/build-rest-route-artifact.py").read()
ops_block = builder[builder.index("OPS = {"): builder.index("NO_EQUIVALENT = {")]
ops = dict((m.group(1), m.group(2)) for m in re.finditer(r"\"(/[^\"]+)\": \"(\w+)\"", ops_block))
no_equiv = dict((m.group(1), m.group(2)) for m in re.finditer(
    r"\"(/[^\"]+)\": \"([^\"]+)\"", builder[builder.index("NO_EQUIVALENT = {"):]))

files = subprocess.run(["git", "-C", WT, "ls-files", "rust/crates/server/src/auth"],
                       capture_output=True, text=True).stdout.split()
registrations = {}
handlers_by_path = {}
for f in files:
    if not f.endswith(".rs"):
        continue
    src = open(RUST + "/" + f.replace("rust/", "", 1) if f.startswith("rust/") else WT + "/" + f).read()
    for m in re.finditer(r"\.route\(\s*\"(/auth[^\"]*)\"(?:\s*,\s*(?:get|post)\((\w+)\))?", src):
        registrations.setdefault(m.group(1), []).append(
            (f.split("/")[-1], src[: m.start()].count("\n") + 1))
        if m.group(2):
            handlers_by_path[m.group(1)] = m.group(2)


def cookie_borne(fn):
    m = re.search(r"async fn " + re.escape(fn) + r"\((?:[^()]|\([^()]*\))*\) -> [^{]*\{(.*?)\n\}",
                  tf, re.S)
    if not m:
        return "?"
    body = m.group(1)
    return "COOKIE" if re.search(r"Set-Cookie|set_cookie|insert\(|append\(", body, re.I) else "json"

print("measured: dispatch_public_arms=%d authenticated_arms=%d stub_names=%d ops_table=%d registrations=%d"
      % (len(public_arms), len(auth_arms), len(stub_at), len(ops), len(registrations)))

closeable, blocked_carrier, blocked_caller, no_root = [], [], [], []
tf = open(RUST + "/crates/server/src/auth/two_factor.rs").read()
tf += open(RUST + "/crates/server/src/auth/routes.rs").read()
tf += open(RUST + "/crates/server/src/auth/workspace_lifecycle.rs").read()
tf += open(RUST + "/crates/server/src/auth/account_tokens.rs").read()
tf += open(RUST + "/crates/server/src/auth/api_keys.rs").read()
tf += open(RUST + "/crates/server/src/auth/sso.rs").read()
for path in sorted(registrations):
    root = ops.get(path)
    boundary = re.compile(re.escape(path) + r"(?![\w/\-])")
    prod = subprocess.run(["grep", "-rn", path, "crates/front-app/src", "crates/front-core/src",
                           "crates/front-ui/src"], cwd=RUST, capture_output=True, text=True).stdout
    prod = [l for l in prod.splitlines() if l and boundary.search(l)]
    ci = subprocess.run(["grep", "-rn", path, "tools/e2e", "tools/auth-e2e.sh"], cwd=RUST,
                        capture_output=True, text=True).stdout
    ci = [l for l in ci.splitlines()
          if boundary.search(l)
          and re.search(r"[:\s](post_cookie_flow|get_cookie_flow|post_json|meta_post|md_\w+|post|get|curl)\s", l)]
    if root is None:
        cls = "NO-ROOT-IN-OPS-TABLE"
        (no_equiv.get(path) and no_root.append((path, "NO_EQUIVALENT"))) or no_root.append((path, cls))
        continue
    has_arm = root in public_arms or root in auth_arms
    site = "stub service.rs:%d" % stub_at[root] if root in stub_at else "not-in-stub-table"
    borne = cookie_borne(handlers_by_path.get(path, ""))
    line = "%-34s root=%-52s %s %-28s product=%d ci_legs=%d transport=%s" % (
        path, root, "ARM" if has_arm else "no-arm", site, len(prod), len(ci), borne)
    print(line)
    if not has_arm:
        blocked_carrier.append(path)
    elif prod or ci or borne == "COOKIE":
        blocked_caller.append((path, len(prod), len(ci), borne))
    else:
        closeable.append(path)

print("CLOSEABLE_NOW(%d): %s" % (len(closeable), ", ".join(closeable) or "(none)"))
print("BLOCKED_ON_CARRIER(%d): %s" % (len(blocked_carrier), ", ".join(blocked_carrier) or "(none)"))
print("BLOCKED_ON_CALLER(%d): %s" % (len(blocked_caller), blocked_caller or "(none)"))
print("NO_ROOT(%d): %s" % (len(no_root), no_root or "(none)"))
