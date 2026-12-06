// One two-sided instrument for the CC-5..CC-9 census rows, because each of them is a behaviour or a computed
// style that a source grep cannot settle:
//
//   CC-5  a row click — does the surface open in-page (aside[role=dialog]) or does the URL change?
//   CC-6  is there a create-record affordance, and what is its FULL class/text (no 40-char truncation)?
//   CC-7  the computed caret-color on a real input, per input
//   CC-8  document.title AND the <title> node, per route (the census said "empty title" without saying which)
//   CC-9  what /settings/communications actually renders, plus /settings/emails and an unknown slug
//
// Every step is guarded: a step that throws records {error, step} and the run continues, because the earlier
// rounds lost whole artifacts to one failing interaction. All node reads use FULL class/text strings.
//
//   node probe-cc4-9.mjs --token /tmp/x.json  --origin http://127.0.0.1:3093 --port 9581 --out port.json
//   node probe-cc4-9.mjs --creds /tmp/nudge-ref-creds.json --port 9582 --out reference.json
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

// A single page dump. Written as a function of the current document so every step compares like with like.
const DUMP = `(() => {
  const cls = (node) => String(node.getAttribute('class') === null ? '' : node.getAttribute('class')).replace(/\\s+/g, ' ').trim();
  const txt = (node) => String(node.textContent === null ? '' : node.textContent).replace(/\\s+/g, ' ').trim();
  const shape = (node) => ({
    tag: node.tagName.toLowerCase(),
    cls: cls(node),
    aria: node.getAttribute('aria-label'),
    testid: node.getAttribute('data-testid'),
    role: node.getAttribute('role'),
    text: txt(node),
  });
  // Caret colour, per input the page actually offers, computed rather than declared.
  const inputNodes = [...document.querySelectorAll('input, textarea, [contenteditable="true"], [role="combobox"], [role="searchbox"]')].slice(0, 8);
  const caret = inputNodes.map((node) => {
    const style = getComputedStyle(node);
    return Object.assign(shape(node), {
      type: node.getAttribute('type'),
      placeholder: node.getAttribute('placeholder'),
      caretColor: style.caretColor,
      color: style.color,
      selectionColor: style.getPropertyValue('-webkit-text-fill-color'),
    });
  });
  // Create-record affordances: by class hook, by visible text, and by test id — the census named a class that
  // exists only on one side, so all three readings are kept.
  const classHits = [...document.querySelectorAll('[class*="add-new"], [class*="add_new"], [class*="create"]')].slice(0, 12).map(shape);
  const textHits = [...document.querySelectorAll('button, [role="button"], a')]
    .filter((node) => /^(add new|new record|create record|create|add)\\b/i.test(txt(node)))
    .slice(0, 12)
    .map(shape);
  const testidHits = [...document.querySelectorAll('[data-testid]')]
    .filter((node) => /add|create|new/i.test(String(node.getAttribute('data-testid'))))
    .slice(0, 12)
    .map(shape);
  // The side-panel surface, named by every spelling either side uses.
  const panelSelector = 'aside[role="dialog"], [role="dialog"], [class*="side-panel"], [class*="record-show"], [data-panel-id]';
  const panels = [...document.querySelectorAll(panelSelector)].slice(0, 12).map((node) => {
    const style = getComputedStyle(node);
    return Object.assign(shape(node), { visible: style.display !== 'none' && style.visibility !== 'hidden', width: node.getBoundingClientRect().width });
  });
  const headings = [...document.querySelectorAll('h1, h2, h3, [class*="header-title"], [class*="page-title"]')]
    .slice(0, 12)
    .map((node) => Object.assign(shape(node), { level: node.tagName.toLowerCase() }));
  const navItems = [...document.querySelectorAll('a[href^="/settings"]')]
    .slice(0, 30)
    .map((node) => ({
      href: node.getAttribute('href'),
      text: txt(node),
      cls: cls(node),
      current: node.getAttribute('aria-current'),
      selected: node.getAttribute('data-selected'),
    }));
  return JSON.stringify({
    path: location.pathname + location.search,
    href: location.href,
    title: document.title,
    titleTagText: (() => {
      const node = document.querySelector('title');
      return node ? node.textContent : null;
    })(),
    caret,
    classHits,
    textHits,
    testidHits,
    panels,
    headings,
    navItems,
    counts: {
      inputs: document.querySelectorAll('input, textarea').length,
      dialogs: document.querySelectorAll('[role="dialog"]').length,
      asides: document.querySelectorAll('aside').length,
      cells: document.querySelectorAll('[data-testid="editable-cell-display-mode"], .record-table-cell-display').length,
      rows: document.querySelectorAll('.record-table-row, [data-testid="table-row"], [data-testid^="row-id-"]').length,
      settingsLinks: document.querySelectorAll('a[href^="/settings"]').length,
      bodyTextLength: String(document.body ? document.body.innerText : '').length,
    },
  });
})();`;

