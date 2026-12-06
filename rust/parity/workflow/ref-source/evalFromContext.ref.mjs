import { isDefined as e } from "./validation/isDefined.mjs";
import { isNonEmptyString as t } from "@sniptt/guards";
//#region src/utils/evalFromContext.ts
var n = /^\{\{([^{}]*)\}\}$/, r = /^-?\d+(\.\d+)?$/, i = [
	".",
	"this",
	"@root"
], a = [
	"./",
	"this.",
	"@root."
], o = [
	"true",
	"false",
	"null",
	"undefined"
], s = (e) => {
	let t = "";
	for (let n = 0; n < e.length; ++n) {
		let r = e.charAt(n);
		if (r === "[") {
			let r = e.indexOf("]", n + 1);
			if (r === -1) return;
			t += e.slice(n, r + 1), n = r;
			continue;
		}
		if (/\s/.test(r)) break;
		t += r;
	}
	return t;
}, c = (e) => {
	let t = [], n = "", r = !1, i = !1;
	for (let a = 0; a < e.length; ++a) {
		let o = e[a];
		if (o === "[") {
			if (r) return;
			let n = e.indexOf("]", a + 1);
			if (n === -1) return;
			t.push({
				value: e.slice(a + 1, n),
				isLiteralSegment: !0
			}), a = n, i = !0;
			continue;
		}
		if (o === ".") {
			if (r) {
				t.push({
					value: n,
					isLiteralSegment: !1
				}), n = "", r = !1;
				continue;
			}
			if (i) {
				i = !1;
				continue;
			}
			return t.length === 0 ? void 0 : t;
		}
		if (i) return;
		n += o, r = !0;
	}
	return r && t.push({
		value: n,
		isLiteralSegment: !1
	}), t;
}, l = (e, t) => {
	if (Object.prototype.hasOwnProperty.call(e, t)) return e[t];
}, u = (e) => {
	try {
		let t = JSON.stringify(e);
		return t === void 0 ? void 0 : JSON.parse(t);
	} catch {
		return;
	}
}, d = (d, f) => {
	let p = d.match(n);
	if (p === null) return;
	let m = p[1]?.trim();
	if (!t(m)) return;
	let h = s(m);
	if (!t(h)) return;
	if (i.includes(h)) return u(f);
	let g = a.find((e) => h.startsWith(e)), _ = g === void 0 ? h : h.slice(g.length);
	if (g !== void 0 && _.startsWith(".")) return u(f);
	if (g === void 0) {
		if (h.startsWith("@")) return;
		if (h === "true") return !0;
		if (h === "false") return !1;
		if (h === "null") return null;
		if (h === "undefined") return;
		if (r.test(h)) return Number(h);
		if (h.startsWith("\"") && h.endsWith("\"") && h.length > 1 || h.startsWith("'") && h.endsWith("'") && h.length > 1) return h.slice(1, -1);
	}
	if (h.includes("../")) return;
	let v = c(_);
	if (v === void 0) return;
	let y = v[0], b = v[v.length - 1];
	if (!e(y) || !e(b)) return u(f);
	if (!b.isLiteralSegment && (r.test(b.value) || o.includes(b.value))) return;
	if (g !== "@root." && y.isLiteralSegment && y.value === "") return u(f);
	let x = g === "@root.", S = f;
	for (let t of v) {
		if (x ? !S : !e(S)) return u(S);
		S = l(S, t.value);
	}
	return u(S);
};
//#endregion
export { d as evalFromContext };
