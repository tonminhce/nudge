// Third instrument for CC-4/5/6/7/9. It exists because the first two rounds could not answer three
// questions: (1) the reference's command-menu panel has no data-testid="command-menu", so a panel-scoped
// census returned {} on the reference half and CC-4's remaining role/aria deltas were unattributed;
// (2) the reference's record side panel uses hashed styled-component classes, so "fresh panels" was [] and
// CC-5's `role=dialog` / `aria-label="Record details"` claim was never checked against the reference's own
// node; (3) a row click was measured by the row's rect centre only, so "the port opens from the row and the
// reference does not" could equally be a column-layout artifact. Here the panel root is found by walking up
// from the input to the outermost visible ancestor below a node-count cap (framework-agnostic), the mounted
// record surface is found by diffing body's child inventory across the click, and every click records
// document.elementFromPoint at the exact coordinates it used.
//
//   node probe-semantics.mjs --token /tmp/fui-cc49-port-token.json --origin http://127.0.0.1:3093 \
//        --port 9581 --theme dark --out sem-port.json
//   node probe-semantics.mjs --creds /tmp/nudge-ref-creds.json --port 9582 --out sem-reference.json
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const credsPath = args.creds;
const origin = args.origin ?? (credsPath ? JSON.parse(readFileSync(credsPath, 'utf8')).origin : null);
const out = args.out;
if (!origin || !out) throw new Error('--origin (or --creds with an origin) and --out are required');
if (!args.token && !credsPath) throw new Error('--token or --creds is required');
mkdirSync(dirname(out), { recursive: true });

const PRELUDE = `  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const box = (node) => { const r = node.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }; };
  const shown = (node) => { const r = node.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const desc = (node) => {
    const cls = norm(node.getAttribute('class')).split(' ').filter(Boolean).slice(0, 2).join('.');
    return node.tagName.toLowerCase() + (cls ? '.' + cls : '') + (node.getAttribute('role') ? '[role=' + node.getAttribute('role') + ']' : '')
      + (node.getAttribute('aria-label') ? '[aria-label=' + norm(node.getAttribute('aria-label')).slice(0, 24) + ']' : '');
  };
  const ariaSet = (node) => [...node.attributes].filter((a) => /^(aria-|role$|data-focus)/.test(a.name))
    .map((a) => a.name + '=' + String(a.value).slice(0, 28)).sort().join(' ');
  const attrSet = (node) => [...node.attributes].map((a) => a.name).sort().join(' ');`;

// The command-menu panel, found from the input rather than from a port class name. One ancestor is not a
// safe definition of "the panel": on the reference the outermost-visible-ancestor-under-a-cap rule climbed to
// an app-level wrapper (232 divs, 17 separators, one aside), so this dumps three candidate roots and the
// per-level geometry instead, and the choice is made from the artifact rather than in the script.
const MENU = `(() => {${PRELUDE}
  const input = document.querySelector('input[data-testid="side-panel-focus"]')
    || document.querySelector('input[placeholder="Type anything..."]');
  if (!input) return JSON.stringify({ found: false, path: location.pathname });
  const istyle = getComputedStyle(input);
  const summarize = (node) => {
    if (!node) return null;
    const counts = {};
    const aria = [];
    [...node.querySelectorAll('*')].forEach((child) => {
      const key = child.tagName.toLowerCase() + (child.getAttribute('role') ? '[role=' + child.getAttribute('role') + ']' : '');
      counts[key] = (counts[key] || 0) + 1;
      if (ariaSet(child)) aria.push({ d: desc(child), a: ariaSet(child), t: norm(child.textContent).slice(0, 22), vis: shown(child) });
    });
    return { root: desc(node), attrs: attrSet(node), aria: ariaSet(node), n: node.querySelectorAll('*').length,
            rect: box(node), roleCounts: counts, ariaNodes: aria.slice(0, 90) };
  };
  const levels = [];
  let farFixed = null;
  let portal = null;
  let cur = input;
  for (let d = 0; d < 14 && cur && cur !== document.body; d += 1) {
    const cs = getComputedStyle(cur);
    const n = cur.querySelectorAll('*').length;
    if (cur.parentElement === document.body) portal = cur;
    if (d > 0 && (cs.position === 'fixed' || cs.position === 'absolute') && n < 500) farFixed = cur;
    if (d > 0) levels.push({ depth: d, d: desc(cur), pos: cs.position, n: n, rect: box(cur),
                             ariaChildren: [...cur.querySelectorAll('*')].filter((c) => ariaSet(c)).length });
    cur = cur.parentElement;
  }
  return JSON.stringify({
    found: true,
    path: location.pathname + location.search,
    levels: levels.slice(0, 10),
    roots: {
      parent: summarize(input.parentElement),
      farFixed: summarize(farFixed),
      portal: summarize(portal),
      aside: summarize((() => { let a = input; for (let d = 0; d < 12 && a && a !== document.body; d += 1) { a = a.parentElement; if (a && a.tagName === 'ASIDE') return a; } return null; })()),
    },
    input: { d: desc(input), attrs: attrSet(input), aria: ariaSet(input), caret: istyle.caretColor, color: istyle.color,
             value: input.value, parentId: input.parentElement ? desc(input.parentElement) : null },
  });
})()`;

