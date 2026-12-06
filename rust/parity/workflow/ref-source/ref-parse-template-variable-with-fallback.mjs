import { isDefined as e } from "../validation/isDefined.mjs";
import { isNonEmptyArray as t } from "../array/isNonEmptyArray.mjs";
//#region src/utils/template-variable/parse-template-variable-with-fallback.ts
var n = /^{{([^{}]+)}}$/, r = /^[a-zA-Z]\w*(?:\.[a-zA-Z]\w*)*$/, i = /^default\s*:\s*"((?:[^"\\]|\\["\\])*)"$/, a = (a) => {
	let [, o] = a.match(n) ?? [];
	if (!e(o)) return;
	let [s = "", ...c] = o.split("|"), l = s.trim();
	if (!r.test(l)) return;
	if (!t(c)) return { name: l };
	let [, u] = c.join("|").trim().match(i) ?? [];
	if (e(u)) return {
		name: l,
		fallback: u.replace(/\\(["\\])/g, "$1")
	};
};
//#endregion
export { a as parseTemplateVariableWithFallback };
