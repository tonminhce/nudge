import pathlib
import sys

label = sys.argv[1]
selection = sys.argv[2]

path = pathlib.Path(selection)
text = path.read_text()

REGISTRY_ROW = '    ("RichTextBody", &["blocknote", "markdown", "tiptap"], &[]),\n'
SCALAR_MARKDOWN = '    ("RichTextBody", "markdown", "String"),\n'
FIELD_DEP = '    ("RichTextBody", "blocknote", "Use markdown or tiptap instead. This value is cleared whenever the field is written in another format."),\n'
IS_CUSTOM = '''            (
                "isCustom",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
'''
AND_SELF = '            ("and", "[IndexFilter!]", false, "I:IndexFilter"),\n'
INPUT_DEP = '''    (
        "IndexFilter",
        "isCustom",
        "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead.",
    ),
'''

if label == "f1":
    target, new_text = REGISTRY_ROW, ""
elif label == "f2":
    target, new_text = SCALAR_MARKDOWN, '    ("RichTextBody", "markdown", "String!"),\n'
elif label == "f3":
    target, new_text = FIELD_DEP, FIELD_DEP.replace(
        "Use markdown or tiptap instead.", "Use markdown instead."
    )
elif label == "f4":
    target, new_text = IS_CUSTOM, ""
elif label == "f5":
    target, new_text = IS_CUSTOM, IS_CUSTOM.replace('"BooleanFieldComparison",', '"Boolean",', 1)
elif label == "f6":
    target, new_text = AND_SELF, '            ("and", "[FieldFilter!]", false, "I:FieldFilter"),\n'
elif label == "f7":
    target, new_text = IS_CUSTOM, IS_CUSTOM.replace('"isCustom",', '"isCustom ",', 1)
else:
    raise SystemExit("UNKNOWN_LABEL")

hits = text.count(target)
assert hits == 1, f"PATTERN_HITS={hits}"
path.write_text(text.replace(target, new_text, 1))
print(f"CORRUPT_{label}_APPLIED=1")
