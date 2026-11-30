# Twenty CRM 2.61.0 animation inventory

Upstream commit: `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`.
Source roots: `packages/twenty-front/src` and `packages/twenty-ui/src`.
Story, test, spec, and website sources are excluded. The declaration index includes CSS/SCSS rules and motion properties embedded in product TS/TSX/JS/JSX.

Inventory totals: 40 CSS `@keyframes` blocks across 39 unique keyframe names; 960 source lines matching animation, transition, reduced-motion, transform-origin, transform/translate/scale/rotate, opacity, or declarative motion timing/state fields in 257 files. The duplicated `caret-blink` source name has separate sign-in and settings OTP definitions; the upstream build hashes those component-local blocks separately.

## Duration tokens

```text
packages/twenty-ui/src/theme/theme-light.css:31: --t-animation-duration-instant: 0.075;
packages/twenty-ui/src/theme/theme-light.css:32: --t-animation-duration-fast: 0.15;
packages/twenty-ui/src/theme/theme-light.css:33: --t-animation-duration-normal: 0.3;
packages/twenty-ui/src/theme/theme-light.css:34: --t-animation-duration-slow: 1.5;
packages/twenty-ui/src/theme/theme-dark.css:31: --t-animation-duration-instant: 0.075;
packages/twenty-ui/src/theme/theme-dark.css:32: --t-animation-duration-fast: 0.15;
packages/twenty-ui/src/theme/theme-dark.css:33: --t-animation-duration-normal: 0.3;
packages/twenty-ui/src/theme/theme-dark.css:34: --t-animation-duration-slow: 1.5;
```

## Complete keyframe blocks

### `calendarDayEnded` — `packages/twenty-front/src/modules/activities/calendar/components/CalendarDayCardContent.tsx:17`

```css
@keyframes calendarDayEnded {
    to {
      background-color: ${themeCssVariables.background.primary};
    }
  }
```

### `email-recipient-chip-flash` — `packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:63`

```css
@keyframes email-recipient-chip-flash {
    0%,
    100% {
      filter: none;
    }
    50% {
      filter: brightness(0.85);
    }
  }
```

### `shimmer-wave` — `packages/twenty-front/src/modules/ai-chat/components/ShimmeringText.tsx:26`

```css
@keyframes shimmer-wave {
    0% {
      background-position: 200% top;
    }
    100% {
      background-position: -200% top;
    }
  }
```

### `blink` — `packages/twenty-front/src/modules/ai-chat/message-content/components/TerminalOutput.tsx:76`

```css
@keyframes blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0;
    }
  }
```

### `animated-ease-in-animatedEaseInFadeIn` — `packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:25`

```css
@keyframes animated-ease-in-animatedEaseInFadeIn {
      from {
        opacity: 0;
      }
      to {
        opacity: 1;
      }
    }
```

### `caret-blink` — `packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:103`

```css
@keyframes caret-blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0;
    }
  }
```

### `getting-started-step-card-draw-check` — `packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:86`

```css
@keyframes getting-started-step-card-draw-check {
    to {
      stroke-dashoffset: 0;
    }
  }
```

### `gettingStartedStepPreviewFloatingCardIn` — `packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:22`

```css
@keyframes gettingStartedStepPreviewFloatingCardIn {
    from {
      opacity: 0;
      transform: var(--floating-card-entry-transform);
    }
    to {
      opacity: 1;
      transform: var(--floating-card-transform);
    }
  }
```

### `logConsoleSpacerEntrance` — `packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:97`

```css
@keyframes logConsoleSpacerEntrance {
    from {
      height: 0;
    }
  }
```

### `logConsolePanelEntrance` — `packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:152`

```css
@keyframes logConsolePanelEntrance {
    from {
      height: 0;
      opacity: 0;
    }
  }
```

### `logConsoleLiveEntryEntrance` — `packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:46`

```css
@keyframes logConsoleLiveEntryEntrance {
    from {
      height: 0;
      opacity: 0;
    }
  }
```

### `logConsoleLiveEntryHighlight` — `packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:53`

```css
@keyframes logConsoleLiveEntryHighlight {
    from {
      background-color: ${themeCssVariables.accent.quaternary};
    }
  }
```

### `developer-mode-caret-blink` — `packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:32`

```css
@keyframes developer-mode-caret-blink {
    50% {
      opacity: 0;
    }
  }
```

### `onboardingConstructionSiteIn` — `packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:30`

```css
@keyframes onboardingConstructionSiteIn {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
```

### `onboardingPulsingLogo` — `packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:10`

```css
@keyframes onboardingPulsingLogo {
    from {
      opacity: 1;
    }
    to {
      opacity: 0.4;
    }
  }
```

### `onboardingFreeCreditsProgressBarGrow` — `packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:23`

```css
@keyframes onboardingFreeCreditsProgressBarGrow {
    from {
      width: 0;
    }
  }
```

### `onboardingFreeCreditsProgressBarGlint` — `packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:87`

```css
@keyframes onboardingFreeCreditsProgressBarGlint {
    from {
      transform: translateX(-100%);
    }

    to {
      transform: translateX(100%);
    }
  }
```

### `onboardingImportPreviewEventCardIn` — `packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:109`

```css
@keyframes onboardingImportPreviewEventCardIn {
    from {
      opacity: 0;
      transform: var(--event-card-entry-transform);
    }
    to {
      opacity: 1;
      transform: var(--event-card-transform);
    }
  }
```

### `onboardingImportPreviewArrowIn` — `packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:30`

```css
@keyframes onboardingImportPreviewArrowIn {
    from {
      opacity: 0.3;
      transform: translateX(-6px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
```

### `settings-section-anchor-highlight` — `packages/twenty-front/src/modules/settings/components/SettingsSectionAnchor.tsx:24`

```css
@keyframes settings-section-anchor-highlight {
    from {
      background-color: ${themeCssVariables.accent.tertiary};
    }
    to {
      background-color: transparent;
    }
  }
```

### `caret-blink` — `packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:44`

```css
@keyframes caret-blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0;
    }
  }
```

### `sidePanelShrinkFromFullWidth` — `packages/twenty-front/src/modules/side-panel/components/SidePanelForDesktop.tsx:42`

```css
@keyframes sidePanelShrinkFromFullWidth {
    from {
      width: 100%;
    }
  }
```

### `emptyStateFadeIn` — `packages/twenty-front/src/modules/ui/feedback/empty-state/components/EmptyState.tsx:15`

```css
@keyframes emptyStateFadeIn {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
```

### `base-chip-flash` — `packages/twenty-front/src/modules/ui/input/components/BaseChip.tsx:54`

```css
@keyframes base-chip-flash {
    0%,
    100% {
      filter: none;
    }
    50% {
      filter: brightness(0.85);
    }
  }
```

### `animated-container-animatedContainerFadeIn` — `packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:14`

```css
@keyframes animated-container-animatedContainerFadeIn {
      from {
        opacity: 0;
      }
      to {
        opacity: 1;
      }
    }
```

### `animated-checkmark-draw-checkmark` — `packages/twenty-front/src/modules/ui/navigation/step-bar/components/internal/AnimatedCheckmark/AnimatedCheckmark.tsx:11`

```css
@keyframes animated-checkmark-draw-checkmark {
      from {
        stroke-dashoffset: 1;
      }
      to {
        stroke-dashoffset: 0;
      }
    }
```

### `animated-circle-loading-animatedCircleLoadingSpin` — `packages/twenty-front/src/modules/workflow/components/internal/AnimatedCircleLoading/AnimatedCircleLoading.tsx:13`

```css
@keyframes animated-circle-loading-animatedCircleLoadingSpin {
      from {
        transform: rotate(0deg);
      }
      to {
        transform: rotate(360deg);
      }
    }
```

### `defaultIdle` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:118`

```css
@keyframes defaultIdle {
  0%,
  #{math.percentage(math.div(2200ms, $default-duration))},
  #{math.percentage(math.div(2420ms, $default-duration))},
  #{math.percentage(math.div(3820ms, $default-duration))},
  100% {
    transform: translateX(0) scaleY(1);
  }

  #{math.percentage(math.div(2280ms, $default-duration))},
  #{math.percentage(math.div(2340ms, $default-duration))} {
    transform: translateX(0) scaleY(0.153846154);
  }

  #{math.percentage(math.div(4040ms, $default-duration))},
  #{math.percentage(math.div(4940ms, $default-duration))} {
    transform: translateX(8%) scaleY(1);
  }
}
```

### `happyIdle` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:138`

```css
@keyframes happyIdle {
  0%,
  #{math.percentage(math.div(500ms, $happy-duration))},
  100% {
    transform: translateY(0);
  }

  #{math.percentage(math.div(800ms, $happy-duration))},
  #{math.percentage(math.div(1000ms, $happy-duration))} {
    transform: translateY(-4.5%);
  }
}
```

### `winkEye` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:151`

```css
@keyframes winkEye {
  0%,
  #{math.percentage(math.div(1800ms, $wink-duration))},
  100% {
    opacity: 1;
    transform: scaleY(1);
  }

  #{math.percentage(math.div(1920ms, $wink-duration))},
  #{math.percentage(math.div(2470ms, $wink-duration))} {
    opacity: 0;
    transform: scaleY(0.153846154);
  }
}
```

### `winkExpression` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:166`

```css
@keyframes winkExpression {
  0%,
  #{math.percentage(math.div(1800ms, $wink-duration))},
  100% {
    opacity: 0;
  }

  #{math.percentage(math.div(1920ms, $wink-duration))},
  #{math.percentage(math.div(2470ms, $wink-duration))} {
    opacity: 1;
  }
}
```

### `surprisedIdle` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:179`

```css
@keyframes surprisedIdle {
  0%,
  #{math.percentage(math.div(1600ms, $surprised-duration))},
  100% {
    transform: scale(1);
  }

  #{math.percentage(math.div(1750ms, $surprised-duration))},
  #{math.percentage(math.div(2000ms, $surprised-duration))} {
    transform: scale(1.184210526);
  }
}
```

### `sleepyIdle` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:192`

```css
@keyframes sleepyIdle {
  0%,
  #{math.percentage(math.div(300ms, $sleepy-duration))},
  100% {
    opacity: 0;
    transform: translate(-4.75069%, 13.99903%) scale(0.874968, 0.852958);
  }

  #{math.percentage(math.div(1400ms, $sleepy-duration))},
  #{math.percentage(math.div(1600ms, $sleepy-duration))} {
    opacity: 1;
    transform: translate(0, 0) scale(1, 1);
  }

  #{math.percentage(math.div(2700ms, $sleepy-duration))} {
    opacity: 0;
    transform: translate(4.50026%, -14.49951%) scale(1.093712, 1.088168);
    animation-timing-function: step-end;
  }
}
```

### `loveIdle` — `packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:213`

```css
@keyframes loveIdle {
  0%,
  #{math.percentage(math.div(900ms, $love-duration))},
  #{math.percentage(math.div(1210ms, $love-duration))},
  #{math.percentage(math.div(1290ms, $love-duration))},
  100% {
    transform: translateY(0) scale(1);
  }

  #{math.percentage(math.div(1020ms, $love-duration))},
  #{math.percentage(math.div(1070ms, $love-duration))},
  #{math.percentage(math.div(1410ms, $love-duration))},
  #{math.percentage(math.div(1460ms, $love-duration))} {
    transform: translateY(-0.328125%) scale(1.205882353);
  }
}
```

### `toastCountdown` — `packages/twenty-ui/src/components/feedback/Toast/internal/components/ToastProgress.module.scss:16`

```css
@keyframes toastCountdown {
  from {
    width: var(--toast-countdown-width);
  }

  to {
    width: 0;
  }
}
```

### `avatarPulsing` — `packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:90`

```css
@keyframes avatarPulsing {
  from {
    opacity: 1;
  }
  to {
    opacity: 0.4;
  }
}
```

### `loaderDot` — `packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:30`

