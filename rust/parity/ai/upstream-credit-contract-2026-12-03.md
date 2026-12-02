# Upstream AI credit-debit contract (evidence digest)

Source of truth: `/Users/tonminh-mac/Documents/GitHub/twenty-2610` (tag `twenty/v2.61.0`).
All `file:line` references below are relative to `twenty-2610/packages/twenty-server/src/`.
Call site: `engine/metadata-modules/ai/ai-agent-execution/services/agent-step-loop.service.ts:345-357`.

```ts
        const stepDebit =
          await this.aiBillingService.decrementAndCheckAvailableCredits({
            modelId: registeredModel.modelId,
            billingInput: { usage: step.usage },
            workspaceId: billing.workspaceId,
            operationType: billing.operationType,
            spenders: billing.spenders,
          });

        stopReason ??= stepDebit.stopReason;
        userCreditsUsedMicro += stepDebit.userCreditsUsedMicro;

        await notifyUserCreditsCrossing(stepDebit);
```

Loop state: `stopReason: StepDebitResult['stopReason'] = null` (`agent-step-loop.service.ts:177`),
`userCreditsUsedMicro = 0` (`:178`), stop gate `stopWhen: isDefined(stopReason) || ...` (`:279-281`),
`getStopReason: () => stopReason` (`:408`).

---

## §1 StepDebitResult field set

`engine/metadata-modules/ai/ai-billing/types/step-debit-result.type.ts:1-7` (verbatim):

```ts
import { type ExhaustedKind } from 'src/engine/core-modules/usage-limit/types/exhausted-kind.type';

export type StepDebitResult = {
  stopReason: Exclude<ExhaustedKind, 'limit'> | null;
  userCreditsUsedMicro: number;
  userAllowanceExhaustedUntil: Date | null;
};
```

`engine/core-modules/usage-limit/types/exhausted-kind.type.ts:1` (verbatim):

```ts
export type ExhaustedKind = 'limit' | 'workspaceAllowance' | 'userAllowance';
```

So the only three possible `stopReason` values are the strings `'workspaceAllowance'`,
`'userAllowance'`, or `null`. The mapping from `QuotaDebitResult.exhaustedKind` happens in
`engine/metadata-modules/ai/ai-billing/services/ai-billing.service.ts:267-275` (verbatim):

```ts
  private toStepDebitResult({
    exhaustedKind,
    ...userAllowanceDebit
  }: QuotaDebitResult): StepDebitResult {
    return {
      stopReason: exhaustedKind === 'limit' ? null : exhaustedKind,
      ...userAllowanceDebit,
    };
  }
```

`exhaustedKind === 'limit'` (an ordinary per-scope quota limit row) is therefore converted to
`stopReason: null` — a per-limit exhaustion does **not** stop the step loop. Only the two
allowance kinds stop it.

Upstream `QuotaDebitResult` (`engine/core-modules/usage-limit/types/quota-debit-result.type.ts:3-7`):

```ts
export type QuotaDebitResult = {
  exhaustedKind: ExhaustedKind | null;
  userCreditsUsedMicro: number;
  userAllowanceExhaustedUntil: Date | null;
};
```

`userCreditsUsedMicro: number` is an integer count of **micro credits** (same unit as
`creditsUsedMicro`; `$0.000001 = 1 credit`, `engine/metadata-modules/ai/ai-billing/constants/dollar-to-credit-multiplier.ts:2`).

Input shapes:
- `BillingUsageInput = { usage: BillingTokenUsage }` — `ai-billing.service.ts:27-29`.
- `BillingTokenUsage` — `engine/metadata-modules/ai/ai-billing/types/billing-token-usage.type.ts:2-12`: all fields optional (`inputTokens`, `outputTokens`, `inputTokenDetails.cacheReadTokens`, `inputTokenDetails.cacheWriteTokens`, `outputTokenDetails.reasoningTokens`).
- `operationType: UsageOperationType`, `spenders: UsageSpenders`, `workspaceId: string` — `ai-billing.service.ts:138-143`.
- Entry point `decrementAndCheckAvailableCredits` — `ai-billing.service.ts:132-164`: cost → credits → `totalTokens = (inputTokens ?? 0) + (outputTokens ?? 0)` → `buildAiTokenUsageEvent` → `usageLimitQuotaService.debitAheadOfRecord` → `toStepDebitResult`.
- Event builder — `ai-billing.service.ts:277-300` (verbatim return):

```ts
    return {
      resourceType: UsageResourceType.AI,
      operationType,
      creditsUsedMicro,
      quantity: totalTokens,
      unit: UsageUnit.TOKEN,
      resourceId: spenders.agentId || null,
      resourceContext: modelId,
      spenders,
    };
```

- `WebSearchOperationType` — `ai-billing.service.ts:23-25`: union of `UsageOperationType.WEB_SEARCH | UsageOperationType.AI_WORKFLOW_WEB_SEARCH`; used only by `billNativeWebSearchUsage` (`:166-210`), which is invoked from `recordStepsUsage` (`:256-261`) with `webSearchOperationType` (`:226`). Native web search costs `NATIVE_WEB_SEARCH_COST_PER_CALL_DOLLARS = 0.01` per call (`engine/metadata-modules/ai/ai-billing/constants/native-web-search-cost-per-call-dollars.ts:3`) and is debited through the same `debitAheadOfRecord`, then immediately recorded (`ai-billing.service.ts:205-207`). `billNativeWebSearchUsage` returns `null` when `nativeWebSearchCallCount <= 0` (`:177-179`).

---

## §2 Cost math

`decrementAndCheckAvailableCredits` uses `calculateCost` (`ai-billing.service.ts:145`), which is
`getCostConfig(modelId)` + `computeStepCostBreakdown(...).totalCostInDollars`
(`ai-billing.service.ts:79-96`). Cost config resolution — `ai-billing.service.ts:59-65` (verbatim):

```ts
  // evaluation models first: getEffectiveModelConfig throws on ids outside its registry
  private getCostConfig(modelId: ModelId): AiModelCostConfig {
    return (
      this.aiModelRegistryService.getEvaluationModelConfig(modelId) ??
      this.aiModelRegistryService.getEffectiveModelConfig(modelId)
    );
  }
```

