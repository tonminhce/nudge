import { isDefined as e } from "../validation/isDefined.mjs";
import { parseTemplateVariableWithFallback as t } from "./parse-template-variable-with-fallback.mjs";
import { TEMPLATE_VARIABLE_PATTERN as n } from "./template-variable-pattern.mjs";
//#region src/utils/template-variable/replace-template-variables.ts
var r = (r, i) => r.replace(n, (n) => {
	let r = t(n);
	return e(r) ? i(r) : n;
});
//#endregion
export { r as replaceTemplateVariables };
