import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

// CC-4: the reference half of the opened command menu has never been located, because the earlier probe
// searched with PORT selectors (#command-menu-results, .command-menu-*). The reference is styled with hashed
// class names, so this probe anchors on the ONE node that is identical on both surfaces — the menu's own
// search input — and walks its ancestors. It also attributes every [role] node in the document to its
// container, which is the only way to tell whether the port's menu/menuitem nodes belong to the command menu
// or to eagerly-mounted navigation menus (the CC-13 mechanism).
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

const session = await openSession({ port: Number(args.port ?? 9571) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);
const CELL_PRESENT = 'Boolean(document.querySelector(\'[data-testid="editable-cell-display-mode"], .record-table-cell-display\'))';

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1200);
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
  const clickSubmit = `(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`;
  await session.evaluate(clickSubmit);
  await wait(`Boolean(document.querySelector('input[type="password"]'))`);
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(clickSubmit);
  await wait('!location.pathname.startsWith("/welcome")');
}

await session.goto(`${origin}/objects/people`);
await wait(CELL_PRESENT, 20000).catch(() => {});
await session.settle(2000);

const FIND_INPUT = `(() => {
  const inputs = [...document.querySelectorAll('input')].filter((node) => (
    /type anything|search/i.test(node.getAttribute('placeholder') ?? '')
    || /search/i.test(node.getAttribute('aria-label') ?? '')));
  return JSON.stringify({ count: inputs.length, placeholder: inputs[0]?.getAttribute('placeholder') ?? null });
})();`;

// Open the menu the same way on both surfaces: a trusted mouse click on whatever trigger the page exposes.
const OPEN_TRIGGER = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('button, [role="button"], [class*="menu" i], [data-testid*="menu" i]')];
  const node = nodes.find((candidate) => (
    /command menu/i.test(candidate.getAttribute('aria-label') ?? '')
    || /^command menu$/i.test(norm(candidate.textContent)))
  ) ?? nodes.find((candidate) => /search/i.test(candidate.getAttribute('aria-label') ?? ''));
  if (!node) return JSON.stringify({ found: false, candidates: nodes.slice(0, 12).map((n) => ({
    tag: n.tagName, aria: n.getAttribute('aria-label'), text: norm(n.textContent).slice(0, 30) })) });
  const rect = node.getBoundingClientRect();
  return JSON.stringify({
    found: true,
    x: rect.x + rect.width / 2,
    y: rect.y + rect.height / 2,
    tag: node.tagName,
    ariaLabel: node.getAttribute('aria-label'),
    role: node.getAttribute('role'),
    ariaExpanded: node.getAttribute('aria-expanded'),
    ariaHasPopup: node.getAttribute('aria-haspopup'),
    ariaKeyshortcuts: node.getAttribute('aria-keyshortcuts'),
    cls: String(node.className).slice(0, 140),
  });
})();`;

const clickAt = async (x, y) => {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
};

// One expression, both questions: the ancestor chain of the menu input, and where the document's roles live.
const ANCESTRY = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const firstClass = (node) => String(node.className ?? '').split(/\\s+/).filter(Boolean)[0] ?? null;
  const shape = (node) => ({
    tag: node.tagName,
    id: node.id || null,
    role: node.getAttribute('role'),
    ariaLabel: node.getAttribute('aria-label'),
    ariaLabelledBy: node.getAttribute('aria-labelledby'),
    ariaDescribedBy: node.getAttribute('aria-describedby'),
    ariaExpanded: node.getAttribute('aria-expanded'),
    ariaSelected: node.getAttribute('aria-selected'),
    ariaMultiline: node.getAttribute('aria-multiline'),
    ariaHasPopup: node.getAttribute('aria-haspopup'),
    testid: node.getAttribute('data-testid'),
    cls: String(node.className ?? '').slice(0, 140),
    children: node.children.length,
  });
  const input = [...document.querySelectorAll('input')].find((node) => (
    /type anything|search/i.test(node.getAttribute('placeholder') ?? '')
    || /search/i.test(node.getAttribute('aria-label') ?? '')));
  const chain = [];
  let cursor = input;
  for (let depth = 0; depth < 9 && cursor; depth += 1) {
    const descendantRoles = {};
    for (const node of cursor.querySelectorAll('[role]')) {
      const value = node.getAttribute('role');
      descendantRoles[value] = (descendantRoles[value] ?? 0) + 1;
    }
    chain.push({
      ...shape(cursor),
      depth,
      buttons: cursor.querySelectorAll('button').length,
      roleNodes: cursor.querySelectorAll('[role]').length,
      descendantRoles,
    });
    cursor = cursor.parentElement;
  }
  const documentRoles = {};
  for (const node of document.querySelectorAll('[role]')) {
    const value = node.getAttribute('role');
    documentRoles[value] = (documentRoles[value] ?? 0) + 1;
  }
  // Attribute every menu-shaped role node to its container chain so a count is not read as ownership.
  const owners = [];
  for (const node of document.querySelectorAll('[role="menu"], [role="menuitem"], [role="listbox"], [role="option"], [role="tree"], [role="treeitem"], [role="combobox"]')) {
    const trail = [];
    let walk = node;
    for (let depth = 0; depth < 6 && walk; depth += 1) {
      trail.push(walk.tagName.toLowerCase()
        + (firstClass(walk) ? '.' + firstClass(walk) : '')
        + (walk.id ? '#' + walk.id : ''));
      walk = walk.parentElement;
    }
    owners.push({ role: node.getAttribute('role'), inMenuChain: chain.some((entry) => entry.tag === node.tagName && entry.cls === node.className), text: norm(node.textContent).slice(0, 60), trail });
  }
  const items = [];
  // The menu root candidate: the shallowest ancestor that already holds several result nodes.
  const candidate = chain.find((entry) => entry.depth >= 1 && entry.buttons >= 2) ?? chain[chain.length - 1];
  if (candidate) {
    const root = chain[candidate.depth];
    void root;
    const scoped = (() => {
      let node = input;
      for (let depth = 0; depth < candidate.depth && node?.parentElement; depth += 1) node = node.parentElement;
      return node;
    })();
    for (const node of [...scoped.querySelectorAll('button, [role="option"], [role="menuitem"], [role="treeitem"], a[href^="/object"], a[href^="/objects"]')].slice(0, 16)) {
      items.push({
        ...shape(node),
        tabindex: node.getAttribute('tabindex'),
        text: norm(node.textContent),
        parentRole: node.parentElement?.getAttribute('role') ?? null,
        parentTag: node.parentElement?.tagName ?? null,
        outerTag: node.parentElement?.parentElement?.tagName ?? null,
        outerRole: node.parentElement?.parentElement?.getAttribute('role') ?? null,
      });
    }
  }
  return JSON.stringify({
    url: location.pathname + location.search,
    hasInput: Boolean(input),
    chain,
    documentRoles,
    owners: owners.slice(0, 40),
    ownerTotal: owners.length,
    menuScope: candidate ? { tag: candidate.tag, cls: candidate.cls, depth: candidate.depth } : null,
    items,
  });
})();`;