Model ids are composite `provider/modelName` (`engine/metadata-modules/ai/ai-models/utils/composite-model-id.util.ts:3-12`; returns `modelName` unchanged when it already starts with `providerName/`). `ModelId = string` (`engine/metadata-modules/ai/ai-models/types/model-id.type.ts:3`). An unknown id throws `AiException` (`ai-model-registry.service.ts:712-715`).

Credits conversion — `engine/metadata-modules/ai/ai-billing/utils/convert-dollars-to-credits-micro.util.ts:3-4` (verbatim):

```ts
export const convertDollarsToCreditsMicro = (dollars: number): number =>
  Math.round(dollars * DOLLAR_TO_CREDIT_MULTIPLIER);
```

`DOLLAR_TO_CREDIT_MULTIPLIER = 1_000_000` (`constants/dollar-to-credit-multiplier.ts:2`).

Field mapping step usage → cost input — `engine/metadata-modules/ai/ai-billing/utils/compute-step-cost-breakdown.util.ts:15-21`:
`inputTokens ← usage.inputTokens`, `outputTokens ← usage.outputTokens`,
`reasoningTokens ← usage.outputTokenDetails?.reasoningTokens`,
`cachedInputTokens ← usage.inputTokenDetails?.cacheReadTokens`,
`cacheCreationTokens ← usage.inputTokenDetails?.cacheWriteTokens`.

Formula — `engine/metadata-modules/ai/ai-billing/utils/compute-cost-breakdown.util.ts:32-73`. Every
token count passes through `safeNumber` (`:25-29`: `value ?? 0`, non-finite → 0). Verbatim core:

```ts
  const adjustedInputTokens = Math.max(
    0,
    rawInputTokens - cachedInputTokens - cacheCreationTokens,
  );

  const adjustedOutputTokens = Math.max(0, rawOutputTokens - reasoningTokens);

  const totalInputTokens = rawInputTokens;

  const costInfo =
    model.longContextCost &&
    totalInputTokens > model.longContextCost.thresholdTokens
      ? model.longContextCost
      : model;

  const inputRate = costInfo.inputCostPerMillionTokens;
  const outputRate = costInfo.outputCostPerMillionTokens;
  const cachedRate = costInfo.cachedInputCostPerMillionTokens ?? inputRate;
  const cacheCreationRate =
    costInfo.cacheCreationCostPerMillionTokens ?? inputRate;

  const inputCostInDollars =
    (adjustedInputTokens / 1_000_000) * inputRate +
    (cachedInputTokens / 1_000_000) * cachedRate +
    (cacheCreationTokens / 1_000_000) * cacheCreationRate;

  const outputCostInDollars =
    (adjustedOutputTokens / 1_000_000) * outputRate +
    (reasoningTokens / 1_000_000) * outputRate;
```

i.e. `costInDollars = (adjIn·inRate + cacheRead·cacheReadRate + cacheWrite·cacheWriteRate + adjOut·outRate + reasoning·outRate) / 1e6`,
then `creditsUsedMicro = round(costInDollars · 1e6)`. `quantity` sent to the quota layer is
`inputTokens + outputTokens` (raw, not adjusted) with `unit = TOKEN`
(`ai-billing.service.ts:148-150`, `:294-295`).

### Pricing table rows (JSON source of truth)

`engine/metadata-modules/ai/ai-models/ai-providers.json`. Top-level provider keys with their line:
`openai` (`:2`), `anthropic` (`:1036`), `google` (`:1638`), `mistral` (`:2133`), `xai` (`:2487`).
Model id = `provider + '/' + name` unless the name already carries the provider prefix.
Columns: base rates unless flagged `[long]` (inside `longContextCost`, used when raw input tokens > `thresholdTokens`).

GPT / OpenAI family:

| model id | input $/1M | output $/1M | cacheRead $/1M | cacheWrite $/1M | line |
|---|---|---|---|---|---|
| `openai/gpt-4o` | 2.5 | 10 | 1.25 | (→2.5) | :122, :123, :124 |
| `openai/gpt-4o-mini` | 0.15 | 0.6 | 0.075 | (→0.15) | :506, :507, :508 |
| `openai/gpt-4o-2024-08-06` | 2.5 | 10 | 1.25 | (→2.5) | :81, :82, :83 |
| `openai/gpt-4o-2024-05-13` | 5 | 15 | (→5) | (→5) | :96, :97 |
| `openai/gpt-4o-2024-11-20` | 2.5 | 10 | 1.25 | (→2.5) | :762, :763, :764 |
| `openai/gpt-4.1` | 2 | 8 | 0.5 | (→2) | :364, :365, :366 |
| `openai/gpt-4.1-mini` | 0.4 | 1.6 | 0.1 | (→0.4) | :38, :39, :40 |
| `openai/gpt-4.1-nano` | 0.1 | 0.4 | 0.025 | (→0.1) | :453, :454, :455 |
| `openai/o3` | 2 | 8 | 0.5 | (→2) | :65, :66, :67 |
| `openai/o3-mini` | 1.1 | 4.4 | 0.55 | (→1.1) | :521, :522, :523 |
| `openai/o4-mini` | 1.1 | 4.4 | 0.275 | (→1.1) | :435, :436, :437 |
| `openai/gpt-5` | 1.25 | 10 | 0.125 | (→1.25) | :406, :407, :408 |
| `openai/gpt-5-mini` | 0.25 | 2 | 0.025 | (→0.25) | :568, :569, :570 |
| `openai/gpt-5-nano` | 0.05 | 0.4 | 0.005 | (→0.05) | :585, :586, :587 |
| `openai/gpt-5.4` | 2.5 | 15 | 0.25 | (→2.5) | :680, :681, :682 |
| `openai/gpt-5.4` [long, thr 272000] | 5 | 22.5 | 0.5 | (→5) | :684, :685, :686, :687 |
| `openai/gpt-5.4-mini` | 0.75 | 4.5 | 0.075 | (→0.75) | :721, :722, :723 |
| `openai/gpt-5.4-pro` | 30 | 180 | (→30) | (→30) | :602, :603 |
| `openai/gpt-5.4-pro` [long, thr 272000] | 60 | 270 | (→60) | (→60) | :605, :606, :607 |
| `openai/gpt-5.5` | 5 | 30 | 0.5 | (→5) | :137, :138, :139 |
| `openai/gpt-5.5` [long, thr 272000] | 10 | 45 | 1 | (→10) | :141, :142, :143, :144 |
| `openai/gpt-5.5-pro` | 30 | 180 | (→30) | (→30) | :348, :349 |
| `openai/gpt-5.5-pro` [long, thr 272000] | 60 | 270 | (→60) | (→60) | :351, :352 |
| `openai/gpt-5.6` | 4 | 20 | 0.4 | 5 | :469, :470, :471, :472 |
| `openai/gpt-5.6` [long, thr 272000] | 8 | 30 | 0.8 | 10 | :474, :475, :476, :477, :478 |
| `openai/gpt-6.1-sol` | 2 | 10 | 0.1 | 2.5 | :11, :12, :13, :14 |
| `openai/gpt-6.1-sol` [long, thr 272000] | 4 | 15 | 0.2 | 5 | :16, :17, :18, :19, :20 |
| `openai/gpt-6.1-terra` | 1 | 5 | 0.05 | 1.25 | :379, :380, :381, :382 |
| `openai/gpt-6.1-terra` [long, thr 272000] | 2 | 7.5 | 0.1 | 2.5 | :384-:388 |
| `openai/o1` | 15 | 60 | 7.5 | (→15) | :538, :539, :540 |
| `openai/o1-pro` | 150 | 600 | (→150) | (→150) | :423, :424 |
| `openai/o3-pro` | 20 | 80 | (→20) | (→20) | :738, :739 |
| `openai/gpt-4` | 30 | 60 | (→30) | (→30) | :311, :312 |
| `openai/gpt-4-turbo` | 10 | 30 | (→10) | (→10) | :321, :322 |

