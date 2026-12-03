import json
import sys

for slug in sys.argv[1:]:
    print('=== ' + slug)
    nodes = json.load(open(f'{slug}/reference-{slug}-interactive.json'))
    for n in nodes:
        label = n.get('aria') or n.get('text') or n.get('href') or n.get('placeholder') or ''
        print(f"{n['tag']:<7} {str(label)[:44]:<46} {n['box']['width']:>6}x{n['box']['height']:<5} "
              f"@{n['box']['x']},{n['box']['y']:<6} vis={n['visible']}")