```css
@keyframes loaderDot {
  0% {
    transform: translateX(-16px);
    width: 8px;
    height: 8px;
  }

  15% {
    transform: translateX(0);
    width: 12px;
    height: 2px;
  }

  30%,
  100% {
    transform: translateX(16px);
    width: 8px;
    height: 8px;
  }
}
```

### `progressBarIndeterminate` — `packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:53`

```css
@keyframes progressBarIndeterminate {
  from {
    transform: translateX(-100%);
  }

  to {
    transform: translateX(400%);
  }
}
```

### `progressRingIndeterminate` — `packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:37`

```css
@keyframes progressRingIndeterminate {
  to {
    transform: rotate(270deg);
  }
}
```

### `skeletonShimmer` — `packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:42`

```css
@keyframes skeletonShimmer {
  to {
    transform: translateX(100%);
  }
}
```

## Motion constants referenced by animated components

```text
packages/twenty-front/src/modules/ui/theme/constants/EaseOut.ts:1: export const EASE_OUT = [0.2, 0, 0, 1] as const;
packages/twenty-front/src/modules/navigation/constants/NavigationDrawerModeTransition.ts:1: export const NAVIGATION_DRAWER_MODE_TRANSITION = {
packages/twenty-front/src/modules/navigation/constants/NavigationDrawerModeTransition.ts:2: durationInMs: 180,
packages/twenty-front/src/modules/navigation/constants/NavigationDrawerModeTransition.ts:3: easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
packages/twenty-front/src/modules/navigation/constants/NavigationDrawerModeTransition.ts:4: offsetInPx: 8,
packages/twenty-front/src/modules/navigation/constants/NavigationDrawerModeTransition.ts:5: } as const;
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:1: import { themeCssVariables } from 'twenty-ui/theme';
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:2: 
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:3: export const SIDE_PANEL_ANIMATION_VARIANTS = {
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:4: fullScreen: {
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:5: x: '0%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:6: width: '100%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:7: height: '100%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:8: bottom: '0',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:9: top: '0',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:10: },
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:11: normal: {
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:12: x: '0%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:13: width: themeCssVariables.sidePanelWidth,
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:14: height: '100%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:15: bottom: '0',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:16: top: '0',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:17: },
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:18: closed: {
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:19: x: '100%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:20: width: themeCssVariables.sidePanelWidth,
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:21: height: '100%',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:22: bottom: '0',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:23: top: 'auto',
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:24: },
packages/twenty-front/src/modules/side-panel/constants/SidePanelAnimationVariants.ts:25: };
packages/twenty-front/src/modules/log-console/constants/LogConsoleAnimationEasing.ts:1: export const LOG_CONSOLE_ANIMATION_EASING = 'cubic-bezier(0.33, 1, 0.68, 1)';
packages/twenty-front/src/modules/onboarding/constants/OnboardingMotionSlideOffset.ts:1: export const ONBOARDING_MOTION_SLIDE_OFFSET = 12;
packages/twenty-front/src/modules/onboarding/constants/OnboardingMotionStaggerDelay.ts:1: export const ONBOARDING_MOTION_STAGGER_DELAY = 0.07;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:1: import { EASE_OUT } from '@/ui/theme/constants/EaseOut';
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:2: import { styled } from '@linaria/react';
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:3: import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:4: import { useTheme } from 'twenty-ui/theme';
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:5: 
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:6: const ROLL_OFFSET_PERCENT = 60;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:7: 
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:8: const StyledContainer = styled.span`
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:9: display: inline-flex;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:10: position: relative;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:11: `;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:12: 
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:13: type GettingStartedRollingTextProps = {
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:14: text: string;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:15: };
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:16: 
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:17: export const GettingStartedRollingText = ({
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:18: text,
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:19: }: GettingStartedRollingTextProps) => {
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:20: const theme = useTheme();
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:21: const shouldReduceMotion = useReducedMotion();
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:22: const rollOffsetPercent = shouldReduceMotion ? 0 : ROLL_OFFSET_PERCENT;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:23: 
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:24: return (
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:25: <StyledContainer>
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:26: <AnimatePresence initial={false} mode="popLayout">
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:27: <motion.span
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:28: key={text}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:29: initial={{ opacity: 0, y: `${rollOffsetPercent}%` }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:30: animate={{ opacity: 1, y: '0%' }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:31: exit={{ opacity: 0, y: `${-rollOffsetPercent}%` }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:32: transition={{
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:33: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:34: ease: EASE_OUT,
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:35: }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:36: >
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:1: import { GETTING_STARTED_CONTENT_MAX_WIDTH } from '@/getting-started/constants/GettingStartedContentMaxWidth';
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:2: 
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:3: export const GETTING_STARTED_STACKED_STEP_DIMENSIONS = {
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:4: height: 44,
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:5: overlap: 6,
packages/twenty-front/src/modules/getting-started/constants/GettingStartedStackedStepDimensions.ts:6: depthShrinkRatio: 32 / GETTING_STARTED_CONTENT_MAX_WIDTH,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:1: import { isDefined } from 'twenty-shared/utils';
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:2: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:3: import { ONBOARDING_CONSTRUCTION_SITE_FINAL_STAGE_INDEX } from '@/onboarding/components/OnboardingConstructionSite/buildOnboardingConstructionSiteScene';
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:4: import { type OnboardingConstructionSiteConstruction } from '@/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSiteConstruction';
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:5: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:6: const INITIAL_STAGE_INDEX = -1;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:7: const TRANSITION_SECONDS_PER_STEP = 1.6;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:8: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:9: type Transition = {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:10: lowerStageIndex: number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:11: segments: { upperStageIndex: number; startPosition: number }[];
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:12: position: number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:13: direction: 1 | -1;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:14: durationSeconds: number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:15: };
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:16: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:17: const clampToUnitRange = (value: number) => Math.max(0, Math.min(1, value));
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:18: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:19: const easeInOutCubic = (ratio: number) =>
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:20: ratio < 0.5 ? 4 * ratio * ratio * ratio : 1 - Math.pow(-2 * ratio + 2, 3) / 2;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:21: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:22: export type OnboardingConstructionSiteTimeline = {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:23: setTargetStageIndex: (stageIndex: number) => void;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:24: jumpToStageIndex: (stageIndex: number) => void;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:25: advance: (deltaSeconds: number) => void;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:26: isTransitioning: () => boolean;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:27: getConstruction: () => OnboardingConstructionSiteConstruction;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:28: getMotion: () => number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:29: getFinaleBump: () => number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:30: };
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:31: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:32: export const createOnboardingConstructionSiteTimeline = ({
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:33: transitionSecondsPerStep = TRANSITION_SECONDS_PER_STEP,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:34: easing = easeInOutCubic,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:35: }: {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:36: transitionSecondsPerStep?: number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:37: easing?: (ratio: number) => number;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:38: } = {}): OnboardingConstructionSiteTimeline => {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:39: const getTransitionSeconds = (stepCount: number) =>
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:40: transitionSecondsPerStep * Math.sqrt(stepCount);
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:41: let settledStageIndex = INITIAL_STAGE_INDEX;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:42: let transition: Transition | null = null;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:43: let pendingStageIndex: number | null = null;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:44: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:45: const getUpperStageIndex = (activeTransition: Transition) =>
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:46: activeTransition.segments[activeTransition.segments.length - 1]
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:47: .upperStageIndex;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:48: 
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:49: const getTargetStageIndex = (activeTransition: Transition) =>
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:1: export const CHART_MOTION_CONFIG = {
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:2: mass: 0.01,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:3: tension: 2000,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:4: friction: 100,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:5: clamp: true,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:6: precision: 0.01,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:7: velocity: 10,
packages/twenty-front/src/modules/page-layout/widgets/graph/constants/ChartMotionConfig.ts:8: };
```

## Complete motion declaration index

Each row preserves the exact upstream source line and line number. The index includes animation and transition shorthand/longhand, reduced-motion rules, opacity/transform geometry, and declarative motion fields such as delay, easing, initial, animate, and exit.

