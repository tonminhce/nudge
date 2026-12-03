# Reference display contract for the four unmeasured cell types

Source of truth: upstream Twenty 2.61.0 (`/Users/tonminh-mac/Documents/GitHub/twenty-2610`).
The live reference (:3001) has no rendered row for any of these types (see
`ref-fieldtype-census.txt`), so the expected DOM is derived from this source,
NOT captured two-sided. Every claim here cites a file and line.

## Dispatch: `FieldDisplay.tsx`
`object-record/record-field/ui/components/FieldDisplay.tsx` renders a display
component through a fixed ternary chain and returns `null` when no branch
matches (line 140). The chain has no branch for NUMERIC, POSITION, or
TS_VECTOR. RATING is the only one of the four with a branch:

- Line 126-127: `isFieldRating(fieldDefinition) ? <RatingFieldDisplay readonly={isRecordFieldReadOnly} />`

## Guards (each matches exactly one FieldMetadataType)
- `isFieldRating`  → `field.type === FieldMetadataType.RATING`  (guards/isFieldRating.ts:9-12)
- `isFieldNumber`  → `field.type === FieldMetadataType.NUMBER`  (guards/isFieldNumber.ts:9-12)
- `isFieldText`    → `field.type === FieldMetadataType.TEXT`    (guards/isFieldText.ts:9-12)

NUMERIC is therefore NOT captured by `isFieldNumber` (that guard tests NUMBER,
a different enum value). No other display branch tests NUMERIC.

## Label-identifier chip gate: `isFieldIdentifierDisplay`
`meta-types/display/utils/isFieldIdentifierDisplay.ts:7-15`:
```
isLabelIdentifier && (isFieldText || isFieldFullName || isFieldNumber || isFieldUuid)
```
A NUMERIC label identifier does NOT become a chip and does NOT fall through to
any display branch, so the reference cell is empty even in the label column.

## RATING DOM: `RatingFieldDisplay` → `RatingInput`
`meta-types/display/components/RatingFieldDisplay.tsx:4-8` returns
`<RatingInput value={rating} readonly={readonly} />`.
`ui/field/input/components/RatingInput.tsx`:
- Container `StyledContainer` (linaria `styled.div`): `align-items: center; display: flex;` (lines 11-14)
- Star container `StyledRatingIconContainer`: `display: inline-flex;` + runtime `color` (lines 16-21)
- Rendered attributes (lines 64-71):
  `role="slider"`, `aria-label=t\`Rating\``, `aria-valuemin={1}`,
  `aria-valuemax={RATING_VALUES.length}`, `aria-valuenow={selectedIndex + 1}`, `tabIndex={0}`
- One `IconTwentyStarFilled size={iconSizeMd}` per RATING_VALUES entry (line 72-84).
  `theme.icon.size.md` = 16.
- Active/inactive color: `activeColor = themeCssVariables.font.color.secondary`,
  `inactiveColor = themeCssVariables.background.quaternary` (lines 39-40, 78).
- `isActive = index <= selectedIndex` (line 73). `selectedIndex = -1` when value
  is null, so aria-valuenow=0 and no star is active.
- `RATING_VALUES` = ['RATING_1'..'RATING_5'] (twenty-shared/src/constants/RatingValues.ts:1-7),
  so `aria-valuemax = 5`.

## Why the port uses `data-active` instead of an inline `color`
Linaria hashed class names (`StyledRatingIconContainer_abc123`) are not stable
across builds and cannot be matched byte-for-byte, so the parity target for
RatingInput is the semantic structure + the computed color, not the class name.
The port emits `data-active="true|false"` per star (matching the file's existing
`data-*` idiom in record_index.rs) and selects the color in parity-cells.css via
`var(--t-font-color-secondary)` / `var(--t-background-quaternary)` — the same
two theme tokens the reference reads. This is a mechanism substitution, not a
behavioral difference; it can only be confirmed pixel-equal once a real RATING
row exists to capture.
