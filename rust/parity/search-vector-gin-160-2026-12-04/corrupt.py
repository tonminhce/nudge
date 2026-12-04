import pathlib
import sys

label = sys.argv[1]
source = pathlib.Path(sys.argv[2])
text = source.read_text()

# Each anchor is chosen so it hits exactly once in service.rs. The bare literals
# `&["searchVector"],` (5 hits) and `{object_universal_identifier}:{name}` (2 hits)
# also occur in the test module and in `field_universal_identifier`, so the
# column-key and uid-key flips are scoped by their neighbouring lines.
COL_BLOCK = "\n".join(
    [
        "        &object.name_singular,",
        "        &object.application_universal_identifier,",
        '        &["searchVector"],',
    ]
)
COL_BLOCK_FLIPPED = "\n".join(
    [
        "        &object.name_singular,",
        "        &object.application_universal_identifier,",
        '        &["search_vector"],',
    ]
)
UID_BLOCK = "\n".join(
    [
        "        INDEX_NAMESPACE,",
        '        &format!("{object_universal_identifier}:{name}"),',
    ]
)
UID_BLOCK_FLIPPED = "\n".join(
    [
        "        INDEX_NAMESPACE,",
        '        &format!("{name}:{object_universal_identifier}"),',
    ]
)

FLIPS = {
    "f1": (
        "                flat_entity: Some(UniversalFlatEntity::IndexMetadata(Box::new(gin_index))),\n",
        "",
    ),
    "f2": ("index_type: IndexType::Gin,", "index_type: IndexType::Btree,"),
    "f3": (COL_BLOCK, COL_BLOCK_FLIPPED),
    "f4": (
        'pub const INDEX_NAMESPACE: &str = "index";',
        'pub const INDEX_NAMESPACE: &str = "idx";',
    ),
    "f5": (UID_BLOCK, UID_BLOCK_FLIPPED),
}

if label not in FLIPS:
    raise SystemExit("UNKNOWN_LABEL")

target, replacement = FLIPS[label]
hits = text.count(target)
assert hits == 1, f"PATTERN_HITS={hits}"
source.write_text(text.replace(target, replacement, 1))
print(f"CORRUPT_{label}_APPLIED=1")
