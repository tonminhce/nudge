import { readFileSync, writeFileSync } from "node:fs";

import { resolveInput, resolveStringTemplate, isVariableReference } from "./variable-resolver.mjs";

const [, , matrixPath, outPath] = process.argv;

const matrix = JSON.parse(readFileSync(matrixPath, "utf8"));

const probe = (run) => {
  try {
    const value = run();
    if (value === undefined) {
      return { threw: null, state: "undefined", json: null };
    }
    const serialized = JSON.stringify(value);
    return {
      threw: null,
      state: value === null ? "null" : "value",
      json: serialized === undefined ? null : serialized,
      type: Array.isArray(value) ? "array" : typeof value,
    };
  } catch (error) {
    return {
      threw: `${error?.name ?? "Error"}: ${error?.message ?? String(error)}`,
      state: "threw",
      json: null,
    };
  }
};

const cases = matrix.cases.map(({ id, context, input }) => {
  const ctx = matrix.contexts[context];
  return {
    id,
    context,
    input,
    whole: probe(() => resolveInput(input, ctx)),
    template: probe(() => resolveStringTemplate(input, ctx)),
    isReference: probe(() => isVariableReference(input)),
  };
});

const trees = matrix.inputTrees.map(({ id, context, input }) => {
  const ctx = matrix.contexts[context];
  return { id, context, input, whole: probe(() => resolveInput(input, ctx)) };
});

const report = {
  capturedVia:
    "node execution of the deployed twenty-shared resolver modules read out of the twenty-ref container (the reference is never written to)",
  modules: {
    "variable-resolver.mjs": "packages/twenty-shared/dist/utils/variable-resolver.mjs",
    "evalFromContext.mjs": "packages/twenty-shared/dist/utils/evalFromContext.mjs",
    "validation/isDefined.mjs": "packages/twenty-shared/dist/utils/validation/isDefined.mjs",
    guards: "@sniptt/guards shipped build, copied verbatim rather than reimplemented",
  },
  stateLegend: {
    undefined: "the resolver returned JavaScript undefined",
    null: "the resolver returned null",
    value: "the resolver returned a defined non-null value; json holds the serialization",
    threw: "the resolver threw; threw holds the message",
  },
  matrix: matrixPath,
  cases,
  trees,
};

writeFileSync(outPath, `${JSON.stringify(report, null, 2)}\n`);
console.log(outPath);
console.log(`cases=${cases.length} trees=${trees.length}`);
