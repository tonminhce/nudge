#!/usr/bin/env python3
"""Reads a served stylesheet set and prints the stacking tokens the CC-12 row turns on.

CC-12 was scored as "port 2147483647 vs reference 10002", a pair taken from source files. This reads what a
browser actually loads: every stylesheet linked by the page, the value each one gives to
--t-last-layer-z-index, and every rule whose selector mentions toast / snack-bar together with a z-index. A
token that no rule consumes is not a divergence, and a component rule that overrides it is invisible in the
source tree — so both are printed rather than judged.

usage: python3 css-token-probe.py <origin> [cookie-header]
"""
import json
import re
import sys
import urllib.parse
import urllib.request
from urllib.parse import urlsplit, urlunsplit

origin, cookie = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else None)


def resolve(url):
    """The reference is a name-based vhost on `*.localhost`, which getaddrinfo does not resolve on this
    host even though the browser does — so the socket goes to loopback and the name travels in Host."""
    parts = urllib.parse.urlsplit(url)
    host = parts.hostname or ""
    if host.endswith(".localhost") or host == "localhost":
        netloc = "127.0.0.1" + (f":{parts.port}" if parts.port else "")
        return urlunsplit((parts.scheme, netloc, parts.path, parts.query, parts.fragment)), host
    return url, None


def get(url):
    target, vhost = resolve(url)
    req = urllib.request.Request(target)
    if vhost:
        req.add_header("Host", vhost)
    if cookie:
        req.add_header("Cookie", cookie)
    req.add_header("User-Agent", "nudge-parity-css-probe/1")
    with urllib.request.urlopen(req, timeout=20) as resp:
        return resp.read().decode("utf-8", "replace")


html = get(origin.rstrip("/") + "/")
links = re.findall(r'<link[^>]+rel="stylesheet"[^>]*href="([^"]+)"', html)
links += re.findall(r'href="(/[^"]+\.css)"', html)
links += re.findall(r'href="(http[^"]+\.css)"', html)
seen, urls = set(), []
for link in links:
    url = link if link.startswith("http") else origin.rstrip("/") + (link if link.startswith("/") else "/" + link)
    if url not in seen:
        seen.add(url)
        urls.append(url)
print(f"css_links={len(urls)}")
report = {"origin": origin, "stylesheets": []}
for url in urls:
    try:
        css = get(url)
    except Exception as exc:  # an asset that needs auth is a fact about this probe, not the page
        print(f"  FETCH_FAIL {url} {type(exc).__name__}")
        continue
    last_layer = re.findall(r"--t-last-layer-z-index:\s*([^;}]+)", css)
    max_z = re.findall(r"--t-max-z-index:\s*([^;}]+)", css)
    toast_rules = re.findall(r"([^{}]*(?:toast|snack)[^{}]*)\{([^}]*)\}", css, flags=re.I)
    toast_z = [(sel.strip()[:90], re.findall(r"z-index:\s*([^;}]+)", body)) for sel, body in toast_rules]
    toast_z = [(sel, zs) for sel, zs in toast_z if zs]
    print(f"  {url.rsplit('/', 1)[-1]} bytes={len(css)} last_layer={last_layer[:2]} max_z={max_z[:2]} "
          f"count_2147483647={css.count('2147483647')} count_10002={css.count('10002')}")
    for sel, zs in toast_z[:14]:
        print(f"    RULE {sel} => z-index {zs}")
    report["stylesheets"].append({"url": url, "bytes": len(css), "last_layer": last_layer,
                                  "toast_rules": toast_z, "count_2147483647": css.count("2147483647"),
                                  "count_10002": css.count("10002")})
out = sys.argv[3] if len(sys.argv) > 3 else None
if out:
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2)
    print(f"wrote {out}")
