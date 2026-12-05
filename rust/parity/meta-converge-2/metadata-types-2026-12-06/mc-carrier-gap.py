#!/usr/bin/env python3
"""Diff the reference's carrier chain (ref-carriers.json) against the port's own tables.

The shape instrument proves the eleven types carry the reference's fields; it cannot say whether the
port actually SERVES them. This reads the parent slots the reference uses — `EnqueueJobsResult.jobs`,
`EventSubscription.metadataEvents`, `Query.webhooks`, … — and answers, per slot, whether the port
tables the parent, has the field row naming the target, and can reach that parent from a root.

Exit code is the number of reference carrier slots the port does not reproduce, so the same file
re-verifies the fold: 0 means every path the reference walks to reach these types exists in the port.
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CAPTURE = os.path.join(HERE, "ref-carriers.json")
ROOT_OWNERS = {"Query": "query", "Mutation": "mutation", "Subscription": "subscription"}


def load_shape_module():
    """Import diff-shapes.py so this instrument parses the tables with the same regexes it does.

    A second hand-written parser is how an instrument reports a divergence the validator does not see.
    """
    spec = importlib.util.spec_from_file_location("ds", os.path.join(HERE, "diff-shapes.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def port_reachable(reg, obj, sca, roots):
    """Types the port can reach from a root, walking its own field rows."""
    edges = {}
    for parent, (_fields, targets) in reg.items():
        edges.setdefault(parent, set()).update(t for t in targets if t in reg)
    for parent, fields in {**obj, **sca}.items():
        edges.setdefault(parent, set()).update(
            ds.unwrap(t) for t in fields.values() if ds.unwrap(t) in reg
        )
    reachable = set(roots)
    frontier = set(roots)
    while frontier:
        nxt = {c for n in frontier for c in edges.get(n, ()) if c not in reachable}
        reachable |= nxt
        frontier = nxt
    return reachable


def main():
    global ds
    ds = load_shape_module()
    cap = json.load(open(CAPTURE))
    text = open(ds.SELECTION).read()
    reg = ds.registry(text)
    obj = ds.rows_for(text, "OBJECT_FIELD_TYPES")
    sca = ds.rows_for(text, "SCALAR_FIELD_TYPES")
    roots = ds.roots_by_type(text)
    reach = port_reachable(reg, obj, sca, roots)

    assert len(reg) > 200, f"TYPE_REGISTRY parsed {len(reg)} entries"
    print(
        f"PORT registry_types={len(reg)} object_type_owners={len(obj)} roots_with_types={len(roots)} "
        f"reachable_types={len(reach)}"
    )
    print(f"REFERENCE capture: types={cap['types_introspected']} reachable={cap['reachable_from_a_root']}")

    missing = 0
    for target, slots in sorted(cap["parents"].items()):
        verdicts = []
        for slot in slots:
            parent, _, field = slot.partition(".")
            if parent in ROOT_OWNERS:
                carrier = [c for c in roots.get(target, []) if c.startswith(field + "[")]
                if carrier:
                    verdicts.append(f"{slot}: SERVED via {carrier}")
                else:
                    verdicts.append(f"{slot}: ABSENT (no root `{field}` returning {target})")
                    missing += 1
                continue
            if parent not in reg:
                verdicts.append(f"{slot}: PARENT_TYPE_NOT_TABLED ({parent})")
                missing += 1
                continue
            got = {**sca.get(parent, {}), **obj.get(parent, {})}.get(field)
            if got is None:
                verdicts.append(f"{slot}: FIELD_ROW_ABSENT ({parent}.{field})")
                missing += 1
            elif ds.unwrap(got) != target:
                verdicts.append(f"{slot}: FIELD_ROW_NAMES {ds.unwrap(got)} not {target}")
                missing += 1
            elif parent not in reach:
                verdicts.append(f"{slot}: PARENT_UNREACHABLE from any port root")
                missing += 1
            else:
                verdicts.append(f"{slot}: PRESENT ({parent}.{field} -> {got})")
        print(f"\n{target}:")
        for v in verdicts:
            print(f"   {v}")
    print(f"\nMISSING_REF_CARRIER_SLOTS={missing}")
    return 0 if missing == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
