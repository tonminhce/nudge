# Icon color audit (2026-11-30)

Method: scan every upstream `packages/*` .ts/.tsx file for `<Icon...>` usages that pass an
explicit `color=` prop, and bucket the values. The Nudge generated set renders icons with
`currentColor`, so the color must be threaded at the call site; the audit lists which call
sites upstream colors explicitly, and with which token.

- upstream files scanned: all .ts/.tsx under /Users/tonminh-mac/Documents/GitHub/twenty/packages
- icons used with an explicit color upstream: 55
- color value buckets: design-token expressions 42, other expressions 57, hex 0, explicit currentColor 2

## Implication for the port

The dominant upstream pattern is a design-token color at the call site
(`theme.font.color.tertiary`, `themeCssVariables.*`, `SCENE.colors.*`, `inks.*`), so the
icon SVG itself stays `currentColor` and the parity work is at the call sites and the token
map, not inside the generated icon set. The exceptions that carry fixed colors inside the
component must be checked individually:

```
=== top 25 icons with colors ===
IconChevronDown -> ['SCENE.colors.textLight', 'THEME_LIGHT.font.color.extraLight', 'iconColor', 'inks.eyeInk']
IconButton -> ['accent', 'buttonAccent ===', 'danger', 'isFilterActive ?']
IconCheck -> ['THEME_LIGHT.border.color.blue', 'THEME_LIGHT.font.color.secondary', 'color', 'theme.color.blue']
IconSparkles -> ['SCENE.colors.mutedStrong', 'getActionIconColorOrThrow(', 'inks.eyeInk', 'themeCssVariables.color.purple11']
IconGripVertical -> ['gripColor', 'inks.eyeInk', 'theme.font.color.extraLight', 'themeCssVariables.font.color.tertiary']
IconX -> ['SCENE.colors.blue', 'theme.font.color.tertiary', 'themeCssVariables.tag.text.red']
IconPlus -> ['SCENE.colors.muted', 'theme.font.color.tertiary', 'themeCssVariables.font.color.tertiary']
IconLock -> ['theme.font.color.light', 'theme.font.color.tertiary', 'themeCssVariables.font.color.tertiary']
IconChevronRight -> ['theme.font.color.light', 'theme.font.color.tertiary', 'themeCssVariables.font.color.tertiary']
IconList -> ['SCENE.colors.textSecondary', 'inks.fieldInk']
IconLink -> ['THEME_LIGHT.font.color.secondary', 'theme.font.color.tertiary']
IconBuildingSkyscraper -> ['theme.font.color.tertiary', 'themeCssVariables.font.color.tertiary']
IconChevronLeft -> ['SCENE.colors.mutedStrong', 'inks.eyeInk']
IconComponent -> ['color', 'inks.fieldInk']
IconSettingsAutomation -> ['color', 'theme.font.color.primary']
IconBox -> ['color', 'theme.font.color.tertiary']
IconInfoCircle -> ['currentColor', 'theme.font.color.tertiary']
IconCoins -> ['currentColor', 'themeCssVariables.color.green9']
IconAlertTriangle -> ['theme.color.orange', 'theme.color.red']
IconOpenaiRaw -> ['props.color ??']
IconBrandXaiRaw -> ['props.color ??']
IconChartBar -> ['props.color']
IconBrandTypesafeAiRaw -> ['props.color ??']
IconHeartHandshake -> ['SCENE.colors.blue']
IconUser -> ['SCENE.colors.blue']
```

Open work: for each of the 55 icons, verify the Nudge call site passes the same token and
that the ported component (IconButton, the avatar chip, the navigation items) reproduces the
upstream color transitions (hover, active, disabled). Each divergence gets a capture under
rust/parity/icons/ and an open task in rust/UI_PARITY.md with file:line.
