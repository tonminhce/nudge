import json
import re
import sys


def neutralise_host(text):
    if text is None:
        return None
    return re.sub(
        r"(https?://)(localhost|127\.0\.0\.1)(:\d+)",
        r"\1localhost:{PORT}",
        text,
    )


def normalize(text, port_ids, ref_ids):
    if text is None:
        return None
    out = text
    pairs = [
        (port_ids.get("applicationId"), ref_ids.get("applicationId")),
        (port_ids.get("realApplicationId"), ref_ids.get("realApplicationId")),
        (port_ids.get("frontComponentId"), ref_ids.get("frontComponentId")),
        (port_ids.get("draftId"), ref_ids.get("draftId")),
        (port_ids.get("workspaceId"), ref_ids.get("workspaceId")),
        (port_ids.get("metadataChecksum"), ref_ids.get("metadataChecksum")),
    ]
    for port_value, ref_value in pairs:
        if port_value and ref_value and port_value != ref_value:
            out = out.replace(port_value, ref_value)
    return out


def leg(entry):
    return {
        "status": entry.get("status"),
        "contentType": entry.get("contentType"),
        "bodySha256": entry.get("bodySha256"),
        "bodyBytes": entry.get("bodyBytes"),
        "location": entry.get("location"),
        "cacheControl": entry.get("cacheControl"),
        "xContentTypeOptions": entry.get("xContentTypeOptions"),
        "jsonShape": entry.get("jsonShape"),
        "bodyHead": entry.get("bodyHead"),
    }


def compare(ref_entry, port_entry, ref_ids, port_ids):
    rows = {}
    for field in ("status", "contentType", "cacheControl", "xContentTypeOptions"):
        rows[field] = (ref_entry.get(field), port_entry.get(field))
    ref_body = neutralise_host(normalize(ref_entry.get("bodyHead"), port_ids, ref_ids))
    port_body = neutralise_host(normalize(port_entry.get("bodyHead"), port_ids, ref_ids))
    rows["bodyHead"] = (ref_body, port_body)
    rows["byteIdentical"] = (
        ref_entry.get("bodySha256") == port_entry.get("bodySha256")
        or (ref_body is not None and ref_body == port_body)
    )
    ref_location = neutralise_host(normalize(ref_entry.get("location"), port_ids, ref_ids))
    port_location = neutralise_host(normalize(port_entry.get("location"), port_ids, ref_ids))
    rows["location"] = (ref_location, port_location)
    return rows


def main():
    ref_file, port_file, out_file = sys.argv[1:4]
    ref_ids = json.load(open("/tmp/rar-ids-ref.json"))
    port_ids = json.load(open("/tmp/rar-ids-port.json"))
    ref = json.load(open(ref_file))["rows"]
    port = json.load(open(port_file))["rows"]
    report = {"reference": ref_file, "port": port_file, "legs": {}}
    for name in sorted(set(ref) & set(port)):
        report["legs"][name] = {
            leg_name: compare(ref[name][leg_name], port[name][leg_name], ref_ids, port_ids)
            for leg_name in ("authed", "credentialLess")
        }
    report["missingInPort"] = sorted(set(ref) - set(port))
    report["extraInPort"] = sorted(set(port) - set(ref))
    mismatched = []
    for name, legs in report["legs"].items():
        for leg_name, fields in legs.items():
            for field, values in fields.items():
                if field in ("byteIdentical", "bodyHead"):
                    continue
                ref_value, port_value = values
                if ref_value != port_value:
                    mismatched.append("%s [%s] %s: ref=%r port=%r" % (name, leg_name, field, ref_value, port_value))
            if not fields["byteIdentical"]:
                mismatched.append(
                    "%s [%s] BODY: ref=%r port=%r"
                    % (name, leg_name, fields["bodyHead"][0], fields["bodyHead"][1])
                )
    report["mismatchLines"] = mismatched
    json.dump(report, open(out_file, "w"), indent=1, sort_keys=True)
    print("legs compared:", len(report["legs"]))
    print("mismatches:", len(mismatched))
    for line in mismatched:
        print(" -", line)
    print("verdicts:")
    for name, legs in sorted(report["legs"].items()):
        flags = "".join(
            " %s=%s" % (leg_name, "identical" if fields["byteIdentical"] else "DIFFERS")
            for leg_name, fields in sorted(legs.items())
        )
        print("  %-70s%s" % (name, flags))


if __name__ == "__main__":
    main()
