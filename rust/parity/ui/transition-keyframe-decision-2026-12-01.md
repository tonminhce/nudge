# Transition token and keyframe port decisions (2026-12-01)

Branch `feature/animation-tokens`. Upstream source of truth: Twenty checkout
`packages/twenty-ui` (theme tokens + `.module.scss` primitives) and
`packages/twenty-front` (styled components). Live reference measured read-only from
`twenty-ref` at `http://127.0.0.1:3001/welcome` with the parity CDP harness
(`rust/tools/ui-parity-cdp.mjs`) under Chrome for Testing 158.0.8127.88. Raw capture:
`rust/parity/ui/reference-welcome-transition-2026-12-01.json`. No reference login and no
reference write were performed.

## 1. Interaction transition tokens

The port's `--t-animation-duration-*` and `--t-clickable-element-background-transition`
values are identical to the live reference and to upstream `Animation.ts` /
`ThemeCommon.ts`. Measured reference root custom properties vs the port mirror files
(`front-app/assets/tokens-{light,dark}.css`, `front-ui/theme/generated/tokens-{light,dark}.css`,
`front-ui/src/tokens/generated.rs`):

| token | reference (measured) | port | upstream source |
| --- | --- | --- | --- |
| `--t-animation-duration-instant` | `.075` | `.075` | `twenty-ui/.../Animation.ts:5` |
| `--t-animation-duration-fast` | `.15` | `.15` | `Animation.ts:6` |
| `--t-animation-duration-normal` | `.3` | `.3` | `Animation.ts:7` |
| `--t-animation-duration-slow` | `1.5` | `1.5` | `Animation.ts:8` |
| `--t-clickable-element-background-transition` | `background 0.1s ease` | `background 0.1s ease` | `ThemeCommon.ts:76`, `theme-light.css:76` |

Measured reference computed transitions vs the port declarations in
`front-app/assets/style.css` (and upstream real-app component file:line):

| port selector (style.css) | measured reference | port value | upstream (real app) |
| --- | --- | --- | --- |
| `.auth-input` (:272) | `all 0s ease` | `transition: all` → `all 0s ease` | `TextInput.tsx` has no `transition` |
| `.auth-submit` / `.t-button` (:281, :34) | `background 0.1s ease` | `background .1s` / `background 0.1s ease` | `Button.module.scss:47`, `ImageInput.module.scss:23` |
| `.t-switch` / `.t-switch-thumb` (:82, :85) | (login-gated) | `background-color/inset-inline-start calc(normal*1s) ease` | `Switch.module.scss:17,57` |
| `.t-table-row` / `.record-table-row` (:343, :329) | (login-gated) | `background-color calc(normal*1s)` | `TableRow.tsx:38` |
| `.drawer-item` (:310) | (login-gated) | `background/color calc(fast*1s) ease, gap calc(normal*1s) ease` | `MainNavigationDrawerTab.tsx:57` |
| `.record-side-panel-shell` (:573) | (login-gated) | `width calc(normal*1s)` | `SidePanelForDesktop.tsx:36` |
| `.command-menu-panel` (:592) | (login-gated) | `transform calc(normal*1s) cubic-bezier(0.42,0,0.58,1)` | `CommandMenuOpenContainer.tsx:99` framer-motion `{duration: normal}` → default easeInOut = `cubic-bezier(0.42,0,0.58,1)` |
| `.t-collapsible-content` (:133,135,136) | `0.3s ease-in-out` (evidence) | `height/width/opacity calc(normal*1s) ease-in-out` | `animation-browser-evidence.json:189-191` |
| `.t-toast-item` (:156) | `0.5s ease-in-out` (evidence) | `grid-template-rows/opacity/transform 500ms ease-in-out` | `animation-browser-evidence.json:317-319` (sonner) |

Result: every interaction transition in the owned stylesheets already resolves to the
upstream duration and easing. The `ease-in-out` instances are confined to the collapsible
and the toast (both confirmed ease-in-out in the measured reference) and to ambient
animations; there is no interaction transition resolving above `calc(normal*1s) = 0.3s`.
The `1s`/`1.5s`/`2s` values in the stylesheets belong to ambient/idle animations
(skeleton shimmer `1.5s ease-in-out infinite`, avatar pulsing, progress indeterminate,
monaco/codicon/spin) and are kept at their upstream durations per the worklist. No token
or transition-token edit is warranted; changing them would move the port off the measured
reference.

## 2. Missing keyframes

All 53 keyframes listed as "genuinely missing" in
`transition-keyframe-audit-2026-11-30.md` are declared in `packages/twenty-website/src`
(the marketing site's auto-playing `app-preview` mock, feature-card visuals, and
marketplace/pricing pages). None belong to the CRM design system. The 26 keyframes the
real app declares under `packages/twenty-front/src` are all already present in the port
(`animated-container-animatedContainerFadeIn`, `animated-ease-in-animatedEaseInFadeIn`,
`emptyStateFadeIn`, `sidePanelShrinkFromFullWidth`, `caret-blink`, `base-chip-flash`,
`logConsole*`, `gettingStarted*`, `onboarding*`, `settings-section-anchor-highlight`,
`shimmer-wave`, `email-recipient-chip-flash`, `calendarDayEnded`, and the rest).

Decision per group — **not-applicable**, reason: source is `twenty-website`, not a surface
Nudge ships. The marketing preview animates a scripted fake UI; the real app renders these
surfaces instantly (e.g. the real people table has no row-entrance keyframe — `TableRow.tsx`
only transitions `background-color` on hover).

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

No CRM-app keyframe is missing, so none are ported. The audit's "80 upstream / 89 port"
gap is entirely the `twenty-website` preview set, which Nudge does not port.
