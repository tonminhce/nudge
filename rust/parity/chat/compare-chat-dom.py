#!/usr/bin/env python3
"""Compare a reference and a port chat DOM capture produced by capture-chat.mjs.

Usage: compare-chat-dom.py reference.json port.json [out.json]

Nodes are aligned by pre-order position inside the div[data-page-surface="main"]
subtree because the class names differ by construction (the reference ships
hashed Linaria classes, the port ships .chat-* hooks). Generated ids and the
class/style attributes are excluded; colors are compared after converting
display-p3 to sRGB so a token expressed in either space matches.
"""
import json
import sys

IGNORE_ATTRS = {"class", "style", "href"}
GENERATED_ID_PREFIXES = ("base-ui-", "radix-")
GEOMETRY_TOLERANCE = 0.6
COLOR_TOLERANCE = 2.0
STYLE_PROPS = (
    "fontSize",
    "fontWeight",
    "lineHeight",
    "letterSpacing",
    "color",
    "backgroundColor",
    "fontFamily",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "borderTopWidth",
    "borderTopColor",
    "borderBottomWidth",
    "borderBottomColor",
    "borderRightWidth",
    "borderRightColor",
    "borderRadius",
    "display",
    "position",
    "flexDirection",
    "justifyContent",
    "alignItems",
    "gap",
    "overflowY",
    "opacity",
    "visibility",
    "boxShadow",
    "textAlign",
    "whiteSpace",
    "width",
    "height",
    "minHeight",
    "maxWidth",
    "filter",
    "backdropFilter",
)


def subtree(nodes):
    kids = {}
    for node in nodes:
        kids.setdefault(node["parent"], []).append(node)
    root = next(
        (n for n in nodes if (n.get("attrs") or {}).get("data-page-surface") == "main"),
        None,
    )
    if root is None:
        raise SystemExit("no div[data-page-surface=main] in capture")
    ordered = []

    def walk(node):
        ordered.append(node)
        for child in kids.get(node["i"], []):
            walk(child)

    walk(root)
    return ordered


def px(value):
    if value is None:
        return None
    text = str(value).strip()
    if text.endswith("px"):
        try:
            return float(text[:-2])
        except ValueError:
            return None
    return None


def linear(v):
    return v * 12.92 if v <= 0.04045 else 1.055 * (v ** (1 / 2.4)) - 0.055


def _alpha(token):
    if token is None:
        return 1.0
    text = token.strip()
    if text.endswith("%"):
        return float(text[:-1]) / 100.0
    return float(text)


def _split_rgb(tokens):
    """CSS Color 4 allows `r g b / a` as well as `r, g, b, a`."""
    if "/" in tokens:
        cut = tokens.index("/")
        return tokens[:cut], tokens[cut + 1] if len(tokens) > cut + 1 else None
    return tokens, None


def to_rgb(value):
    text = str(value).strip()
    if text.startswith("color(display-p3"):
        parts = text.replace("color(display-p3", "").replace(")", "").strip().split()
        parts, alpha_token = _split_rgb(parts)
        if len(parts) >= 3:
            r, g, b = (float(p) for p in parts[:3])
            rl, gl, bl = linear(r), linear(g), linear(b)
            m = [
                0.8225,
                0.1774,
                0.0,
                0.0332,
                0.9968,
                0.0,
                0.0171,
                0.0724,
                0.9108,
            ]
            out = []
            for row in range(3):
                lin = sum(m[row * 3 + col] * v for col, v in enumerate((rl, gl, bl)))
                lin = max(0.0, min(1.0, lin))
                srgb = lin / 12.92 if lin <= 0.0031308 else 1.055 * (lin ** (1 / 2.4)) - 0.055
                out.append(round(max(0.0, min(1.0, srgb)) * 255))
            return tuple(out), _alpha(alpha_token)
    for prefix in ("rgb(", "rgba("):
        if text.startswith(prefix):
            inner = text[text.index("(") + 1 : -1]
            vals = [v.strip() for v in inner.replace(",", " ").split()]
            vals, alpha_token = _split_rgb(vals)
            nums = [
                float(v[:-1]) * 255.0 / 100.0 if v.endswith("%") else float(v)
                for v in vals[:3]
            ]
            return (round(nums[0]), round(nums[1]), round(nums[2])), _alpha(alpha_token)
    if text.startswith("#"):
        hexd = text[1:]
        if len(hexd) == 8:
            return (int(hexd[0:2], 16), int(hexd[2:4], 16), int(hexd[4:6], 16)), int(
                hexd[6:8], 16
            ) / 255
        if len(hexd) == 6:
            return (int(hexd[0:2], 16), int(hexd[2:4], 16), int(hexd[4:6], 16)), 1.0
    return None, None