Anthropic family (note: Anthropic rows carry no `longContextCost` except `claude-haiku-5-5`):

| model id | input $/1M | output $/1M | cacheRead $/1M | cacheWrite $/1M | line |
|---|---|---|---|---|---|
| `anthropic/claude-opus-4-8` | 5 | 25 | 0.5 | 6.25 | :1045, :1046, :1047, :1048 |
| `anthropic/claude-opus-4-6` | 5 | 25 | 0.5 | 6.25 | :1097, :1098, :1099, :1100 |
| `anthropic/claude-opus-4-5` | 5 | 25 | 0.5 | 6.25 | :1177, :1178, :1179, :1180 |
| `anthropic/claude-opus-4-5-20251101` | 5 | 25 | 0.5 | 6.25 | :1297, :1298, :1299, :1300 |
| `anthropic/claude-opus-4-7` | 5 | 25 | 0.5 | 6.25 | :1266, :1267, :1268, :1269 |
| `anthropic/claude-opus-5` | 5 | 25 | 0.5 | 6.25 | :1479, :1480, :1481, :1482 |
| `anthropic/claude-opus-5-5` | 4 | 20 | 0.2 | 5 | :1208, :1209, :1210, :1211 |
| `anthropic/claude-fable-5` | 10 | 50 | 1 | 12.5 | :1071, :1072, :1073, :1074 |
| `anthropic/claude-fable-5-1` | 10 | 50 | 0.25 | 12.5 | :1407, :1408, :1409, :1410 |
| `anthropic/claude-fable-5-2` | 8 | 40 | 0.2 | 10 | :1373, :1374, :1375, :1376 |
| `anthropic/claude-sonnet-4-5` | 3 | 15 | 0.3 | 3.75 | :1465, :1466, :1467, :1468 |
| `anthropic/claude-sonnet-4-5-20250929` | 3 | 15 | 0.3 | 3.75 | :1393, :1394, :1395, :1396 |
| `anthropic/claude-sonnet-4-6` | 3 | 15 | 0.3 | 3.75 | :1128, :1129, :1130, :1131 |
| `anthropic/claude-sonnet-5` | 2 | 10 | 0.2 | 2.5 | :1594, :1595, :1596, :1597 |
| `anthropic/claude-sonnet-5-5` | 2 | 10 | 0.1 | 2.5 | :1315, :1316, :1317, :1318 |
| `anthropic/claude-haiku-4-5` | 1 | 5 | 0.1 | 1.25 | :1164, :1165, :1166, :1167 |
| `anthropic/claude-haiku-4-5-20251001` | 1 | 5 | 0.1 | 1.25 | :1195, :1196, :1197, :1198 |
| `anthropic/claude-haiku-5-5` | 0.1 | 0.5 | 0.01 | 0.125 | :1529, :1530, :1531, :1532 |
| `anthropic/claude-haiku-5-5` [long, thr 100000] | 0.5 | 2.5 | 0.05 | (→0.5) | :1534, :1535, :1536, :1537 |

Google / Gemini family (Google rows carry `cachedInputCostPerMillionTokens` and no cache-write rate → cacheWrite falls back to the input rate):

| model id | input $/1M | output $/1M | cacheRead $/1M | line |
|---|---|---|---|---|
| `google/gemini-2.5-pro` | 1.25 | 10 | 0.125 | :2077, :2078, :2079 |
| `google/gemini-2.5-pro` [long, thr 200000] | 2.5 | 15 | (→2.5) | :2081, :2082, :2083 |
| `google/gemini-2.5-flash` | 0.3 | 2.5 | 0.03 | :1845, :1846, :1847 |
| `google/gemini-2.5-flash-lite` | 0.1 | 0.4 | 0.01 | :2099, :2100, :2101 |
| `google/gemini-3.1-pro-preview` | 2 | 12 | 0.2 | :1685, :1686, :1687 |
| `google/gemini-3.1-pro-preview` [long, thr 200000] | 4 | 18 | (→4) | :1689, :1690, :1691 |
| `google/gemini-3.1-pro-preview-customtools` | 2 | 12 | 0.2 | :2059, :2060, :2061 |
| `google/gemini-3.1-pro-preview-customtools` [long, thr 200000] | 4 | 18 | (→4) | :2063, :2064, :2065 |
| `google/gemini-pro-latest` | 2 | 12 | 0.2 | :1708, :1709, :1710 |
| `google/gemini-pro-latest` [long, thr 200000] | 4 | 18 | (→4) | :1712, :1713, :1714 |
| `google/gemini-flash-latest` | 0.75 | 3.75 | 0.075 | :1666, :1667, :1668 |
| `google/gemini-3-flash-preview` | 0.5 | 3 | 0.05 | :1744, :1745, :1746 |
| `google/gemini-3.5-flash` | 1.5 | 9 | 0.15 | :1781, :1782, :1783 |
| `google/gemini-3.5-flash-lite` | 0.3 | 2.5 | 0.03 | :1762, :1763, :1764 |
| `google/gemini-3.1-flash-lite` | 0.25 | 1.5 | 0.025 | :1816, :1817, :1818 |
| `google/gemini-3.1-flash-lite-preview` | 0.25 | 1.5 | 0.025 | :2116, :2117, :2118 |
| `google/gemini-3.1-flash-live-preview` | 0.75 | 4.5 | — | :1993, :1994 |
| `google/gemini-4-hydrogen` | 1.5 | 7.5 | 0.075 | :1647, :1648, :1649 |
| `google/gemini-4-argon` | 2 | 10 | 0.1 | :1974, :1975, :1976 |
| `google/gemini-4-carbon` | 2 | 10 | 0.1 | :2004, :2005, :2006 |
| `google/gemma-4-31b-it` | 0 | 0 | — | :1938, :1939 |
| `google/gemma-4-26b-a4b-it` | 0 | 0 | — | :1834, :1835 |

