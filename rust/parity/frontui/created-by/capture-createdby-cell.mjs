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
const origin = args.origin ?? (credsPath
  ? JSON.parse(readFileSync(credsPath, 'utf8')).origin
  : null);
const out = args.out;
if (!origin || !out) throw new Error('--origin (or --creds with an origin) and --out are required');
mkdirSync(dirname(out), { recursive: true });

const session = await openSession({ port: Number(args.port ?? 9551) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);
const CELL_PRESENT = 'Boolean(document.querySelector(\'[data-testid="editable-cell-display-mode"], .record-table-cell-display\'))';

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
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")');
}

const CELLS = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const heads = [...document.querySelectorAll('[class*="header-cell"]')].map((node) => ({
    cls: String(node.className),
    text: norm(node.textContent),
    left: Math.round(node.getBoundingClientRect().left),
  }));
  const cells = [...document.querySelectorAll('[data-testid="editable-cell-display-mode"], .record-table-cell-display')]
    .slice(0, 160)
    .map((node) => {
      const raw = node.textContent ?? '';
      return {
        raw,
        codes: [...raw].map((ch) => ch.codePointAt(0)),
        cls: String(node.className),
        top: Math.round(node.getBoundingClientRect().top),
        left: Math.round(node.getBoundingClientRect().left),
      };
    });
  return JSON.stringify({
    url: location.pathname + location.search,
    title: document.title,
    rowCount: document.querySelectorAll('.record-table-row, [data-testid="table-row"]').length,
    heads,
    cells,
  });
})();`;

const PROBE = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const roots = ['#command-menu-results', '[data-testid="command-menu"]', '[role="listbox"]', '[role="dialog"]', '[role="menu"]', 'input[placeholder]'];
  const found = {};
  for (const selector of roots) {
    const node = document.querySelector(selector);
    found[selector] = node ? {
      tag: node.tagName,
      role: node.getAttribute('role'),
      ariaLabel: node.getAttribute('aria-label'),
      cls: String(node.className).slice(0, 140),
      childCount: node.children.length,
      placeholder: node.getAttribute('placeholder'),
    } : null;
  }
  return JSON.stringify({
    url: location.pathname + location.search,
    counts: {
      listbox: document.querySelectorAll('[role="listbox"]').length,
      option: document.querySelectorAll('[role="option"]').length,
      ariaSelected: document.querySelectorAll('[aria-selected]').length,
      tree: document.querySelectorAll('[role="tree"]').length,
      treeitem: document.querySelectorAll('[role="treeitem"]').length,
      dialog: document.querySelectorAll('[role="dialog"]').length,
      menu: document.querySelectorAll('[role="menu"]').length,
      menuitem: document.querySelectorAll('[role="menuitem"]').length,
    },
    items: [...document.querySelectorAll('[role="option"], [role="treeitem"], [data-testid="command-menu-item"]')]
      .slice(0, 4)
      .map((node) => ({
        tag: node.tagName,
        role: node.getAttribute('role'),
        ariaSelected: node.getAttribute('aria-selected'),
        cls: String(node.className).slice(0, 90),
        text: norm(node.textContent).slice(0, 44),
      })),
    found,
  });
})();`;

const TRIGGER = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('button, [role="button"], [class*="search" i], [class*="command" i]')];
  const node = nodes.find((candidate) => /command menu|search/i.test(candidate.getAttribute('aria-label') ?? '')
    || /^(command menu|search)$/i.test(norm(candidate.textContent)));
  if (!node) {
    return JSON.stringify({ found: false, sample: nodes.slice(0, 14).map((n) => (
      n.tagName + ' ' + (n.getAttribute('aria-label') ?? '') + ' ' + norm(n.textContent)).slice(0, 60)) });
  }
  const rect = node.getBoundingClientRect();
  return JSON.stringify({
    found: true,
    x: rect.x + rect.width / 2,
    y: rect.y + rect.height / 2,
    tag: node.tagName,
    ariaLabel: node.getAttribute('aria-label'),
    cls: String(node.className).slice(0, 120),
  });
})();`;

async function mouseClick(x, y) {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
}

async function pressCmdK() {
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
}

const objects = {};
for (const name of ['people', 'companies', 'notes', 'tasks', 'opportunities']) {
  await session.goto(`${origin}/objects/${name}`);
  const seen = await wait(CELL_PRESENT, 15000).catch(() => false);
  await session.settle(1400);
  objects[name] = seen ? JSON.parse(await session.evaluate(CELLS)) : { skipped: 'no cells rendered' };
}

await session.goto(`${origin}/objects/people`);
await wait(CELL_PRESENT, 20000).catch(() => {});
await session.settle(1500);

const menu = { steps: [] };
menu.before = JSON.parse(await session.evaluate(PROBE));
const trigger = JSON.parse(await session.evaluate(TRIGGER));
menu.trigger = trigger;
await pressCmdK();
await session.settle(900);
const afterKey = JSON.parse(await session.evaluate(PROBE));
menu.steps.push({ by: 'trusted-cmd-k', opened: afterKey.counts.listbox + afterKey.counts.option > 0 });
if (afterKey.counts.listbox + afterKey.counts.option === 0 && trigger.found) {
  await mouseClick(trigger.x, trigger.y);
  await session.settle(900);
  const afterClick = JSON.parse(await session.evaluate(PROBE));
  menu.steps.push({ by: 'trusted-mouse', opened: afterClick.counts.listbox + afterClick.counts.option > 0 });
  menu.after = afterClick;
} else {
  menu.after = afterKey;
}
await session.settle(400);

const result = {
  origin,
  capturedAt: new Date().toISOString(),
  menu,
  menuScreenshot: null,
  objects,
};
writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
for (const [name, dump] of Object.entries(objects)) {
  console.log('OBJECT', name, 'cells', dump.cells?.length ?? 0, 'rows', dump.rowCount ?? '-', 'url', dump.url ?? dump.skipped);
}
console.log('MENU after', JSON.stringify(menu.after?.counts ?? null), 'steps', JSON.stringify(menu.steps));
await session.close();
process.exit(0);
