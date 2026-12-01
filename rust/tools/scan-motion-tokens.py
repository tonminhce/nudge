#!/usr/bin/env python3
import re, os, json, sys, collections

BASE = os.environ.get("TWENTY_REF", "/Users/tonminh-mac/Documents/GitHub/twenty-2610")
PORT = os.environ.get("NUDGE_REPO", os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXTS = (".ts", ".tsx", ".css", ".scss")
SKIP = ("node_modules", "/__tests__/", "/__stories__/", ".test.", ".stories.", "/testing/", "/mocks/", "/generated/")
NUM = {"instant": "0.075s", "fast": "0.15s", "normal": "0.3s", "slow": "1.5s"}
DUR_RE = re.compile(r"(?<!\w)(\.\d+|\d+(?:\.\d+)?)ms|(?<!\w)(\.\d+|\d+(?:\.\d+)?)s(?![a-z])")


def mul(name, k):
    try:
        return f"{float(NUM[name][:-1]) * float(k)}s"
    except Exception:
        return "?"


def norm(v):
    v = re.sub(r"\s+", " ", v)
    v = re.sub(r"calc\(\s*\$\{?\s*(?:theme(?:CssVariables)?\.animation\.duration\.(\w+)|var\(--t-animation-duration-(\w+)\)|duration\((\w+)\))\s*\}?\s*\*\s*(\d+(?:\.\d+)?)s?\s*\)",
               lambda m: mul(m.group(1) or m.group(2) or m.group(3), m.group(4)), v)
    v = re.sub(r"calc\(\s*#\{?\s*duration\((\w+)\)\s*\}?\s*\*\s*(\d+)\)", lambda m: mul(m.group(1), m.group(2)), v)
    v = re.sub(r"duration\((\w+)\)", lambda m: NUM.get(m.group(1), "?"), v)
    v = re.sub(r"\$\{\s*(?:theme(?:CssVariables)?\.animation\.duration\.(\w+)|var\(--t-animation-duration-(\w+))\s*\}?\s*\*\s*(\d+)s",
               lambda m: mul(m.group(1) or m.group(2), m.group(3)), v)
    v = re.sub(r"\$\{\s*theme(?:CssVariables)?\.animation\.duration\.(\w+)\s*\}?s", lambda m: NUM.get(m.group(1), "?"), v)
    v = re.sub(r"var\(--t-animation-duration-(\w+)\)s?", lambda m: NUM.get(m.group(1), "?"), v)
    return v.strip()


def times(p):
    vals = []
    for a, c in DUR_RE.findall(p):
        vals.append(float(a) if a else float(c) * 1000)
    return sorted(vals)


def parse(v, kind):
    rows = []
    for p in [x.strip() for x in re.split(r",(?![^(]*\))", v) if x.strip()]:
        t = times(p)
        if not t:
            continue
        ease = next((c for c in ("cubic-bezier", "ease-in-out", "ease-out", "ease-in", "linear", "steps", "ease") if c in p), "default")
        prop = (re.match(r"([-a-zA-Z_]+)", p).group(1) if re.match(r"([-a-zA-Z_]+)", p) else p[:24])
        rows.append({"prop": prop, "dur": f"{t[0]:g}ms", "ease": ease, "loop": "infinite" in p, "raw": p[:110]})
    return rows


def read_value(src, start):
    out = []
    i = start
    open_interp = 0
    while i < len(src) and i - start < 260:
        ch = src[i]
        if src[i:i + 2] == "${":
            open_interp += 1
            out.append("${")
            i += 2
            continue
        if ch == ";" or ch == "{":
            break
        if ch == "}" and open_interp == 0:
            break
        if ch == "}":
            open_interp -= 1
        out.append(ch)
        i += 1
    return "".join(out)


def scan(base, rel_prefix, skip):
    hits = []
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = [d for d in dirnames if d not in ("node_modules", "target", "dist")]
        for fn in filenames:
            if not fn.endswith(EXTS):
                continue
            p = os.path.join(dirpath, fn)
            rel = os.path.relpath(p, base)
            if any(s in rel for s in skip):
                continue
            try:
                src = open(p, encoding="utf-8").read()
            except Exception:
                continue
            for m in re.finditer(r"(?<![-\w])(transition|animation)\s*:\s*", src):
                val = norm(read_value(src, m.end()))
                if "duration:" in val or "{" in val:
                    continue
                line = src.count("\n", 0, m.start()) + 1
                for row in parse(val, m.group(1)):
                    hits.append({"kind": m.group(1), "loc": f"{rel_prefix}{rel}:{line}", **row})
    return hits


if __name__ == "__main__":
    if sys.argv[1] == "upstream":
        out = []
        for pkg in ["twenty-front", "twenty-ui", "twenty-shared", "twenty-front-component-renderer"]:
            out += scan(os.path.join(BASE, "packages", pkg, "src"), f"{pkg}/", SKIP)
        json.dump(out, open(os.environ.get("MOTION_OUT", "upstream_anim.json"), "w"), indent=1)
    else:
        out = scan(os.path.join(PORT, "rust", "crates"), "", SKIP)
        json.dump(out, open(os.environ.get("MOTION_OUT", "port_anim.json"), "w"), indent=1)
    tr = [h for h in out if h["kind"] == "transition"]
    an = [h for h in out if h["kind"] == "animation"]
    print("transition rows", len(tr), "animation rows", len(an))
    print("dur:", collections.Counter(h["dur"] for h in tr).most_common())
    print("ease:", collections.Counter(h["ease"] for h in tr).most_common())
