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

const session = await openSession({ port: Number(args.port ?? 9561) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);
const CELL_PRESENT = 'Boolean(document.querySelector(\'[data-testid="editable-cell-display-mode"], .record-table-cell-display\'))';

// The port half can be driven from a minted token instead of the sign-in form, which keeps the two surfaces
// on the same navigation path (the form is the only way the reference is entered).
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

await session.goto(`${origin}/objects/people`);
await wait(CELL_PRESENT, 20000).catch(() => {});
await session.settle(1500);

const STRUCTURE = `(() => {
  const shape = (node) => {
    const raw = node.textContent ?? '';
    return {
      tag: node.tagName,
      role: node.getAttribute('role'),
      cls: String(node.className).slice(0, 90),
      raw,
      codes: [...raw].map((ch) => ch.codePointAt(0)),
      children: [...node.children].map((child) => {
        const text = child.textContent ?? '';
        return {
          tag: child.tagName,
          cls: String(child.className).slice(0, 70),
          raw: text,
          codes: [...text].map((ch) => ch.codePointAt(0)),
          grand: [...child.children].map((gc) => ({
            tag: gc.tagName,
            cls: String(gc.className).slice(0, 60),
            raw: gc.textContent ?? '',
          })),
        };
      }),
    };
  };
  const cell = (label) => {
    const nodes = [...document.querySelectorAll('.record-table-cell-display, [data-testid="editable-cell-display-mode"]')];
    return nodes[label] ? shape(nodes[label]) : null;
  };
  return JSON.stringify({ nameCell: cell(0), createdCell: cell(2) });
})();`;

const OPEN_TRIGGER = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const node = [...document.querySelectorAll('button, [role="button"]')].find((candidate) => (
    /command menu|search/i.test(candidate.getAttribute('aria-label') ?? '')
    || /^(command menu|search)$/i.test(norm(candidate.textContent))));
  if (!node) return JSON.stringify({ found: false });
  const rect = node.getBoundingClientRect();
  return JSON.stringify({
    found: true,
    x: rect.x + rect.width / 2,
    y: rect.y + rect.height / 2,
    ariaLabel: node.getAttribute('aria-label'),
    cls: String(node.className).slice(0, 120),
  });
})();`;

const OPENED_PROBE = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const root = document.querySelector('#command-menu-results')
    ?? document.querySelector('[data-testid="command-menu"]')
    ?? document.querySelector('[role="listbox"]');
  const search = [...document.querySelectorAll('input')].find((node) => (
    /type anything|search/i.test(node.getAttribute('placeholder') ?? '')
    || /search/i.test(node.getAttribute('aria-label') ?? '')));
  const panel = root?.closest('[class*="modal" i], [class*="overlay" i], [class*="drawer" i], [class*="command" i]') ?? null;
  const itemNodes = root
    ? [...root.querySelectorAll('button, [role="option"], [role="menuitem"], [data-testid="command-menu-item"]')]
    : [];
  return JSON.stringify({
    url: location.pathname + location.search,
    root: root ? {
      tag: root.tagName,
      id: root.id || null,
      testid: root.getAttribute('data-testid'),
      role: root.getAttribute('role'),
      ariaLabel: root.getAttribute('aria-label'),
      ariaLabelledBy: root.getAttribute('aria-labelledby'),
      cls: String(root.className).slice(0, 120),
      childCount: root.children.length,
    } : null,
    panel: panel ? { tag: panel.tagName, role: panel.getAttribute('role'), cls: String(panel.className).slice(0, 120) } : null,
    search: search ? {
      tag: search.tagName,
      role: search.getAttribute('role'),
      ariaLabel: search.getAttribute('aria-label'),
      placeholder: search.getAttribute('placeholder'),
      cls: String(search.className).slice(0, 120),
    } : null,
    items: itemNodes.slice(0, 4).map((node) => ({
      tag: node.tagName,
      role: node.getAttribute('role'),
      ariaSelected: node.getAttribute('aria-selected'),
      cls: String(node.className).slice(0, 90),
      text: norm(node.textContent).slice(0, 40),
    })),
    counts: {
      listbox: document.querySelectorAll('[role="listbox"]').length,
      option: document.querySelectorAll('[role="option"]').length,
      ariaSelected: document.querySelectorAll('[aria-selected]').length,
      dialog: document.querySelectorAll('[role="dialog"]').length,
      menu: document.querySelectorAll('[role="menu"]').length,
      menuitem: document.querySelectorAll('[role="menuitem"]').length,
      inputs: document.querySelectorAll('input').length,
    },
  });
})();`;

const structure = JSON.parse(await session.evaluate(STRUCTURE));
const before = JSON.parse(await session.evaluate(OPENED_PROBE));
const trigger = JSON.parse(await session.evaluate(OPEN_TRIGGER));
if (trigger.found) {
  await session.cdp('Input.dispatchMouseEvent', {
    type: 'mousePressed', x: trigger.x, y: trigger.y, button: 'left', buttons: 1, clickCount: 1,
  });
  await session.cdp('Input.dispatchMouseEvent', {
    type: 'mouseReleased', x: trigger.x, y: trigger.y, button: 'left', buttons: 0, clickCount: 1,
  });
}
await session.settle(1200);
let opened = JSON.parse(await session.evaluate(OPENED_PROBE));
if (!opened.root && !opened.search) {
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
  await session.settle(1200);
  opened = JSON.parse(await session.evaluate(OPENED_PROBE));
  opened.openedBy = 'trusted-cmd-k';
} else {
  opened.openedBy = 'trusted-mouse';
}
opened.opened = Boolean(opened.root || opened.search);

const result = {
  origin,
  capturedAt: new Date().toISOString(),
  trigger,
  closedState: before,
  structure,
  opened,
};
writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log('opened', opened.opened, 'by', opened.openedBy, 'counts', JSON.stringify(opened.counts));
console.log('root', JSON.stringify(opened.root));
console.log('search', JSON.stringify(opened.search));
console.log('items', JSON.stringify(opened.items));
console.log('createdCell', JSON.stringify(structure.createdCell?.codes), 'nameCell', JSON.stringify(structure.nameCell?.codes));
await session.close();
process.exit(0);
