import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const FILL = process.env.CAPTURE_FILL;
const SUBMIT_EMPTY = process.env.CAPTURE_SUBMIT_EMPTY === '1';

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
if (SUBMIT_EMPTY && TARGET !== 'nudge') {
  throw new Error('CAPTURE_SUBMIT_EMPTY is refused on non-nudge targets: the reference DB is read-only');
}
if (TARGET === 'nudge' && !TOKEN_FILE) throw new Error('CAPTURE_TOKEN_FILE is required for the nudge target');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(250);
  }
  return false;
};

const centerOf = async (session, expr) => await session.evaluate(`(() => {
  const el = ${expr};
  if (!el) return null;
  el.scrollIntoView({ block: 'center', inline: 'center' });
  const r = el.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) return null;
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
})()`);

const clickAt = async (session, pt) => {
  await session.evaluate(`(() => {
    const target = document.elementFromPoint(${JSON.stringify(pt.x)}, ${JSON.stringify(pt.y)});
    if (!target) return;
    const opts = { bubbles: true, cancelable: true, view: window, clientX: ${JSON.stringify(pt.x)}, clientY: ${JSON.stringify(pt.y)}, button: 0 };
    target.dispatchEvent(new PointerEvent('pointerover', opts));
    target.dispatchEvent(new MouseEvent('mouseover', opts));
    target.dispatchEvent(new PointerEvent('pointerdown', opts));
    target.dispatchEvent(new MouseEvent('mousedown', opts));
    target.dispatchEvent(new PointerEvent('pointerup', opts));
    target.dispatchEvent(new MouseEvent('mouseup', opts));
    target.dispatchEvent(new MouseEvent('click', opts));
    target.click?.();
  })()`);
};

const clickExpr = async (session, expr) => {
  const pt = await centerOf(session, expr);
  if (!pt) return false;
  await clickAt(session, pt);
  return true;
};

const ADD_NEW_EXPR = `(() => {
  const nodes = [...document.querySelectorAll('button, [role=button], span, a')].filter((el) => !el.closest('[role=dialog]'));
  const hit = nodes.filter((el) => /^add new$/i.test([...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim()));
  return hit.sort((a, b) => a.children.length - b.children.length)[0] ?? null;
})()`;

const CREATE_BUTTON_EXPR = `[data-testid=record-creation-form-create-button], .record-creation-form-create-button`;

const ROOT_EXPR = `(() => {
  const dialogs = [...document.querySelectorAll('[role=dialog]')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 200 && r.height > 200 && !el.querySelector('[data-testid=record-creation-form-create-button]') ? r.width * r.height > 0 : true;
  });
  const createDialog = dialogs.find((el) => el.querySelector('input:not([type=search]), textarea')) ?? null;
  const panel = document.querySelector('[data-side-panel] ' + ${JSON.stringify(CREATE_BUTTON_EXPR)})
    ? document.querySelector('[data-side-panel]')
    : (document.querySelector('.side-panel [data-testid*=record-creation], aside [data-testid*=record-creation]')?.closest('aside')?.parentElement ?? null);
  const root = createDialog ?? panel;
  if (!root) return null;
  if (root !== createDialog) return root;
  let node = root;
  let overlay = root;
  while (node.parentElement && node.parentElement !== document.body) {
    node = node.parentElement;
    const r = node.getBoundingClientRect();
    const s = getComputedStyle(node);
    if (s.position === 'fixed' && r.width >= window.innerWidth * 0.9 && r.height >= window.innerHeight * 0.9) overlay = node;
  }
  return overlay;
})()`;

const FORM_OPEN = `(() => {
  const root = ${ROOT_EXPR};
  if (!root) return false;
  const fields = root.querySelectorAll('input:not([type=search]), textarea, select, [role=combobox]');
  return fields.length > 0 || Boolean(root.querySelector(${JSON.stringify(CREATE_BUTTON_EXPR)}));
})()`;

