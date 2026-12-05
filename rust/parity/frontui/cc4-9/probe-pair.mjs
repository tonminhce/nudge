// The second, narrower two-sided instrument for the CC-4..CC-9 block. It exists because the first round
// (probe-cc4-9.mjs) paired inputs BY DOM INDEX, and the two trees have different input counts — so its
// CC-7 "caret differs" row compared a port checkbox against a reference file input, and its CC-5 row found
// 0 panels on the reference because the panel selector was too narrow. Here:
//
//   caret   text-like inputs only, keyed by their OWNED LABEL (label[for] / wrapping label / aria-label /
//           placeholder), plus the :root tokens the caret resolves from. Label keying is what makes the
//           comparison "the same input" instead of "the nth input".
//   buttons every visible button with UN-CUT text and class, so "the reference has no create affordance"
//           is proved from the reference's own control list rather than from the absence of a port class.
//   panel   what actually mounts over the record index after a trusted row click, from a deliberately
//           broad selector list (class contains panel/drawer/side/aside, aside, [role=dialog],
//           [data-testid*=panel]) because the reference ships hashed class names.
//
//   node probe-pair.mjs --token /tmp/fui-cc49-port-token.json --origin http://127.0.0.1:3093 \
//        --port 9585 --out pair-port.json
//   node probe-pair.mjs --creds /tmp/nudge-ref-creds.json --port 9586 --out pair-reference.json
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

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

// "The reference has no create affordance" cannot be proved by a control-list filter alone: an affordance
// rendered as a bare div with no role would be missed. This asks the page directly, by visible text.
const CREATE_TEXT = `(() => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const re = /create|add a record|add new|new record/i;
  const hits = [];
  [...document.querySelectorAll('body *')].forEach((node) => {
    if (node.children.length > 2) return;
    const text = norm(node.textContent);
    if (!text || text.length > 40 || !re.test(text)) return;
    const rect = node.getBoundingClientRect();
    hits.push({
      tag: node.tagName.toLowerCase(),
      cls: norm(node.getAttribute('class')),
      text: text,
      visible: rect.width > 0 && rect.height > 0,
      y: Math.round(rect.y),
    });
  });
  return JSON.stringify({
    path: location.pathname + location.search,
    bodyHasCreateWord: re.test(document.body.innerText || ''),
    hits: hits.slice(0, 20),
  });
})()`;

const PAGES = (args.pages ?? '/settings/profile,/objects/people').split(',').filter(Boolean);

// The name cell (what a user reads as "the record link") and the row element itself, measured separately on
// both surfaces.
const CLICK_TARGETS = ['.record-table-cell-display', '[data-testid^="row-id-"]'];

// ---- injected expressions (each is parse-guarded below before a browser opens) ----

const CARET = `(() => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const TEXTISH = ['text', 'search', 'email', 'tel', 'url', 'number', 'password', ''];
  const rootStyle = getComputedStyle(document.documentElement);
  const tokens = {};
  ['--t-font-color-primary', '--t-font-color-secondary', '--t-font-color-tertiary',
   '--t-font-color-placeholder', '--t-font-color-light'].forEach((name) => {
    tokens[name] = norm(rootStyle.getPropertyValue(name));
  });
  const labelFor = (node) => {
    if (node.getAttribute('aria-label')) return norm(node.getAttribute('aria-label'));
    if (node.id) {
      const owned = document.querySelector('label[for="' + node.id + '"]');
      if (owned && norm(owned.textContent)) return norm(owned.textContent);
    }
    let cur = node.parentElement;
    for (let depth = 0; depth < 5 && cur; depth += 1) {
      if (cur.tagName === 'LABEL' && norm(cur.textContent)) return norm(cur.textContent);
      const inner = cur.querySelector('label');
      if (inner && norm(inner.textContent)) return norm(inner.textContent);
      cur = cur.parentElement;
    }
    if (node.getAttribute('placeholder')) return norm(node.getAttribute('placeholder'));
    return '(unlabelled)';
  };
  const nodes = [...document.querySelectorAll('input, textarea, [contenteditable="true"]')].filter((node) => {
    if (node.tagName !== 'INPUT') return true;
    const type = norm(node.getAttribute('type')).toLowerCase();
    return TEXTISH.indexOf(type) >= 0 && type !== 'hidden';
  });
  return JSON.stringify({
    path: location.pathname + location.search,
    href: location.href,
    bodyCaret: getComputedStyle(document.body).caretColor,
    bodyColor: getComputedStyle(document.body).color,
    tokens: tokens,
    inputs: nodes.map((node) => {
      const style = getComputedStyle(node);
      const rect = node.getBoundingClientRect();
      return {
        tag: node.tagName.toLowerCase(),
        type: node.getAttribute('type'),
        id: node.id || null,
        label: labelFor(node),
        cls: norm(node.getAttribute('class')),
        caretColor: style.caretColor,
        color: style.color,
        w: Math.round(rect.width),
        h: Math.round(rect.height),
      };
    }),
  });
})()`;

