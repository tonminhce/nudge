# Transition and keyframe audit (2026-11-30)

Method: scan every upstream .ts/.tsx/.css under packages/ and every Nudge .css/.rs under
rust/crates for `transition:`/`animation:`/`@keyframes`; Nudge CSS-module names are
normalized by stripping the trailing hash before comparing.

> Correction (2026-12-01, `feature/animation-tokens`): the upstream scan below included
> `packages/twenty-website`. Over the app packages only, the "0.14s-0.2s plain `ease`" cluster
> does not exist (`0.2s`/`0.14s` occur 0 times) and all 53 names in the "Genuinely missing"
> keyframe block are `twenty-website`/`twenty-docs` definitions. See
> `animations-token-inventory-2026-12-01.md` for the app-side inventory and live measurements.

## Transition tokens

Upstream interaction transitions cluster at **0.14s-0.2s with plain `ease`**
(0.2s x14, 0.15s x14, 0.14s x11, 180ms x8, 120ms x5, 0.18s x5). Nudge interaction
transitions use .1s-.3s but with an ease-in-out bias and several 1s entries that come from
ambient/idle animations, not interactions. The token-level gap: upstream interaction
transitions are shorter and use plain ease.

## Keyframes

Upstream defines 80 keyframes; Nudge defines 89 after hash normalization. Genuinely missing:

```
 - activityRowAppear
 - aiStepAppear
 - aiSummaryAppear
 - appCardEnter
 - barGrow
 - calendarDayAppear
 - caseCardEnter
 - chatBubbleRise
 - chatCardEnter
 - chatCardRise
 - chatCaretBlink
 - chatFileRowFade
 - chatThinkingBounce
 - confetti-burst
 - cursor-pop
 - dashboardWidgetAppear
 - donutSliceDraw
 - dotPop
 - employees-filter-pop-away
 - fieldRowAppear
 - fingerTap
 - headerIn
 - kanbanCardAppear
 - kanbanLaneAppear
 - kanbanSkeletonCardAppear
 - live-data-row-enter
 - marketplaceSkeletonPulse
 - noteCardAppear
 - objectAppearIcon
 - partnerCardEnter
 - pinnedActionIn
 - previewSkeletonShimmer
 - pricingFeatureItemEnter
 - pricingFeatureItemExit
 - profileNameEnter
 - profileRailEnter
 - promptTextSwap
 - promptWiggle
 - recordHeaderAppear
 - relationAppear
 - rowIn
 - serviceCardEnter
 - sidebarItemAppear
 - tabBarAppear
 - tableHeaderAppear
 - tableRowAppear
 - timelineRowAppear
 - whyTwentyMarqueeSlide
 - workflowBranchLabelAppear
 - workflowEdgeDraw
 - workflowNodeAppear
 - workflowNodeContentAppear
 - workflowPortsAppear
```

Caveats: names are compared after stripping CSS-module hashes; several of the missing
keyframes belong to surfaces Nudge has not ported yet (workflow editor, kanban, chat,
marketing pages) and a few belong to the twenty.website package. The port decision is per
keyframe: port the ones used by ported surfaces, record the rest as not-applicable with the
reason. Next step: for each keyframe on a ported surface, capture the reference behaviour
(wire + DOM + pixels) and port it with the upstream duration and easing.