def color_equal(a, b):
    rgb_a, alpha_a = to_rgb(a)
    rgb_b, alpha_b = to_rgb(b)
    if rgb_a is None or rgb_b is None:
        return str(a) == str(b)
    if alpha_a is None or alpha_b is None:
        return False
    if abs(alpha_a - alpha_b) > 0.01:
        return False
    return all(abs(x - y) <= COLOR_TOLERANCE for x, y in zip(rgb_a, rgb_b))


def style_equal(prop, a, b):
    if a == b:
        return True
    if "color" in prop.lower():
        return color_equal(a, b)
    pa, pb = px(a), px(b)
    if pa is not None and pb is not None:
        return abs(pa - pb) <= (0.0 if prop == "fontWeight" else GEOMETRY_TOLERANCE)
    if str(a).strip() in ("normal", "") and str(b).strip() in ("normal", ""):
        return True
    return False


def attrs(node):
    out = {}
    for key, value in (node.get("attrs") or {}).items():
        if key in IGNORE_ATTRS:
            continue
        if key.startswith("data-") or key.startswith("aria-") or key in ("role", "type"):
            out[key] = value
    identifier = node.get("id")
    if identifier and not identifier.startswith(GENERATED_ID_PREFIXES):
        out["id"] = identifier
    return out


def compare(reference, port):
    ref = subtree(json.load(open(reference))["nodes"])
    prt = subtree(json.load(open(port))["nodes"])
    deltas = []
    if len(ref) != len(prt):
        deltas.append(
            {
                "kind": "node-count",
                "reference": len(ref),
                "port": len(prt),
                "detail": "the page subtree differs in element count",
            }
        )
    for index in range(min(len(ref), len(prt))):
        a, b = ref[index], prt[index]
        path = "/".join(
            node["tag"]
            for node in prt[max(0, index - 3) : index + 1]
        )
        if a["tag"] != b["tag"]:
            deltas.append(
                {
                    "kind": "tag",
                    "index": index,
                    "reference": a["tag"],
                    "port": b["tag"],
                    "detail": path,
                }
            )
            continue
        ref_attrs, port_attrs = attrs(a), attrs(b)
        for key in sorted(set(ref_attrs) | set(port_attrs)):
            if ref_attrs.get(key) != port_attrs.get(key):
                deltas.append(
                    {
                        "kind": "attribute",
                        "index": index,
                        "reference": a["tag"],
                        "attribute": key,
                        "reference_value": ref_attrs.get(key),
                        "port_value": port_attrs.get(key),
                        "detail": path,
                    }
                )
        if (a.get("text") or "") != (b.get("text") or ""):
            deltas.append(
                {
                    "kind": "text",
                    "index": index,
                    "reference": a["tag"],
                    "reference_value": a.get("text"),
                    "port_value": b.get("text"),
                    "detail": path,
                }
            )
        for prop in STYLE_PROPS:
            if prop not in (a.get("style") or {}):
                continue
            va = (a.get("style") or {}).get(prop)
            vb = (b.get("style") or {}).get(prop)
            if not style_equal(prop, va, vb):
                deltas.append(
                    {
                        "kind": "style",
                        "index": index,
                        "reference": a["tag"],
                        "property": prop,
                        "reference_value": va,
                        "port_value": vb,
                        "detail": path,
                    }
                )
        ra, rb = a.get("rect") or [], b.get("rect") or []
        if len(ra) == 4 and len(rb) == 4:
            if any(abs(x - y) > GEOMETRY_TOLERANCE for x, y in zip(ra, rb)):
                deltas.append(
                    {
                        "kind": "geometry",
                        "index": index,
                        "reference": a["tag"],
                        "reference_value": ra,
                        "port_value": rb,
                        "detail": path,
                    }
                )
    return {
        "reference_nodes": len(ref),
        "port_nodes": len(prt),
        "deltas": deltas,
        "delta_count": len(deltas),
        "by_kind": {
            kind: sum(1 for d in deltas if d["kind"] == kind)
            for kind in sorted({d["kind"] for d in deltas})
        },
    }


if __name__ == "__main__":
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    report = compare(sys.argv[1], sys.argv[2])
    text = json.dumps(report, indent=1)
    if len(sys.argv) > 3:
        open(sys.argv[3], "w").write(text)
    print("DELTA_COUNT=%d" % report["delta_count"], "BY_KIND=" + json.dumps(report["by_kind"]))
    for delta in report["deltas"][:60]:
        print(json.dumps(delta, ensure_ascii=False))
