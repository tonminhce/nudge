import json
import sys

path = sys.argv[1]
max_depth = int(sys.argv[2]) if len(sys.argv) > 2 else 99
data = json.load(open(path))
nodes = data["structure"] if "structure" in data else data
for node in nodes:
    if not node.get("visible"):
        continue
    if node["depth"] > max_depth:
        continue
    classes = " ".join(node["classes"])[:46]
    box = node["box"]
    text = node.get("text", "")[:44]
    indent = "  " * node["depth"]
    print(f"{indent}{node['tag']:<6} .{classes:<46} "
          f"{node['box']['width']:>6}x{node['box']['height']:<5} @{node['box']['x']},{node['box']['y']:<5} {text}")