const BUTTONS = `(() => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('button, [role="button"], a[href^="/"]')];
  const seen = new Set();
  const rows = [];
  nodes.forEach((node) => {
    const rect = node.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const text = norm(node.textContent) || norm(node.getAttribute('aria-label')) || norm(node.getAttribute('title'));
    const cls = norm(node.getAttribute('class'));
    const key = node.tagName + '|' + text + '|' + cls;
    if (seen.has(key)) return;
    seen.add(key);
    rows.push({
      tag: node.tagName.toLowerCase(),
      text: text,
      cls: cls,
      href: node.getAttribute('href'),
      role: node.getAttribute('role'),
      testid: node.getAttribute('data-testid'),
      y: Math.round(rect.y),
    });
  });
  return JSON.stringify({ path: location.pathname + location.search, buttons: rows });
})()`;

const PANELS = `(() => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const SELECTORS = [
    'aside', '[role="dialog"]', '[class*="panel" i]', '[class*="drawer" i]', '[class*="side" i]',
    '[data-testid*="panel" i]', '[data-testid*="show" i]', '[class*="show" i]',
  ];
  const found = new Map();
  SELECTORS.forEach((selector) => {
    [...document.querySelectorAll(selector)].forEach((node) => {
      const rect = node.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const key = node.tagName + '|' + norm(node.getAttribute('class')) + '|' + norm(node.getAttribute('data-testid'));
      if (found.has(key)) return;
      found.set(key, {
        selector: selector,
        tag: node.tagName.toLowerCase(),
        cls: norm(node.getAttribute('class')),
        testid: node.getAttribute('data-testid'),
        role: node.getAttribute('role'),
        aria: node.getAttribute('aria-label'),
        x: Math.round(rect.x),
        w: Math.round(rect.width),
        h: Math.round(rect.height),
        head: norm(node.textContent).slice(0, 60),
      });
    });
  });
  return JSON.stringify({
    path: location.pathname + location.search,
    href: location.href,
    panels: [...found.values()],
    inputs: document.querySelectorAll('input').length,
    headings: [...document.querySelectorAll('h1,h2,h3')].map((node) => norm(node.textContent)).slice(0, 12),
  });
})()`;

const ROW_POS = `((selector) => {
  const cell = document.querySelector(selector);
  if (!cell) return JSON.stringify({ found: false, selector: selector });
  const rect = cell.getBoundingClientRect();
  return JSON.stringify({ found: true, selector: selector, x: rect.x + rect.width / 2, y: rect.y + rect.height / 2,
    tag: cell.tagName.toLowerCase(), cls: String(cell.getAttribute('class') || ''),
    testid: cell.getAttribute('data-testid') });
})`;

