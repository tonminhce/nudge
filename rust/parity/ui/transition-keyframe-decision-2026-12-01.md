# Transition token and keyframe port decisions (2026-12-01)

Branch `feature/animation-tokens`. Upstream source of truth: the Twenty checkout
(`packages/twenty-ui` theme tokens and `.module.scss` primitives, `packages/twenty-front`
styled components). Live reference measured read-only from `twenty-ref` at
`http://127.0.0.1:3001` with the parity CDP harness (`rust/tools/ui-parity-cdp.mjs`) under
Chrome for Testing 158.0.8127.88. The reference database was not written to.

Captures:

- `rust/parity/ui/reference-welcome-transition-2026-12-01.json` — reference welcome surface.
- `rust/parity/ui/reference-interactions-transition-2026-12-01.json` — reference census of
  every element with a live transition on the signed-in people grid and the command menu.
- `rust/parity/ui/port-css-transition-2026-12-01.json` — port stylesheet measured in the
  same browser, same stylesheet order the app loads (`index.html:75-80`).
- `rust/parity/ui/port-css-transition-before-2026-12-01.json` — the same measurement before
  the row transition fix.

## 1. Interaction transition tokens

Root custom properties, reference measured live against the port mirrors
(`front-app/assets/tokens-{light,dark}.css`, `front-ui/theme/generated/tokens-{light,dark}.css`,
`front-ui/src/tokens/generated.rs`):

| token | reference (measured) | port (measured) | upstream source |
| --- | --- | --- | --- |
| `--t-animation-duration-instant` | `.075` | `.075` | `twenty-ui/.../Animation.ts:5` |
| `--t-animation-duration-fast` | `.15` | `.15` | `Animation.ts:6` |
| `--t-animation-duration-normal` | `.3` | `.3` | `Animation.ts:7` |
| `--t-animation-duration-slow` | `1.5` | `1.5` | `Animation.ts:8` |
| `--t-clickable-element-background-transition` | `background 0.1s ease` | `background 0.1s ease` | `ThemeCommon.ts:76` |

Complete set of transitions measured on the reference people grid and command menu, with the
port counterpart measured in the same browser:

| reference element (measured) | reference value | port selector | port value (measured) | upstream source |
| --- | --- | --- | --- | --- |
| nav item `s1uu8zwp` "Home"/"Settings" | `background 0.15s, color 0.15s, gap 0.3s ease, ease, ease` | `.drawer-item` | identical | `MainNavigationDrawerTab.tsx:57` |
| collapsible `_panel_i9x0u_1` | `height 0.3s ease-in-out, opacity 0.3s ease-in-out` | `.t-collapsible-content` | `opacity 0.3s ease-in-out` (+ height/width variants) | measured reference |
| button `_button_1tycy_1`, "Filter"/"Sort"/"Options" | `background 0.1s ease` | `.t-button`, `.auth-submit` | `background 0.1s ease` | `Button.module.scss:47` |
| context menu item `_root_fylp5_2` | `background 0.075s ease` | `.t-list-item-action`, `.command-menu-item` | `background 0.075s ease` | `themeCssVariables.animation.duration.instant` |
| side panel `sobflnn`, drawer `sufr6t7` | `width 0.3s ease` | `.record-side-panel-shell` | `width 0.3s ease` | `SidePanelForDesktop.tsx:36` |
| auth field | `all 0s ease` | `.auth-input` | `all 0s ease` | `TextInput.tsx` declares no transition |
| record table row `slojy2m`, cell `record-table-column-field-0`, header cell `header-cell` | `all 0s ease` | `.record-table-row` | `all 0s ease` (was `background-color 0.3s ease`) | `RecordTableRowSortable.tsx:55` sets `transition: null`; the `record-table` directory declares no row background transition |
| generic table row | not on the grid | `.t-table-row` | `background-color 0.3s ease` | `TableRow.tsx:38` |
| switch | (no switch on the grid) | `.t-switch`, `.t-switch-thumb` | `background-color`/`inset-inline-start 0.3s ease` | `Switch.module.scss:17,57` |
| toast item | `0.5s ease-in-out` (measured in `animation-browser-evidence.json:317-319`) | `.t-toast-item` | `grid-template-rows, opacity, transform 0.5s ease-in-out` | sonner |
| command menu panel | framer-motion `{duration: normal}` = default easeInOut | `.command-menu-panel` | `transform 0.3s cubic-bezier(0.42, 0, 0.58, 1)` | `CommandMenuOpenContainer.tsx:99` |

### Change made

`front-app/assets/style.css:329` — the record index grid row carried
`transition: background-color calc(var(--t-animation-duration-normal) * 1s)`, so a hover
highlight eased over 0.3s. The reference row, cell and header cell all compute to
`all 0s ease`, and upstream's `record-table` directory declares no row background
transition (`RecordTableRowSortable.tsx:55` sets `transition: null` on the row). The
declaration was removed; the generic `.t-table-row` keeps upstream `TableRow.tsx:38`.

Measured before → after for `.record-table-row`:
`background-color 0.3s ease` → `all 0s ease`, matching the reference row.

`front-app/src/main.rs:171` asserts the row rule so the value cannot silently regress.

### Reference transitions with no port counterpart

Not-applicable, reason: the feature is not ported, so there is nothing to transition.