// Whole-body element inventory keyed by node description; diffing two snapshots finds whatever the click
// mounted even when every class name is hashed.
const BODY = `(() => {${PRELUDE}
  const top = [...document.body.children].map((node) => desc(node) + '|' + node.querySelectorAll('*').length);
  const inputs = [...document.querySelectorAll('input, textarea, [contenteditable="true"]')].map((node) => {
    const st = getComputedStyle(node);
    return { d: desc(node), attrs: attrSet(node), caret: st.caretColor, color: st.color,
             type: node.getAttribute('type'), size: box(node).w + 'x' + box(node).h };
  });
  const layers = [];
  [...document.querySelectorAll('body *')].forEach((node) => {
    const cs = getComputedStyle(node);
    if (cs.position !== 'fixed' && cs.position !== 'absolute') return;
    const r = node.getBoundingClientRect();
    if (r.height < 200 || r.width < 220) return;
    layers.push({ d: desc(node), pos: cs.position, attrs: attrSet(node), aria: ariaSet(node),
                  n: node.querySelectorAll('*').length, z: cs.zIndex, rect: box(node),
                  head: norm(node.textContent).slice(0, 44) });
  });
  layers.sort((a, b) => b.n - a.n);
  const labels = [...document.querySelectorAll('label')].map((node) => norm(node.textContent).slice(0, 30)).filter(Boolean);
  return JSON.stringify({
    path: location.pathname + location.search,
    href: location.href,
    elCount: document.querySelectorAll('*').length,
    top: top,
    dialogs: document.querySelectorAll('[role="dialog"]').length,
    recordAria: [...document.querySelectorAll('[aria-label]')].map((n) => norm(n.getAttribute('aria-label')))
      .filter((v) => /record|panel|detail/i.test(v)).slice(0, 10),
    headings: [...document.querySelectorAll('h1,h2,h3,h4')].map((n) => n.tagName + '.' + norm(n.getAttribute('class')).split(' ')[0] + ' ' + norm(n.textContent).slice(0, 30)),
    layers: layers.slice(0, 18),
    inputs: inputs.slice(0, 40),
    labels: labels.slice(0, 30),
    documentTitle: document.title,
  });
})()`;