const beforeFind = JSON.parse(await session.evaluate(FIND_INPUT));
const before = JSON.parse(await session.evaluate(ANCESTRY));
const trigger = JSON.parse(await session.evaluate(OPEN_TRIGGER));
let openedBy = 'none';
if (trigger.found) {
  await clickAt(trigger.x, trigger.y);
  await session.settle(1500);
  openedBy = 'trusted-mouse';
}
let after = JSON.parse(await session.evaluate(ANCESTRY));
if (!after.hasInput) {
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
  await session.settle(1500);
  after = JSON.parse(await session.evaluate(ANCESTRY));
  openedBy = 'trusted-cmd-k';
}
// Type a query so the result list is populated on both surfaces, then re-read: an empty menu can hide the
// roles a populated one carries.
if (after.hasInput) {
  await session.evaluate(`(() => {
    const input = [...document.querySelectorAll('input')].find((node) => (
      /type anything|search/i.test(node.getAttribute('placeholder') ?? '')
      || /search/i.test(node.getAttribute('aria-label') ?? '')));
    if (!input) return false;
    input.focus();
    return true;
  })();`);
  for (const ch of 'peo') {
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyDown', key: ch, code: `Key${ch.toUpperCase()}`,
      windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0), text: ch,
    });
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyUp', key: ch, code: `Key${ch.toUpperCase()}`,
      windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0),
    });
    await session.settle(350);
  }
  await session.settle(1200);
}
const typed = JSON.parse(await session.evaluate(ANCESTRY));
typed.typedQuery = 'peo';

const result = {
  origin,
  capturedAt: new Date().toISOString(),
  inputsBefore: beforeFind,
  trigger,
  openedBy,
  closed: before,
  opened: after,
  typed,
};
writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log('inputs_before', JSON.stringify(beforeFind), 'openedBy', openedBy);
console.log('opened_chain', JSON.stringify((after.chain ?? []).map((e) => `${e.depth}:${e.tag}${e.role ? `[role=${e.role}]` : ''} buttons=${e.buttons} roles=${JSON.stringify(e.descendantRoles)}`)));
console.log('opened_documentRoles', JSON.stringify(after.documentRoles), 'ownerTotal', after.ownerTotal);
console.log('typed_items', JSON.stringify((typed.items ?? []).slice(0, 6).map((e) => `${e.tag}${e.role ? `[role=${e.role}]` : ''} sel=${e.ariaSelected} parent=${e.parentRole ?? e.parentTag} text=${e.text.slice(0, 28)}`)));
console.log('typed_documentRoles', JSON.stringify(typed.documentRoles));
await session.close();
process.exit(0);
