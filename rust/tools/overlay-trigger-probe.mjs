import { readFileSync } from 'node:fs';
import { openSession, saveCapture } from './ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, value] = arg.split('=');
    return flag.startsWith('--') ? [flag.slice(2), value] : [null, null];
  }),
);

const origin = args.origin ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001';
const mode = args.mode ?? 'ref';
const tokenFile = args['token-file'];
const out = args.out ?? `overlay-probe-${mode}`;
const width = Number(args.width ?? 1440);
const height = Number(args.height ?? 900);
const outDir = args.dir ?? '/tmp';

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const overlayShape = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const pick = (el) => {
    const s = getComputedStyle(el);
    return {
      tag: el.tagName,
      role: el.getAttribute('role'),
      cls: (el.getAttribute('class') || '').slice(0, 160),
      ariaModal: el.getAttribute('aria-modal'),
      radius: s.borderRadius,
      cornerShape: s.getPropertyValue('corner-shape'),
      border: s.border,
      bg: s.backgroundColor,
      shadow: (s.boxShadow || '').slice(0, 80),
      blur: (s.backdropFilter || '').slice(0, 60),
      transition: (s.transition || '').slice(0, 90),
      padding: s.padding,
      fontSize: s.fontSize,
      color: s.color,
      rect: box(el),
    };
  };
  const panels = [...document.querySelectorAll('[role="dialog"],[role="menu"],[role="alertdialog"],[data-floating-ui-floating="true"]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 24; });
  const backdrops = [...document.querySelectorAll('body > div *')].filter((el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return s.position === 'fixed' && r.width >= innerWidth * 0.9 && r.height >= innerHeight * 0.9
      && s.backgroundColor !== 'rgba(0, 0, 0, 0)';
  }).slice(0, 3).map(pick);
  const positioned = [...document.querySelectorAll('body *')].filter((el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return s.position === 'fixed' && r.width > 40 && r.height > 24;
  }).slice(0, 8).map((el) => {
    const s = getComputedStyle(el);
    return {
      tag: el.tagName,
      role: el.getAttribute('role'),
      cls: (el.getAttribute('class') || '').slice(0, 120),
      data: Object.fromEntries([...el.attributes].filter((a) => a.name.startsWith('data-')).map((a) => [a.name, a.value])),
      radius: s.borderRadius,
      z: s.zIndex,
      opacity: s.opacity,
      visibility: s.visibility,
      display: s.display,
      rect: box(el),
    };
  });
  const inert = [...document.querySelectorAll('[inert],[aria-hidden="true"]')].length;
  return {
    url: location.pathname,
    panelCount: panels.length,
    panels: panels.map(pick).slice(0, 4),
    positioned,
    backdrops,
    hiddenBackgroundNodes: inert,
    portalParents: [...document.querySelectorAll('body > div')].map((el) => ({
      cls: (el.getAttribute('class') || '').slice(0, 60),
      children: el.children.length,
    })).slice(-6),
  };
})()`;

const triggerBy = (matcher, scope) => `(() => {
  const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
  const root = ${scope ? `document.querySelector(${JSON.stringify(scope)})` : 'document'};
  if (!root) return null;
  const node = [...root.querySelectorAll('button,[role="button"],[role="gridcell"] div,th,span')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 4 && r.height > 4; })
    .find((el) => rx.test((el.textContent || '').trim()) || rx.test(el.getAttribute('aria-label') || ''));
  if (!node) return null;
  node.scrollIntoView({ block: 'center', inline: 'center' });
  const r = node.getBoundingClientRect();
  return JSON.stringify({ label: (node.textContent || node.getAttribute('aria-label') || '').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

const coordsOf = (elExpr) => `(() => {
  const el = ${elExpr};
  if (!el) return null;
  el.scrollIntoView({ block: 'center', inline: 'center' });
  const r = el.getBoundingClientRect();
  return JSON.stringify({
    label: (el.textContent || el.getAttribute('aria-label') || '').trim().slice(0, 40),
    x: r.x + r.width / 2,
    y: r.y + r.height / 2,
  });
})()`;

const session = await openSession({ width, height, port: Number(args.port ?? 9533) });
const report = { origin, mode, viewport: { width, height }, surfaces: {} };

async function realClick(desc) {
  const raw = await session.evaluate(desc);
  if (!raw) return null;
  const { label, x, y } = JSON.parse(raw);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
  return label;
}

async function pressEscape() {
  await pressKey('Escape', 'Escape', 27, 0);
}

async function pressKey(key, code, vk, modifiers) {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', {
      type,
      key,
      code,
      windowsVirtualKeyCode: vk,
      nativeVirtualKeyCode: vk,
      modifiers,
      ...(type === 'keyDown' && key === 'Enter' ? { text: '\r' } : {}),
    });
  }
  await settle(500);
}

