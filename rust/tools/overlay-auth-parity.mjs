import { readFileSync } from 'node:fs';
import { mkdir, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, ...rest] = arg.replace(/^--/, '').split('=');
    return [flag, rest.join('=')];
  }),
);

const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const DPR = Number(args.dpr ?? 2);
const DIR = args.dir ?? 'rust/parity/overlays';
const SIDES = {
  reference: {
    origin: args['ref-origin'] ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001',
    mode: 'ref',
    creds: process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json',
  },
  port: {
    origin: args['port-origin'] ?? 'http://127.0.0.1:3131',
    mode: 'port',
    token: args['port-token'] ?? '/tmp/nudge-token-shell-e2e.json',
  },
};
const WANT = (args.surfaces ?? '').split(',').filter(Boolean);

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const SURFACES = [
  {
    name: 'menu-workspace',
    kind: 'menu',
    trigger: 'workspace',
    start: { ref: '[role="menu"]', port: '.t-menu-root, .t-popover-content' },
  },
  {
    name: 'menu-options',
    kind: 'menu',
    trigger: 'options',
    start: { ref: '[role="listbox"], [role="menu"]', port: '.t-menu-root' },
  },
  {
    name: 'menu-column-header',
    kind: 'menu',
    triggerSel: { ref: 'th[aria-haspopup="menu"], [aria-haspopup="menu"]', port: 'th[aria-haspopup="menu"], [aria-haspopup="menu"]' },
    start: { ref: '[role="menu"]', port: '.t-menu-root, .t-popover-content' },
  },
  {
    name: 'popover-sort',
    kind: 'popover',
    trigger: 'sort',
    start: { ref: '[role="dialog"]', port: '.t-popover-content, .record-sort-bar' },
  },
  {
    name: 'popover-filter',
    kind: 'popover',
    trigger: 'filter',
    start: { ref: '[role="listbox"]', port: '.t-popover-content, .record-filter-bar' },
  },
  {
    name: 'dialog-add-column',
    kind: 'dialog',
    triggerSel: { ref: '[aria-label="Add column"]', port: '[aria-label="Add column"]' },
    start: { ref: '[role="dialog"], [role="listbox"]', port: '.t-dialog-popup, .t-popover-content, .t-menu-root' },
  },
  {
    name: 'dialog-aggregate',
    kind: 'dialog',
    trigger: 'calculate',
    start: { ref: '[role="dialog"], [role="listbox"]', port: '.t-dialog-popup, .t-popover-content, .t-menu-root' },
  },
  {
    name: 'panel-command-menu',
    kind: 'panel',
    triggerSel: { ref: '[aria-label="Command Menu"]', port: '[aria-label="Command Menu"]' },
    start: { ref: '[data-side-panel]', port: '.command-menu-panel' },
  },
  {
    name: 'panel-record-search',
    kind: 'panel',
    triggerSel: { ref: '[aria-label="Search"]', port: '[aria-label="Search"]' },
    start: { ref: '[class*="positioner"], [role="listbox"]', port: '.command-menu-panel, .command-menu-filter-popup' },
  },
  {
    name: 'panel-side-panel',
    kind: 'panel',
    trigger: 'row',
    start: { ref: '[data-side-panel]', port: '.record-side-panel-shell, [data-side-panel]' },
  },
];

const STYLE_KEYS = [
  'position', 'z-index', 'border-radius', 'corner-shape', 'border-top-width', 'border-top-color',
  'background-color', 'box-shadow', 'backdrop-filter', 'padding', 'gap', 'min-height', 'max-height',
  'height', 'width', 'font-family', 'font-size', 'font-weight', 'line-height', 'color', 'opacity',
  'visibility', 'display', 'overflow-y', 'transform', 'transition-property', 'transition-duration',
  'transition-timing-function',
];