// Where a trusted click would land for a given selector, and what the node is.
const POS = `(selector) => {
  const node = document.querySelector(selector);
  if (!node) return JSON.stringify({ found: false, selector: selector });
  const box = node.getBoundingClientRect();
  const cls = String(node.getAttribute('class') === null ? '' : node.getAttribute('class')).replace(/\\s+/g, ' ').trim();
  return JSON.stringify({
    found: true,
    selector: selector,
    x: Math.round(box.x + box.width / 2),
    y: Math.round(box.y + box.height / 2),
    tag: node.tagName.toLowerCase(),
    cls: cls,
    text: String(node.textContent === null ? '' : node.textContent).replace(/\\s+/g, ' ').trim().slice(0, 60),
    width: Math.round(box.width),
    height: Math.round(box.height),
  });
}`;

for (const [label, expr] of [['DUMP', DUMP], ['POS', POS]]) {
  try {
    new Function('return ' + expr);
    console.log(`${label}_PARSE=ok`);
  } catch (err) {
    console.log(`${label}_PARSE=FAIL ${err.message}`);
    process.exit(2);
  }
}

const session = await openSession({ port: Number(args.port ?? 9581), width: 1440, height: 900 });
const wait = (cond, ms = 25000) => session.wait(cond, ms);

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    localStorage.setItem('nudge.theme', 'light');
    return true;
  })();`);
} else {
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]');
    const fallback = [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent || ''));
    const target = button || fallback;
    if (target) target.click();
    return Boolean(target);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]');
    const fallback = [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent || ''));
    const target = button || fallback;
    if (target) target.click();
    return Boolean(target);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")');
}

const steps = {};
const dump = async (label) => {
  try {
    steps[label] = JSON.parse(await session.evaluate(DUMP));
    const seen = steps[label];
    console.log(
      `${label.padEnd(22)} path=${seen.path} title="${seen.title}" titleTag=${JSON.stringify(seen.titleTagText)} ` +
        `inputs=${seen.counts.inputs} dialogs=${seen.counts.dialogs} rows=${seen.counts.rows} cells=${seen.counts.cells} ` +
        `classHits=${seen.classHits.length} textHits=${seen.textHits.length} settingsLinks=${seen.counts.settingsLinks}`,
    );
    if (seen.caret.length) {
      console.log(`  caret[0]=${JSON.stringify({ cls: seen.caret[0].cls.slice(0, 40), caretColor: seen.caret[0].caretColor, color: seen.caret[0].color })}`);
    }
  } catch (err) {
    steps[label] = { error: String(err && err.message ? err.message : err) };
    console.log(`${label.padEnd(22)} DUMP_ERROR=${steps[label].error}`);
  }
};

const gotoRoute = async (route, readyExpr) => {
  await session.goto(`${origin}${route}`);
  if (readyExpr) await wait(readyExpr, 22000).catch(() => false);
  await session.settle(1800);
};

// CC-8: the home shell's title, both signals.
await gotoRoute('/home', 'Boolean(document.querySelector("[class*=\"home\"], [class*=\"dashboard\"], [class*=\"shell\"], h1, h2"))');
await dump('home');

// CC-6 / CC-7: the people table — create affordance and caret colour before any interaction.
await gotoRoute('/objects/people', 'Boolean(document.querySelector(\'[data-testid="editable-cell-display-mode"], .record-table-cell-display\'))');
await dump('people-before-click');

// CC-5: one trusted click on the first row's name cell, then what changed.
const rowSelector = '[data-testid="editable-cell-display-mode"], .record-table-cell-display';
let target = JSON.parse(await session.evaluate(`(${POS})(${JSON.stringify(rowSelector)})`));
if (!target.found) {
  target = JSON.parse(await session.evaluate(`(${POS})(${JSON.stringify('[data-testid^="row-id-"]')})`));
}
const before = await session.evaluate('location.href');
let click = { target, clicked: false };
if (target.found) {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: target.x, y: target.y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: target.x, y: target.y, button: 'left', buttons: 0, clickCount: 1 });
  click.clicked = true;
  await session.settle(2600);
  await wait('location.href !== ' + JSON.stringify(before), 12000).catch(() => false);
  await session.settle(1500);
}
click.beforeUrl = before;
click.afterUrl = await session.evaluate('location.href');
steps.rowClick = click;
console.log(`rowClick               clicked=${click.clicked} before=${before} after=${click.afterUrl} target=${JSON.stringify({ tag: target.tag, cls: String(target.cls || '').slice(0, 40) })}`);
await dump('people-after-click');

// CC-9: the communications surface, the slug the census invented, and an unknown slug (the fallback shape).
for (const route of ['/settings/communications', '/settings/emails', '/settings/zz-not-a-section', '/settings/profile']) {
  const key = 'settings-' + route.split('/').pop();
  await gotoRoute(route, 'Boolean(document.querySelector("h1, h2, h3, [class*=\"settings\"]"))');
  await dump(key);
}

writeFileSync(
  out,
  JSON.stringify({ origin, capturedAt: new Date().toISOString(), steps }, null, 2),
);
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
await session.close();
process.exit(0);
