import json
import re
import sys

AGG_OPS = ("countEmpty", "countNotEmpty", "countUniqueValues", "percentageEmpty",
           "percentageNotEmpty", "min", "max", "sum", "average")


def suffix(name):
    for op in sorted(AGG_OPS, key=len, reverse=True):
        if name.startswith(op) and len(name) > len(op):
            return name[len(op):]
    return None


def leg(path, label=None):
    d = json.load(open(path))
    for key, v in d.items():
        if label and key != label:
            continue
        print("###", key, "endpoint:", v.get("endpoint"))
        types = v["types"]
        for tname in ("Probe", "NoteTarget", "TaskTarget", "Attachment",
                      "TimelineActivity", "AgentChatThreadTarget"):
            tv = types.get(tname)
            if not tv:
                print(f"  {tname}: MISSING")
                continue
            print(f"  {tname}: fields={tv.get('fieldCount')} relations={len(tv.get('relationFields') or [])}")
            for cname, cv in (tv.get("connections") or {}).items():
                targets = set(cv.get("aggregateTargets") or {})
                on_type = set(tv.get("fields") or []) | set(tv.get("relationFields") or [])
                missing = sorted(targets - on_type) if on_type else []
                print(f"    {cname}: fields={cv.get('fieldCount')} aggs={cv.get('aggregateCount')} "
                      f"targets={sorted(targets)} notOnObjectType={missing}")


if __name__ == "__main__":
    leg(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
