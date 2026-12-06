import { isDefined as e } from "./validation/isDefined.mjs";
import { evalFromContext as t } from "./evalFromContext.mjs";
import { isObject as n, isString as r } from "@sniptt/guards";
//#region src/utils/variable-resolver.ts
var i = RegExp("\\{\\{([^{}]+)\\}\\}", "g"), a = (t) => r(t) && e(t.match(i)), o = (t, i) => e(t) ? r(t) ? u(t, i) : Array.isArray(t) ? s(t, i) : n(t) ? c(t, i) : t : t, s = (e, t) => {
	let n = e;
	for (let r = 0; r < e.length; ++r) n[r] = o(e[r], t);
	return n;
}, c = (e, t) => Object.entries(e).reduce((e, [n, i]) => {
	let a = o(n, t);
	return e[r(a) ? a : String(a)] = o(i, t), e;
}, {}), l = (e, r) => e.replace(i, (e, i) => {
	let a = t(e, r);
	return n(a) ? JSON.stringify(a) : String(a);
}), u = (e, n) => {
	let r = e.match(i);
	return !r || r.length === 0 ? e : r.length === 1 && r[0] === e ? t(e, n) : l(e, n);
};
//#endregion
export { a as isVariableReference, o as resolveInput, l as resolveStringTemplate };
