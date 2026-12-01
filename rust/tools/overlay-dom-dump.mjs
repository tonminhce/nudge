import { readFileSync, writeFileSync } from 'node:fs';
import { openSession } from './ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, value] = arg.split('=');
    return flag.startsWith('--') ? [flag.slice(2), value] : [null, null];
  }),
);

const origin = args.origin;
const mode = args.mode ?? 'ref';
const out = args.out ?? `overlay-dom-${mode}`;
const outDir = args.dir ?? '/tmp';
const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const paintDump = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const pathOf = (el) => {
    const parts = [];
    let node = el;
    while (node && node !== document.body) {
      const parent = node.parentElement;
      parts.unshift(node.tagName.toLowerCase() + '>' + (parent ? [...parent.children].indexOf(node) : -1));
      node = parent;
    }
    return parts.join('/');
  };
  const chainOf = (el) => {
    const chain = [];
    let node = el;
    for (let i = 0; i < 7 && node && node !== document.body; i += 1) {
      const s = getComputedStyle(node);
      chain.push({
        tag: node.tagName,
        role: node.getAttribute('role'),
        cls: (node.getAttribute('class') || '').slice(0, 90),
        attrs: Object.fromEntries([...node.attributes]
          .filter((a) => a.name.startsWith('data-') || a.name === 'aria-modal' || a.name === 'aria-label')
          .map((a) => [a.name, a.value.slice(0, 40)])),
        pos: s.position,
        z: s.zIndex,
        radius: s.borderRadius,
        corner: s.getPropertyValue('corner-shape'),
        bg: s.backgroundColor,
        border: s.borderTopWidth + ' ' + s.borderTopColor,
        blur: (s.backdropFilter || '').slice(0, 46),
        shadow: (s.boxShadow || '').slice(0, 40),
        tr: s.transitionProperty.slice(0, 40) + ' ' + s.transitionDuration,
        rect: (() => { const r = node.getBoundingClientRect(); return [px(r.x), px(r.y), px(r.width), px(r.height)]; })(),
      });
      node = node.parentElement;
    }
    return chain;
  };
  const painted = (el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const ink = s.backgroundColor !== 'rgba(0, 0, 0, 0)' || s.boxShadow !== 'none' || parseFloat(s.borderRadius) > 0;
    return ink && r.width >= 40 && r.height >= 24 && s.visibility !== 'hidden' && s.opacity !== '0' && s.display !== 'none';
  };
  const nodes = [...document.querySelectorAll('body *')].filter((el) => {
    const s = getComputedStyle(el);
    return (s.position === 'fixed' || s.position === 'absolute') && painted(el);
  });
  return {
    url: location.pathname + location.search,
    candidates: nodes.map((el) => ({ path: pathOf(el), top: chainOf(el) })).slice(0, 12),
  };
})()`;

const pathKeyExpr = `(() => {
  const pathOf = (el) => {
    const parts = [];
    let node = el;
    while (node && node !== document.body) {
      const parent = node.parentElement;
      parts.unshift(node.tagName.toLowerCase() + '>' + (parent ? [...parent.children].indexOf(node) : -1));
      node = parent;
    }
    return parts.join('/');
  };
  return [...document.querySelectorAll('body *')].map(pathOf);
})()`;

const appearedExpr = (beforeKeys) => `(() => {
  ${facetChain}
  const before = new Set(${JSON.stringify(beforeKeys)});
  const pathOf = (el) => {
    const parts = [];
    let node = el;
    while (node && node !== document.body) {
      const parent = node.parentElement;
      parts.unshift(node.tagName.toLowerCase() + '>' + (parent ? [...parent.children].indexOf(node) : -1));
      node = parent;
    }
    return parts.join('/');
  };
  const appeared = [...document.querySelectorAll('body *')].filter((el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 24 || r.height < 16) return false;
    const p = pathOf(el);
    return !before.has(p);
  });
  const roots = appeared.filter((el) => !appeared.includes(el.parentElement));
  return {
    appearedCount: appeared.length,
    roots: roots.slice(0, 6).map((el) => chainOf(el)),
  };
})()`;

const facetChain = `
  const PX = (n) => Math.round(n * 100) / 100;
  const chainOf = (el) => {
    const chain = [];
    let node = el;
    for (let i = 0; i < 4 && node && node !== document.body; i += 1) {
      const s = getComputedStyle(node);
      const r = node.getBoundingClientRect();
      chain.push({
        tag: node.tagName,
        role: node.getAttribute('role'),
        cls: (node.getAttribute('class') || '').slice(0, 80),
        attrs: Object.fromEntries([...node.attributes]
          .filter((a) => a.name.startsWith('data-') || a.name === 'aria-modal' || a.name === 'aria-haspopup')
          .map((a) => [a.name, a.value.slice(0, 30)])),
        pos: s.position,
        z: s.zIndex,
        radius: s.borderRadius,
        corner: s.getPropertyValue('corner-shape'),
        bg: s.backgroundColor,
        border: s.borderTopWidth + ' ' + s.borderTopColor,
        blur: (s.backdropFilter || '').slice(0, 40),
        shadow: (s.boxShadow || '').slice(0, 30),
        tr: s.transitionProperty.slice(0, 30) + ' ' + s.transitionDuration,
        rect: [PX(r.x), PX(r.y), PX(r.width), PX(r.height)],
        kids: node.children.length,
      });
      node = node.parentElement;
    }
    return chain;
  };
