import subprocess

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3061"
ORIGIN = "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
# Paths the port already dropped (registration absent from the product region) plus one still mounted,
# so the same probe shows what a closed row's wire looks like next to an open one.
DROPPED = ["/auth/api-keys", "/auth/session", "/auth/check-user", "/auth/me"]
MOUNTED = ["/auth/sign-out", "/auth/workspace"]


def head(base, method, path):
    args = ["curl", "-sS", "-m", "20", "-X", method, base + path,
            "-H", "content-type: application/json", "-H", "origin: " + ORIGIN, "-D", "-"]
    if method == "POST":
        args += ["-d", "{}"]
    out = subprocess.run(args, capture_output=True, text=True).stdout.replace("\r\n", "\n")
    head_block = out.split("\n\n", 1)[0]
    lines = [l for l in head_block.split("\n") if l]
    names = sorted({l.split(":")[0].lower() for l in lines[1:] if ":" in l})
    body = out.split("\n\n", 1)[1] if "\n\n" in out else ""
    return lines[0], names, " ".join(body.split())[:120]


for group, paths in (("already dropped", DROPPED), ("still mounted", MOUNTED)):
    print("=== %s ===" % group)
    for p in paths:
        for verb in ("GET", "POST"):
            rs, rn, rb = head(REF, verb, p)
            ps, pn, pb = head(PORT, verb, p)
            print("%-18s %s" % (p, verb))
            print("   ref  %s names=%s" % (rs.split(" ", 1)[1][:12], ",".join(rn)))
            print("   port %s names=%s" % (ps.split(" ", 1)[1][:12], ",".join(pn)))
            print("   only_in_ref=%s only_in_port=%s" % (
                ",".join(sorted(set(rn) - set(pn))) or "-",
                ",".join(sorted(set(pn) - set(rn))) or "-"))
            print("   ref_body=%s" % rb)
            print("   port_body=%s" % pb)
    print()