```text
packages/twenty-front/src/index.css:56: --dnd-drag-feedback-opacity: 0.6;
packages/twenty-front/src/index.css:57: --dnd-drag-source-opacity: 0.3;
packages/twenty-front/src/index.css:63: opacity: var(--dnd-drag-feedback-opacity) !important;
packages/twenty-front/src/loading/components/LeftPanelSkeletonLoader.tsx:53: initial={false}
packages/twenty-front/src/loading/components/LeftPanelSkeletonLoader.tsx:54: animate={{
packages/twenty-front/src/loading/components/LeftPanelSkeletonLoader.tsx:56: opacity: isMobile ? 0 : 1,
packages/twenty-front/src/loading/components/LeftPanelSkeletonLoader.tsx:59: duration: theme.animation.duration.fast,
packages/twenty-front/src/modules/activities/calendar/components/CalendarDayCardContent.tsx:17: @keyframes calendarDayEnded {
packages/twenty-front/src/modules/activities/calendar/components/CalendarDayCardContent.tsx:24: animation: calendarDayEnded calc(var(--t-animation-duration-fast) * 1s) ease
packages/twenty-front/src/modules/activities/emails/components/ChatThreadPendingMessage.tsx:20: opacity: ${({ isDimmed }) => (isDimmed ? 0.6 : 1)};
packages/twenty-front/src/modules/activities/emails/components/ChatThreadPendingMessage.tsx:30: opacity: ${({ isDimmed }) => (isDimmed ? 0.6 : 1)};
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:24: opacity: 0;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:31: opacity: 1;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:59: opacity: 1;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:63: @keyframes email-recipient-chip-flash {
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientChip.tsx:74: animation: email-recipient-chip-flash 300ms ease-in-out 2;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientsFieldChipCell.tsx:30: opacity: 0;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientsFieldChipCell.tsx:33: transition: opacity 120ms ease-out;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientsFieldChipCell.tsx:47: opacity: 1;
packages/twenty-front/src/modules/activities/emails/recipients/components/EmailRecipientsFieldInput.tsx:79: transition:
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditor.tsx:39: transition-duration: calc(
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditor.tsx:42: transition-property: left, top, width, height;
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditor.tsx:43: transition-timing-function: ease-out;
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditor.tsx:161: transition: transform
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditor.tsx:172: transform: rotate(90deg);
packages/twenty-front/src/modules/advanced-text-editor/components/AdvancedTextEditorTableHandleMenu.tsx:27: transform: translate(-50%, -50%);
packages/twenty-front/src/modules/advanced-text-editor/extensions/resizable-image/ResizableImageView.tsx:50: transform: translateY(-50%);
packages/twenty-front/src/modules/advanced-text-editor/types/AdvancedTextEditorBlockCatalog.ts:45: translate: (message: MessageDescriptor) => string,
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:47: opacity: ${({ disabled }) => (disabled ? 0.5 : 1)};
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:64: transition: width 180ms cubic-bezier(0.22, 1, 0.36, 1);
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:70: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:71: transition: none;
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:93: transition: background-color 180ms ease-out;
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:96: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:97: transition: none;
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:111: transform: translateY(-50%);
packages/twenty-front/src/modules/ai-chat/components/AiModelTierSlider.tsx:122: opacity: 0;
packages/twenty-front/src/modules/ai-chat/components/ShimmeringText.tsx:7: animation: shimmer-wave 1s infinite linear;
packages/twenty-front/src/modules/ai-chat/components/ShimmeringText.tsx:20: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/ai-chat/components/ShimmeringText.tsx:22: animation: none;
packages/twenty-front/src/modules/ai-chat/components/ShimmeringText.tsx:26: @keyframes shimmer-wave {
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:125: transition-duration: calc(
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:128: transition-property: flex-grow;
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:129: transition-timing-function: ease-out;
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:133: transition-property: none;
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:136: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/ai-chat/composer/components/AiChatEditorSection.tsx:137: transition-property: none;
packages/twenty-front/src/modules/ai-chat/message-content/components/CodeExecutionDisplay.tsx:69: transition: background calc(${themeCssVariables.animation.duration.fast} * 1s);
packages/twenty-front/src/modules/ai-chat/message-content/components/LazyMarkdownRendererStyledComponents.tsx:134: transition: all calc(${themeCssVariables.animation.duration.fast} * 1s) ease;
packages/twenty-front/src/modules/ai-chat/message-content/components/MarkdownCodeBlock.tsx:22: opacity: 0;
packages/twenty-front/src/modules/ai-chat/message-content/components/MarkdownCodeBlock.tsx:26: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/message-content/components/MarkdownCodeBlock.tsx:31: opacity: 1;
packages/twenty-front/src/modules/ai-chat/message-content/components/TerminalOutput.tsx:68: animation: blink 1s step-end infinite;
packages/twenty-front/src/modules/ai-chat/message-content/components/TerminalOutput.tsx:76: @keyframes blink {
packages/twenty-front/src/modules/ai-chat/message-content/components/TerminalOutput.tsx:79: opacity: 1;
packages/twenty-front/src/modules/ai-chat/message-content/components/TerminalOutput.tsx:82: opacity: 0;
packages/twenty-front/src/modules/ai-chat/messages/components/AiChatInitialLoadingIndicator.tsx:18: transform: rotate(90deg);
packages/twenty-front/src/modules/ai-chat/messages/hooks/useAiChatSentMessageHandOff.ts:44: transform: `translate(${origin.left - destination.left}px, ${origin.top - destination.top}px)`,
packages/twenty-front/src/modules/ai-chat/messages/hooks/useAiChatSentMessageHandOff.ts:46: { transform: 'none' },
packages/twenty-front/src/modules/ai-chat/messages/hooks/useAiChatSentMessageHandOff.ts:49: duration: theme.animation.duration.normal * 1000,
packages/twenty-front/src/modules/ai-chat/messages/hooks/useAiChatSentMessageHandOff.ts:50: easing: 'ease-out',
packages/twenty-front/src/modules/ai-chat/messages/utils/scrollToAiChatMessage.ts:14: { duration: HIGHLIGHT_DURATION_MS, easing: 'ease-out' },
packages/twenty-front/src/modules/ai-chat/messages/utils/scrollToAiChatMessage.ts:29: window.matchMedia(doNotTranslate('(prefers-reduced-motion: reduce)'))
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepRowLayout.tsx:21: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepRowLayout.tsx:47: transform: rotate(0deg);
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepRowLayout.tsx:48: transition: transform calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepRowLayout.tsx:52: transform: rotate(90deg);
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepRowLayout.tsx:74: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepsDisplay.tsx:42: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepsDisplay.tsx:80: transform: rotate(0deg);
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepsDisplay.tsx:81: transition: transform calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ai-chat/thinking-steps/components/ThinkingStepsDisplay.tsx:85: transform: rotate(90deg);
packages/twenty-front/src/modules/ai-chat/threads/components/AiChatThreadRow.tsx:123: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/ai-chat/usage/components/AiChatContextUsageButton.tsx:127: duration: shouldReduceMotion ? 0 : { open: 150, close: 100 },
packages/twenty-front/src/modules/ai-chat/usage/components/AiChatContextUsageButton.tsx:128: initial: { opacity: 0 },
packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:10: animation: animated-ease-in-animatedEaseInFadeIn
packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:25: @keyframes animated-ease-in-animatedEaseInFadeIn {
packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:27: opacity: 0;
packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:30: opacity: 1;
packages/twenty-front/src/modules/auth/components/internal/AnimatedEaseIn/AnimatedEaseIn.tsx:43: duration = 'normal',
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpEmailField.tsx:30: initial={{ opacity: 0, height: 0 }}
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpEmailField.tsx:31: animate={{ opacity: 1, height: 'auto' }}
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpPasswordField.tsx:30: initial={{ opacity: 0, height: 0 }}
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpPasswordField.tsx:31: animate={{ opacity: 1, height: 'auto' }}
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:73: transition: all 0.3s;
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:79: opacity: 0.2;
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:96: animation: caret-blink 1s steps(2, start) infinite;
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:103: @keyframes caret-blink {
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:106: opacity: 1;
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:109: opacity: 0;
packages/twenty-front/src/modules/auth/sign-in-up/components/internal/SignInUpTwoFactorAuthenticationVerification.tsx:156: opacity: 0.3;
packages/twenty-front/src/modules/chat/components/ChatRecipientChip.tsx:19: opacity: 1;
packages/twenty-front/src/modules/chat/components/ChatRecipientChip.tsx:32: opacity: 0;
packages/twenty-front/src/modules/chat/components/StyledChatMessageActions.tsx:13: opacity: 0;
packages/twenty-front/src/modules/chat/components/StyledChatMessageActions.tsx:15: transition: opacity calc(${themeCssVariables.animation.duration.normal} * 1s)
packages/twenty-front/src/modules/chat/components/StyledChatMessageActions.tsx:19: opacity: 1;
packages/twenty-front/src/modules/chat/components/StyledChatMessageRow.tsx:13: opacity: 1;
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:64: const duration = theme.animation.duration.fast;
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:83: const initial =
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:86: opacity: 0,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:87: x: position.x,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:88: y: position.y - DROP_DISTANCE_IN_PX,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:89: scale: DROP_SCALE,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:93: opacity: 0,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:96: scale: HIDDEN_SCALE,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:103: initial={initial}
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:104: animate={{
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:105: opacity: 1,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:106: x: position.x,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:107: y: position.y,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:108: scale: 1,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:111: exit={{
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:112: opacity: 0,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:113: scale: HIDDEN_SCALE,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:115: transition: {
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:117: ease: EASE_OUT,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:118: zIndex: { duration: 0 },
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:123: ease: EASE_OUT,
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:124: delay:
packages/twenty-front/src/modules/command-menu-item/display/components/CommandMenuItemSelectionRecordStack.tsx:128: zIndex: { duration: 0 },
packages/twenty-front/src/modules/command-menu-item/display/components/PinnedCommandMenuItemButtons.tsx:117: initial={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/command-menu-item/display/components/PinnedCommandMenuItemButtons.tsx:118: animate={{ width: 'unset', opacity: 1 }}
packages/twenty-front/src/modules/command-menu-item/display/components/PinnedCommandMenuItemButtons.tsx:119: exit={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/command-menu-item/display/components/PinnedCommandMenuItemButtons.tsx:121: duration: theme.animation.duration.instant,
packages/twenty-front/src/modules/command-menu-item/display/components/PinnedCommandMenuItemButtons.tsx:122: ease: 'easeInOut',
packages/twenty-front/src/modules/getting-started/components/GettingStartedImportAction.tsx:37: transition:
packages/twenty-front/src/modules/getting-started/components/GettingStartedImportAction.tsx:58: opacity: 0.5;
packages/twenty-front/src/modules/getting-started/components/GettingStartedImportAction.tsx:61: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedImportAction.tsx:62: transition: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedPageContent.tsx:88: opacity: 0.2;
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:26: <AnimatePresence initial={false} mode="popLayout">
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:29: initial={{ opacity: 0, y: `${rollOffsetPercent}%` }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:30: animate={{ opacity: 1, y: '0%' }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:31: exit={{ opacity: 0, y: `${-rollOffsetPercent}%` }}
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:33: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/getting-started/components/GettingStartedRollingText.tsx:34: ease: EASE_OUT,
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:33: transition: border-color
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:37: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:38: transition: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:56: transition:
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:62: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:63: transition: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:81: animation: getting-started-step-card-draw-check
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:86: @keyframes getting-started-step-card-draw-check {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:92: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepCard.tsx:94: animation: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:56: transform-origin: top center;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:92: transition:
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:97: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:98: transition: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:135: transition:
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:141: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:142: transition: none;
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:182: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:183: ease: EASE_OUT,
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:184: opacity: { duration: theme.animation.duration.fast, ease: EASE_OUT },
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:237: initial={false}
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:258: initial="hidden"
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:259: animate="visible"
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:260: exit="exit"
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:333: initial={false}
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:345: initial="hidden"
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:346: animate="visible"
packages/twenty-front/src/modules/getting-started/components/GettingStartedStepStack.tsx:347: exit="exit"
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewBadge.tsx:17: transform: translateX(-50%);
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:7: animation: gettingStartedStepPreviewFloatingCardIn 900ms
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:19: transform: var(--floating-card-transform);
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:22: @keyframes gettingStartedStepPreviewFloatingCardIn {
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:24: opacity: 0;
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:25: transform: var(--floating-card-entry-transform);
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:28: opacity: 1;
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:29: transform: var(--floating-card-transform);
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:33: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:34: animation: none;
packages/twenty-front/src/modules/getting-started/components/step-preview/GettingStartedStepPreviewFloatingCard.tsx:61: rotate: number;
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:18: opacity: 0,
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:20: scale: 1 / getWidthRatio(1),
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:24: opacity: 0,
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:26: scale: getWidthRatio(stackDepth),
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:43: visible: { opacity: 1, y: 0, scale: 1 },
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedSelectedStepVariants.ts:44: exit: ({
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedStackedStepVariants.ts:21: ? { opacity: 0, y: slotOffset * depth, scale: 1 / getWidthRatio(depth) }
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedStackedStepVariants.ts:23: opacity: 0,
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedStackedStepVariants.ts:25: scale: getWidthRatio(depth + 1) / getWidthRatio(depth),
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedStackedStepVariants.ts:39: visible: { opacity: 1, y: 0, scale: 1 },
packages/twenty-front/src/modules/getting-started/utils/getGettingStartedStackedStepVariants.ts:40: exit: ({
packages/twenty-front/src/modules/inbox/components/InboxPageListPane.tsx:30: transition: width calc(${themeCssVariables.animation.duration.normal} * 1s)
packages/twenty-front/src/modules/inbox/components/InboxPageListPane.tsx:35: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/inbox/components/InboxPageListPane.tsx:36: transition: none;
packages/twenty-front/src/modules/layout-customization/components/LayoutCustomizationBar.tsx:91: initial={{ height: 0, opacity: 0 }}
packages/twenty-front/src/modules/layout-customization/components/LayoutCustomizationBar.tsx:92: animate={{ height: 'auto', opacity: 1 }}
packages/twenty-front/src/modules/layout-customization/components/LayoutCustomizationBar.tsx:93: exit={{ height: 0, opacity: 0 }}
packages/twenty-front/src/modules/layout-customization/components/LayoutCustomizationBar.tsx:95: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/layout-customization/components/LayoutCustomizationBar.tsx:96: ease: 'easeInOut',
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:88: transition: ${({ isResizing }) =>
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:91: @media (prefers-reduced-motion: no-preference) {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:93: animation: logConsoleSpacerEntrance ${LOG_CONSOLE_TRANSITION_TIMING};
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:97: @keyframes logConsoleSpacerEntrance {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:103: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:104: transition: none;
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:134: opacity: ${({ isExiting }) => (isExiting ? 0 : 1)};
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:138: transition: ${({ isResizing }) =>
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:146: @media (prefers-reduced-motion: no-preference) {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:148: animation: logConsolePanelEntrance ${LOG_CONSOLE_TRANSITION_TIMING};
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:152: @keyframes logConsolePanelEntrance {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:155: opacity: 0;
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:159: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:160: transition: none;
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:174: transition: height ${LOG_CONSOLE_TRANSITION_TIMING};
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:177: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:179: transition: none;
packages/twenty-front/src/modules/log-console/components/LogConsole.tsx:238: transition: ${({ isResizing }) =>
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:38: animation:
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:46: @keyframes logConsoleLiveEntryEntrance {
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:49: opacity: 0;
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:53: @keyframes logConsoleLiveEntryHighlight {
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:59: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/log-console/components/LogConsoleTable.tsx:60: animation: none;
packages/twenty-front/src/modules/log-console/components/LogConsoleTableHeaderCell.tsx:29: transition: background-color
packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:23: animation: developer-mode-caret-blink 1.06s steps(1) infinite;
packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:32: @keyframes developer-mode-caret-blink {
packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:34: opacity: 0;
packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:38: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/navigation/components/LogsSwitchLabel.tsx:39: animation: none;
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:44: transition:
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:122: delay={TooltipDelay.noDelay}
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:146: initial={false}
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:147: animate={{ width: isExpanded && isActive ? 'auto' : 0 }}
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:149: duration: shouldReduceMotion ? 0 : theme.animation.duration.normal,
packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTab.tsx:150: ease: 'easeInOut',
packages/twenty-front/src/modules/navigation/components/MobileNavigationBar.tsx:51: transition:
packages/twenty-front/src/modules/navigation/components/MobileNavigationBar.tsx:58: opacity: 0;
packages/twenty-front/src/modules/navigation/components/MobileNavigationBar.tsx:60: transform: translateY(calc(100% + ${themeCssVariables.spacing[4]}));
packages/twenty-front/src/modules/navigation/components/MobileNavigationBar.tsx:64: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/navigation/components/MobileNavigationBar.tsx:65: transition: none;
packages/twenty-front/src/modules/navigation/components/MultiWorkspaceDropdown/internal/MultiWorkspacesDropdownStyles.tsx:25: opacity: ${({ disabled }) => (disabled ? 0.5 : 1)};
packages/twenty-front/src/modules/navigation/components/NavigationDrawerModeTransitionEffect.tsx:57: opacity: 0,
packages/twenty-front/src/modules/navigation/components/NavigationDrawerModeTransitionEffect.tsx:58: transform: `translateX(${modeTransition.direction * offsetInPx}px)`,
packages/twenty-front/src/modules/navigation/components/NavigationDrawerModeTransitionEffect.tsx:60: { opacity: 1, transform: 'translateX(0)' },
packages/twenty-front/src/modules/navigation/components/NavigationDrawerModeTransitionEffect.tsx:62: { duration: durationInMs, easing },
packages/twenty-front/src/modules/navigation-menu-item/display/dnd/components/NavigationItemDropTarget.tsx:17: transition: all 150ms ease-in-out;
packages/twenty-front/src/modules/navigation-menu-item/display/dnd/components/NavigationMenuItemSortableItem.tsx:42: transition: null,
packages/twenty-front/src/modules/navigation-menu-item/display/dnd/components/NavigationMenuTabDropTarget.tsx:18: transition: box-shadow 150ms ease-in-out;
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevron.tsx:7: transform: rotate(${({ isOpen }) => (isOpen ? 90 : 0)}deg);
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevron.tsx:8: transition: transform
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevron.tsx:11: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevron.tsx:12: transition: none;
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevronButton.tsx:9: transition: transform
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevronButton.tsx:13: transform: rotate(90deg);
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevronButton.tsx:16: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderChevronButton.tsx:17: transition: none;
packages/twenty-front/src/modules/navigation-menu-item/display/folder/components/NavigationMenuItemFolderDnd.tsx:65: transition: background-color 150ms ease-in-out;
packages/twenty-front/src/modules/navigation-menu-item/edit/components/NavigationMenuItemEditable.tsx:40: opacity: 1;
packages/twenty-front/src/modules/navigation-menu-item/edit/components/NavigationMenuItemEntrance.tsx:24: initial={shouldReduceMotion ? false : { height: 0, opacity: 0 }}
packages/twenty-front/src/modules/navigation-menu-item/edit/components/NavigationMenuItemEntrance.tsx:25: animate={{ height: 'auto', opacity: 1 }}
packages/twenty-front/src/modules/navigation-menu-item/edit/components/NavigationMenuItemEntrance.tsx:27: duration: shouldReduceMotion ? 0 : theme.animation.duration.normal,
packages/twenty-front/src/modules/navigation-menu-item/edit/components/NavigationMenuItemRowActions.tsx:12: opacity: 0;
packages/twenty-front/src/modules/object-record/record-board/record-board-card/components/RecordBoardCard.tsx:35: transform: ${({ isPrimaryMultiDrag }) =>
packages/twenty-front/src/modules/object-record/record-board/record-board-column/components/RecordBoardColumnHeader.tsx:57: opacity: 0;
packages/twenty-front/src/modules/object-record/record-board/record-board-column/components/RecordBoardColumnHeader.tsx:61: transition:
packages/twenty-front/src/modules/object-record/record-board/record-board-column/components/RecordBoardColumnHeader.tsx:70: opacity: 1;
packages/twenty-front/src/modules/object-record/record-calendar/grid/components/RecordCalendarGridDay.tsx:91: transition: background-color 0.1s ease;
packages/twenty-front/src/modules/object-record/record-calendar/record-calendar-card/components/RecordCalendarCard.tsx:33: transform: ${({ isPrimaryMultiDrag }) =>
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:15: opacity: ${({ isDragging }) => (isDragging ? DRAG_SOURCE_OPACITY : 1)};
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:44: opacity: 0;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:47: transition: all ease-in-out 160ms;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:53: opacity: 1;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:58: opacity: 0;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:59: transition: all ease-in-out 160ms;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCard.tsx:62: opacity: 1;
packages/twenty-front/src/modules/object-record/record-card/components/RecordCardHeaderContainer.tsx:17: transition: padding ease-in-out 160ms;
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/components/RecordDetailRecordsListItemContainer.tsx:20: opacity: 0;
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/components/RecordDetailRecordsListItemContainer.tsx:22: transition: opacity
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/components/RecordDetailRecordsListItemContainer.tsx:29: opacity: 1;
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/components/RecordDetailRecordsListItemContainer.tsx:33: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/components/RecordDetailRecordsListItemContainer.tsx:35: transition: none;
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/relation/components/RecordDetailRelationRecordsListItem.tsx:202: initial={{ rotate: isExpanded ? 0 : -180 }}
packages/twenty-front/src/modules/object-record/record-field-list/record-detail-section/relation/components/RecordDetailRelationRecordsListItem.tsx:203: animate={{ rotate: isExpanded ? -180 : 0 }}
packages/twenty-front/src/modules/object-record/record-group/components/RecordGroupSectionHeader.tsx:32: transform: rotate(${({ isExpanded }) => (isExpanded ? 0 : -90)}deg);
packages/twenty-front/src/modules/object-record/record-list/components/RecordListDraggableRow.tsx:18: opacity: ${({ $isDragSourceFaded }) =>
packages/twenty-front/src/modules/object-record/record-list/components/RecordListDraggableRow.tsx:67: transition: null,
packages/twenty-front/src/modules/object-record/record-show/components/ObjectRecordShowPageBreadcrumb.tsx:41: opacity: 0.64;
packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordTableCellBaseContainer.tsx:42: opacity: 0.64;
packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordTableCellDragAndDrop.tsx:21: opacity: 1;
packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordTableCellDragAndDrop.tsx:29: opacity: ${({ isDragging }) => (isDragging ? 1 : 0)};
packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordTableCellDragAndDrop.tsx:30: transition: opacity 0.1s;
packages/twenty-front/src/modules/object-record/record-table/record-table-row/components/RecordTableDraggableTr.tsx:55: opacity:
packages/twenty-front/src/modules/object-record/record-table/record-table-row/components/RecordTableRowSortable.tsx:55: transition: null,
packages/twenty-front/src/modules/onboarding/components/OnboardingActivationSteps.tsx:47: initial={false}
packages/twenty-front/src/modules/onboarding/components/OnboardingActivationSteps.tsx:48: animate={{
packages/twenty-front/src/modules/onboarding/components/OnboardingActivationSteps.tsx:49: opacity: isVisible ? STEP_OPACITIES[stepOffset] : 0,
packages/twenty-front/src/modules/onboarding/components/OnboardingActivationSteps.tsx:50: y: stepOffset * STEP_HEIGHT_IN_PX,
packages/twenty-front/src/modules/onboarding/components/OnboardingAnimatedReveal.tsx:27: <AnimatePresence initial={false}>
packages/twenty-front/src/modules/onboarding/components/OnboardingAnimatedReveal.tsx:31: initial={{ opacity: 0, height: 0 }}
packages/twenty-front/src/modules/onboarding/components/OnboardingAnimatedReveal.tsx:32: animate={{ opacity: 1, height: 'auto' }}
packages/twenty-front/src/modules/onboarding/components/OnboardingAnimatedReveal.tsx:33: exit={{ opacity: 0, height: 0 }}
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:20: animation: onboardingConstructionSiteIn 0.8s ease-out both;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:30: @keyframes onboardingConstructionSiteIn {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:32: opacity: 0;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:35: opacity: 1;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:39: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:40: animation: none;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/OnboardingConstructionSite.tsx:58: doNotTranslate('(prefers-reduced-motion: reduce)'),
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/buildOnboardingConstructionSiteScene.ts:135: scale: OnboardingConstructionSiteVector,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/buildOnboardingConstructionSiteScene.ts:201: scale: number,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:34: easing = easeInOutCubic,
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/createOnboardingConstructionSiteTimeline.ts:42: let transition: Transition | null = null;
packages/twenty-front/src/modules/onboarding/components/OnboardingConstructionSite/onboardingConstructionSiteMatrices.ts:100: scale: OnboardingConstructionSiteVector,
packages/twenty-front/src/modules/onboarding/components/OnboardingHeader.tsx:62: opacity: 0.4;
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:5: animation: onboardingPulsingLogo 0.8s ease-in-out infinite alternate;
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:10: @keyframes onboardingPulsingLogo {
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:12: opacity: 1;
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:15: opacity: 0.4;
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:19: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:20: animation: none;
packages/twenty-front/src/modules/onboarding/components/OnboardingPulsingLogo.tsx:21: opacity: 1;
packages/twenty-front/src/modules/onboarding/components/OnboardingSkipDialogAvatarItem.tsx:22: initial={{ opacity: 0, scale: shouldReduceMotion ? 1 : 0.6 }}
packages/twenty-front/src/modules/onboarding/components/OnboardingSkipDialogAvatarItem.tsx:23: animate={{ opacity: 1, scale: 1 }}
packages/twenty-front/src/modules/onboarding/components/OnboardingSkipDialogAvatarItem.tsx:28: delay: index * 0.05,
packages/twenty-front/src/modules/onboarding/components/OnboardingStepAnimatedItem.tsx:50: initial={{
packages/twenty-front/src/modules/onboarding/components/OnboardingStepAnimatedItem.tsx:51: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/OnboardingStepAnimatedItem.tsx:52: y: shouldReduceMotion ? 0 : directionalEnterSlideOffset,
packages/twenty-front/src/modules/onboarding/components/OnboardingStepAnimatedItem.tsx:54: animate={{ opacity: 1, y: 0 }}
packages/twenty-front/src/modules/onboarding/components/OnboardingStepAnimatedItem.tsx:57: delay: shouldReduceMotion ? 0 : index * ONBOARDING_MOTION_STAGGER_DELAY,
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:32: initial: { opacity: 0 },
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:33: animate: { opacity: 1 },
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:34: exit: (exitSlideOffset: number) => ({
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:35: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:36: y: exitSlideOffset,
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:64: initial="initial"
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:65: animate="animate"
packages/twenty-front/src/modules/onboarding/components/OnboardingTransitionOutlet.tsx:66: exit="exit"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:38: <AnimatePresence initial={false} mode="popLayout" custom={rollDirection}>
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:44: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:45: y: `${direction * rollOffsetPercent}%`,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:47: center: { opacity: 1, y: '0%' },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:48: exit: (direction: number) => ({
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:49: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:50: y: `${-direction * rollOffsetPercent}%`,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:53: initial="enter"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:54: animate="center"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:55: exit="exit"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:57: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsAnimatedCount.tsx:58: ease: EASE_OUT,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:19: delay: number;
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:51: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:52: scale: shouldReduceMotion ? 1 : 0.6,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:53: x: slideOffset,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:54: y: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:57: opacity: [0, 1, 1, 0],
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:58: scale: 1,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:59: x: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:60: y: [0, 0, 0, -slideOffset],
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:61: transition: {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:62: opacity: { duration: displayDuration, times: fadeTimes, delay },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:63: y: { duration: displayDuration, times: fadeTimes, delay },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:64: scale: { type: 'spring', stiffness: 500, damping: 14, delay },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:65: x: { duration: fadeInDuration, delay },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:68: exit: {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:69: opacity: 0,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:70: y: -slideOffset,
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:71: transition: { duration: fadeOutDuration },
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:74: initial="hidden"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:75: animate="displayed"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsChange.tsx:76: exit="exit"
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:64: transition:
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:182: delay={creditsChangeDelay}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:193: delay={creditsChangeDelay}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:217: initial={{ opacity: 0 }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:218: animate={{ opacity: 1 }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:219: exit={{ opacity: 0 }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:220: transition={{ duration: theme.animation.duration.fast }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:273: <AnimatePresence initial={false}>
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:277: initial={{ opacity: 0, y: tooltipSlideOffset }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:278: animate={{ opacity: 1, y: 0 }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:279: exit={{ opacity: 0, y: -tooltipSlideOffset }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsPill.tsx:280: transition={{ duration: theme.animation.duration.normal }}
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:18: animation: onboardingFreeCreditsProgressBarGrow
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:23: @keyframes onboardingFreeCreditsProgressBarGrow {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:29: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:31: animation: none;
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:47: transition: width calc(${themeCssVariables.animation.duration.normal} * 2s)
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:72: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:73: transition: none;
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:78: animation: onboardingFreeCreditsProgressBarGlint
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:85: transform: translateX(-100%);
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:87: @keyframes onboardingFreeCreditsProgressBarGlint {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:89: transform: translateX(-100%);
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:93: transform: translateX(100%);
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBar.tsx:97: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/free-credits/OnboardingFreeCreditsProgressBarReducedMotionEffect.tsx:5: const REDUCED_MOTION_QUERY = doNotTranslate('(prefers-reduced-motion: reduce)');
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:94: animation: onboardingImportPreviewEventCardIn 900ms
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:106: transform: var(--event-card-transform);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:109: @keyframes onboardingImportPreviewEventCardIn {
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:111: opacity: 0;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:112: transform: var(--event-card-entry-transform);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:115: opacity: 1;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:116: transform: var(--event-card-transform);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:120: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:121: animation: none;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:125: animation-delay: 300ms;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:132: animation-delay: 150ms;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:157: rotate: number;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:158: entry: { x: number; y: number; rotate: number; scale: number };
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:164: rotate: -7,
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:165: entry: { x: 8, y: -10, rotate: -2, scale: 0.94 },
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:170: rotate: 10,
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewEmails.tsx:171: entry: { x: 8, y: 10, rotate: 5, scale: 0.94 },
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:22: transform: translateX(-50%);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:26: animation: onboardingImportPreviewArrowIn 800ms cubic-bezier(0.22, 1, 0.36, 1)
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:30: @keyframes onboardingImportPreviewArrowIn {
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:32: opacity: 0.3;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:33: transform: translateX(-6px);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:36: opacity: 1;
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:37: transform: translateX(0);
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:41: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/onboarding/components/import-contacts/OnboardingImportPreviewSyncBadge.tsx:42: animation: none;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridLayout.tsx:48: transition: none !important;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridLayout.tsx:52: transition: none !important;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridLayout.tsx:56: transition-property: none !important;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridLayout.tsx:106: transform: none !important;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridOverlay.tsx:45: transition: background-color 0.3s ease;
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridResizeHandle.tsx:37: transform: ${({ position }) => {
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridResizeHandle.tsx:74: transform: ${({ widgetHandleAxis }) =>
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridResizeHandle.tsx:97: transform: ${({ widgetHandleAxis }) =>
packages/twenty-front/src/modules/page-layout/components/PageLayoutGridResizeHandle.tsx:157: transform: ${({ widgetHandleAxis }) => {
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingTranscriptEntryListItem.tsx:74: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s) ease;
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingTranscriptEntryWords.tsx:14: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s) ease;
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:29: opacity: ${({ isFirstFrameReady }) => (isFirstFrameReady ? 1 : 0)};
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:30: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:34: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:35: transition: none;
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:45: opacity: ${({ isVisible }) => (isVisible ? 1 : 0)};
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:48: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:50: transition-delay: ${({ isVisible }) =>
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:55: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/components/CallRecordingVideoPlayer.tsx:56: transition-duration: 0ms;
packages/twenty-front/src/modules/page-layout/widgets/call-recording-transcript/utils/watchCallRecordingTranscriptFollowScroll.ts:67: doNotTranslate('(prefers-reduced-motion: reduce)'),
packages/twenty-front/src/modules/page-layout/widgets/components/RecordPageWidgetInsertionSeparator.tsx:11: opacity: 0;
packages/twenty-front/src/modules/page-layout/widgets/components/RecordPageWidgetInsertionSeparator.tsx:33: opacity: 0;
packages/twenty-front/src/modules/page-layout/widgets/components/RecordPageWidgetInsertionSeparator.tsx:41: opacity: 1;
packages/twenty-front/src/modules/page-layout/widgets/components/RecordPageWidgetInsertionSeparator.tsx:53: opacity: 1;
packages/twenty-front/src/modules/page-layout/widgets/field/components/FieldWidgetRelationEditAction.tsx:37: opacity: 1;
packages/twenty-front/src/modules/page-layout/widgets/fields/components/FieldsConfigurationGroupEditor.tsx:60: transform: translateY(-50%);
packages/twenty-front/src/modules/page-layout/widgets/fields/components/FieldsWidgetGroupContainer.tsx:24: transform: ${({ isExpanded }) =>
packages/twenty-front/src/modules/page-layout/widgets/fields/components/FieldsWidgetGroupContainer.tsx:26: transition: transform
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphDataLabel.tsx:36: transform: styles.transformOffset,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetFloatingTooltip.tsx:51: transform: `translate(${xPos}px, ${yPos}px)`,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetFloatingTooltip.tsx:52: opacity: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetFloatingTooltip.tsx:55: transform: `translate(${xPos}px, ${yPos}px)`,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetFloatingTooltip.tsx:56: opacity: isVisible ? 1 : 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:89: opacity: ${({ isHidden }) =>
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:97: opacity: 1;
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:103: opacity: ${({ isHidden }) =>
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:123: opacity: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:126: y: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:127: opacity: 1,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:129: exit: {
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:130: y: 10,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:131: opacity: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:218: x: direction === 'forward' ? slideOffset : -slideOffset,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:221: x: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:223: exit: (direction: AnimationDirection) => ({
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:224: x: direction === 'forward' ? -slideOffset : slideOffset,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:229: <AnimatePresence mode="popLayout" initial={false}>
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:233: initial="hidden"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:234: animate="visible"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:235: exit="exit"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:237: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:238: ease: 'easeInOut',
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:289: initial={false}
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:295: initial="enter"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:296: animate="center"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:297: exit="exit"
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:299: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/page-layout/widgets/graph/components/GraphWidgetLegend.tsx:300: ease: 'easeInOut',
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomCrosshairLayer.tsx:154: initial={{
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomCrosshairLayer.tsx:157: opacity: 0,
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomCrosshairLayer.tsx:159: animate={{
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomCrosshairLayer.tsx:162: opacity: 0.5,
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomCrosshairLayer.tsx:164: exit={{ opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/CustomLinesLayer.tsx:51: transition: doNotTranslate('opacity 0.15s ease-in-out'),
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/components/LineAnimatedAreaPath.tsx:37: transition: doNotTranslate('opacity 0.15s ease-in-out'),
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/utils/createAreaFillDef.ts:19: opacity: LINE_CHART_CONSTANTS.AREA_FILL_START_OPACITY,
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-line-chart/utils/createAreaFillDef.ts:24: opacity: LINE_CHART_CONSTANTS.AREA_FILL_END_OPACITY,
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/CustomArcsLayer.tsx:78: transition: doNotTranslate('opacity 0.15s ease-in-out'),
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/GraphWidgetPieChart.tsx:69: transition: filter 0.15s ease-in-out;
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:24: transform: translate(-50%, -50%);
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:67: initial={{ opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:68: animate={{ opacity: 1 }}
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:69: exit={{ opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:71: duration: theme.animation.duration.fast,
packages/twenty-front/src/modules/page-layout/widgets/graph/graph-widget-pie-chart/components/PieChartCenterMetricLayer.tsx:72: ease: 'easeInOut',
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:95: <AnimatePresence initial={false}>
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:105: <AnimatePresence initial={false}>
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:108: initial={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:109: animate={{ width: 'auto', opacity: 1 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:110: exit={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:112: duration: theme.animation.duration.fast,
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeader.tsx:113: ease: 'easeInOut',
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeaderHoverReveal.tsx:11: opacity: ${({ isVisible }) => (isVisible ? '1' : '0')};
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetCardHeaderHoverReveal.tsx:13: transition: opacity ${themeCssVariables.animation.duration.instant}s ease;
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetGrip.tsx:77: initial={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetGrip.tsx:78: animate={{ width: 20, opacity: 1 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetGrip.tsx:79: exit={{ width: 0, opacity: 0 }}
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetGrip.tsx:81: duration: theme.animation.duration.fast,
packages/twenty-front/src/modules/page-layout/widgets/widget-card/components/WidgetGrip.tsx:82: ease: 'easeInOut',
packages/twenty-front/src/modules/salesfarce/styles/salesfarce-icons.css:1069: opacity: 0;
packages/twenty-front/src/modules/salesfarce/styles/salesfarce-retro.css:732: text-transform: uppercase;
packages/twenty-front/src/modules/salesfarce/styles/salesfarce-retro.css:863: transform: none;
packages/twenty-front/src/modules/settings/accounts/components/message-folders/SettingsMessageFoldersTreeItem.tsx:46: transition: background-color
packages/twenty-front/src/modules/settings/admin-panel/ai/constants/DataResidencyOptions.ts:7: translate: (message: MessageDescriptor) => string,
packages/twenty-front/src/modules/settings/admin-panel/components/SettingsAdminChatCollapsibleSection.tsx:24: transform: rotate(0deg);
packages/twenty-front/src/modules/settings/admin-panel/components/SettingsAdminChatCollapsibleSection.tsx:27: transform: rotate(180deg);
packages/twenty-front/src/modules/settings/admin-panel/components/SettingsAdminChatMessage.tsx:28: text-transform: capitalize;
packages/twenty-front/src/modules/settings/admin-panel/components/SettingsAdminWorkspaceUsageLimitModal.tsx:103: scale: inputScale,
packages/twenty-front/src/modules/settings/admin-panel/components/SettingsAdminWorkspaceUsageLimitModal.tsx:107: ? parseUsageLimitValue({ value: burstValue, min: 1, scale: 1 })
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationScreenshotLightbox.tsx:58: transform: translateY(-50%);
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationScreenshotLightbox.tsx:65: transform: translateY(-50%);
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationTypeOrStatusCell.tsx:10: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s);
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationTypeOrStatusCell.tsx:15: opacity: 0;
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationTypeOrStatusCell.tsx:16: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s);
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationTypeOrStatusCell.tsx:25: opacity: 0;
packages/twenty-front/src/modules/settings/applications/components/SettingsApplicationTypeOrStatusCell.tsx:29: opacity: 1;
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:314: <AnimatePresence initial={false}>
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:318: initial={{
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:321: opacity: 0,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:322: y: -2,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:324: animate={{
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:327: opacity: 1,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:328: y: 0,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:330: exit={{
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:333: opacity: 0,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:334: y: -2,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:337: duration: theme.animation.duration.fast,
packages/twenty-front/src/modules/settings/billing/components/internal/ResourceCreditPackagePickerModal.tsx:338: ease: 'easeInOut',
packages/twenty-front/src/modules/settings/billing/utils/buildCreateUsageLimitInput.ts:21: scale: getUsageLimitInputScale(scope.unit),
packages/twenty-front/src/modules/settings/billing/utils/parseUsageLimitValue.ts:10: scale: number;
packages/twenty-front/src/modules/settings/components/SettingsDiscoveryHeroCardFooter.tsx:32: transform: rotate(-4deg);
packages/twenty-front/src/modules/settings/components/SettingsDnsRecordsTable.tsx:39: transition:
packages/twenty-front/src/modules/settings/components/SettingsOptions/SettingsOptionIconCustomizer.tsx:11: const StyledIconCustomizer = styled.div<{ zoom: number; rotate: number }>`
packages/twenty-front/src/modules/settings/components/SettingsOptions/SettingsOptionIconCustomizer.tsx:15: transform: scale(${({ zoom }) => zoom}) rotate(${({ rotate }) => rotate}deg);
packages/twenty-front/src/modules/settings/components/SettingsSectionAnchor.tsx:20: animation: settings-section-anchor-highlight
packages/twenty-front/src/modules/settings/components/SettingsSectionAnchor.tsx:24: @keyframes settings-section-anchor-highlight {
packages/twenty-front/src/modules/settings/components/SettingsSectionAnchor.tsx:33: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/settings/components/SettingsSectionAnchor.tsx:35: animation: none;
packages/twenty-front/src/modules/settings/components/SettingsTextLink.tsx:43: opacity: 0.5;
packages/twenty-front/src/modules/settings/data-model/fields/components/SettingsObjectNewFieldHeaderIcon.tsx:10: opacity: 0.64;
packages/twenty-front/src/modules/settings/data-model/fields/forms/components/SettingsObjectNewFieldSelector.tsx:66: opacity: 0.64;
packages/twenty-front/src/modules/settings/data-model/fields/forms/morph-relation/components/SettingsDataModelFieldRelationPreviewImageCard.tsx:8: transform: ${({ flip, isMobile }) => {
packages/twenty-front/src/modules/settings/data-model/graph-overview/components/SettingsDataModelOverview.tsx:56: transform: translateX(-50%) translateY(-50%);
packages/twenty-front/src/modules/settings/data-model/graph-overview/components/SettingsDataModelOverview.tsx:61: transform: translateX(50%) translateY(-50%);
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:48: transition: background ${themeCssVariables.animation.duration.normal}s ease;
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:93: opacity: 0;
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:96: transform: translateY(-50%);
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:97: transition: opacity ${themeCssVariables.animation.duration.normal}s ease;
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:103: opacity: 1;
packages/twenty-front/src/modules/settings/emailing-domains/components/SettingsEmailingDomainAiSetup.tsx:108: opacity: 1;
packages/twenty-front/src/modules/settings/experience/components/OpenRecordInCardMedia.tsx:50: transform: translate(-50%, -50%);
packages/twenty-front/src/modules/settings/roles/role-permissions/rule-conditions/components/SettingsRoleRuleConditionFilterRow.tsx:24: text-transform: lowercase;
packages/twenty-front/src/modules/settings/roles/role-settings/components/SettingsRoleApplicability.tsx:15: transition: background-color
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationOtpInput.tsx:13: opacity: 0.3;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:31: transition: all 0.3s;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:37: animation: caret-blink 1s steps(2, start) infinite;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:44: @keyframes caret-blink {
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:47: opacity: 1;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:50: opacity: 0;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:56: opacity: 0.2;
packages/twenty-front/src/modules/settings/two-factor-authentication/components/TwoFactorAuthenticationVerificationCodeSlot.tsx:60: opacity: 1;
packages/twenty-front/src/modules/settings/utils/watchSettingsSectionAnchorScroll.ts:15: doNotTranslate('(prefers-reduced-motion: reduce)'),
packages/twenty-front/src/modules/side-panel/components/SidePanelForDesktop.tsx:36: transition: ${({ isResizing }) =>
packages/twenty-front/src/modules/side-panel/components/SidePanelForDesktop.tsx:42: @keyframes sidePanelShrinkFromFullWidth {
packages/twenty-front/src/modules/side-panel/components/SidePanelForDesktop.tsx:49: animation: sidePanelShrinkFromFullWidth
packages/twenty-front/src/modules/side-panel/components/SidePanelRouter.tsx:89: initial={{ opacity: 0 }}
packages/twenty-front/src/modules/side-panel/components/SidePanelRouter.tsx:90: animate={{ opacity: 1 }}
packages/twenty-front/src/modules/side-panel/components/SidePanelRouter.tsx:91: exit={{ opacity: 0 }}
packages/twenty-front/src/modules/side-panel/components/SidePanelRouter.tsx:93: duration: theme.animation.duration.instant,
packages/twenty-front/src/modules/side-panel/components/SidePanelRouter.tsx:94: delay: 0.1,
packages/twenty-front/src/modules/side-panel/components/SidePanelTopBar.tsx:208: exit={{ opacity: 0, width: 0 }}
packages/twenty-front/src/modules/side-panel/components/SidePanelTopBar.tsx:210: duration: theme.animation.duration.instant,
packages/twenty-front/src/modules/side-panel/pages/email-block-settings/components/EmailColorInput.tsx:28: opacity: 0;
packages/twenty-front/src/modules/side-panel/pages/page-layout/components/record-table-settings/RecordTableSettingsFieldVisibility.tsx:29: text-transform: uppercase;
packages/twenty-front/src/modules/spreadsheet-import/steps/components/MatchColumnsStep/components/UnmatchColumnBanner.tsx:16: transition: transform
packages/twenty-front/src/modules/spreadsheet-import/steps/components/MatchColumnsStep/components/UnmatchColumnBanner.tsx:21: transform: rotate(180deg);
packages/twenty-front/src/modules/spreadsheet-import/steps/components/UploadStep/components/DropZone.tsx:95: transform: translateX(-50%);
packages/twenty-front/src/modules/spreadsheet-import/steps/components/ValidationStep/ValidationStep.tsx:56: transform: translateX(-50%);
packages/twenty-front/src/modules/ui/feedback/dialog-manager/components/Dialog.tsx:75: open: { opacity: 1 },
packages/twenty-front/src/modules/ui/feedback/dialog-manager/components/Dialog.tsx:76: closed: { opacity: 0 },
packages/twenty-front/src/modules/ui/feedback/dialog-manager/components/Dialog.tsx:127: initial="closed"
packages/twenty-front/src/modules/ui/feedback/dialog-manager/components/Dialog.tsx:128: animate="open"
packages/twenty-front/src/modules/ui/feedback/dialog-manager/components/Dialog.tsx:129: exit="closed"
packages/twenty-front/src/modules/ui/feedback/empty-state/components/AnimatedPlaceholder/AnimatedPlaceholder.tsx:40: transform: translate(var(--parallax-x, 0), var(--parallax-y, 0));
packages/twenty-front/src/modules/ui/feedback/empty-state/components/AnimatedPlaceholder/AnimatedPlaceholder.tsx:41: transition: transform calc(var(--t-animation-duration-normal) * 1s)
packages/twenty-front/src/modules/ui/feedback/empty-state/components/EmptyState.tsx:6: animation: emptyStateFadeIn calc(var(--t-animation-duration-fast) * 1s) ease;
packages/twenty-front/src/modules/ui/feedback/empty-state/components/EmptyState.tsx:15: @keyframes emptyStateFadeIn {
packages/twenty-front/src/modules/ui/feedback/empty-state/components/EmptyState.tsx:17: opacity: 0;
packages/twenty-front/src/modules/ui/feedback/empty-state/components/EmptyState.tsx:20: opacity: 1;
packages/twenty-front/src/modules/ui/field/input/components/TextAreaInput.tsx:64: transform: translateY(-50%);
packages/twenty-front/src/modules/ui/input/components/BaseChip.tsx:54: @keyframes base-chip-flash {
packages/twenty-front/src/modules/ui/input/components/BaseChip.tsx:65: animation: base-chip-flash 300ms ease-in-out 2;
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:6: animation: animated-container-animatedContainerFadeIn
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:8: transition: transform calc(var(--t-animation-duration-fast) * 1s) ease;
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:11: transform: scale(1.04);
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:14: @keyframes animated-container-animatedContainerFadeIn {
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:16: opacity: 0;
packages/twenty-front/src/modules/ui/layout/animation/components/internal/AnimatedContainer/AnimatedContainer.tsx:19: opacity: 1;
packages/twenty-front/src/modules/ui/layout/draggable-list/components/DraggableListRowLeadingContent.tsx:12: opacity: 0;
packages/twenty-front/src/modules/ui/layout/draggable-list/components/DraggableListRowLeadingContent.tsx:31: opacity: 0;
packages/twenty-front/src/modules/ui/layout/draggable-list/components/DraggableListRowLeadingContent.tsx:37: opacity: 1;
packages/twenty-front/src/modules/ui/layout/draggable-list/components/DraggableListRowPrimaryAction.tsx:43: opacity: ${DISABLED_PRIMARY_ACTION_OPACITY};
packages/twenty-front/src/modules/ui/layout/dropdown/components/DropdownMenuInput.tsx:61: transform: translateY(-50%);
packages/twenty-front/src/modules/ui/layout/hero/components/HeroPlayButton.tsx:24: transition:
packages/twenty-front/src/modules/ui/layout/hero/components/HeroPlayButton.tsx:31: transform: scale(1.04);
packages/twenty-front/src/modules/ui/layout/hero/components/HeroPlayButton.tsx:35: transform: scale(0.98);
packages/twenty-front/src/modules/ui/layout/table/components/TableRow.tsx:38: transition: background-color
packages/twenty-front/src/modules/ui/layout/table/components/TableSection.tsx:28: opacity: ${({ isExpanded }) => (isExpanded ? 1 : 0)};
packages/twenty-front/src/modules/ui/layout/table/components/TableSection.tsx:30: transition:
packages/twenty-front/src/modules/ui/navigation/list-item/components/ListItemSubmenuIndicator.tsx:10: transform: rotate(90deg);
packages/twenty-front/src/modules/ui/navigation/menu-item/components/MenuItemWithOptionDropdown.tsx:43: opacity: ${({ showActions }) => (showActions ? 1 : 0)};
packages/twenty-front/src/modules/ui/navigation/menu-item/components/MenuItemWithOptionDropdown.tsx:48: opacity: 1;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawer.tsx:40: transition: ${({ isResizing }) =>
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:23: const animate: AnimationControls | TargetAndTransition =
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:26: opacity: 1,
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:32: opacity: 0,
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:41: initial={false}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:42: animate={animate}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerAnimatedCollapseWrapper.tsx:44: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItem.tsx:203: opacity: 0;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItem.tsx:207: transition: opacity 150ms;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItem.tsx:217: opacity: 1;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItem.tsx:317: delay={TooltipDelay.noDelay}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItemsCollapsableContainer.tsx:25: transition: background-color
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItemsCollapsableContainer.tsx:45: const animate: AnimationControls | TargetAndTransition = isExpanded
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItemsCollapsableContainer.tsx:52: initial={false}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItemsCollapsableContainer.tsx:53: animate={animate}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerItemsCollapsableContainer.tsx:55: duration: theme.animation.duration.normal,
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:44: opacity: 0;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:45: transition: opacity calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:48: opacity: 1;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:61: opacity: ${({ isMobile, $alwaysVisible }) =>
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:65: opacity: 1;
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:103: initial={false}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:104: animate={{ rotate: isOpen ? 90 : 0 }}
packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerSectionTitle.tsx:105: transition={{ duration: theme.animation.duration.normal }}
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:90: transition: { duration: 0.5 },
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:94: transition: { duration: 0.5 },
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:101: transition: { duration: 0.5 },
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:105: transition: { duration: 0.5 },
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:109: transition: { duration: 0.5 },
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:121: animate={
packages/twenty-front/src/modules/ui/navigation/step-bar/components/Step.tsx:142: animate={isInPreviousSteps ? 'previous' : 'next'}
packages/twenty-front/src/modules/ui/navigation/step-bar/components/internal/AnimatedCheckmark/AnimatedCheckmark.tsx:7: animation: animated-checkmark-draw-checkmark
packages/twenty-front/src/modules/ui/navigation/step-bar/components/internal/AnimatedCheckmark/AnimatedCheckmark.tsx:11: @keyframes animated-checkmark-draw-checkmark {
packages/twenty-front/src/modules/ui/navigation/step-bar/components/internal/AnimatedCheckmark/AnimatedCheckmark.tsx:32: duration = 0.5,
packages/twenty-front/src/modules/ui/suggestion/components/SuggestionMenu.tsx:208: initial={{ opacity: 0 }}
packages/twenty-front/src/modules/ui/suggestion/components/SuggestionMenu.tsx:209: animate={{ opacity: 1 }}
packages/twenty-front/src/modules/ui/suggestion/components/SuggestionMenu.tsx:210: transition={{ duration: 0.1 }}
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:22: transition: background-color 120ms ease-out;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:37: opacity: 0;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:39: transform-origin: center;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:40: transition:
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:49: transform: translateX(-50%) scaleY(0.7);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:57: transform: translateY(calc(-50% - var(--drop-line-nudge))) scaleX(0.7);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:66: opacity: 1;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:67: transform: translateX(-50%) scaleY(1);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:71: opacity: 1;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:72: transform: translateY(calc(-50% - var(--drop-line-nudge))) scaleX(1);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:77: transform: scaleX(0.7);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemDropTarget.tsx:82: transform: scaleX(1);
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemSortableCell.tsx:24: duration: 180,
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemSortableCell.tsx:25: easing: 'cubic-bezier(0.2, 0, 0, 1)',
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemSortableCell.tsx:47: opacity: ${({ $isDragSourceFaded }) =>
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemSortableCell.tsx:51: transition: background 0.1s ease;
packages/twenty-front/src/modules/ui/utilities/drag-and-drop/components/DragDropItemSortableCell.tsx:113: transition: hasTransition ? SORTABLE_TRANSITION : null,
packages/twenty-front/src/modules/ui/utilities/drag-select/components/DragSelect.tsx:32: opacity: 0.2;
packages/twenty-front/src/modules/ui/utilities/scroll/components/ScrollOverlayButton.tsx:11: opacity: ${({ isVisible }) => (isVisible ? 1 : 0)};
packages/twenty-front/src/modules/ui/utilities/scroll/components/ScrollOverlayButton.tsx:14: transform: translateX(-50%);
packages/twenty-front/src/modules/ui/utilities/scroll/components/ScrollOverlayButton.tsx:15: transition: opacity calc(${themeCssVariables.animation.duration.normal} * 1s)
packages/twenty-front/src/modules/views/components/SortOrFilterChip.tsx:91: opacity: 0.6;
packages/twenty-front/src/modules/workflow/components/internal/AnimatedCircleLoading/AnimatedCircleLoading.tsx:7: animation: animated-circle-loading-animatedCircleLoadingSpin
packages/twenty-front/src/modules/workflow/components/internal/AnimatedCircleLoading/AnimatedCircleLoading.tsx:13: @keyframes animated-circle-loading-animatedCircleLoadingSpin {
packages/twenty-front/src/modules/workflow/components/internal/AnimatedCircleLoading/AnimatedCircleLoading.tsx:15: transform: rotate(0deg);
packages/twenty-front/src/modules/workflow/components/internal/AnimatedCircleLoading/AnimatedCircleLoading.tsx:18: transform: rotate(360deg);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-edges/components/WorkflowDiagramEdgeLabelContainer.tsx:13: transform: ${({ position, sourceX, sourceY, centerX, centerY }) => {
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-edges/components/WorkflowDiagramEdgeV2Container.tsx:8: transform: ${({ labelX, labelY }) =>
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-edges/components/WorkflowDiagramEdgeV2VisibilityContainer.tsx:4: opacity: ${({ shouldDisplay }) => (shouldDisplay ? 1 : 0)};
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:19: opacity: var(--handle-opacity, 1);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:20: transform: var(--handle-transform);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:21: transform-origin: var(--handle-transform-origin);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:22: transition:
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:33: transform: translate(-50%, -50%);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:50: transform: var(--handle-hover-transform, var(--handle-transform));
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleSource.tsx:101: '--handle-transform-origin': transformOrigin,
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleTarget.tsx:21: opacity: 0;
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleTarget.tsx:23: transform: translate(-1px, -5px);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramHandleTarget.tsx:34: opacity: 0;
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramStepNodeEditableContent.tsx:37: transform: translateX(-50%) translateY(100%);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowDiagramStepNodeOptionsDropdown.tsx:23: transform: translateX(100%);
packages/twenty-front/src/modules/workflow/workflow-diagram/workflow-nodes/components/WorkflowNodeContainer.tsx:39: transition: border-color 0.1s;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/AgentOutputSchemaFieldHeader.tsx:74: transition: transform
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/AgentOutputSchemaFieldHeader.tsx:79: transform: rotate(-180deg);
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/AgentOutputSchemaFieldHeader.tsx:82: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/AgentOutputSchemaFieldHeader.tsx:83: transition: none;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/WorkflowRunStepLogsToolCallRow.tsx:37: transition: color calc(${themeCssVariables.animation.duration.fast} * 1s)
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/WorkflowRunStepLogsToolCallRow.tsx:79: transform: rotate(0deg);
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/ai-agent-action/components/WorkflowRunStepLogsToolCallRow.tsx:82: transform: rotate(180deg);
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/components/WorkflowRunStepLogsEmailDetail.tsx:42: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/components/WorkflowRunStepLogsEmailDetail.tsx:65: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/components/WorkflowRunStepLogsEntries.tsx:67: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/components/workflowRunStepLogsStyles.ts:78: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/components/workflowRunStepLogsStyles.ts:101: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/http-request-action/components/WorkflowRunStepLogsHttpRequestDetail.tsx:44: text-transform: uppercase;
packages/twenty-front/src/modules/workflow/workflow-steps/workflow-actions/mcp-tool-action/components/WorkflowEditActionMcpTool.tsx:60: transform: rotate(180deg);
packages/twenty-front/src/pages/auth/PasswordReset.tsx:225: initial={{ opacity: 0, height: 0 }}
packages/twenty-front/src/pages/auth/PasswordReset.tsx:226: animate={{ opacity: 1, height: 'auto' }}
packages/twenty-front/src/pages/auth/PasswordReset.tsx:246: initial={{ opacity: 0, height: 0 }}
packages/twenty-front/src/pages/auth/PasswordReset.tsx:247: animate={{ opacity: 1, height: 'auto' }}
packages/twenty-front/src/pages/onboarding/InviteTeam.tsx:79: <AnimatePresence initial={false}>
packages/twenty-front/src/pages/onboarding/InviteTeam.tsx:84: initial={{ opacity: 0, y: -ONBOARDING_MOTION_SLIDE_OFFSET }}
packages/twenty-front/src/pages/onboarding/InviteTeam.tsx:85: animate={{ opacity: 1, y: 0 }}
packages/twenty-front/src/pages/onboarding/InviteTeam.tsx:86: exit={{ opacity: 0, y: -ONBOARDING_MOTION_SLIDE_OFFSET }}
packages/twenty-front/src/pages/onboarding/PaymentSuccess.tsx:96: <AnimatePresence mode="wait" initial={false}>
packages/twenty-front/src/pages/onboarding/PaymentSuccess.tsx:99: initial={{ opacity: 0 }}
packages/twenty-front/src/pages/onboarding/PaymentSuccess.tsx:100: animate={{ opacity: 1 }}
packages/twenty-front/src/pages/onboarding/PaymentSuccess.tsx:101: exit={{ opacity: 0 }}
packages/twenty-front/src/pages/settings/ai/components/SettingsSkillTableRow.tsx:39: style={{ opacity: skill.isActive ? 1 : 0.5 }}
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:38: opacity: 0.32;
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:59: opacity: 0;
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:61: transition:
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:68: opacity: 1;
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:69: transition:
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:75: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearanceOption.tsx:78: transition: none;
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearancePreview.tsx:58: transition:
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearancePreview.tsx:69: @media (prefers-reduced-motion: reduce) {
packages/twenty-front/src/pages/settings/profile/appearance/components/SettingsAppearancePreview.tsx:70: transition: none;
packages/twenty-ui/src/components/data-display/AssistantAvatar/AssistantAvatar.module.scss:27: @media (prefers-reduced-motion: no-preference) {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:31: animation-timing-function: ease-in-out;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:32: animation-iteration-count: infinite;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:37: transform-origin: 37.5% 50%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:43: transform-origin: 62.5% 50%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:48: opacity: 0;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:52: transform-origin: 77.50016% 24.00098%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:55: @media (prefers-reduced-motion: no-preference) {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:61: animation-name: defaultIdle;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:62: animation-duration: $default-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:66: animation-name: happyIdle;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:67: animation-duration: $happy-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:72: animation-name: winkEye;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:73: animation-duration: $wink-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:77: animation-name: winkExpression;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:78: animation-duration: $wink-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:84: animation-name: surprisedIdle;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:85: animation-duration: $surprised-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:89: transform-origin: 37% 50%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:93: transform-origin: 63% 50%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:98: animation-name: sleepyIdle;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:99: animation-duration: $sleepy-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:104: animation-name: loveIdle;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:105: animation-duration: $love-duration;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:109: transform-origin: 36.5% 48.90625%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:113: transform-origin: 63.5% 48.90625%;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:118: @keyframes defaultIdle {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:124: transform: translateX(0) scaleY(1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:129: transform: translateX(0) scaleY(0.153846154);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:134: transform: translateX(8%) scaleY(1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:138: @keyframes happyIdle {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:142: transform: translateY(0);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:147: transform: translateY(-4.5%);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:151: @keyframes winkEye {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:155: opacity: 1;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:156: transform: scaleY(1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:161: opacity: 0;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:162: transform: scaleY(0.153846154);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:166: @keyframes winkExpression {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:170: opacity: 0;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:175: opacity: 1;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:179: @keyframes surprisedIdle {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:183: transform: scale(1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:188: transform: scale(1.184210526);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:192: @keyframes sleepyIdle {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:196: opacity: 0;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:197: transform: translate(-4.75069%, 13.99903%) scale(0.874968, 0.852958);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:202: opacity: 1;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:203: transform: translate(0, 0) scale(1, 1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:207: opacity: 0;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:208: transform: translate(4.50026%, -14.49951%) scale(1.093712, 1.088168);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:209: animation-timing-function: step-end;
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:213: @keyframes loveIdle {
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:219: transform: translateY(0) scale(1);
packages/twenty-ui/src/components/data-display/AssistantAvatar/internal/components/AnimatedAssistantAvatarFace.module.scss:226: transform: translateY(-0.328125%) scale(1.205882353);
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonArrow.module.scss:23: transform: rotate(-90deg);
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonArrow.module.scss:24: transition: transform 0.3s ease;
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonArrow.module.scss:27: transform: rotate(90deg);
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonArrow.module.scss:31: transform: rotate(0deg);
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonNestedNode.module.scss:26: transition:
packages/twenty-ui/src/components/data-display/JsonTree/internal/JsonNestedNode.module.scss:33: opacity: 0;
packages/twenty-ui/src/components/feedback/Toast/internal/components/ToastProgress.module.scss:2: animation: toastCountdown var(--toast-countdown-duration) linear forwards;
packages/twenty-ui/src/components/feedback/Toast/internal/components/ToastProgress.module.scss:7: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/components/feedback/Toast/internal/components/ToastProgress.module.scss:12: animation-play-state: paused;
packages/twenty-ui/src/components/feedback/Toast/internal/components/ToastProgress.module.scss:16: @keyframes toastCountdown {
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:23: opacity: 1;
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:25: transform: translateY(0);
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:26: transition:
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:33: opacity: 0;
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:34: transform: translateY(var(--toaster-offset));
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:39: opacity: 0;
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:41: transform: translateY(var(--toaster-offset));
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:44: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/components/feedback/Toaster/Toaster.module.scss:45: transition: none;
packages/twenty-ui/src/components/input/CurrencyPicker/CurrencyPicker.module.scss:37: opacity: 0.5;
packages/twenty-ui/src/components/input/DatePicker/DatePicker.module.scss:32: transform: scaleX(-1);
packages/twenty-ui/src/components/input/DatePicker/DatePicker.module.scss:47: transform: none !important;
packages/twenty-ui/src/components/input/DatePicker/DatePicker.module.scss:72: opacity: 0.5;
packages/twenty-ui/src/components/input/IconButton/IconButton.module.scss:24: opacity: 1;
packages/twenty-ui/src/components/input/ImageInput/ImageInput.module.scss:23: transition: background 0.1s ease;
packages/twenty-ui/src/components/input/ImageInput/ImageInput.module.scss:47: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/components/input/ImageInput/ImageInput.module.scss:48: transition: none;
packages/twenty-ui/src/components/input/LightIconButton/LightIconButton.module.scss:15: opacity: 1;
packages/twenty-ui/src/components/input/NumberStepper/NumberStepper.module.scss:24: opacity: 0.5;
packages/twenty-ui/src/components/input/SegmentedControl/SegmentedControl.module.scss:82: transition:
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:15: transition:
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:19: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:20: transition: none;
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:25: opacity: 1;
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:26: transform: scale(1);
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:30: opacity: 0;
packages/twenty-ui/src/components/layout/AnimatedIconCrossfade/AnimatedIconCrossfade.module.scss:31: transform: scale(0.85);
packages/twenty-ui/src/components/layout/OverflowingList/OverflowingList.module.scss:67: opacity: 0;
packages/twenty-ui/src/components/layout/OverflowingList/OverflowingList.module.scss:73: opacity: 1;
packages/twenty-ui/src/components/navigation/CountPager/CountPager.module.scss:24: transform: scaleX(-1);
packages/twenty-ui/src/components/navigation/Dropdown/Dropdown.module.scss:105: transform: scaleX(-1);
packages/twenty-ui/src/components/navigation/Dropdown/Dropdown.module.scss:180: opacity: 0;
packages/twenty-ui/src/components/navigation/TabButton/TabButton.module.scss:7: opacity: 1;
packages/twenty-ui/src/icon/components/IconChartBarHorizontal.module.scss:4: transform: rotate(90deg);
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:87: animation: avatarPulsing 0.8s ease-in-out infinite alternate;
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:90: @keyframes avatarPulsing {
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:92: opacity: 1;
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:95: opacity: 0.4;
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:99: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:101: animation: none;
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:102: opacity: 1;
packages/twenty-ui/src/primitives/data-display/Avatar/Avatar.module.scss:113: opacity: 0;
packages/twenty-ui/src/primitives/data-display/Status/Status.module.scss:15: opacity: 0.5;
packages/twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:45: opacity: 0.5;
packages/twenty-ui/src/primitives/feedback/Banner/Banner.module.scss:79: transform: translateY(-50%);
packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:25: animation: loaderDot 0.8s ease-in-out infinite;
packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:30: @keyframes loaderDot {
packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:32: transform: translateX(-16px);
packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:38: transform: translateX(0);
packages/twenty-ui/src/primitives/feedback/Loader/Loader.module.scss:45: transform: translateX(16px);
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:35: transition: width duration(normal) linear;
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:47: animation: progressBarIndeterminate calc(#{duration(normal)} * 5)
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:53: @keyframes progressBarIndeterminate {
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:55: transform: translateX(-100%);
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:59: transform: translateX(400%);
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:63: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:65: transition: none;
packages/twenty-ui/src/primitives/feedback/ProgressBar/ProgressBar.module.scss:68: animation: none;
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:14: transform: rotate(-90deg);
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:17: animation: progressRingIndeterminate calc(#{duration(normal)} * 5) linear
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:34: transition: stroke-dashoffset duration(normal) ease;
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:37: @keyframes progressRingIndeterminate {
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:39: transform: rotate(270deg);
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:43: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:45: animation: none;
packages/twenty-ui/src/primitives/feedback/ProgressRing/ProgressRing.module.scss:49: transition: none;
packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:23: animation: skeletonShimmer 1.5s ease-in-out infinite;
packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:38: transform: translateX(-100%);
packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:42: @keyframes skeletonShimmer {
packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:44: transform: translateX(100%);
packages/twenty-ui/src/primitives/feedback/Skeleton/Skeleton.module.scss:48: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/input/Autocomplete/Autocomplete.module.scss:29: transition: opacity duration(fast) ease-out;
packages/twenty-ui/src/primitives/input/Autocomplete/Autocomplete.module.scss:37: opacity: 0;
packages/twenty-ui/src/primitives/input/Autocomplete/Autocomplete.module.scss:41: transition-timing-function: ease-in;
packages/twenty-ui/src/primitives/input/Button/Button.module.scss:47: transition: background 0.1s ease;
packages/twenty-ui/src/primitives/input/Button/Button.module.scss:117: opacity: 0.5;
packages/twenty-ui/src/primitives/input/Button/Button.module.scss:122: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/input/Button/Button.module.scss:123: transition: none;
packages/twenty-ui/src/primitives/input/Button/Button.module.scss:248: opacity: 0;
packages/twenty-ui/src/primitives/input/Checkbox/Checkbox.module.scss:147: opacity: 0;
packages/twenty-ui/src/primitives/input/NumberField/NumberField.module.scss:13: opacity: 0.5;
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:27: transform: scale(0.95);
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:28: transition: transform duration(normal) ease;
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:44: transform: scale(1.05);
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:74: opacity: 0.32;
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:78: opacity: 0.375;
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:85: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/input/Radio/Radio.module.scss:87: transition: none;
packages/twenty-ui/src/primitives/input/Select/Select.module.scss:68: transition: opacity duration(fast) ease-out;
packages/twenty-ui/src/primitives/input/Select/Select.module.scss:72: opacity: 0;
packages/twenty-ui/src/primitives/input/Select/Select.module.scss:76: transition-timing-function: ease-in;
packages/twenty-ui/src/primitives/input/Slider/Slider.module.scss:15: opacity: 0.5;
packages/twenty-ui/src/primitives/input/Switch/Switch.module.scss:17: transition: background-color duration(normal) ease;
packages/twenty-ui/src/primitives/input/Switch/Switch.module.scss:24: opacity: 0.5;
packages/twenty-ui/src/primitives/input/Switch/Switch.module.scss:57: transition: inset-inline-start duration(normal) ease;
packages/twenty-ui/src/primitives/input/Switch/Switch.module.scss:63: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/input/Switch/Switch.module.scss:64: transition: none;
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:5: opacity: 1;
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:6: transition: opacity var(--collapsible-opacity-duration) ease-in-out;
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:14: transition:
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:21: transition:
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:28: opacity: 0;
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:59: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/layout/Collapsible/Collapsible.module.scss:61: transition-duration: 0s !important;
packages/twenty-ui/src/primitives/layout/ResizeHandle/ResizeHandle.module.scss:22: opacity: 0.5;
packages/twenty-ui/src/primitives/layout/ResizeHandle/ResizeHandle.module.scss:90: transition: background-color duration(fast);
packages/twenty-ui/src/primitives/layout/ResizeHandle/ResizeHandle.module.scss:106: transition:
packages/twenty-ui/src/primitives/layout/ResizeHandle/ResizeHandle.module.scss:123: transform: scaleY(1.2);
packages/twenty-ui/src/primitives/layout/ResizeHandle/ResizeHandle.module.scss:132: transform: scaleX(1.2);
packages/twenty-ui/src/primitives/layout/ResizeHandle/internal/useResizeHandleInteraction.ts:27: scale: number | (() => number);
packages/twenty-ui/src/primitives/layout/ResizeHandle/internal/useResizeHandlePointerInteraction.ts:21: scale: number | (() => number);
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:26: transition: background duration(instant) ease;
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:58: transition: none;
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:132: transition: opacity duration(instant) ease;
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:137: opacity: 0;
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:143: opacity: 1;
packages/twenty-ui/src/primitives/navigation/ListItem/ListItem.module.scss:175: transform: scaleX(-1);
packages/twenty-ui/src/primitives/surfaces/Card/_CardOwner.scss:35: opacity: 0.5;
packages/twenty-ui/src/primitives/surfaces/Popover/Popover.module.scss:21: transition: opacity duration(fast) ease-out;
packages/twenty-ui/src/primitives/surfaces/Popover/Popover.module.scss:25: opacity: 0;
packages/twenty-ui/src/primitives/surfaces/Popover/Popover.module.scss:29: transition-timing-function: ease-in;
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:27: transition: opacity 0.15s ease-out;
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:31: opacity: 0;
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:38: transition-duration: 0s;
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:42: transition:
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:47: transition-duration: duration(fast);
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:53: transform: translateY(var(--t-spacing-1));
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:57: transform: translateY(calc(-1 * var(--t-spacing-1)));
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:61: transform: translateX(var(--t-spacing-1));
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:65: transform: translateX(calc(-1 * var(--t-spacing-1)));
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:146: @media (prefers-reduced-motion: reduce) {
packages/twenty-ui/src/primitives/surfaces/Tooltip/Tooltip.module.scss:149: transition: none;
packages/twenty-ui/src/primitives/surfaces/internal/Dialog.module.scss:5: transition: opacity duration(normal) ease-out;
packages/twenty-ui/src/primitives/surfaces/internal/Dialog.module.scss:10: opacity: 0;
packages/twenty-ui/src/primitives/surfaces/internal/Dialog.module.scss:60: transition: opacity duration(normal) ease-out;
packages/twenty-ui/src/primitives/surfaces/internal/Dialog.module.scss:68: opacity: 0;
packages/twenty-ui/src/primitives/typography/Shortcut/Shortcut.module.scss:23: opacity: 0.5;
packages/twenty-ui/src/primitives/typography/Shortcut/Shortcut.module.scss:30: opacity: 0.4;
packages/twenty-ui/src/testing/decorators/CatalogDecorator.module.scss:29: text-transform: uppercase;
packages/twenty-ui/src/theme/constants/ThemeCommon.ts:59: animation: {
packages/twenty-ui/src/theme/constants/ThemeCommon.ts:60: duration: {
packages/twenty-ui/src/theme/constants/ThemeDark.ts:60: animation: {
packages/twenty-ui/src/theme/constants/ThemeDark.ts:61: duration: {
packages/twenty-ui/src/theme/constants/ThemeLight.ts:59: animation: {
packages/twenty-ui/src/theme/constants/ThemeLight.ts:60: duration: {
packages/twenty-ui/src/theme/theme-dark.css:31: --t-animation-duration-instant: 0.075;
packages/twenty-ui/src/theme/theme-dark.css:32: --t-animation-duration-fast: 0.15;
packages/twenty-ui/src/theme/theme-dark.css:33: --t-animation-duration-normal: 0.3;
packages/twenty-ui/src/theme/theme-dark.css:34: --t-animation-duration-slow: 1.5;
packages/twenty-ui/src/theme/theme-dark.css:76: --t-clickable-element-background-transition: background 0.1s ease;
packages/twenty-ui/src/theme/theme-light.css:31: --t-animation-duration-instant: 0.075;
packages/twenty-ui/src/theme/theme-light.css:32: --t-animation-duration-fast: 0.15;
packages/twenty-ui/src/theme/theme-light.css:33: --t-animation-duration-normal: 0.3;
packages/twenty-ui/src/theme/theme-light.css:34: --t-animation-duration-slow: 1.5;
packages/twenty-ui/src/theme/theme-light.css:76: --t-clickable-element-background-transition: background 0.1s ease;
packages/twenty-ui/src/theme/themeCssVariables.ts:57: animation: {
packages/twenty-ui/src/theme/themeCssVariables.ts:58: duration: {
packages/twenty-ui/src/theme/themeTypes.ts:57: animation: {
packages/twenty-ui/src/theme/themeTypes.ts:58: duration: {
```