// CC-8 asks what the shell is CALLED on a route, CC-9 asks what actually RENDERED there. Both are one-shot
// reads per page, and the storage census is what lets the two surfaces be compared in the same theme instead
// of one light and one dark (which is what made the first CC-7 pair read as a colour divergence).
const SHELL = `(() => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const storage = [];
  for (let i = 0; i < localStorage.length; i += 1) {
    const key = localStorage.key(i);
    const value = String(localStorage.getItem(key) ?? '');
    storage.push({ key: key, value: value.slice(0, 40), themeish: /theme/i.test(key) || /^(light|dark)$/i.test(value) });
  }
  const titleTag = document.querySelector('title');
  return JSON.stringify({
    path: location.pathname + location.search,
    href: location.href,
    documentTitle: document.title,
    titleTagText: titleTag ? titleTag.textContent : null,
    headings: [...document.querySelectorAll('h1,h2,h3')].map((node) => norm(node.textContent)).slice(0, 12),
    headerText: norm((document.querySelector('header') || document.body).textContent).slice(0, 90),
    storage: storage,
  });
})()`;

// A panel reading that only counts nodes INSIDE the record index that appeared because of the click, so the
// always-mounted navigation drawer cannot be mistaken for a side panel.
const PANELS_AFTER = `((before) => {
  const norm = (v) => String(v === null || v === undefined ? '' : v).replace(/\\s+/g, ' ').trim();
  const known = new Set(before || []);
  const nodes = [...document.querySelectorAll('aside, [role="dialog"], [class*="panel" i], [data-testid*="panel" i]')];
  const fresh = [];
  nodes.forEach((node) => {
    const rect = node.getBoundingClientRect();
    const cls = norm(node.getAttribute('class'));
    if (known.has(cls)) return;
    fresh.push({ tag: node.tagName.toLowerCase(), cls: cls, visible: rect.width > 0 && rect.height > 0,
      role: node.getAttribute('role'), aria: node.getAttribute('aria-label'),
      w: Math.round(rect.width), x: Math.round(rect.x) });
  });
  return JSON.stringify({
    href: location.href,
    dialogs: document.querySelectorAll('[role="dialog"]').length,
    freshPanels: fresh,
  });
})`;

// ---- parse guard: a bad expression used to open a browser, fail inside it, and leave no artifact ----
for (const [label, expr] of [['CARET', CARET], ['BUTTONS', BUTTONS], ['PANELS', PANELS], ['ROW_POS', ROW_POS], ['CREATE_TEXT', CREATE_TEXT], ['SHELL', SHELL]]) {
  try {
    new Function(`return (${expr})`);
    console.log(`${label}_PARSE=ok`);
  } catch (error) {
    console.log(`${label}_PARSE=error ${error.message}`);
    process.exit(2);
  }
}