xAI / Mistral rows exist in the same file (`xai:2487`, `mistral:2133`); e.g.
`xai/grok-4.5` in=2 (:2630) out=6 (:2631) cacheRead=0.3 (:2632), long thr 200000 in=4 (:2634) out=12 (:2635);
`xai/jev-latest` in=0.042 (:2686) out=0 (:2687).
Evaluation-model costs live in a separate file: `engine/metadata-modules/ai/ai-models/ai-evaluation-models.json:5,9,10` → `jev-latest` in=0.042, out=0 (kind `evaluation`, matched first by `getCostConfig`).

Shape: `AiModelCostConfig = { modelId, inputCostPerMillionTokens, outputCostPerMillionTokens, cachedInputCostPerMillionTokens?, cacheCreationCostPerMillionTokens?, longContextCost? }` (`engine/metadata-modules/ai/ai-models/types/ai-model-cost-config.type.ts:3-10`).

---

## §3 Redis keys, TTLs, Lua script, and what "ahead of record" means

### Entry point

`engine/core-modules/usage-limit/services/usage-limit-quota.service.ts:137-148` (verbatim):

```ts
  async debitAheadOfRecord({
    workspaceId,
    event,
  }: {
    workspaceId: string;
    event: RecordUsageInput;
  }): Promise<QuotaDebitResult> {
    return this.debitCountersAdmittingOnFailure({
      workspaceId,
      events: [event],
    });
  }
```

Contrast `charge` (`:112-135`) which debits **and then** calls `usageRecorderService.record(...)`.
`debitAheadOfRecord` performs **no DB / ClickHouse write and emits no usage event** — only Redis
counter increments. The persisted row for the whole run is written once, later, by
`recordStepsUsage` (`ai-billing.service.ts:213-265`) → `UsageRecorderService.record`
(`engine/core-modules/usage/services/usage-recorder.service.ts:65-79`), which emits the custom batch
event `USAGE_RECORDED`; the buffered flush (`:136-151`) dispatches envelopes whose target table is
`usageEvent` — ClickHouse — per `engine/core-modules/usage/utils/build-usage-event-envelopes.ts:13-37`
(fields include `creditsUsedMicro`, `userCreditsUsedMicro: usageEvent.userCreditsUsedMicro ?? 0`,
`periodStart`, `resourceType`, `operationType`, `quantity`, `unit`, `resourceId`, `resourceContext`).
`record` is a no-op when event logging is disabled (`usage-recorder.service.ts:66-68`).
`recordStepsUsage` clamps the recorded user share: `userCreditsUsedMicro: Math.min(userCreditsUsedMicro, creditsUsedMicro)` (`ai-billing.service.ts:250-253`).

### Key formats

Physical Redis key = `{keyPrefix?}:{namespace}:{counterKey}` (`engine/core-modules/cache-storage/utils/get-cache-storage-key.util.ts:16-21`), namespace `EngineUsageLimit = 'engine:usage-limit'` (`engine/core-modules/cache-storage/types/cache-storage-namespace.enum.ts:16`). In `NODE_ENV=test` an extra `integration-tests:` prefix is prepended (`get-cache-storage-key.util.ts:19-21`).

Workspace-allowance key — `engine/core-modules/usage-limit/utils/build-workspace-allowance-counter-key.util.ts:1-8` (verbatim):

```ts
export const buildWorkspaceAllowanceCounterKey = ({
  workspaceId,
  periodStart,
}: {
  workspaceId: string;
  periodStart: Date;
}): string =>
  `{${workspaceId}}:quota-consumed:allowance:${periodStart.getTime()}`;
```

Limit / user-allowance key — `engine/core-modules/usage-limit/utils/build-quota-counter-key.util.ts:22-23` (verbatim template; `const ABSENT = '-'` at `:5`):

```ts
  `{${workspaceId}}:quota-consumed:${counter.resourceType}:${[...counter.operationTypes].sort().join('+')}:${counter.spenderType}:${isNonEmptyString(counter.spenderId) ? counter.spenderId : ABSENT}:${counter.unit}:${counter.periodUnit}:${counter.periodStart.getTime()}`;
```

`{workspaceId}` is a Redis-cluster hash tag, so all of a workspace's counters land on one slot.
For the AI user-credit default the counter key is:

`{<ws>}:quota-consumed:AI:AI_CHAT_TOKEN+WEB_SEARCH:userWorkspace:-:USER_CREDIT:week:<mondayUtcMs>`

(the `{ws}` prefix is followed by `engine:usage-limit:` in the physical key).
`spenderId` `''` normalizes to `null` → `-` in the key (`utils/normalize-spender-id.util.ts:5-6`;
counter construction: limit path `utils/build-limit-quota-counter.util.ts:26`, default path
`utils/build-quota-default-counter.util.ts:33`).

For a single-operation limit row the operation segment is that one string; the segment comes from
`operationTypes: [limit.operationType]` (`build-limit-quota-counter.util.ts:27`).

### TTLs

Only the warm path sets a TTL, in Lua: `SET key warmValue NX PX ttl`, with `ttl = counters[index].periodEnd.getTime() - warmedAt` (`usage-limit-quota.service.ts:953-957`). The script never creates a key via `INCRBY` (`EXISTS` guard, script lines 51-57), so a counter key cannot exist without a TTL except when it was warmed. A `warm.ttl <= 0` is rejected before the call: `Number.isSafeInteger(warm.ttl) && warm.ttl > 0` else `throw` (`utils/build-consume-script-arguments.util.ts:23-35`). Counters whose `periodEnd` already passed are filtered out of the debit set entirely (`usage-limit-quota.service.ts:475-482`) and are also dropped when detecting cold keys (`:924-928`).