| reference element (measured) | value | reason |
| --- | --- | --- |
| drawer section title chevron `s1gro1wk` | `opacity 0.15s ease` | upstream `NavigationDrawerSectionTitle.tsx:44-47` reveals a chevron on hover; the port's drawer section labels have no chevron element |
| drag-and-drop drop target `seaqonp` | `background-color 0.12s ease-out` | upstream `DragDropItemDropTarget.tsx:22`; the port's record grid has no drag-and-drop |
| cell drag handle `s19ruk3m` | `opacity 0.1s` | upstream `RecordTableCellDragAndDrop.tsx:30`; the port has no cell drag handle |
| navigation drawer width `sufr6t7` | `width 0.3s ease` | upstream `NavigationDrawer.tsx:40` animates the drawer width on collapse; the port collapses the drawer with a media query only, so there is no animated width |

The `ease-in-out` instances in the port are confined to the collapsible and the toast (both
confirmed ease-in-out in the measured reference) plus ambient animations, and no interaction
transition resolves above `calc(normal*1s) = 0.3s`. The `1s`/`1.5s` values belong to
ambient/idle animations (skeleton shimmer `1.5s ease-in-out infinite`, avatar pulsing,
progress indeterminate, monaco/codicon) and are kept at their upstream durations.

## 2. Missing keyframes

All 53 keyframes listed as "genuinely missing" in
`transition-keyframe-audit-2026-11-30.md` are declared in `packages/twenty-website/src`
(the marketing site's auto-playing `app-preview` mock, feature-card visuals, and
marketplace/pricing pages). None belong to the CRM design system. The 26 keyframes the real
app declares under `packages/twenty-front/src` are all already present in the port
(`animated-container-animatedContainerFadeIn`, `animated-ease-in-animatedEaseInFadeIn`,
`emptyStateFadeIn`, `sidePanelShrinkFromFullWidth`, `caret-blink`, `base-chip-flash`,
`logConsole*`, `gettingStarted*`, `onboarding*`, `settings-section-anchor-highlight`,
`shimmer-wave`, `email-recipient-chip-flash`, `calendarDayEnded`, and the rest).

Decision per group — **not-applicable**, reason: source is `twenty-website`, not a surface
Nudge ships. The marketing preview animates a scripted fake UI; the real app renders these
surfaces instantly (for example the real people table has no row-entrance keyframe, and the
measured reference row confirms the instant hover change).

| keyframes | upstream file:line (all twenty-website) | reason |
| --- | --- | --- |
| `tableRowAppear`, `tableHeaderAppear` | `app-preview/pages/table/TablePage.tsx:89,64` (420ms `EASING.standard`) | marketing app-preview mock table |
| `recordHeaderAppear`, `fieldRowAppear`, `relationAppear`, `tabBarAppear` | `app-preview/pages/record/RecordPage.tsx:56,98,171,253` | marketing app-preview record mock |
| `headerIn`, `rowIn` | `sections/product-feature/ContactsVisual/ContactsVisual.tsx:99,134` | marketing feature-card contacts demo |
| `sidebarItemAppear` | `app-preview/shell/SidebarItem.tsx:47` | marketing app-preview shell |
| `objectAppearIcon` | `app-preview/primitives/PreviewIcon.tsx:66` | marketing app-preview icon |
| `dashboardWidgetAppear`, `barGrow`, `donutSliceDraw` | `app-preview/pages/dashboard/*` | marketing app-preview charts |
| `noteCardAppear`, `timelineRowAppear`, `activityRowAppear`, `calendarDayAppear` | `app-preview/pages/record/*` | marketing app-preview record panels |
| `kanbanCardAppear`, `kanbanLaneAppear`, `kanbanSkeletonCardAppear` | `app-preview/pages/kanban/*` | marketing kanban preview |
| `workflowNodeAppear`, `workflowNodeContentAppear`, `workflowPortsAppear`, `workflowEdgeDraw`, `workflowBranchLabelAppear` | `app-preview/pages/workflow/*` | marketing workflow preview |
| `chatCardEnter`, `chatCardRise`, `chatBubbleRise`, `chatCaretBlink`, `chatFileRowFade`, `chatThinkingBounce`, `promptTextSwap`, `promptWiggle`, `fingerTap` | `app-preview/terminal/*` | marketing terminal/chat demo |
| `aiStepAppear`, `aiSummaryAppear` | `app-preview/product-visual/AiSteps.tsx` | marketing AI visual |
| `pinnedActionIn`, `previewSkeletonShimmer`, `dotPop` | `app-preview/shell/*`, `app-preview/primitives/*`, `app-preview/stage/*` | marketing chrome |
| `appCardEnter`, `partnerCardEnter`, `serviceCardEnter`, `profileNameEnter`, `profileRailEnter`, `marketplaceSkeletonPulse` | `apps-marketplace/*`, `partners-marketplace/*` | marketing marketplace |
| `pricingFeatureItemEnter`, `pricingFeatureItemExit`, `whyTwentyMarqueeSlide`, `caseCardEnter` | `sections/pricing-plans/*`, `sections/why-twenty-marquee/*`, `sections/feature-cards/*` | marketing landing sections |
| `confetti-burst`, `cursor-pop`, `live-data-row-enter`, `employees-filter-pop-away` | `sections/feature-cards/*` | marketing feature cards |

No CRM-app keyframe is missing, so none are ported. The audit's "80 upstream / 89 port" gap
is entirely the `twenty-website` preview set, which Nudge does not port.
