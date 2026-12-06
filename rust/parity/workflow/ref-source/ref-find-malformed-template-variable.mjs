import { replaceTemplateVariables as e } from "./replace-template-variables.mjs";
//#region src/utils/template-variable/find-malformed-template-variable.ts
var t = (t) => {
	let n = e(t, () => ""), r = n.indexOf("{{");
	if (r === -1) return;
	let i = n.indexOf("}}", r);
	return n.slice(r, i === -1 ? void 0 : i + 2);
};
//#endregion
export { t as findMalformedTemplateVariable };
