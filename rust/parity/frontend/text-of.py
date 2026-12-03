import json
import re
import sys

path = sys.argv[1]
needles = [re.compile(n, re.I) for n in sys.argv[2:]]
data = json.load(open(path))
nodes = data['structure'] if 'structure' in data else data
for node in nodes:
    text = node.get('text', '') or ''
    if not node.get('visible'):
        continue
    if needles and not any(p.search(text) for p in needles):
        continue
    print(f"d{node['depth']:<2} {node['tag']:<6} {' '.join(node['classes'])[:34]:<34} "
          f"{node['box']['width']:>6}x{node['box']['height']:<5} @{node['box']['x']},{node['box']['y']:<5} {text[:70]}")