### Lua script (verbatim, full)

`engine/core-modules/usage-limit/constants/warm-and-consume-counters-script.constant.ts:3-69`:

```ts
export const WARM_AND_CONSUME_COUNTERS_SCRIPT: CacheScript = {
  name: 'usage-limit:warm-and-consume-counters',
  source: `
local amounts = cjson.decode(ARGV[1])
local warmValues = cjson.decode(ARGV[2])
local warmTtls = cjson.decode(ARGV[3])
local splits = cjson.decode(ARGV[4] or '[]')
local userLimits = cjson.decode(ARGV[5] or '[]')
local isUserCreditsFallbackEnabled = ARGV[6] == 'true'
local result = {}
local isSplitCold = false
local userShare = false

for i = 1, #KEYS do
  if warmValues[i] then
    redis.call('SET', KEYS[i], warmValues[i], 'NX', 'PX', warmTtls[i])
  end

  if splits[i] then
    local consumed = redis.call('GET', KEYS[i])

    if not consumed then
      isSplitCold = true
    elseif splits[i] == 'userCredits' then
      local share = amounts[i]

      if isUserCreditsFallbackEnabled then
        share = math.max(0, math.min(share, userLimits[i] - tonumber(consumed)))
      end

      userShare = math.min(userShare or share, share)
    end
  end
end

if isSplitCold then
  userShare = false
end

for i = 1, #KEYS do
  local amount = amounts[i]

  if splits[i] == 'userCredits' then
    amount = userShare
  elseif splits[i] == 'workspaceCredits' then
    amount = math.max(0, amounts[i] - (userShare or 0))
  end

  if not (splits[i] and isSplitCold) and redis.call('EXISTS', KEYS[i]) == 1 then
    result[i] = redis.call('INCRBY', KEYS[i], amount)

    if result[i] < 0 then
      redis.call('SET', KEYS[i], 0, 'KEEPTTL')
      result[i] = 0
    end
  else
    result[i] = false
  end
end

