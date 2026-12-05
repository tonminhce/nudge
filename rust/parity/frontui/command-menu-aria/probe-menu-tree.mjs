import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

// CC-4, second attempt. The first run of this instrument anchored on "an input whose label says search" and
// silently captured the reference's SIDE PANEL (aria-label="Search", data-testid="side-panel-focus") instead
// of the command menu — visible in cc4-9/aria-reference.png as a docked drawer reading "No results found".
// The command menu is now identified by its own input placeholder ("Type anything..."), which is the only
// node both surfaces agree on, and the menu subtree is dumped as a tree rather than guessed from counts.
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

const session = await openSession({ port: Number(args.port ?? 9573) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);
const CELL_PRESENT = 'Boolean(document.querySelector(\'[data-testid="editable-cell-display-mode"], .record-table-cell-display\'))';
const MENU_INPUT = 'Boolean(document.querySelector(\'input[placeholder="Type anything..."]\'))';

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

const TRIGGER_CENSUS = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('button, [role="button"], input[role="button"], div[tabindex]')];
  const hits = nodes.filter((node) => /command|search/i.test(
    (node.getAttribute('aria-label') ?? '') + ' ' + norm(node.textContent).slice(0, 40),
  )).slice(0, 10);
  return JSON.stringify(hits.map((node) => {
    const rect = node.getBoundingClientRect();
    return {
      tag: node.tagName,
      text: norm(node.textContent).slice(0, 40),
      ariaLabel: node.getAttribute('aria-label'),
      role: node.getAttribute('role'),
      ariaExpanded: node.getAttribute('aria-expanded'),
      ariaHasPopup: node.getAttribute('aria-haspopup'),
      ariaControls: node.getAttribute('aria-controls'),
      ariaKeyshortcuts: node.getAttribute('aria-keyshortcuts'),
      title: node.getAttribute('title'),
      testid: node.getAttribute('data-testid'),
      cls: String(node.className ?? '').slice(0, 90),
      x: Math.round(rect.x + rect.width / 2),
      y: Math.round(rect.y + rect.height / 2),
      visible: rect.width > 0 && rect.height > 0,
    };
  }));
})();`;

// The menu subtree, walked from the input up to the shallowest ancestor that holds a real result list.
const MENU_TREE = `(() => {
  const norm = (value) => String(value ?? '').replace(/\\s+/g, ' ').trim();
  const input = document.querySelector('input[placeholder="Type anything..."]');
  if (!input) return JSON.stringify({ found: false });
  const chain = [];
  let cursor = input;
  for (let depth = 0; depth < 9 && cursor; depth += 1) {
    chain.push({ depth, tag: cursor.tagName, id: cursor.id || null, role: cursor.getAttribute('role'),
      ariaLabel: cursor.getAttribute('aria-label'), testid: cursor.getAttribute('data-testid'),
      cls: String(cursor.className ?? '').slice(0, 90), nodes: cursor.querySelectorAll('*').length });
    cursor = cursor.parentElement;
  }
  const chosen = chain.find((entry) => entry.depth >= 2 && entry.nodes >= 8 && entry.nodes <= 400)
    ?? chain[chain.length - 1];
  let root = input;
  for (let depth = 0; depth < chosen.depth && root?.parentElement; depth += 1) root = root.parentElement;
  const rows = [];
  // Every attribute, not a guessed subset: the row asks whether the port's ARIA matches the reference's,
  // and a diff that only looks at the names the author expected cannot find an extra attribute.
  const attrs = (node) => [...node.attributes]
    .map((a) => a.name + '=' + String(a.value).replace(/\\s+/g, ' ').slice(0, 46))
    .sort()
    .join(' ');
  const walk = (node, depth) => {
    if (rows.length >= 140 || depth > 14) return;
    const own = [...node.childNodes].filter((child) => child.nodeType === 3).map((child) => child.nodeValue).join('');
    rows.push({
      depth,
      tag: node.tagName.toLowerCase(),
      role: node.getAttribute('role'),
      ariaLabel: node.getAttribute('aria-label'),
      ariaSelected: node.getAttribute('aria-selected'),
      ariaControls: node.getAttribute('aria-controls'),
      ariaActiveDescendant: node.getAttribute('aria-activedescendant'),
      ariaAutocomplete: node.getAttribute('aria-autocomplete'),
      ariaMultiline: node.getAttribute('aria-multiline'),
      ariaHidden: node.getAttribute('aria-hidden'),
      tabindex: node.getAttribute('tabindex'),
      id: node.id || null,
      testid: node.getAttribute('data-testid'),
      cls: String(node.className ?? '').split(/\\s+/).filter(Boolean).slice(0, 2).join(' '),
      text: norm(own).slice(0, 60),
      attrs: attrs(node),
    });
    for (const child of node.children) walk(child, depth + 1);
  };
  walk(root, 0);
  const documentRoles = {};
  for (const node of document.querySelectorAll('[role]')) {
    const value = node.getAttribute('role');
    documentRoles[value] = (documentRoles[value] ?? 0) + 1;
  }
  // A document-wide role count cannot say who owns the node, and the CC-4 claim is about the COMMAND MENU.
  // This lists every menu/menuitem/listbox/option node with its ancestor chain, so a role is attributed to a
  // component (or to the menu panel itself) instead of being assumed from a count.
  const roleNodes = [];
  for (const node of document.querySelectorAll(
    '[role="menu"], [role="menuitem"], [role="menuitemradio"], [role="listbox"], [role="option"], [role="treeitem"]',
  )) {
    if (roleNodes.length >= 40) break;
    const chain = [];
    let cursor = node.parentElement;
    for (let depth = 0; depth < 8 && cursor; depth += 1) {
      const raw = cursor.getAttribute('class') ?? String(cursor.className ?? '');
      const first = raw.split(/\\s+/).filter(Boolean).slice(0, 2).join(' ');
      chain.push(cursor.tagName.toLowerCase()
        + (cursor.id ? '#' + cursor.id : '')
        + (cursor.getAttribute('data-testid') ? '[t=' + cursor.getAttribute('data-testid') + ']' : '')
        + (first ? '.' + first : ''));
      cursor = cursor.parentElement;
    }
    roleNodes.push({
      role: node.getAttribute('role'),
      tag: node.tagName.toLowerCase(),
      cls: String(node.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 2).join(' '),
      testid: node.getAttribute('data-testid'),
      text: norm(node.textContent).slice(0, 30),
      inMenuPanel: Boolean(node.closest('[data-testid="command-menu"]')),
      chain: chain.slice(0, 6),
    });
  }
  return JSON.stringify({
    found: true,
    url: location.pathname + location.search,
    input: {
      tag: input.tagName, id: input.id || null, role: input.getAttribute('role'),
      ariaLabel: input.getAttribute('aria-label'), ariaLabelledBy: input.getAttribute('aria-labelledby'),
      ariaDescribedBy: input.getAttribute('aria-describedby'), placeholder: input.getAttribute('placeholder'),
      autocomplete: input.getAttribute('autocomplete'), testid: input.getAttribute('data-testid'),
      ariaAutocomplete: input.getAttribute('aria-autocomplete'),
      ariaControls: input.getAttribute('aria-controls'),
      ariaActiveDescendant: input.getAttribute('aria-activedescendant'),
      attrs: attrs(input),
      cls: String(input.className ?? '').slice(0, 90),
    },
    chain,
    root: chosen,
    tree: rows,
    documentRoles,
    roleNodes,
  });
})();`;

const cmdK = async () => {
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
};

const triggers = JSON.parse(await session.evaluate(TRIGGER_CENSUS));
const closed = JSON.parse(await session.evaluate(MENU_TREE));
let openedBy = 'none';
await cmdK();
await session.settle(1200);
let opened = JSON.parse(await session.evaluate(MENU_TREE));
if (opened.found) openedBy = 'trusted-cmd-k';
else {
  const commandTrigger = triggers.find((entry) => /command menu/i.test(entry.ariaLabel ?? '') && entry.visible);
  if (commandTrigger) {
    await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: commandTrigger.x, y: commandTrigger.y, button: 'left', buttons: 1, clickCount: 1 });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: commandTrigger.x, y: commandTrigger.y, button: 'left', buttons: 0, clickCount: 1 });
    await session.settle(1200);
    opened = JSON.parse(await session.evaluate(MENU_TREE));
    openedBy = 'trusted-mouse-on-command-menu-trigger';
  }
}
await wait(MENU_INPUT, 8000).catch(() => {});
let typed = { found: false };
if (opened.found) {
  await session.evaluate(`(() => {
    const input = document.querySelector('input[placeholder="Type anything..."]');
    input?.focus();
    return Boolean(input);
  })();`);
  for (const ch of 'bob') {
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyDown', key: ch, code: `Key${ch.toUpperCase()}`, windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0), text: ch,
    });
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyUp', key: ch, code: `Key${ch.toUpperCase()}`, windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0),
    });
    await session.settle(400);
  }
  await session.settle(1500);
  typed = JSON.parse(await session.evaluate(MENU_TREE));
  typed.typedQuery = 'bob';
}

const result = { origin, capturedAt: new Date().toISOString(), triggers, closed, openedBy, opened, typed };
writeFileSync(out, JSON.stringify(result, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log('triggers', JSON.stringify(triggers.map((t) => `${t.tag}[aria=${t.ariaLabel}] expanded=${t.ariaExpanded} popup=${t.ariaHasPopup} keys=${t.ariaKeyshortcuts} @${t.x},${t.y} vis=${t.visible}`)));
console.log('openedBy', openedBy, 'found', opened.found);
console.log('opened_input', JSON.stringify(opened.input));
console.log('typed_input', JSON.stringify(typed.input));
console.log('opened_chain', JSON.stringify((opened.chain ?? []).map((e) => `${e.depth}:${e.tag}${e.role ? `[${e.role}]` : ''} nodes=${e.nodes}`)));
console.log('opened_root', JSON.stringify(opened.root), 'documentRoles', JSON.stringify(opened.documentRoles));
console.log('opened_tree', JSON.stringify((opened.tree ?? []).slice(0, 40).map((e) => `${'  '.repeat(e.depth)}${e.tag}${e.role ? `[role=${e.role}]` : ''}${e.ariaLabel ? `[aria=${e.ariaLabel}]` : ''}${e.ariaSelected != null ? `[sel=${e.ariaSelected}]` : ''}${e.tabindex ? `[tab=${e.tabindex}]` : ''} ${e.text || e.cls || ''}`)));
console.log('typed_found', typed.found, 'typed_root', JSON.stringify(typed.root), 'typed_roles', JSON.stringify(typed.documentRoles));
console.log('typed_tree', JSON.stringify((typed.tree ?? []).slice(0, 60).map((e) => `${'  '.repeat(e.depth)}${e.tag}${e.role ? `[role=${e.role}]` : ''}${e.ariaLabel ? `[aria=${e.ariaLabel}]` : ''}${e.ariaSelected != null ? `[sel=${e.ariaSelected}]` : ''}${e.tabindex ? `[tab=${e.tabindex}]` : ''} ${e.text || e.cls || ''}`)));
await session.close();
process.exit(0);