// openSession only launches the browser — the auth bootstrap is the caller's job. Same two branches as
// probe-cc4-9.mjs: a minted port token goes into localStorage, the reference is signed in with real input.
const session = await openSession({ port: Number(args.port ?? 9585), width: 1440, height: 900 });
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
    localStorage.setItem('nudge.theme', ${JSON.stringify(args.theme ?? 'light')});
    return true;
  })();`);
} else {
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await clickSubmit();
  await wait(`Boolean(document.querySelector('input[type="password"]'))`);
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await clickSubmit();
  await wait('!location.pathname.startsWith("/welcome")');
}

const result = { origin, capturedAt: new Date().toISOString(), pages: {} };

for (const page of PAGES) {
  const entry = {};
  try {
    await session.goto(origin + page);
    await session.settle(2500);
    // The reference needs longer than a fixed settle to mount the table and the profile form; a short settle
    // is what produced the 0-input / 0-button half in the first pair round.
    await wait(`document.querySelectorAll('button').length > ${page === '/objects/people' ? 5 : 3}`).catch(() => {});
    await session.settle(1200);
    entry.caret = JSON.parse(await session.evaluate(CARET));
    entry.buttons = JSON.parse(await session.evaluate(BUTTONS));
    entry.createText = JSON.parse(await session.evaluate(CREATE_TEXT));
    entry.shell = JSON.parse(await session.evaluate(SHELL));
  } catch (error) {
    entry.error = String(error && error.message ? error.message : error);
  }
  if (page.indexOf('/objects/people') >= 0) {
    // Two different click targets, measured on BOTH surfaces, because the first pair round clicked a row on one
    // side and a cell on the other and the two produce different URLs. Each target is measured from a fresh
    // page load so one panel cannot be left open for the next measurement.
    entry.clicks = {};
    for (const selector of CLICK_TARGETS) {
      const record = {};
      try {
        await session.goto(origin + page);
        await wait(`Boolean(document.querySelector(${JSON.stringify(selector)}))`).catch(() => {});
        await session.settle(1500);
        const before = JSON.parse(await session.evaluate(PANELS));
        record.panelClassesBefore = before.panels.map((panel) => panel.cls);
        const pos = JSON.parse(await session.evaluate(`(${ROW_POS})(${JSON.stringify(selector)})`));
        record.target = pos;
        if (pos.found) {
          record.urlBefore = await session.evaluate('location.href');
          await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: pos.x, y: pos.y, button: 'left', buttons: 1, clickCount: 1 });
          await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pos.x, y: pos.y, button: 'left', buttons: 0, clickCount: 1 });
          await session.settle(3000);
          record.urlAfter = await session.evaluate('location.href');
          const afterExpr = `(${PANELS_AFTER})(${JSON.stringify(record.panelClassesBefore)})`;
          record.result = JSON.parse(await session.evaluate(afterExpr));
          record.tableStillMounted = await session.evaluate('document.querySelectorAll(".record-table-row, [data-testid^=\\"row-id-\\"]").length');
        }
      } catch (error) {
        record.error = String(error && error.message ? error.message : error);
      }
      entry.clicks[selector] = record;
      console.log(
        `click ${selector}: target=${record.target ? record.target.tag + '.' + record.target.cls.slice(0, 40) : 'none'}`
        + ` urlChanged=${record.urlAfter ? String(record.urlAfter !== record.urlBefore) : 'n/a'}`
        + ` dialogs=${record.result ? record.result.dialogs : '-'} freshPanels=${record.result ? record.result.freshPanels.length : '-'}`
        + ` rows=${record.tableStillMounted ?? '-'}`,
      );
      if (record.urlAfter) console.log(`  after=${record.urlAfter}`);
      if (record.result) {
        record.result.freshPanels.slice(0, 8).forEach((panel) => {
          console.log(`  +panel <${panel.tag} class='${panel.cls}' role=${panel.role} aria=${panel.aria} visible=${panel.visible} w=${panel.w}>`);
        });
      }
    }
  }
  result.pages[page] = entry;
  const shell = entry.shell;
  console.log(`${page} title='${shell ? shell.documentTitle : 'ERR'}' titleTag=${shell ? JSON.stringify(shell.titleTagText) : ''} headings=${shell ? shell.headings.length : '-'}`);
  if (shell) shell.headings.slice(0, 6).forEach((text, index) => console.log(`  h[${index}] '${text}'`));
  const caret = entry.caret;
  console.log(
    `${page} caretInputs=${caret ? caret.inputs.length : 'ERR'} bodyCaret=${caret ? caret.bodyCaret : ''}`
    + ` primary=${caret ? caret.tokens['--t-font-color-primary'] : ''}`
    + ` buttons=${entry.buttons ? entry.buttons.buttons.length : 'ERR'}`,
  );
  if (caret) {
    caret.inputs.forEach((input) => {
      console.log(`  caret label='${input.label}' type=${input.type} id=${input.id} caret=${input.caretColor} color=${input.color} size=${input.w}x${input.h}`);
    });
  }
  if (entry.buttons) {
    // The whole visible control list, un-cut: "the reference has no create affordance" can only be judged from
    // what the reference actually offers, not from the absence of a port class name.
    entry.buttons.buttons.slice(0, 40).forEach((button, index) => {
      console.log(`  btn[${index}] <${button.tag}> text='${button.text}' cls='${button.cls}' testid=${button.testid} y=${button.y}`);
    });
  }
  if (entry.createText) {
    console.log(`  createWordInBody=${entry.createText.bodyHasCreateWord} textHits=${entry.createText.hits.length}`);
    entry.createText.hits.forEach((hit) => {
      console.log(`    ct <${hit.tag}> text='${hit.text}' cls='${hit.cls}' visible=${hit.visible} y=${hit.y}`);
    });
  }
}

writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
await session.close();