`;

const fieldBy = (matcher) => `(() => {
  const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
  const node = [...document.querySelectorAll('input,textarea')].find((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 4 && r.height > 4
      && (rx.test(el.placeholder || '') || rx.test(el.getAttribute('aria-label') || '')
        || rx.test(el.type || '') || rx.test(el.name || '') || rx.test(el.id || ''));
  }) || [...document.querySelectorAll('input,textarea')].find((el) => el.getBoundingClientRect().width > 4);
  if (!node) return null;
  node.focus();
  const r = node.getBoundingClientRect();
  return JSON.stringify({ label: (node.placeholder || node.type || node.id || 'field').slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

const smallestBy = (matcher, scopeSel) => `(() => {
  const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
  const root = ${scopeSel ? `document.querySelector(${JSON.stringify(scopeSel)})` : 'document'} || document;
  const nodes = [...root.querySelectorAll('button,[role="button"],a,div,span,th,td,[aria-label]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 6 && r.height > 6; })
    .filter((el) => rx.test((el.textContent || '').replace(/\\s+/g, ' ').trim()) || rx.test(el.getAttribute('aria-label') || ''));
  nodes.sort((a, b) => {
    const area = (el) => { const r = el.getBoundingClientRect(); return r.width * r.height; };
    return area(a) - area(b);
  });
  const node = nodes[0];
  if (!node) return null;
  node.scrollIntoView({ block: 'center', inline: 'center' });
  const r = node.getBoundingClientRect();
  return JSON.stringify({ label: (node.getAttribute('aria-label') || node.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

const session = await openSession({ width: 1440, height: 900, port: Number(args.port ?? 9537) });
const report = { origin, mode, steps: {} };

const STEPS = (args.steps ?? '').split(',').filter(Boolean);

async function act(name, action) {
  if (STEPS.length && !STEPS.includes(name)) return;
  const before = await session.evaluate(pathKeyExpr);
  const label = await action();
  await settle(1100);
  report.steps[name] = {
    trigger: label,
    appeared: await session.evaluate(appearedExpr(before)),
    dump: await session.evaluate(paintDump),
  };
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
  await settle(600);
}

async function click(desc) {
  const raw = await session.evaluate(desc);
  if (!raw) return null;
  const { label, x, y } = JSON.parse(raw);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
  return label;
}

async function key(keyName, code, vk, modifiers) {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', {
      type, key: keyName, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers,
    });
  }
}

try {
  if (mode === 'port') {
    const seeded = JSON.parse(readFileSync(args.token ?? '/tmp/nudge-token-shell-e2e.json', 'utf8'));
    await session.goto(origin + '/welcome');
    await settle(1500);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? origin,
    });
  } else {
    const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
    await session.goto(origin + '/welcome');
    await session.wait('document.readyState === "complete"', 40000);
    await settle(2500);
    const gate = smallestBy('^continue$');
    if (await session.evaluate(`Boolean(${gate})`)) {
      await click(gate);
      await settle(2000);
    }
    await session.wait('Boolean(document.querySelector("input"))', 40000);
    await click(fieldBy('email'));
    await session.insertText(creds.email);
    await settle(700);
    await click(smallestBy('^sign in$|^continue$|^log in$'));
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
    await click(fieldBy('password'));
    await session.insertText(creds.password);
    await settle(700);
    await click(smallestBy('^sign in$|^log in$|^continue$'));
    await session.wait('!location.pathname.startsWith("/welcome")', 90000);
  }
  await session.goto(origin + '/objects/people');
  await session.wait('Boolean(document.querySelector("table, [class*=table], [class*=record]"))', 60000);
  await settle(6000);

  await act('command-menu-button', () => click(smallestBy('^command menu$')));
  await act('command-menu-meta-k', async () => {
    await key('k', 'KeyK', 75, 4);
    return 'meta+k';
  });
  await act('row-click', () => click(smallestBy('^bob diaz$|bob diaz')));
  await act('row-hover-ellipsis', async () => {
    const row = await session.evaluate(smallestBy('bob diaz'));
    if (row) {
      const { x, y } = JSON.parse(row);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      await settle(700);
    }
    return await click(smallestBy('more options|^actions|ellipsis'));
  });
  await act('add-new', () => click(smallestBy('^add new$|^new record$|^\\+ new$')));
  await act('hotkey-n', async () => {
    await key('n', 'KeyN', 78, 0);
    return 'n';
  });
  await act('search-input', () => click(smallestBy('^search')));
  await act('filter', () => click(smallestBy('^filter$')));
  await act('options', () => click(smallestBy('^options$')));
  await act('cell-email', () => click(smallestBy('@')));
  writeFileSync(`${outDir}/${out}.json`, JSON.stringify(report, null, 2));
  for (const [name, step] of Object.entries(report.steps)) {
    process.stdout.write(`[${name}] trigger=${step.trigger} appeared=${step.appeared?.appearedCount ?? '-'}\n`);
    for (const chain of step.appeared?.roots ?? []) {
      const head = chain[0];
      process.stdout.write(`   ROOT <${head.tag}[${head.role ?? ''}] '${head.cls}'> ${head.rect.join(',')} pos=${head.pos} z=${head.z} r=${head.radius} bg=${head.bg} blur=${head.blur} attrs=${JSON.stringify(head.attrs)}\n`);
      for (const link of chain.slice(1, 3)) {
        process.stdout.write(`        ^ <${link.tag}[${link.role ?? ''}] '${link.cls}'> ${link.rect.join(',')} pos=${link.pos} r=${link.radius} bg=${link.bg} blur=${link.blur}\n`);
      }
    }
    for (const cand of step.dump.candidates) {
      const head = cand.top[0];
      process.stdout.write(`   ${head.tag}[${head.role ?? ''}] '${head.cls}' ${head.rect.join(',')} pos=${head.pos} z=${head.z} r=${head.radius} bg=${head.bg} blur=${head.blur}\n`);
    }
  }
  process.stdout.write(`${outDir}/${out}.json\n`);
} finally {
  await session.close();
}