if userShare then
  result[#KEYS + 1] = userShare
end

return result
`,
};
```

Argument packing — `utils/build-consume-script-arguments.util.ts:47-58` (six JSON arrays/strings, in this order): amounts, warm values (`false` when no warm), warm TTLs (`false` when no warm), `split?.kind` (`false` when unsplit), per-index `split.limitValue` for `userCredits` else `false`, and `String(isUserCreditsFallbackEnabled)`. `isUserCreditsFallbackEnabled = userCreditsFallback === UserCreditsFallback.WORKSPACE_CREDITS` (`usage-limit-quota.service.ts:1040-1042`).

Return → JS mapping — `usage-limit-quota.service.ts:1046-1053`: every element is coerced
`typeof result === 'number' ? result : null`; `consumedValues = values.slice(0, counters.length)`
(the post-increment period total per key) and `userShare = values[counters.length] ?? null` (the
extra trailing element, present only when `userShare` was truthy).

### Value → ExhaustedKind

1. `findExhaustedCounters` (`utils/find-exhausted-counters.util.ts:15-27`): a counter is exhausted when its consumed value is defined and `isLimitExhausted({consumed, cost: cost?.[counter.unit] ?? 0, limitValue})`. In the debit path no `cost` is passed, so `cost = 0` and the rule reduces to `consumed >= limitValue || consumed > limitValue` → effectively `consumed >= limitValue` (`utils/is-limit-exhausted.util.ts:1-9`, verbatim `consumed >= limitValue || consumed + cost > limitValue`). `consumed == null` (cold key, period ended, or script degraded) is never exhausted.
2. `findBlockingCounters` (`utils/find-blocking-counters.util.ts:13-52`) filters the exhausted set:
   - `userAllowance` exhaustion only blocks when `userCreditsFallback === STOP` (`:24`, `:36-39`);
   - `workspaceAllowance` and workspace-credit limits (`spenderType === 'workspace' && unit === 'CREDIT'`, `utils/is-workspace-credit-limit-counter.util.ts:4-7`) are suppressed while the user is still spending user credits, i.e. `isSpendingUserCredits` = at least one `userAllowance` counter exists, all of them have defined consumed values, and (fallback is STOP or no userAllowance is exhausted) (`:29-33`, `:41-44`);
   - everything else (a non-workspace-credit `limit`) always blocks (`:44`).
   Sorting: `PRIORITY_BY_KIND = { workspaceAllowance: 0, userAllowance: 1, limit: 2 }` (`:7-11`), ties among `userAllowance` broken by later `periodEnd` first (`:46-52`). First element is the blocker.
3. `exhaustedKind: blockingCounter?.kind ?? null` (`usage-limit-quota.service.ts:536`), then `toStepDebitResult` turns `'limit'` into `null` (§1). So `stopReason ∈ {'workspaceAllowance','userAllowance'}` iff a blocking counter of that kind exists.

### Debit amounts and splits

`buildQuotaDebits` (`utils/build-quota-debits.util.ts:33-74`):
- `workspaceAllowance` counter amount = sum over all events' `creditsUsedMicro` using scope
  `{operationTypes: [ALL], spenderType: 'workspace', spenderId: null, unit: CREDIT}` (`:15-20`, `:42-46`).
- other counters: events filtered by `counter.resourceType === ALL || event.resourceType === counter.resourceType`, and for `userAllowance` the scope unit is forced to `CREDIT` (`:47-59`).
- rows come from `fromRecordUsageInputToUsageConsumptionRow`, which sets `userCreditsUsedMicro: 0`, `workspaceCreditsUsedMicro = creditsUsedMicro`, `''` for absent spender ids (`engine/core-modules/usage/utils/from-record-usage-input-to-usage-consumption-row.util.ts:18-31`); `computeRowConsumed` picks `userCreditsUsedMicro` for `USER_CREDIT`, `workspaceCreditsUsedMicro` for a workspace-credit limit, `creditsUsedMicro` for `CREDIT`, else `quantity` only when `row.unit === scope.unit` (`engine/core-modules/usage-limit/utils/compute-row-consumed.util.ts:20-32`).
- a debit survives only if `amount > 0 && isValidCreditAmountMicro(amount)` (`build-quota-debits.util.ts:61-63`; `engine/core-modules/usage/utils/is-valid-credit-amount-micro.util.ts:8-9` → `Number.isSafeInteger && >= 0`).
- splits: `hasUserAllowanceDebit` gate — if no userAllowance debit exists every split is `null` (`:66-73`); otherwise `userAllowance` → `{kind:'userCredits', limitValue: counter.limitValue}`, `workspaceAllowance` or workspace-credit limit → `{kind:'workspaceCredits'}`, other limits → `null` (`:22-31`).
- result `userCreditsUsedMicro` = `userShare ?? warmedUserShare ?? 0` (`usage-limit-quota.service.ts:933`, `:968`).

### Cold/warm two-pass + failure modes

`consumeCounters` (`:898-1013`): first pass runs the script with `warm: null` for every counter; any
counter returning `null` while `periodEnd > now` is "cold" (`:924-928`); warm values are then fetched
(`fetchWarmValues`, `:1056-1090`: `workspaceAllowance` → `usageAnalyticsService.getCreditsUsedMicroForBillingPeriod`, others → `getConsumptionRowsForAllScopes` grouped by `buildPeriodGroupKey` = `resourceType:periodUnit:periodStartMs`, `utils/build-period-group-key.util.ts:4-7`, anchor `getPeriodAnchor(periodUnit)` → `'billing'` for `allowancePeriod` else `'calendar'`, `utils/get-period-anchor.util.ts:4-5`), then the script runs a second time for still-open counters only.
If the warm path throws, the split rows are "held back" and re-run with `unmeteredUserCreditsShare`
(`findUnmeteredUserCreditsShare` = `Math.min` of the user-credit amounts, else 0 —
`utils/find-unmetered-user-credits-share.util.ts:5-14`), `isDegraded: true` (`:987-1011`).
Any exception at the outer level is admitted open: `admitDebitOnFailure` returns
`{ exhaustedKind: null, userCreditsUsedMicro: findUnmeteredUserCreditsShare(debits) | 0, userAllowanceExhaustedUntil: null }`
(`:556-583`), except `WorkspaceCacheException` / `UsageLimitException` which rethrow
(`admitOnFailure`, `:658-663` — `debitCountersAdmittingOnFailure` itself catches everything reaching it).

---

## §4 Limit definitions relevant to AI chat / agent operations

Resource type: `UsageResourceType.AI = 'AI'` (`engine/core-modules/usage/enums/usage-resource-type.enum.ts:7`).
Units: `UsageUnit.CREDIT | USER_CREDIT | TOKEN | INVOCATION | ...` (`engine/core-modules/usage/enums/usage-unit.enum.ts:5-18`).

Definition block — `engine/core-modules/usage-limit/constants/usage-limit-definitions.constant.ts:71-116` (verbatim):

```ts
  [UsageResourceType.AI]: {
    quota: {
      allowedOperations: [
        {
          operationType: UsageOperationType.AI_CHAT_TOKEN,
          allowedUnits: [UsageUnit.CREDIT, UsageUnit.TOKEN],
        },
        {
          operationType: UsageOperationType.AI_WORKFLOW_TOKEN,
          allowedUnits: [UsageUnit.CREDIT, UsageUnit.TOKEN],
        },
        {
          operationType: UsageOperationType.WEB_SEARCH,
          allowedUnits: [UsageUnit.CREDIT, UsageUnit.INVOCATION],
        },
        {
          operationType: UsageOperationType.AI_WORKFLOW_WEB_SEARCH,
          allowedUnits: [UsageUnit.CREDIT, UsageUnit.INVOCATION],
        },
      ],
      allowedSpenderTypes: [
        'workspace',
        'userWorkspace',
        'apiKey',
        'application',
      ],
      defaults: [
        {
          resourceType: UsageResourceType.AI,
          operationTypes: [
            UsageOperationType.AI_CHAT_TOKEN,
            UsageOperationType.WEB_SEARCH,
          ],
          limitKind: 'quota',
          spenderType: 'userWorkspace',
          spenderId: '',
          isPerSpender: true,
          unit: UsageUnit.USER_CREDIT,
          periodUnit: 'week',
          periodCount: 1,
          limitValueConfigVariable: 'AI_USER_CREDITS_LIMIT',
          isOverridable: true,
        },
      ],
    },
  },
```

operationType strings (`engine/core-modules/usage/enums/usage-operation-type.enum.ts:5-25`): `ALL`,
`AI_CHAT_TOKEN`, `AI_WORKFLOW_TOKEN`, `WORKFLOW_EXECUTION`, `CODE_EXECUTION`, `WEB_SEARCH`,
`AI_WORKFLOW_WEB_SEARCH`, `CALL_RECORDING`, `EMAIL_SEND`, `MESSAGE_CAMPAIGN_SEND`, `APP_OPERATION`,
`API_REQUEST`, `WEBHOOK_CALL`, `STORAGE_FILE`, `RECORD_WRITE`, `SUBSCRIPTION`.
Chat turn uses `AI_CHAT_TOKEN` + `WEB_SEARCH` (`engine/metadata-modules/ai/ai-chat/services/chat-execution.service.ts:283-284`); agent/workflow runs use `AI_WORKFLOW_TOKEN` + `AI_WORKFLOW_WEB_SEARCH` (`engine/metadata-modules/ai/ai-agent-execution/services/agent-run-turn.service.ts:221-222`, also `ai-generate-text.controller.ts:96`).

Magnitude of the user allowance: `AI_USER_CREDITS_LIMIT` is an **optional** numeric config variable
in micro credits, with no default in code (`engine/core-modules/twenty-config/config-variables.ts:1128-1136`; description at `:1131`: "User credits each user can spend on AI chat and web search per period of the AI user credit limit default, before workspace credits (in microCredits). No user credits when unset. USAGE_LIMIT_DEFAULTS_BY_PLAN can set it per billing plan").
Resolution — `engine/core-modules/usage-limit/services/usage-limit-default-value.service.ts:24-54`:
instance value first (`twentyConfigService.get(variable) ?? null`), and only when some plan sets it
does it consult the workspace's subscription plan (`:41-42` →
`BillingCreditAllowanceService.getSubscriptionPlan`, `engine/core-modules/billing/services/billing-credit-allowance.service.ts:69-82`);
plan/Trial precedence in `utils/get-plan-limit-default-value.util.ts:21-35` (TRIAL wins over the plan, key `'TRIAL'` from `constants/trial-usage-limit-defaults-key.constant.ts:1`).
`USAGE_LIMIT_DEFAULTS_BY_PLAN` is an optional JSON config variable (`config-variables.ts:1138-1145`).