// Click the nth match of a selector at its geometric centre, and prove what was actually under the point.
const CLICK = `((selector, index) => {${PRELUDE}
  const nodes = [...document.querySelectorAll(selector)];
  const node = nodes[index === null || index === undefined ? 0 : index];
  if (!node) return JSON.stringify({ found: false, selector: selector, matches: nodes.length });
  const r = node.getBoundingClientRect();
  const x = r.x + r.width / 2;
  const y = r.y + r.height / 2;
  const hit = document.elementFromPoint(x, y);
  const hitChain = [];
  let cur = hit;
  for (let d = 0; d < 5 && cur; d += 1) { hitChain.push(desc(cur)); cur = cur.parentElement; }
  return JSON.stringify({
    found: true, selector: selector, matches: nodes.length, index: index,
    self: desc(node), selfAttrs: attrSet(node), selfAria: ariaSet(node),
    point: { x: Math.round(x), y: Math.round(y) },
    hitSelf: hit ? desc(hit) : null, hitChain: hitChain,
    hitIsSameNode: hit === node,
    urlBefore: location.href,
  });
})`;


// Every pointer-carrying node in the toolbar band, un-cut: CC-6 can only be judged from what the reference
// itself offers, not from the absence of a port class name.
const TOOLBAR = `(() => {${PRELUDE}
  const rows = [];
  [...document.querySelectorAll('body *')].forEach((node) => {
    if (!shown(node)) return;
    const b = box(node);
    if (b.y < 40 || b.y > 130) return;
    const tag = node.tagName.toLowerCase();
    const role = node.getAttribute('role');
    const cursor = getComputedStyle(node).cursor;
    if (!(tag === 'button' || tag === 'a' || role === 'button' || role === 'menuitem' || cursor === 'pointer')) return;
    const text = norm(node.textContent) || norm(node.getAttribute('aria-label')) || norm(node.getAttribute('title'));
    if (text.length > 34) return;
    rows.push({ tag: tag, role: role, text: text, cls: norm(node.getAttribute('class')).split(' ').slice(0, 2).join('.'),
                cursor: cursor, x: b.x, y: b.y, aria: ariaSet(node), testid: node.getAttribute('data-testid') });
  });
  rows.sort((a, b) => a.y - b.y || a.x - b.x);
  return JSON.stringify({ path: location.pathname + location.search, rows: rows });
})()`;

// CC-9 residual: is the port's extra "Communication" heading a thing the reference renders as a non-heading?
const NAMED = `((word) => {${PRELUDE}
  const hits = [];
  [...document.querySelectorAll('body *')].forEach((node) => {
    if (node.children.length > 1) return;
    const text = norm(node.textContent);
    if (text !== word) return;
    const b = box(node);
    hits.push({ tag: node.tagName.toLowerCase(), cls: norm(node.getAttribute('class')).split(' ').slice(0, 2).join('.'),
                role: node.getAttribute('role'), vis: shown(node), x: b.x, y: b.y,
                parent: node.parentElement ? desc(node.parentElement) : null });
  });
  return JSON.stringify({ word: word, path: location.pathname + location.search, count: hits.length, hits: hits.slice(0, 14) });
})`;

for (const [label, expr] of [['MENU', MENU], ['BODY', BODY], ['CLICK', CLICK], ['TOOLBAR', TOOLBAR], ['NAMED', NAMED]]) {
  try {
    new Function(`return (${expr})`);
    console.log(`${label}_PARSE=ok`);
  } catch (error) {
    console.log(`${label}_PARSE=error ${error.message}`);
    process.exit(2);
  }
}

const { openSession } = await import(new URL('../../../tools/ui-parity-cdp.mjs', import.meta.url).href);
const session = await openSession({ port: Number(args.port ?? 9581), width: 1440, height: 900 });
const wait = (cond, ms = 25000) => session.wait(cond, ms);
const clickSubmit = () => session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]');
  const fallback = [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent || ''));
  const target = button || fallback;
  if (target) target.click();
  return Boolean(target);
})();`);

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    localStorage.setItem('nudge.theme', ${JSON.stringify(args.theme ?? 'dark')});
    return true;
  })();`);
} else {
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await clickSubmit();
  await wait("Boolean(document.querySelector('input[type=\"password\"]'))");
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await clickSubmit();
  await wait('!location.pathname.startsWith("/welcome")');
}