const facetFn = `
  const PX = (n) => Math.round(n * 100) / 100;
  const KEYS = ${JSON.stringify(STYLE_KEYS)};
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) }; };
  const style = (el) => {
    const s = getComputedStyle(el);
    const out = {};
    for (const key of KEYS) out[key] = s.getPropertyValue(key);
    return out;
  };
  const node = (el) => el ? {
    tag: el.tagName,
    role: el.getAttribute('role'),
    cls: (el.getAttribute('class') || '').split(/\\s+/).slice(0, 4).join(' '),
    data: Object.fromEntries([...el.attributes].filter((a) => a.name.startsWith('data-')).map((a) => [a.name, a.value])),
    text: (el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 60),
    rect: box(el),
    style: style(el),
  } : null;
  const visible = (el) => {
    const st = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return r.width > 40 && r.height > 24 && st.visibility !== 'hidden'
      && st.display !== 'none' && parseFloat(st.opacity) > 0.02;
  };
  const candidates = (startSel) => startSel
    .split(',')
    .flatMap((sel) => [...document.querySelectorAll(sel.trim())])
    .filter(visible);
  const leafOf = (startSel) => {
    const matches = candidates(startSel);
    return matches.length ? matches[matches.length - 1] : null;
  };
  const chainOf = (leaf) => {
    const chain = [];
    let el = leaf;
    while (el && el !== document.body && chain.length < 6) {
      chain.push(node(el));
      const parent = el.parentElement;
      if (!parent || parent === document.body) break;
      const pr = parent.getBoundingClientRect();
      const cr = el.getBoundingClientRect();
      if (getComputedStyle(parent).position === 'fixed' || Math.abs(pr.width - cr.width) > 40 || Math.abs(pr.height - cr.height) > 40) {
        chain.push(node(parent));
        break;
      }
      el = parent;
    }
    return chain;
  };
  const painted = (el) => {
    const s = getComputedStyle(el);
    return s.backgroundColor !== 'rgba(0, 0, 0, 0)' || s.boxShadow !== 'none' || parseFloat(s.borderRadius) > 0;
  };
  const containerOf = (leaf) => {
    let host = leaf;
    let positionedHost = null;
    while (host && host !== document.body) {
      const pos = getComputedStyle(host).position;
      if (pos === 'fixed' || pos === 'absolute') { positionedHost = host; break; }
      host = host.parentElement;
    }
    if (!positionedHost) return leaf;
    let el = leaf;
    while (el && el !== positionedHost) {
      if (painted(el)) return el;
      el = el.parentElement;
    }
    return painted(positionedHost) ? positionedHost : leaf;
  };
  const hostKind = (leaf) => {
    const portal = leaf.closest('[data-floating-ui-portal], [data-floating-ui-viewport]');
    if (portal) return portal.hasAttribute('data-floating-ui-portal') ? 'floating-ui-portal' : 'floating-ui-viewport';
    const top = [...document.querySelectorAll('body > div')].find((el) => el.contains(leaf));
    return top ? 'body-div.' + (top.getAttribute('class') || 'unnamed').split(' ')[0].slice(0, 30) : 'inline';
  };
  const mounted = (startSel) => startSel
    .split(',')
    .flatMap((sel) => [...document.querySelectorAll(sel.trim())]);
  const panelOf = (root) => {
    if (painted(root)) return root;
    const rb = root.getBoundingClientRect();
    let frontier = [...root.children];
    for (let depth = 0; depth < 4 && frontier.length; depth += 1) {
      for (const child of frontier) {
        const r = child.getBoundingClientRect();
        if (r.width < rb.width * 0.5 || r.height < Math.min(rb.height, 60) * 0.5) continue;
        if (painted(child)) return child;
      }
      frontier = frontier.flatMap((el) => [...el.children]);
    }
    return root;
  };
`;