Workspace allowance magnitude is **not** a constant: it comes from the billing subscription
(`planAllowanceMicro` + credit grants), gated on `IS_BILLING_ENABLED`
(`billing-credit-allowance.service.ts:24-26`, `:43-67`; `computePlanAllowanceMicro`
`engine/core-modules/billing/utils/compute-plan-allowance-micro.util.ts:23-36`;
`computeCreditAllowanceMicro` sums active grants onto the plan allowance,
`engine/core-modules/usage-limit/utils/compute-credit-allowance-micro.util.ts:5-23`).
Counter construction: `usage-limit-quota.service.ts:817-847` — returns `null` when billing is off or
no allowance/subscription exists, `kind: 'workspaceAllowance'`, `unit: UsageUnit.CREDIT`.

Spender resolution order — `engine/core-modules/usage-limit/utils/build-spenders-from-usage-spenders.util.ts:7-29`:
`userWorkspaceId → 'userWorkspace'`, `apiKeyId → 'apiKey'`, `applicationId → 'application'`,
`agentId → 'agent'`, `workflowId → 'workflow'`, `logicFunctionId → 'logicFunction'` (only non-empty
strings, in that object-key order), then `{ spenderType: 'workspace', spenderId: '' }` is always
appended last. `UsageSpenders` fields (all `string | null | undefined`) —
`engine/core-modules/usage/types/usage-spenders.type.ts:3-10`:
`userWorkspaceId, apiKeyId, applicationId, agentId, workflowId, logicFunctionId`.
`RecordUsageInput = Omit<UsageEvent, 'periodStart' | 'creditsUsedMicro'> & { creditsUsedMicro?: number }`
(`engine/core-modules/usage/types/record-usage-input.type.ts:5-10`); `UsageEvent` fields at
`engine/core-modules/usage/types/usage-event.type.ts:8-20`
(`resourceType, operationType, creditsUsedMicro, userCreditsUsedMicro?, quantity, unit, periodStart?, resourceId?, resourceContext?, spenders?, metadata?`).

Counter ordering: `buildQuotaCounters` sorts **ascending** by
`SPENDER_TYPE_SPECIFICITY[spenderType] * 8 + (isDefined(spenderId) ? 0 : 4) + usageScopeSpecificity(counter)`
(`utils/build-quota-counters.util.ts:35-43`, `:123-125`) with
`apiKey 0, userWorkspace 1, agent 2, workflow 3, logicFunction 4, application 5, workspace 6`
(`constants/spender-type-specificity.constant.ts:3-11`) and usage scope specificity
`resourceType ALL → 3`, else `operationTypes includes ALL → 2`, else `length > 1 → 1`, else `0`
(`build-quota-counters.util.ts:21-33`). Limit counters precede default counters in the input array
(`:62-74`, `:78-121`), and counters whose period is missing are dropped (`:67-69`, `:100-102`).
`LIMIT_KINDS = ['speed','quota','stock']` (`constants/limit-kinds.constant.ts:1`); quota rules:
`allowedPeriodUnits = ANCHORED_PERIOD_UNITS`, `requiredPeriodCount: 1`,
`isZeroLimitValueAllowed: true`, `isBurstValueAllowed: false`
(`constants/limit-kind-rules.constant.ts:13-19`). `PERIOD_UNITS = ['second','day','week','month','allowancePeriod','lifetime']`,
`ANCHORED_PERIOD_UNITS = ['day','week','month','allowancePeriod']` (`constants/period-units.constant.ts:1-15`).
`SPENDER_TYPES = ['workspace','userWorkspace','apiKey','application','agent','workflow','logicFunction']` (`constants/spender-types.constant.ts:1-9`).

When no limit row exists:
- Limit counters: `findQuotaLimits` (`:850-870`) reads `usageLimits` from the workspace cache, filters to the resource type + quota kind, then `findEnforceableLimits` (`services/usage-limit-entitlement.service.ts:24-49`; entitlement outage → enforce everything, fails open). Empty → only defaults contribute.
- Defaults: **skipped entirely when `CLICKHOUSE_URL` is unset** (`usage-limit-quota.service.ts:746-760`, verbatim guard `if (!this.twentyConfigService.get('CLICKHOUSE_URL')) { return []; }`), and a default whose resolved `limitValue` is `null`/`undefined` is dropped (`utils/apply-per-spender-default-overrides.util.ts:37-46`, `utils/build-quota-counters.util.ts:78-96`), as is a `USER_CREDIT` default with `limitValue === 0` (`build-quota-counters.util.ts:86-89`).
- `quotaLimits.length === 0 && quotaLimitDefaults.length === 0` → `buildQuotaCountersForScope` returns `[]` (`usage-limit-quota.service.ts:699-702`); with no counters at all the script short-circuits to `{consumedValues: [], userShare: null}` (`:1030-1032`) → `exhaustedKind: null`, `userCreditsUsedMicro: 0`.
- A stored limit row that matches an overridable default's scope **replaces** it and is removed from the limit-counter list (`apply-per-spender-default-overrides.util.ts:18-50`, suppression match in `utils/does-usage-limit-row-suppress-default.util.ts:17-27`, re-checked in `build-quota-counters.util.ts:90-95`).

Admission (pre-run) is a separate call: `assertAiExecutionAllowed` →
`usageQuotaAdmissionService.assertUsageAllowed({ resourceType: AI, operationType, spenders })`
(`ai-billing.service.ts:42-57`).

---

## §5 Renewal / `userAllowanceExhaustedUntil` rule

Computed in `usage-limit-quota.service.ts:537-546` (verbatim):

```ts
        userAllowanceExhaustedUntil: exhaustedCounters.reduce<Date | null>(
          (latestPeriodEnd, counter) =>
            counter.kind === 'userAllowance' &&
            (!isDefined(latestPeriodEnd) || counter.periodEnd > latestPeriodEnd)
              ? counter.periodEnd
              : latestPeriodEnd,
          null,
        ),
```

