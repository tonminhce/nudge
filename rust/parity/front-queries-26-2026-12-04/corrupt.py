import json
import pathlib
import sys

label = sys.argv[1]
selection = sys.argv[2]
inventory = sys.argv[3]

if label in ("f1", "f2"):
    path = pathlib.Path(selection)
    text = path.read_text()
    if label == "f1":
        target = "ROOT_FIELDS.iter().any(|(name, _)| *name == field)"
        new_text = "ROOT_FIELDS.iter().any(|(name, _)| *name != field)"
    else:
        target = "if !fields.contains(&field.name.as_str()) {"
        new_text = "if fields.contains(&field.name.as_str()) {"
    assert text.count(target) == 1, f"PATTERN_HITS={text.count(target)}"
    path.write_text(text.replace(target, new_text, 1))
    print(f"CORRUPT_{label}_APPLIED=1")
    raise SystemExit(0)

path = pathlib.Path(inventory)
raw = path.read_text()
payload = json.loads(raw)
print(f"ROUNDTRIP_IDENTICAL={1 if json.dumps(payload, indent=1, sort_keys=True) + chr(10) == raw or json.dumps(payload, indent=1, sort_keys=True) == raw else 0}")

groups = [payload["rows"], payload["metadata"]]

if label == "f3":
    target_root = "gettingStartedProgress"
    hits = 0
    for rows in groups:
        for row in rows:
            if row["endpoint"] == "Metadata" and row["root"] == target_root:
                row["root"] = target_root + "Renamed"
                hits += 1
    assert hits == 2, f"F3_HITS={hits}"
elif label == "f4":
    hits = 0
    for rows in groups:
        for row in rows:
            if row["const"] == "ONBOARDING_STATUS_DOCUMENT" and row["endpoint"] == "Metadata":
                row["endpoint"] = "Core"
                hits += 1
    assert hits == 2, f"F4_HITS={hits}"
elif label == "f5":
    hits = 0
    for rows in groups:
        for row in rows:
            if row["const"] == "FLOW_DOCUMENT" and row["endpoint"] == "Metadata":
                pieces = row["pieces"]
                pieces[0] = pieces[0] + "Zz"
                hits += 1
    assert hits == 2, f"F5_HITS={hits}"
else:
    raise SystemExit("UNKNOWN_LABEL")

path.write_text(json.dumps(payload, indent=1, sort_keys=True))
print(f"CORRUPT_{label}_APPLIED=1")