const measureExpr = (startSel) => `(() => {
  ${facetFn}
  const leaf = leafOf(${JSON.stringify(startSel)});
  if (!leaf) return { found: false, selector: ${JSON.stringify(startSel)}, mounted: mounted(${JSON.stringify(startSel)}).length };
  const root = containerOf(leaf);
  const panel = panelOf(root);
  const chain = chainOf(panel);
  const surface = node(panel);
  const positioner = chain.find((n) => n.style.position === 'fixed') ?? chain[chain.length - 1];
  const itemSel = '[role="menuitem"],[role="option"],[role="menuitemradio"],.t-menu-item,.command-menu-filter-option';
  const items = [...panel.querySelectorAll(itemSel)].slice(0, 3).map(node);
  const itemCount = panel.querySelectorAll(itemSel).length;
  const headings = [...panel.querySelectorAll('[role="heading"],h1,h2,h3,h4,[class*="heading"],[class*="section"],[class*="groupLabel"],[class*="label"]')]
    .slice(0, 3).map((el) => ({
      tag: el.tagName,
      text: (el.textContent || '').trim().slice(0, 40),
      style: (({ fontFamily, fontSize, fontWeight, color, padding, textTransform, letterSpacing }) => ({ fontFamily, fontSize, fontWeight, color, padding, textTransform, letterSpacing }))(getComputedStyle(el)),
    }));
  const backdrop = [...document.querySelectorAll('body *')].filter((el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return s.position === 'fixed' && r.width >= innerWidth * 0.95 && r.height >= innerHeight * 0.95
      && s.backgroundColor !== 'rgba(0, 0, 0, 0)' && el !== root && !el.contains(root);
  }).slice(0, 2).map(node);
  const active = document.activeElement;
  return {
    found: true,
    url: location.pathname,
    counts: {
      matched: mounted(${JSON.stringify(startSel)}).length,
      visible: candidates(${JSON.stringify(startSel)}).length,
    },
    hostKind: hostKind(leaf),
    leaf: node(leaf),
    container: node(root),
    chainDepth: chain.length,
    surface,
    positioner,
    outer: chain[chain.length - 1],
    items,
    itemCount,
    headings,
    backdrop,
    hiddenBackground: {
      inert: document.querySelectorAll('[inert]').length,
      ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
      bodyOverflow: getComputedStyle(document.body).overflow,
    },
    focus: {
      tag: active ? active.tagName : null,
      inside: root && active ? root.contains(active) : false,
      cls: active ? (active.getAttribute('class') || '').slice(0, 60) : null,
    },
    viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio },
  };
})()`;

const TRIGGERS = {
  workspace: 'MMy Workspace|^\\s*[A-Z]?[\\w ]*Workspace\\s*$',
  options: '^\\s*options\\s*$',
  column: '^name',
  sort: '^\\s*sort\\s*$',
  filter: '^\\s*filters?\\s*$',
  create: '^\\+?\\s*new$|^add new$|^\\+\\s*new|create record',
  command: '^command menu$|^search',
  calculate: '^\\s*calculate\\s*$',
  row: 'Bob Diaz',
};

function findTrigger(matcher) {
  return `(() => {
    const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
    const nodes = [...document.querySelectorAll('button,[role="button"],th,[data-testid],a,div,span')]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 6 && r.height > 6 && r.y < innerHeight; });
    const area = (el) => { const r = el.getBoundingClientRect(); return r.width * r.height; };
    const tier = (el) => (el.matches('button,[role="button"],a[href],[aria-haspopup],input[type="button"],summary,th') ? 0 : 1);
    const node = nodes
      .filter((el) => {
        const label = (el.getAttribute('aria-label') || el.textContent || '').replace(/\\s+/g, ' ').trim();
        return label.length < 60 && rx.test(label);
      })
      .sort((a, b) => tier(a) - tier(b) || area(a) - area(b))[0];
    if (!node) return null;
    node.scrollIntoView({ block: 'center', inline: 'center' });
    const r = node.getBoundingClientRect();
    return JSON.stringify({ label: (node.getAttribute('aria-label') || node.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`;
}