Only `kind === 'userAllowance'` counters in `exhaustedCounters` (i.e. post-increment
`consumed >= limitValue`, §3 step 1) contribute, and the **latest** `periodEnd` wins. It is set
independently of `exhaustedKind`/`stopReason` — under the default `WORKSPACE_CREDITS` fallback the
user can be past their allowance while `stopReason` stays `null`, and the caller uses that pair:
`notifyUserCreditsCrossing` fires when `userAllowanceExhaustedUntil` is defined **and**
`userCreditsUsedMicro > 0`, reporting `renewsAt` and
`isFallingBackToWorkspaceCredits: debit.stopReason === null`
(`agent-step-loop.service.ts:195-205`). Failure/degraded paths return
`userAllowanceExhaustedUntil: null` (`:581`).

The period anchor for `userAllowance` counters comes from the AI default's
`periodUnit: 'week'` (`usage-limit-definitions.constant.ts:109`) resolved by
`UsagePeriodService.findCurrentPeriodsByUnit` → `findCurrentPeriod`
(`engine/core-modules/usage-limit/services/usage-period.service.ts:47-70`, `:31-45`): non-`allowancePeriod`
units are calendar periods from `new Date()` at debit time (`:72-88`), `allowancePeriod` is the
subscription period (`billing-credit-allowance.service.ts:28-41` → `currentPeriodStart` / `currentPeriodEnd`).

Calendar week rule — `engine/core-modules/usage-limit/utils/get-calendar-week-period.util.ts:5-23`
(verbatim core): `const daysSinceMonday = (now.getUTCDay() + 6) % 7;` with
`periodStart = Date.UTC(y, m, day - daysSinceMonday)` and
`periodEnd = Date.UTC(y, m, day - daysSinceMonday + 7)`, i.e. Monday 00:00 UTC boundaries and the
renewal instant is the next Monday 00:00 UTC. Day/month analogues:
`get-calendar-day-period.util.ts`, `get-calendar-month-period.util.ts:5-8` (month start/end UTC).
`periodStart` (ms epoch) is the last key segment; `periodEnd` is only the warm TTL and the renewal
date, never part of the key (`build-quota-counter-key.util.ts:23`).

---

## §6 Port surprises (non-obvious, evidence-backed)

1. **`'limit'` exhaustion never stops the loop.** `toStepDebitResult` collapses `exhaustedKind === 'limit'` to `stopReason: null` (`ai-billing.service.ts:272`), so a per-agent/per-API-key quota row is metered but non-blocking, while `PRIORITY_BY_KIND` still ranks it last (`find-blocking-counters.util.ts:7-11`). A Rust port that returns the raw kind would stop runs upstream does not stop.
2. **Whether the user's own credits block depends on the fallback enum.** `workspaceAllowance` and workspace-credit limits are *suppressed* as blockers whenever the user is still spending user credits, and a `userAllowance` exhaustion blocks only in `STOP` mode (`find-blocking-counters.util.ts:24-44`, `UserCreditsFallback` at `engine/core-modules/billing/enums/billing-user-credits-fallback.enum.ts:5-8`; value from the subscription with default `WORKSPACE_CREDITS`, `billing-credit-allowance.service.ts:84-92`). `isSpendingUserCredits` requires **every** userAllowance counter to have a defined consumed value (`:31`) — one cold key flips the workspace back into being the blocker.
3. **The Lua `userShare` trailing element is only appended when truthy, and cold split keys are skipped entirely.** `if userShare then result[#KEYS+1] = userShare end` (script `:63-65`) means a legitimate zero share yields `userCreditsUsedMicro = 0`, and `isSplitCold` (`:24-26`, `:38-40`) makes *all* split counters return `false` in pass one — they are debited only in the warm re-run (`usage-limit-quota.service.ts:939-971`). Skipping the two-pass structure loses the debit for split counters, and `userShare = math.min(userShare or share, share)` (`:33`) means the **minimum** across user-credit splits wins, with workspace entries taking `amounts[i] - userShare` (`:47-48`). Also Lua-`0` is truthy, so a warm value of `0` *is* written by `SET ... NX` (`:17-19`) while JSON `false` is not — a Rust port using `Option::unwrap_or_default()`-style falsiness diverges.
4. **Zero-credit rounding silently cancels the whole debit.** `Math.round(cost·1e6)` (`convert-dollars-to-credits-micro.util.ts:3-4`) of a sub-0.5-microcredit step yields `0`, and `buildQuotaDebits` drops non-positive amounts (`:61-63`), so no userAllowance debit → `hasUserAllowanceDebit` false → every `split` becomes `null` (`:66-73`) → the workspace allowance is charged the full amount with no user share, and `userCreditsUsedMicro` is 0. `adjustedOutputTokens = max(0, out - reasoning)` with reasoning re-billed at the output rate (`compute-cost-breakdown.util.ts:47,68-70`) means reasoning tokens are never double-counted but never cheaper either, and the long-context switch is `>` strictly (`:53`) and swaps the *whole* rate set — so a `longContextCost` missing `cachedInputCostPerMillionTokens` falls back to the long-context input rate, not the base rate (`:59-61`; e.g. `openai/gpt-5.5-pro` :350-353, `anthropic/claude-haiku-5-5` :1534-1537).
5. **The AI user-credit default needs ClickHouse, and its unit changes the column read.** Defaults vanish when `CLICKHOUSE_URL` is unset (`usage-limit-quota.service.ts:753-755`) and when `AI_USER_CREDITS_LIMIT` is unset (`config-variables.ts:1136` — optional, no default), so a self-hosted reference run produces `userAllowance`-free results. When a `USER_CREDIT` counter does exist, the amount debited is `creditsUsedMicro` (scope unit forced to `CREDIT` in `build-quota-debits.util.ts:56-58`) while the *key* carries `USER_CREDIT` (`build-quota-default-counter.util.ts:21-27`) — and `userAllowance`/`workspaceAllowance` keys are only metered, never read, by the recorded row, because `fromRecordUsageInputToUsageConsumptionRow` hard-codes `userCreditsUsedMicro: 0` (`from-record-usage-input-to-usage-consumption-row.util.ts:28`) while the persisted `userCreditsUsedMicro` comes from the separate `recordStepsUsage` clamp (`ai-billing.service.ts:250-253`). `debitAheadOfRecord` writes no row at all; the row is ClickHouse `usageEvent`, not Postgres (`build-usage-event-envelopes.ts:14`).