const result = { origin, capturedAt: new Date().toISOString(), theme: args.theme ?? 'dark', pages: {}, clicks: {}, menu: {} };

const freshPeople = async () => {
  await session.goto(`${origin}/objects/people`);
  await wait('Boolean(document.querySelector(".record-table-row, [data-testid^=\\"row-id-\\"]"))').catch(() => {});
  await session.settle(2000);
  return JSON.parse(await session.evaluate(BODY));
};

// ---- CC-6 / CC-5: toolbar band, then the three clicks, each from a fresh page load ----
try {
  await freshPeople();
  result.toolbar = JSON.parse(await session.evaluate(TOOLBAR));
  console.log(`toolbar rows=${result.toolbar.rows.length}`);
  result.toolbar.rows.forEach((row, i) => {
    console.log(`  tb[${i}] <${row.tag}> role=${row.role} text='${row.text}' cls='${row.cls}' cur=${row.cursor} x=${row.x} y=${row.y} aria='${row.aria}'`);
  });
} catch (error) {
  result.toolbar = { error: String(error && error.message ? error.message : error) };
}

const TARGETS = [
  ['.record-table-cell-display', 0, 'name-cell'],
  ['[data-testid^="row-id-"]', 0, 'row-centre'],
  ['[data-testid="editable-cell-display-mode"]', 2, 'third-cell'],
];
for (const [selector, index, label] of TARGETS) {
  const rec = {};
  try {
    const before = await freshPeople();
    rec.before = { elCount: before.elCount, top: before.top, dialogs: before.dialogs, path: before.path, layers: before.layers };
    rec.probe = JSON.parse(await session.evaluate(`(${CLICK})(${JSON.stringify(selector)}, ${index})`));
    if (rec.probe.found) {
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: rec.probe.point.x, y: rec.probe.point.y, button: 'left', buttons: 1, clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: rec.probe.point.x, y: rec.probe.point.y, button: 'left', buttons: 0, clickCount: 1 });
      await session.settle(3000);
      const after = JSON.parse(await session.evaluate(BODY));
      rec.after = { elCount: after.elCount, top: after.top, dialogs: after.dialogs, recordAria: after.recordAria, path: after.path };
      rec.urlAfter = after.href;
      const known = new Set(before.top);
      rec.newTop = after.top.filter((entry) => !known.has(entry));
      rec.countDelta = after.elCount - before.elCount;
    }
    console.log(`click ${label}: found=${rec.probe.found} hit='${rec.probe.hitSelf}' sameNode=${rec.probe.hitIsSameNode}`);
    console.log(`  urlAfter=${rec.urlAfter}`);
    console.log(`  countDelta=${rec.countDelta ?? '-'} dialogs=${rec.after ? rec.after.dialogs : '-'} newTop=${JSON.stringify(rec.newTop || [])}`);
    console.log(`  recordAria=${JSON.stringify(rec.after ? rec.after.recordAria : [])}`);
    (rec.after && rec.after.layers ? rec.after.layers : []).slice(0, 8).forEach((layer, i) => {
      console.log(`    layer[${i}] <${layer.d}> ${layer.pos} z=${layer.z} n=${layer.n} rect=${JSON.stringify(layer.rect)} attrs='${layer.attrs}' aria='${layer.aria}' head='${layer.head}'`);
    });
    (before.layers || []).slice(0, 6).forEach((layer, i) => {
      console.log(`      b-layer[${i}] <${layer.d}> ${layer.pos} n=${layer.n} attrs='${layer.attrs}'`);
    });
  } catch (error) {
    rec.error = String(error && error.message ? error.message : error);
    console.log(`click ${label}: ERROR ${rec.error}`);
  }
  result.clicks[label] = rec;
}

