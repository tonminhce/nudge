import importlib.util
import sys

spec = importlib.util.spec_from_file_location(
    "px", "rust/tools/compare-objects-plane-pixels.py"
)
px_mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(px_mod)

REGIONS = {
    "send-disc": (2326, 1176, 2386, 1234),
    "composer-left": (985, 1176, 1045, 1234),
    "tier-pill": (2255, 1176, 2320, 1234),
    "avatar-band": (1600, 620, 1720, 720),
    "greeting": (1300, 560, 1780, 660),
    "prompts": (1220, 850, 1900, 960),
    "header": (440, 0, 2880, 110),
}

theme = sys.argv[1]
paths = sys.argv[2:]
rw, rh, ref = px_mod.read_png("rust/parity/chat/reference/_chat-%s.png" % theme)
print("theme", theme)
for name, (x0, y0, x1, y1) in REGIONS.items():
    row = ["  %-15s" % name]
    for path in paths:
        pw, ph, pp = px_mod.read_png(path)
        d = 0
        for y in range(y0, min(y1, rh, ph)):
            for x in range(x0, min(x1, rw, pw)):
                i = (y * rw + x) * 3
                j = (y * pw + x) * 3
                a = ref[i : i + 3]
                b = pp[j : j + 3]
                if max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2])) > 2:
                    d += 1
        row.append("%s=%d" % (path.split("/")[-1][:28], d))
    print(" ".join(row))
