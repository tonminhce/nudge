import json
import re
import sys
from pathlib import Path

LINE = re.compile(r"^RAW side=(\w+)/(\w+) leg=(\S+) http=(\d+) bytes=(\d+) errors=(\d+) codes=(\[[^\]]*\])(.*)$")


def load(path):
    frames = {}
    for line in Path(path).read_text(encoding="utf8", errors="replace").splitlines():
        m = LINE.match(line.strip())
        if not m:
            continue
        side, plane, leg, http, byt, errs, codes, rest = m.groups()
        mm = re.search(r"msgs=(\[.*?\])(?:\s|$)", rest)
        rc = re.search(r"\brcount=(\d+)", rest)
        frames.setdefault(leg, {})[(side, plane)] = {
            "http": http, "errs": int(errs), "codes": codes,
            "msgs": json.loads(mm.group(1)) if mm else None,
            "rcount": rc.group(1) if rc else None,
        }
    return frames


def classes(frames, plane):
    cov, wording, vartype, other, equal = [], [], [], [], []
    for leg in sorted(frames):
        s = frames[leg]
        a, b = s.get(("ref", plane)), s.get(("port", plane))
        if not a or not b:
            continue
        ka = (a["http"], a["errs"], a["codes"], a["msgs"], a["rcount"])
        kb = (b["http"], b["errs"], b["codes"], b["msgs"], b["rcount"])
        if ka == kb:
            equal.append(leg)
            continue
        ref_only = [x for x in (a["msgs"] or []) if x not in (b["msgs"] or [])]
        port_only = [x for x in (b["msgs"] or []) if x not in (a["msgs"] or [])]
        if len(ref_only) == 1 and ref_only[0].startswith("Unknown type") and not port_only:
            vartype.append((leg, ref_only[0]))
        elif len(ref_only) == 1 and "Did you mean" in ref_only[0] and not port_only:
            stem = ref_only[0].split(" Did you mean")[0]
            if stem in (b["msgs"] or []):
                wording.append((leg, stem))
            else:
                cov.append((leg, ref_only[0]))
        elif not ref_only and not port_only:
            other.append((leg, "envelope"))
        else:
            other.append((leg, (ref_only or port_only or ["?"])[0]))
    return equal, vartype, wording, cov, other


def main(argv):
    frames = load(argv[1] if len(argv) > 1 else "legs-pr-frames.txt")
    for plane in ("metadata", "core"):
        eq, vt, wd, cov, other = classes(frames, plane)
        print("PLANE=%s equal=%d unknown_type_only=%d suggestion_suffix_only=%d refusal_absent=%d other=%d"
              % (plane, len(eq), len(vt), len(wd), len(cov), len(other)))
        print("   unknown_type_only=%s" % " ".join(l for l, _ in vt))
        print("   suggestion_suffix_only=%s" % " ".join(l for l, _ in wd))
        print("   refusal_absent=%s" % " ".join("%s[%s]" % (l, m[:52]) for l, m in cov))
        print("   other=%s" % " ".join("%s[%s]" % (l, m[:52]) for l, m in other))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
