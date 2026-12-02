import json
import sys

styles_path = sys.argv[1]
dom_path = sys.argv[2]
needles = sys.argv[3:]
styles = json.load(open(styles_path))
dom = json.load(open(dom_path))
by_path = {node["path"]: node for node in styles}
texts = {node["path"]: node for node in dom["structure"]}
KEYS = [
    "fontFamily", "fontSize", "fontWeight", "lineHeight", "letterSpacing", "color",
    "backgroundColor", "padding", "margin", "border", "borderRadius", "display",
    "flexDirection", "alignItems", "justifyContent", "gap", "height", "width",
    "boxShadow", "cursor", "textAlign", "opacity", "transitionDuration",
    "transitionTimingFunction", "transitionProperty", "position", "inset",
]
for node in dom["structure"]:
    text = node.get("text", "")
    if not any(needle.lower() in text.lower() for needle in needles):
        continue
    style = by_path.get(node["path"], {})
    computed = style.get("styles", {})
    box = node["box"]
    print(f"--- {node['tag']} .{' '.join(node['classes'])} \"{text[:60]}\"")
    print(f"    box {box['width']}x{box['height']} @ {box['x']},{box['y']}")
    print("    " + "; ".join(f"{k}={computed[k]}" for k in KEYS if computed.get(k) not in (None, "", "normal", "auto 0px")))