// ---- CC-4 / CC-7: the command menu itself ----
try {
  await freshPeople();
  const meta = (type) => session.cdp('Input.dispatchKeyEvent', {
    type, key: 'Meta', code: 'MetaLeft', windowsVirtualKeyCode: 91, nativeVirtualKeyCode: 91, modifiers: 4,
  });
  const k = (type) => session.cdp('Input.dispatchKeyEvent', {
    type, key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 4,
  });
  await meta('rawKeyDown');
  await k('rawKeyDown');
  await k('keyUp');
  await meta('keyUp');
  await wait('Boolean(document.querySelector(\'input[data-testid="side-panel-focus"]\') || document.querySelector(\'input[placeholder="Type anything..."]\'))', 12000).catch(() => {});
  await session.settle(1800);
  result.menu.opened = JSON.parse(await session.evaluate(MENU));
  for (const ch of 'bob') {
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyDown', key: ch, code: `Key${ch.toUpperCase()}`, windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0), text: ch,
    });
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyUp', key: ch, code: `Key${ch.toUpperCase()}`, windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0),
    });
    await session.settle(500);
  }
  await session.settle(1500);
  result.menu.typed = JSON.parse(await session.evaluate(MENU));
  for (const state of ['opened', 'typed']) {
    const m = result.menu[state];
    console.log(`menu ${state}: found=${m.found} inputCaret='${m.input ? m.input.caret : ''}' inputColor='${m.input ? m.input.color : ''}'`);
    console.log(`  inputAttrs=${m.input ? m.input.attrs : ''}`);
    console.log(`  inputAria=${m.input ? m.input.aria : ''}`);
    (m.levels || []).forEach((lv) => console.log(`  L${lv.depth} <${lv.d}> ${lv.pos} n=${lv.n} aria=${lv.ariaChildren} rect=${JSON.stringify(lv.rect)}`));
    Object.entries(m.roots || {}).forEach(([name, root]) => {
      if (!root) { console.log(`  root ${name}: null`); return; }
      console.log(`  root ${name}: <${root.root}> n=${root.n} attrs='${root.attrs}' aria='${root.aria}'`);
      console.log(`    roles=${JSON.stringify(root.roleCounts)}`);
      (root.ariaNodes || []).slice(0, 40).forEach((node, i) => console.log(`      a[${i}] <${node.d}> aria='${node.a}' text='${node.t}' vis=${node.vis}`));
    });
  }
} catch (error) {
  result.menu.error = String(error && error.message ? error.message : error);
  console.log(`menu: ERROR ${result.menu.error}`);
}

// ---- CC-9 / CC-8 / CC-7: comms surface, profile inputs, home title ----
for (const page of ['/settings/communications', '/settings/profile', '/home']) {
  try {
    await session.goto(origin + page);
    await session.settle(2500);
    await wait(`document.querySelectorAll('${page === '/settings/profile' ? 'input' : 'button'}').length > 3`).catch(() => {});
    await session.settle(1500);
    const body = JSON.parse(await session.evaluate(BODY));
    const named = JSON.parse(await session.evaluate(`(${NAMED})('Communication')`));
    result.pages[page] = { body: body, named: named };
    console.log(`page ${page}: title='${body.documentTitle}' path=${body.path} els=${body.elCount} dialogs=${body.dialogs} inputs=${body.inputs.length} headings=${JSON.stringify(body.headings.slice(0, 8))}`);
    body.inputs.slice(0, 12).forEach((input, i) => console.log(`  in[${i}] <${input.d}> type=${input.type} caret='${input.caret}' color='${input.color}' attrs=${input.attrs}`));
    console.log(`  named '${named.word}' count=${named.count}`);
    (named.hits || []).slice(0, 8).forEach((hit, i) => console.log(`    nm[${i}] <${hit.tag}.${hit.cls}> role=${hit.role} vis=${hit.vis} y=${hit.y} parent='${hit.parent}'`));
  } catch (error) {
    result.pages[page] = { error: String(error && error.message ? error.message : error) };
    console.log(`page ${page}: ERROR ${result.pages[page].error}`);
  }
}

writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
await session.close();
