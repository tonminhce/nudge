import { readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const credsPath = process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json';
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
const origin = creds.origin;

const census = `(() => {
  const label = (node) => {
    if (!node) return '';
    const text = (node.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 40);
    const cls = typeof node.className === 'string' ? node.className.trim().split(/\\s+/).slice(0, 2).join('.') : '';
    const role = node.getAttribute('role');
    const tag = node.tagName.toLowerCase();
    return tag + (role ? '[role=' + role + ']' : '') + (cls ? '.' + cls : '') + (text ? ' "' + text + '"' : '');
  };
  const rows = [];
  for (const node of document.querySelectorAll('*')) {
    const s = getComputedStyle(node);
    if (s.transitionDuration === '0s' && s.animationName === 'none') continue;
    const attrs = {};
    for (const attr of node.attributes) {
      if (attr.name.startsWith('data-')) attrs[attr.name] = attr.value.slice(0, 40);
    }
    rows.push({
      element: label(node),
      testid: node.getAttribute('data-testid'),
      ariaLabel: node.getAttribute('aria-label'),
      parent: label(node.parentElement),
      grandparent: label(node.parentElement?.parentElement),
      dataAttrs: Object.keys(attrs).length ? attrs : null,
      transition: s.transition,
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      transitionDelay: s.transitionDelay,
      animationName: s.animationName,
      animationDuration: s.animationDuration,
      animationTimingFunction: s.animationTimingFunction,
      animationIterationCount: s.animationIterationCount,
    });
  }
  return rows;
})()`;

const specific = `(() => {
  const describe = (node) => {
    if (!node) return null;
    const s = getComputedStyle(node);
    const cls = typeof node.className === 'string' ? node.className.trim().split(/\\s+/).slice(0, 2).join('.') : '';
    return {
      tag: node.tagName.toLowerCase(),
      className: cls,
      id: node.id.slice(0, 48),
      role: node.getAttribute('role'),
      text: (node.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 40),
      transition: s.transition,
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      backgroundColor: s.backgroundColor,
    };
  };
  const out = {};
  const cell = document.querySelector('[id^="record-table-cell-people"]');
  out.recordCell = describe(cell);
  out.recordCellParent = describe(cell?.parentElement);
  out.recordCellGrandparent = describe(cell?.parentElement?.parentElement);
  const header = document.querySelector('.header-cell');
  out.headerCell = describe(header);
  out.headerCellParent = describe(header?.parentElement);
  const rows = [...document.querySelectorAll('[id^="record-table-people-"]')].slice(0, 4);
  out.recordRows = rows.map((row) => describe(row));
  const addNew = [...document.querySelectorAll('*')].find((node) => (node.textContent ?? '').trim() === 'Add New');
  out.addNewRow = describe(addNew?.parentElement?.parentElement ?? addNew);
  const filter = [...document.querySelectorAll('button')].find((node) => (node.textContent ?? '').trim() === 'Filter');
  out.filterButton = describe(filter);
  return out;
})()`;

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9480) });

await session.goto(origin + '/welcome');
await session.wait('document.readyState === "complete"', 30000);
await session.settle(1500);

const hasInput = await session.evaluate('Boolean(document.querySelector("input"))');
if (!hasInput) {
  const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((node) => /^continue$/i.test((node.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
  const found = await session.evaluate(`Boolean(${gate})`);
  if (found) {
    await session.evaluate(`(() => { const node = ${gate}; node.click(); return true; })();`);
    await session.settle(2500);
  }
}

await session.wait('Boolean(document.querySelector("input"))', 30000);

const EMAIL_INPUT = 'input[type="email"], input[autocomplete="email"], input[name="email"], input';
const typeReal = async (selector, text) => {
  await session.focus(selector);
  await session.settle(150);
  await session.insertText(text);
  await session.settle(300);
};

await typeReal(EMAIL_INPUT, creds.email);

if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
  await session.clickText(/sign in|continue/i);
  await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
}
await typeReal('input[type="password"]', creds.password);
await session.clickText(/sign in|continue/i);
await session.wait('!location.pathname.startsWith("/welcome")', 60000);
await session.settle(2500);

const pages = {};

await session.goto(origin + '/objects/people');
await session.wait('document.readyState === "complete"', 60000);
await session.settle(5000);
pages.peopleGrid = await session.evaluate(census);
pages.peopleGridSpecific = await session.evaluate(specific);

await session.evaluate(`(() => {
  const target = document.querySelector('input[type="text"], input[role="combobox"], [cmdk-input], input');
  if (target) target.focus();
  return true;
})();`);
await session.pressEnter();
await session.settle(200);
await session.evaluate(`(() => {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', metaKey: true, bubbles: true }));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', metaKey: true, bubbles: true }));
  return true;
})();`);
await session.settle(2500);
pages.commandMenu = await session.evaluate(census);

const result = {
  browser: 'Chrome for Testing',
  source: 'live reference front at ' + origin,
  capturedAt: new Date().toISOString(),
  url: await session.evaluate('location.href'),
  pages,
};

await session.close().catch(() => {});
const out = process.env.OUT ?? 'parity/ui/reference-interactions-transition-2026-12-01.json';
writeFileSync(out, JSON.stringify(result, null, 2));
for (const [name, rows] of Object.entries(pages)) {
  console.log('==', name, rows.length);
  for (const row of rows.slice(0, 60)) {
    console.log(row.element, '|', row.transitionProperty, row.transitionDuration, row.transitionTimingFunction, '| anim', row.animationName, row.animationDuration);
  }
}
console.log('output', out);
