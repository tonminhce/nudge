import { readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.OUTLINE_ORIGIN;
const OUT = process.env.OUTLINE_OUT ?? '/tmp/rvd-outline.json';
const ROOT = process.env.OUTLINE_ROOT ?? '.s1e6bfi3, [class*="scroll-wrapper-x"], .record-table';
const MAX_DEPTH = Number(process.env.OUTLINE_DEPTH ?? 12);

if (!ORIGIN) throw new Error('OUTLINE_ORIGIN required');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 120000, label = 'condition') => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('Timed out waiting for ' + label);
};

const session = await openSession({ port: 9550 + (process.pid % 40), width: 1440, height: 900 });

try {
  if (process.env.OUTLINE_TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(process.env.OUTLINE_TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 90000, 'port mount');
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? ORIGIN,
      'nudge.theme': process.env.OUTLINE_THEME ?? 'light',
    });
    await session.goto(`${ORIGIN}/objects/people`);
  } else {
  const creds = JSON.parse(readFileSync(process.env.OUTLINE_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
  await session.goto(`${ORIGIN}/welcome`);
  await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000, 'welcome');
  await delay(4000);
  const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
  await session.evaluate(`(() => { const el = ${gate}; el?.click(); return Boolean(el); })()`);
  await delay(2500);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000, 'login form');
  await session.evaluate(`(() => { const el = [...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'); el.focus(); return true; })()`);
  await session.insertText(creds.email);
  await delay(700);
  await session.evaluate(`(() => { ([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))?.click(); return true; })()`);
  await delay(2500);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000, 'password field');
  await session.evaluate(`(() => { document.querySelector('input[type=password]').focus(); return true; })()`);
  await session.insertText(creds.password);
  await delay(700);
  await session.evaluate(`(() => { ([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))?.click(); return true; })()`);
  await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 90000, 'authenticated');
  await delay(3000);
  await session.goto(`${ORIGIN}/objects/people`);
  }
  await wait(async () => await session.evaluate('(document.body.innerText ?? "").includes("Bob Diaz")'), 120000, 'grid row');
  await session.settle(3000);

  const outline = await session.evaluate(`(() => {
    const px = (n) => Math.round(n * 100) / 100;
    const name = (node) => node.tagName.toLowerCase()
      + (node.id ? '#' + node.id : '')
      + (typeof node.className === 'string' && node.className.trim() ? '.' + node.className.trim().split(/\\s+/).slice(0, 4).join('.') : '');
    const own = (node) => [...node.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join('');
    const walk = (node, depth) => {
      const r = node.getBoundingClientRect();
      const s = getComputedStyle(node);
      if (s.display === 'none') return [];
      const text = own(node);
      const line = '  '.repeat(depth) + name(node)
        + (text ? ' "' + text.slice(0, 34) + '"' : '')
        + ' | ' + px(r.x) + ',' + px(r.y) + ' ' + px(r.width) + 'x' + px(r.height)
        + ' | pos=' + s.position + ' z=' + s.zIndex + ' bg=' + s.backgroundColor + ' bd=' + s.borderBottomWidth + ' fs=' + s.fontSize + ' fw=' + s.fontWeight + ' pad=' + s.padding;
      return [line].concat(depth >= ${MAX_DEPTH} ? [] : [...node.children].flatMap((kid) => walk(kid, depth + 1)));
    };
    const out = [];
    const directSel = ${JSON.stringify(process.env.OUTLINE_ROOT ?? '')};
    const directRoot = directSel ? document.querySelector(directSel) : null;
    if (directRoot) {
      out.push('== direct ==');
      out.push(walk(directRoot, 0).join('\\n'));
      return out.join('\\n');
    }
    for (const [label, anchorSel, levels, until] of [
      ['grid', ${JSON.stringify(process.env.OUTLINE_ANCHOR ?? '.header-cell')}, 8, ${JSON.stringify(process.env.OUTLINE_UNTIL ?? 'scroll-wrapper-x')}],
    ]) {
      if (label !== 'grid') continue;
      const anchor = document.querySelector(anchorSel);
      if (!anchor) { out.push('== ' + label + ' MISSING'); continue; }
      let root = anchor;
      for (let i = 0; i < levels && root.parentElement; i += 1) {
        const cls = String(root.getAttribute('class') ?? '');
        if (until && cls.includes(until)) break;
        root = root.parentElement;
      }
      out.push('== ' + label + ' ==');
      out.push(walk(root, 0).join('\\n'));
    }
    const chip = [...document.querySelectorAll('div,button,span')].filter((n) => /^All People/i.test((n.textContent ?? '').trim()) && (n.textContent ?? '').length < 30)[0];
    let band = chip;
    for (let i = 0; i < 10 && band && band.parentElement; i += 1) {
      const r = band.getBoundingClientRect();
      if (r.width > 1000 && r.y < 96 && r.height > 30) break;
      band = band.parentElement;
    }
    out.push('== band ==');
    out.push(band ? walk(band, 0).join('\\n') : 'MISSING');
    return out.join('\\n');
  })()`);

  writeFileSync(OUT, outline);
  console.log(outline.slice(0, 4000));
} finally {
  await session.close();
}
