import json
import sys

IGNORE_ATTRS = {"class"}
PAIR_LABELS = {
    0: "root",
    1: "placeholder",
    2: "bg-image",
    3: "moving-image",
    4: "content",
    5: "title",
    6: "description",
    7: "button",
    8: "button-content",
    9: "button-icon",
    10: "icon-svg",
    11: "svg-path-v",
    12: "svg-path-h",
    13: "button-label",
}


def flat(node, path, out):
    key = path + (node["tag"],)
    out.append(("/".join(key), node))
    for child in node.get("children", []):
        flat(child, key, out)
    return out


def diff_pair(ref, nud):
    diffs = []
    for key, value in ref["style"].items():
        other = nud["style"].get(key)
        if value != other:
            diffs.append(f"style.{key}: ref={value} nudge={other}")
    for key, value in ref["attributes"].items():
        if key in IGNORE_ATTRS:
            continue
        other = nud["attributes"].get(key)
        if value != other:
            diffs.append(f"attr[{key}]: ref={value} nudge={other}")
    for key in ("width", "height"):
        if abs(ref["box"][key] - nud["box"][key]) > 0.6:
            diffs.append(f"box.{key}: ref={ref['box'][key]} nudge={nud['box'][key]}")
    if abs(ref["box"]["x"] - nud["box"]["x"]) > 0.6:
        diffs.append(f"box.x: ref={ref['box']['x']} nudge={nud['box']['x']}")
    if ref["text"] != nud["text"]:
        diffs.append(f"text: ref={ref['text']!r} nudge={nud['text']!r}")
    return diffs


def main():
    ref_path, nud_path = sys.argv[1], sys.argv[2]
    ref = json.load(open(ref_path))
    nud = json.load(open(nud_path))
    ref_nodes = flat(ref["emptyState"], (), [])
    nud_nodes = flat(nud["emptyState"], (), [])
    print(f"reference nodes: {len(ref_nodes)}  nudge nodes: {len(nud_nodes)}")
    matched = 0
    for index, ((ref_key, ref_node), (nud_key, nud_node)) in enumerate(zip(ref_nodes, nud_nodes)):
        label = PAIR_LABELS.get(index, ref_key)
        if ref_key != nud_key:
            print(f"PAIR {index:02d} {label}: STRUCTURE MISMATCH {ref_key} vs {nud_key}")
            continue
        diffs = diff_pair(ref_node, nud_node)
        if diffs:
            print(f"PAIR {index:02d} {label}: {len(diffs)} diffs")
            for line in diffs:
                print(f"    {line}")
        else:
            matched += 1
    print(f"clean pairs: {matched}/{min(len(ref_nodes), len(nud_nodes))}")


if __name__ == "__main__":
    main()