const session = await openSession({
  port: 9700 + (process.pid % 80),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

const media = THEME === 'dark' ? 'dark' : 'light';
await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: media }],
});

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000);
    await delay(4000);
    const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await clickExpr(session, gate)) await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    const emailExpr = `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`;
    await clickExpr(session, emailExpr);
    await session.insertText(creds.email);
    await delay(700);
    const submitExpr = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await clickExpr(session, submitExpr);
    await delay(2000);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await clickExpr(session, submitExpr);
      await delay(2000);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await clickExpr(session, `document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await clickExpr(session, submitExpr);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const gridReady = await wait(async () => await session.evaluate(
    'document.querySelectorAll(\'[data-testid^="row-id-"], [data-testid*=editable-cell], table tbody tr, [role=row], .record-row\').length > 0',
  ), 90000);
  await session.settle(2500);

  const triggerProbe = JSON.parse(await session.evaluate(`(() => {
    const nodes = [...document.querySelectorAll('button, [role=button]')].filter((el) => {
      const r = el.getBoundingClientRect();
      return r.width > 0 && r.height > 0;
    });
    return JSON.stringify(nodes.slice(0, 300).map((el) => {
      const r = el.getBoundingClientRect();
      return {
        text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 40),
        aria: el.getAttribute('aria-label'),
        testid: el.getAttribute('data-testid'),
        cls: String(el.getAttribute('class') ?? '').slice(0, 60),
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      };
    }));
  })()`));

  let openedBy = null;
  if (await clickExpr(session, ADD_NEW_EXPR)) {
    openedBy = 'add-new-row';
  } else {
    const createBtn = `(() => {
      const nodes = [...document.querySelectorAll('button, [role=button]')].filter((el) => !el.closest('[role=dialog]'));
      return nodes.find((el) => /^(create|new|add)\\b/i.test((el.textContent ?? '').replace(/\\s+/g, ' ').trim())) ?? null;
    })()`;
    if (await clickExpr(session, createBtn)) openedBy = 'create-button';
  }

  let formOpen = await wait(async () => await session.evaluate(`Boolean(${FORM_OPEN})`), 20000);
  await session.settle(3000);
  formOpen = await wait(async () => await session.evaluate(`Boolean(${FORM_OPEN})`), 5000);

  if (FILL && formOpen) {
    const target = `(() => {
      const root = ${ROOT_EXPR};
      if (!root) return null;
      return root.querySelector('input:not([type=search]):not([type=checkbox]):not([type=radio]), textarea') ?? null;
    })()`;
    if (await clickExpr(session, target)) {
      await session.insertText(FILL);
      await delay(1500);
    }
  }

  const payload = await session.evaluate(`(() => {
    const root = ${ROOT_EXPR};
    if (!root) return JSON.stringify({ found: false, href: location.href, bodyText: (document.body.innerText ?? '').replace(/\\s+/g, ' ').slice(0, 600) });
    const dialog = root.matches('[role=dialog]') ? root : root.querySelector('[role=dialog]');
    const px = (n) => Math.round(n * 100) / 100;
    const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
    const PROPS = ['display','position','inset','flexDirection','alignItems','justifyContent','gap','padding','paddingInlineStart','margin','marginInlineStart','height','minHeight','maxHeight','width','fontSize','fontWeight','lineHeight','fontFamily','color','backgroundColor','borderTopWidth','borderTopStyle','borderTopColor','borderBottomWidth','borderBottomStyle','borderBottomColor','borderLeftWidth','borderLeftColor','borderInlineStartWidth','borderInlineStartColor','borderRadius','boxShadow','textTransform','letterSpacing','opacity','overflow','overflowY','cursor','boxSizing','textAlign','whiteSpace','zIndex','transform','transition','filter','backdropFilter'];
    const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const p of PROPS) o[p] = s[p]; return o; };
    const iconOf = (el) => { const svg = el.querySelector(':scope > svg, :scope > span > svg, :scope > span > span > svg'); if (!svg) return null; return { name: (svg.getAttribute('class') ?? '').replace('tabler-icon', '').trim().slice(0, 40), viewBox: svg.getAttribute('viewBox'), width: svg.getAttribute('width'), stroke: getComputedStyle(svg).stroke, strokeWidth: svg.getAttribute('stroke-width'), fill: getComputedStyle(svg).fill }; };
    const nodes = [];
    const walk = (el, depth, chain) => {
      if (depth > 16 || nodes.length > 1200) return;
      const s = getComputedStyle(el);
      if (s.display === 'none' || s.visibility === 'hidden') return;
      const direct = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.replace(/\\s+/g, ' ').trim()).join(' ').trim();
      const r = box(el);
      if (r.w === 0 && r.h === 0 && !direct) return;
      nodes.push({
        chain,
        depth,
        tag: el.tagName.toLowerCase(),
        cls: (String(el.getAttribute('class') ?? '')).split(/\\s+/).filter(Boolean).slice(0, 3).join('.'),
        role: el.getAttribute('role'),
        aria: el.getAttribute('aria-label'),
        ph: el.getAttribute('placeholder'),
        type: el.getAttribute('type'),
        testid: el.getAttribute('data-testid'),
        dataVariant: el.getAttribute('data-variant'),
        dataColor: el.getAttribute('data-color'),
        dataSize: el.getAttribute('data-size'),
        disabled: el.hasAttribute('disabled') ? 'true' : null,
        text: direct.slice(0, 90),
        leafCount: el.children.length,
        rect: r,
        style: styleOf(el),
        icon: el.children.length === 0 ? null : iconOf(el),
      });
      [...el.children].forEach((kid, i) => walk(kid, depth + 1, chain + '.' + i));
    };
    walk(root, 0, 'p');
    const themed = document.querySelector('.light, .dark') ?? document.documentElement;
    const rs = getComputedStyle(themed);
    const tokens = {};
    for (const t of ['--t-modal-size-md-width','--t-side-panel-width','--side-panel-width','--t-font-size-sm','--t-font-size-md','--t-font-weight-medium','--t-font-color-primary','--t-font-color-secondary','--t-font-color-tertiary','--t-background-secondary','--t-background-tertiary','--t-border-color-medium','--t-color-accent-primary','--t-color-blue10','--t-border-radius-md','--t-border-radius-lg']) tokens[t] = rs.getPropertyValue(t).trim();
    const scope = dialog ?? root;
    const kbdRoot = scope.querySelector('[aria-label="Command + Enter"]');
    const kbdPseudo = kbdRoot
      ? (() => {
          const b = getComputedStyle(kbdRoot, '::before');
          const a = getComputedStyle(kbdRoot, '::after');
          return { before: { content: b.content, inlineSize: b.inlineSize, width: b.width, blockSize: b.blockSize, background: b.backgroundColor, borderInlineStartWidth: b.borderInlineStartWidth, borderInlineStartColor: b.borderInlineStartColor, marginInlineEnd: b.marginInlineEnd }, after: { content: a.content, inlineSize: a.inlineSize, width: a.width, background: a.backgroundColor } };
        })()
      : null;
    const fields = [...scope.querySelectorAll('input, textarea, select, [role=combobox]')].map((el) => ({
      tag: el.tagName.toLowerCase(),
      type: el.getAttribute('type'),
      ph: el.getAttribute('placeholder'),
      value: el.value ?? null,
      cls: String(el.getAttribute('class') ?? '').slice(0, 60),
      testid: el.getAttribute('data-testid'),
      label: el.closest('label')?.innerText?.replace(/\\s+/g, ' ').trim().slice(0, 60) ?? el.getAttribute('aria-label'),
      rect: box(el),
      style: (({ fontSize, fontWeight, color, height, minHeight, padding, borderRadius, border, backgroundColor }) => ({ fontSize, fontWeight, color, height, minHeight, padding, borderRadius, border, backgroundColor }))(getComputedStyle(el)),
    }));
    const labels = [...scope.querySelectorAll('label, [class*=field-label], [data-testid*=field-label]')].map((el) => ({
      text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 50),
      tag: el.tagName.toLowerCase(),
      cls: String(el.getAttribute('class') ?? '').slice(0, 60),
      rect: box(el),
      style: (({ fontSize, fontWeight, color, lineHeight }) => ({ fontSize, fontWeight, color, lineHeight }))(getComputedStyle(el)),
    }));
    const buttons = [...scope.querySelectorAll('button')].map((el) => ({
      text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 40),
      aria: el.getAttribute('aria-label'),
      testid: el.getAttribute('data-testid'),
      disabled: el.hasAttribute('disabled'),
      variant: el.getAttribute('data-variant'),
      color: el.getAttribute('data-color'),
      size: el.getAttribute('data-size'),
      rect: box(el),
      style: (({ fontSize, fontWeight, color, backgroundColor, borderRadius, padding, height, border, gap }) => ({ fontSize, fontWeight, color, backgroundColor, borderRadius, padding, height, border, gap }))(getComputedStyle(el)),
    }));
    return JSON.stringify({
      found: true,
      href: location.href,
      viewport: { w: window.innerWidth, h: window.innerHeight },
      rootTag: root.tagName.toLowerCase(),
      rootCls: String(root.getAttribute('class') ?? '').slice(0, 200),
      rootRect: box(root),
      dialogTag: dialog ? dialog.tagName.toLowerCase() : null,
      dialogCls: dialog ? String(dialog.getAttribute('class') ?? '').slice(0, 200) : null,
      dialogRect: dialog ? box(dialog) : null,
      dialogStyle: dialog ? styleOf(dialog) : null,
      tokens,
      kbdPseudo,
      nodes,
      fields,
      labels,
      buttons,
      html: scope.outerHTML.slice(0, 90000),
    });
  })()`);

  const parsed = JSON.parse(payload);
  parsed.target = TARGET;
  parsed.route = ROUTE;
  parsed.fill = FILL ?? null;
  parsed.triggerProbe = triggerProbe;
  parsed.openedBy = openedBy;
  parsed.gridReady = gridReady;
  parsed.formOpen = formOpen;

  if (SUBMIT_EMPTY && parsed.found) {
    const submit = await centerOf(session, `(() => {
      const root = ${ROOT_EXPR};
      if (!root) return null;
      const btn = root.querySelector(${JSON.stringify(CREATE_BUTTON_EXPR)}) ?? [...root.querySelectorAll('button')].find((b) => /^(create|save|add)/i.test((b.textContent ?? '').trim()));
      return btn && !btn.disabled ? btn : null;
    })()`);
    parsed.submitEmpty = submit ? 'clicked' : 'submit-unavailable';
    if (submit) {
      await clickAt(session, submit);
      await delay(3000);
    }
    parsed.afterEmptySubmit = JSON.parse(await session.evaluate(`(() => {
      const root = ${ROOT_EXPR};
      const pick = (el) => ({ tag: el.tagName.toLowerCase(), cls: String(el.getAttribute('class') ?? '').slice(0, 70), text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 120) });
      if (!root) return JSON.stringify({ formGone: true, bodyText: (document.body.innerText ?? '').replace(/\\s+/g, ' ').slice(0, 400) });
      return JSON.stringify({
        formGone: false,
        errorNodes: [...root.querySelectorAll('[role=alert], [class*=error], [class*=Error], [class*=danger]')].map(pick),
        toastNodes: [...document.querySelectorAll('[class*=toast], [role=status], [role=alert]')].map(pick),
      });
    })()`));
  }

  writeFileSync(OUT, JSON.stringify(parsed, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT} found=${parsed.found} nodes=${parsed.nodes?.length ?? 'n/a'} openedBy=${openedBy} root=${parsed.rootTag}.${parsed.rootCls} rect=${JSON.stringify(parsed.rootRect ?? null)}`);
  console.log('labels:', (parsed.labels ?? []).map((l) => l.text).filter(Boolean).join(' | ').slice(0, 400));
  console.log('fields:', (parsed.fields ?? []).map((f) => `${f.label ?? '-'}[${f.type ?? f.tag}]`).join(' | ').slice(0, 400));
  console.log('buttons:', (parsed.buttons ?? []).map((b) => `${b.text || b.aria}${b.disabled ? '(disabled)' : ''}`).join(' | ').slice(0, 300));
} finally {
  await session.close();
}
