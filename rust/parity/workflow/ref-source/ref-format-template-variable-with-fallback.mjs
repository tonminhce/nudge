import { isNonEmptyString as e } from "@sniptt/guards";
//#region src/utils/template-variable/format-template-variable-with-fallback.ts
var t = ({ name: t, fallback: n }) => e(n) ? `{{${t} | default: "${n.replace(/["\\]/g, "\\$&")}"}}` : `{{${t}}}`;
//#endregion
export { t as formatTemplateVariableWithFallback };