function findTriggerSel(sel) {
  return `(() => {
    const nodes = [...document.querySelectorAll(${JSON.stringify(sel)})]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 6 && r.height > 6; })
      .sort((a, b) => {
        const area = (el) => { const r = el.getBoundingClientRect(); return r.width * r.height; };
        const tier = (el) => (el.matches('button,[role="button"],a[href],[aria-haspopup],summary,th') ? 0 : 1);
        return tier(a) - tier(b) || area(a) - area(b);
      });
    const node = nodes[0];
    if (!node) return null;
    node.scrollIntoView({ block: 'center', inline: 'center' });
    const r = node.getBoundingClientRect();
    return JSON.stringify({ label: (node.getAttribute('aria-label') || node.textContent || 'selector').replace(/\\s+/g, ' ').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`;
}

async function runSide(sideName, config) {
  const session = await openSession({ width: WIDTH, height: HEIGHT, port: Number(args.port ?? 9540) });
  const out = {
    side: sideName,
    origin: config.origin,
    mode: config.mode,
    viewport: { width: WIDTH, height: HEIGHT, deviceScaleFactor: DPR },
    capturedAt: new Date().toISOString(),
    surfaces: {},
  };
  try {
    await session.goto(config.origin + '/welcome');
    await session.wait('document.readyState === "complete"', 40000);
    await settle(2500);
    if (config.mode === 'port') {
      const seeded = JSON.parse(readFileSync(config.token, 'utf8'));
      await session.storage({
        'nudge.token': seeded.token,
        'nudge.workspaceId': seeded.workspaceId,
        'nudge.serverUrl': seeded.origin ?? config.origin,
      });
      await session.goto(config.origin + '/objects/people');
      await session.wait('Boolean(document.querySelector("[class*=record], table, [class*=grid]"))', 90000);
      await settle(4000);
    } else {
      const creds = JSON.parse(readFileSync(config.creds, 'utf8'));
      const gate = `([...document.querySelectorAll('button,a,div,span,p')].filter((e) => /^continue$/i.test((e.textContent || '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
      const pointOf = (elExpr) => `(() => { const el = ${elExpr}; if (!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({ label: (el.textContent || '').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`;
      const click = async (desc) => {
        const raw = await session.evaluate(desc);
        if (!raw) return null;
        const { label, x, y } = JSON.parse(raw);
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
        return label;
      };
      if (await session.evaluate(`Boolean(${gate})`)) await click(pointOf(gate));
      await settle(2000);
      await session.wait('Boolean(document.querySelector("input"))', 40000);
      await click(pointOf('([...document.querySelectorAll("input")].find((i) => /email/i.test(i.placeholder || "")) || document.querySelector("input"))'));
      await session.insertText(creds.email);
      await settle(800);
      await click(pointOf(`([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent || '')))`));
      await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
      await click(pointOf('document.querySelector("input[type=password]")'));
      await session.insertText(creds.password);
      await settle(800);
      await click(pointOf(`([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent || '')))`));
      await session.wait('!location.pathname.startsWith("/welcome")', 90000);
      await settle(3000);
    }
    await session.goto(config.origin + '/objects/people');
    await session.wait('Boolean(document.querySelector("input, [class*=search]"))', 60000);
    await settle(6000);
    out.authedUrl = await session.evaluate('location.href');
    out.theme = await session.evaluate('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');

    const clickAt = async (desc) => {
      const raw = await session.evaluate(desc);
      if (!raw) return null;
      const { label, x, y } = JSON.parse(raw);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
      return label;
    };
    const pressKey = async (key, code, vk, modifiers) => {
      for (const type of ['keyDown', 'keyUp']) {
        await session.cdp('Input.dispatchKeyEvent', { type, key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers });
      }
      await settle(400);
    };
    const dismiss = async () => {
      await pressKey('Escape', 'Escape', 27, 0);
      await settle(600);
    };

    for (const surface of SURFACES) {
      if (WANT.length && !WANT.includes(surface.name)) continue;
      const attempts = [];
      if (surface.triggerSel) attempts.push(['selector', findTriggerSel(surface.triggerSel[config.mode])]);
      if (surface.trigger === 'command') {
        attempts.push(['text', findTrigger(TRIGGERS.command)]);
        attempts.push(['hotkey', null]);
      } else if (surface.trigger) {
        attempts.push(['text', findTrigger(TRIGGERS[surface.trigger] ?? surface.trigger)]);
      }
      if (surface.fallback) attempts.push(['fallback', findTrigger(surface.fallback)]);
      const nonPanel = new Set(['SELECT', 'OPTION', 'INPUT', 'TEXTAREA', 'BUTTON', 'SVG', 'PATH', 'SPAN', 'LI']);
      let measurement = null;
      for (const [via, expr] of attempts) {
        let opened = null;
        if (via === 'hotkey') {
          await pressKey('k', 'KeyK', 75, 4);
          opened = 'meta+k';
        } else {
          opened = await clickAt(expr);
          if (!opened) continue;
        }
        await settle(900);
        measurement = await session.evaluate(measureExpr(surface.start[config.mode]));
        measurement.trigger = opened;
        measurement.triggerVia = via;
        const visible = measurement.counts?.visible ?? 0;
        if (visible > 0 && !nonPanel.has(measurement.container?.tag)) break;
        await dismiss();
      }
      measurement ??= await session.evaluate(measureExpr(surface.start[config.mode]));
      if (surface.name === 'panel-command-menu') {
        measurement.query = await session.evaluate(`(() => {
          const panel = document.querySelector(${JSON.stringify(config.mode === 'port' ? '.command-menu-panel' : 'body > div:last-child')}) || document.body;
          return [...panel.querySelectorAll('[role="option"],[role="menuitem"],[class*="commandMenu"], li')]
            .map((el) => (el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 60)).filter(Boolean).slice(0, 40);
        })()`);
      }
      out.surfaces[surface.name] = measurement;
      const png = await session.tab.screenshot();
      await writeFile(`${DIR}/${args.out}-${surface.name}-${sideName}.png`, png);
      await dismiss();
      measurement.afterDismiss = await session.evaluate(`(() => {
        ${facetFn}
        const matches = candidates(${JSON.stringify(surface.start[config.mode])});
        return {
          visible: matches.length,
          mounted: mounted(${JSON.stringify(surface.start[config.mode])}).length,
          inert: document.querySelectorAll('[inert]').length,
          ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
          bodyOverflow: getComputedStyle(document.body).overflow,
        };
      })()`);
      if (measurement.afterDismiss.visible > 0) {
        await pressKey('Escape', 'Escape', 27, 0);
        await settle(500);
        measurement.cleanup = 'second-escape';
      }
    }
    await mkdir(DIR, { recursive: true });
    await writeFile(`${DIR}/${args.out}-${sideName}.json`, JSON.stringify(out, null, 2));
  } finally {
    await session.close();
  }
  return out;
}

const sides = (args.sides ?? 'reference,port').split(',');
const results = {};
for (const side of sides) {
  results[side] = await runSide(side, SIDES[side]);
  process.stdout.write(`[${side}] theme=${results[side].theme} surfaces=${Object.entries(results[side].surfaces)
    .map(([name, m]) => `${name}:${m.found ? `${m.surface?.tag}/${m.itemCount ?? 0}` : 'missing'}`).join(' ')}\n`);
}
if (sides.length === 2) {
  const pair = {
    capturedAt: new Date().toISOString(),
    viewport: { width: WIDTH, height: HEIGHT, deviceScaleFactor: DPR },
    reference: { origin: results.reference.origin, theme: results.reference.theme, url: results.reference.authedUrl },
    port: { origin: results.port.origin, theme: results.port.theme, url: results.port.authedUrl },
    surfaces: {},
  };
  const names = new Set([...Object.keys(results.reference.surfaces), ...Object.keys(results.port.surfaces)]);
  let totalDeltas = 0;
  for (const name of names) {
    const entry = diffSurface(results.reference.surfaces[name], results.port.surfaces[name]);
    pair.surfaces[name] = entry;
    totalDeltas += entry.deltas.length;
    process.stdout.write(`${name.padEnd(22)} present=${entry.present ? 'both' : entry.onlyOn} deltas=${entry.deltas.length}\n`);
    for (const delta of entry.deltas) {
      process.stdout.write(`   ${delta.path}: ref=${JSON.stringify(delta.reference)} port=${JSON.stringify(delta.nudge)}\n`);
    }
  }
  pair.totalDeltas = totalDeltas;
  await writeFile(`${DIR}/${args.out}-pair.json`, JSON.stringify(pair, null, 2));
  process.stdout.write(`total facet deltas: ${totalDeltas}\n${DIR}/${args.out}-pair.json\n`);
}

function facetRows(measurement) {
  if (!measurement || !measurement.found) return null;
  const surface = measurement.surface ?? {};
  const style = surface.style ?? {};
  const rect = surface.rect ?? {};
  const rows = {
    'container.tag': surface.tag,
    'container.role': surface.role,
    'container.position': style.position,
    'container.zIndex': style['z-index'],
    'container.radius': style['border-radius'],
    'container.cornerShape': style['corner-shape'],
    'container.border': `${style['border-top-width']} ${style['border-top-color']}`,
    'container.background': style['background-color'],
    'container.shadow': style['box-shadow'],
    'container.backdropFilter': style['backdrop-filter'],
    'container.padding': style.padding,
    'container.gap': style.gap,
    'container.fontSize': style['font-size'],
    'container.fontFamily': style['font-family'],
    'container.color': style.color,
    'container.overflowY': style['overflow-y'],
    'container.transition': `${style['transition-property']} ${style['transition-duration']} ${style['transition-timing-function']}`,
    'container.width': rect.w,
    'container.height': rect.h,
    'container.x': rect.x,
    'container.y': rect.y,
    'host.kind': measurement.hostKind,
    'items.count': measurement.itemCount,
    'items.radius': measurement.items?.[0]?.style?.['border-radius'],
    'items.padding': measurement.items?.[0]?.style?.padding,
    'items.fontSize': measurement.items?.[0]?.style?.['font-size'],
    'items.color': measurement.items?.[0]?.style?.color,
    'items.height': measurement.items?.[0]?.rect?.h,
    'focus.inside': measurement.focus?.inside,
    'focus.tag': measurement.focus?.tag,
    'background.inert': measurement.hiddenBackground?.inert,
    'background.ariaHidden': measurement.hiddenBackground?.ariaHidden,
    'background.bodyOverflow': measurement.hiddenBackground?.bodyOverflow,
    'dismiss.visible': measurement.afterDismiss?.visible,
    'dismiss.mounted': measurement.afterDismiss?.mounted,
  };
  return Object.fromEntries(Object.entries(rows).filter(([, value]) => value !== undefined));
}

function diffSurface(reference, port) {
  const refRows = facetRows(reference);
  const portRows = facetRows(port);
  if (!refRows || !portRows) {
    return {
      present: false,
      onlyOn: refRows ? 'reference' : portRows ? 'port' : 'neither',
      reference: reference?.trigger ?? null,
      port: port?.trigger ?? null,
      facets: { reference: refRows, port: portRows },
      deltas: [{ path: 'surface.present', reference: Boolean(refRows), nudge: Boolean(portRows) }],
    };
  }
  const deltas = [];
  for (const path of new Set([...Object.keys(refRows), ...Object.keys(portRows)])) {
    const left = refRows[path];
    const right = portRows[path];
    if (typeof left === 'number' && typeof right === 'number') {
      const tolerance = path.startsWith('container.x') || path.startsWith('container.y') ? 4 : 1;
      if (Math.abs(left - right) > tolerance) deltas.push({ path, reference: left, nudge: right, delta: Math.round((right - left) * 100) / 100 });
    } else if (left !== right) {
      deltas.push({ path, reference: left, nudge: right });
    }
  }
  return { present: true, onlyOn: 'both', facets: { reference: refRows, port: portRows }, deltas };
}