async function probe(name, trigger, opts = {}) {
  if (opts.before) {
    await session.evaluate(opts.before);
    await settle(opts.beforeSettle ?? 700);
  }
  const label = opts.open ? await opts.open() : await realClick(trigger);
  if (!label) {
    report.surfaces[name] = { trigger: 'MISSING', shape: null };
    return;
  }
  await settle(opts.settle ?? 900);
  const shape = await session.evaluate(overlayShape);
  report.surfaces[name] = { trigger: label, shape };
  await saveCapture(
    { ...shape, capture: { name }, screenshot: await session.tab.screenshot() },
    `${out}-${name}`,
    outDir,
  );
  if (opts.keepOpen) return;
  await pressEscape();
}

try {
  await session.goto(origin + '/welcome');
  await session.wait('document.readyState === "complete"', 40000);
  await settle(2500);
  if (mode === 'port') {
    const seeded = JSON.parse(readFileSync(tokenFile ?? '/tmp/nudge-token-shell-e2e.json', 'utf8'));
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? origin,
    });
    await session.goto(origin + '/objects/people');
    await session.wait('Boolean(document.querySelector("table, [class*=table], [class*=record]"))', 60000);
    await settle(4000);
  } else {
    const gate = `([...document.querySelectorAll('button,a,div,span,p')].filter((e) => /^continue$/i.test((e.textContent || '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await session.evaluate(`Boolean(${gate})`)) {
      await realClick(coordsOf(gate));
      await settle(2000);
    }
    const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
    const signin = coordsOf(`([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent || '')))`);
    await session.wait('Boolean(document.querySelector("input"))', 40000);
    await realClick(coordsOf('([...document.querySelectorAll("input")].find((i) => /email/i.test(i.placeholder || "")) || document.querySelector("input"))'));
    await session.insertText(creds.email);
    await settle(800);
    await realClick(signin);
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
    await realClick(coordsOf('document.querySelector("input[type=password]")'));
    await session.insertText(creds.password);
    await settle(800);
    await realClick(signin);
    await session.wait('!location.pathname.startsWith("/welcome")', 90000);
    await settle(4000);
  }
  report.authedUrl = await session.evaluate('location.href');
  report.theme = await session.evaluate('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');

  await session.goto(origin + '/objects/people');
  await session.wait('Boolean(document.querySelector("input, [class*=search]"))', 60000);
  await settle(6000);

  report.controls = await session.evaluate(`(() => {
    const nodes = [...document.querySelectorAll('button,[role="button"],a[href^="/settings"]')]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 2 && r.height > 2; });
    return nodes.map((el) => ({
      tag: el.tagName,
      text: (el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 40),
      aria: el.getAttribute('aria-label'),
      haspopup: el.getAttribute('aria-haspopup'),
      x: Math.round(el.getBoundingClientRect().x),
      y: Math.round(el.getBoundingClientRect().y),
    })).slice(0, 140);
  })()`);

  await probe('toolbar-filter', triggerBy('^\\s*filters?\\s*$'));
  await probe('toolbar-sort', triggerBy('^\\s*sort\\s*$|^sort by'));
  await probe('toolbar-options', triggerBy('^\\s*options\\s*$'));
  await probe('workspace-menu', triggerBy('workspace$'));
  await probe('column-menu', triggerBy('^name'));
  await probe('search-button', triggerBy('^search$'));
  await probe('create-dialog', triggerBy('^\\+?\\s*new\\s+record|^new$|^add$|create record'));
  await probe('command-menu', null, {
    open: async () => {
      await pressKey('k', 'KeyK', 75, 4);
      return 'meta+k';
    },
    settle: 900,
  });
  await probe('search-slash', null, {
    open: async () => {
      await pressKey('/', 'Slash', 191, 0);
      return 'slash';
    },
    settle: 900,
  });
  await probe('row-ellipsis', triggerBy('^\\s*more options|^actions|ellipsis'));

  await writeFileReport();
} finally {
  await session.close();
}

async function writeFileReport() {
  const { writeFile } = await import('node:fs/promises');
  const path = `${outDir}/${out}.json`;
  await writeFile(path, JSON.stringify(report, null, 2));
  process.stdout.write(path + '\n');
  process.stdout.write('controls: ' + (report.controls ?? [])
    .filter((c) => c.text || c.aria || c.haspopup)
    .map((c) => `${c.text || c.aria || c.tag}@${c.x},${c.y}${c.haspopup ? `(${c.haspopup})` : ''}`)
    .join(' | ') + '\n');
  for (const [name, entry] of Object.entries(report.surfaces)) {
    const panel = entry.shape?.panels?.[entry.shape.panels.length - 1];
    const fixed = (entry.shape?.positioned ?? [])
      .map((p) => `${p.tag}[${p.role ?? ''}]${(p.cls || '').split(' ')[0].slice(0, 28)} ${Math.round(p.rect.w)}x${Math.round(p.rect.h)} z=${p.z} r=${p.radius}`)
      .join(' ; ');
    process.stdout.write(
      `[${name}] trigger=${entry.trigger} panels=${entry.shape?.panelCount ?? '-'} `
      + `${panel ? `role=${panel.role} cls="${panel.cls.slice(0, 40)}" r=${panel.radius}/${panel.cornerShape} bg=${panel.bg} tr=${panel.transition.slice(0, 40)}` : ''}\n`
      + `      fixed: ${fixed || '-'}\n`,
    );
  }
}
