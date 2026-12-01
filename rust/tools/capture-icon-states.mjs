import { readFileSync, writeFileSync } from 'node:fs';

import { openSession, writeFile } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const LABEL = process.env.CAPTURE_LABEL ?? 'icon-states';
const PROBES = JSON.parse(process.env.CAPTURE_PROBES ?? '[]');

if (!ORIGIN || !OUT || (!CREDS && !process.env.CAPTURE_TOKEN_FILE)) {
  throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required, plus CAPTURE_CREDS or CAPTURE_TOKEN_FILE');
}

const creds = CREDS ? JSON.parse(readFileSync(CREDS, 'utf8')) : {};
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const INJECT_CSS = process.env.CAPTURE_INJECT_CSS;
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 30000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return true;
    await delay(250);
  }
  return false;
};

// Returns a JS function source that, given the probe descriptors, locates each
// target button by a rendered SVG class (stable across the reference and the
// port) and captures its computed colour/background in the DEFAULT state.
const readDefault = (probeList) => {
  const find = (probe) => {
    if (probe.selector) return document.querySelector(probe.selector);
    const svgs = [...document.querySelectorAll('svg.' + probe.svgClass)];
    const svg = svgs[probe.index ?? 0];
    if (!svg) return null;
    return svg.closest('button') ?? svg;
  };
  return probeList.map((probe) => {
    const node = find(probe);
    if (!node) return { label: probe.label, found: false };
    const rect = node.getBoundingClientRect();
    const svg = node.matches('svg') ? node : node.querySelector('svg');
    const computed = getComputedStyle(node);
    const svgComputed = svg ? getComputedStyle(svg) : null;
    return {
      label: probe.label,
      found: true,
      rect: { x: rect.x, y: rect.y, w: rect.width, h: rect.height },
      color: computed.color,
      background: computed.backgroundColor,
      stroke: svgComputed ? svgComputed.stroke : null,
      strokeAttr: svg ? svg.getAttribute('stroke') : null,
    };
  });
};

const session = await openSession({ port: 9360 + (process.pid % 90) });

try {
  await session.cdp('Emulation.setEmulatedMedia', {
    features: [
      { name: 'hover', value: 'hover' },
      { name: 'pointer', value: 'fine' },
      { name: 'any-pointer', value: 'fine' },
      { name: 'prefers-color-scheme', value: THEME },
    ],
  });
  await session.goto(`${ORIGIN}/welcome`);
  await session.storage({ theme: JSON.stringify(THEME.toUpperCase()), 'nudge.theme': THEME });
  if (TOKEN_FILE) {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.evaluate(
      `(() => { localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)}); return true; })();`,
    );
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    await wait(
      async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'),
      30000,
    );
    const hasInput = async () => await session.evaluate('Boolean(document.querySelector("input"))');
    if (!(await hasInput())) {
      await session.evaluate(`(() => {
        const element = [...document.querySelectorAll('button, a, div, span, p')]
          .filter((node) => /^continue$/i.test((node.textContent ?? '').trim()))
          .sort((a, b) => a.children.length - b.children.length)[0];
        element?.click();
        return Boolean(element);
      })();`);
    }
    await wait(hasInput, 30000);
    await session.settle(600);
    await session.focus('input[autocomplete="email"], input[type="email"], input');
    await session.insertText(creds.email);
    await session.settle(300);
    await session.clickText('continue|sign in|log in|next');
    const hasPassword = await wait(
      async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'),
      20000,
    );
    if (hasPassword) {
      await session.focus('input[type=password]');
      await session.insertText(creds.password);
      await session.settle(300);
      await session.clickText('sign in|log in|continue');
    }
    await wait(
      async () => await session.evaluate('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))'),
      30000,
    );
    await session.goto(`${ORIGIN}${ROUTE}`);
  }
  await wait(
    async () => await session.evaluate('Boolean(document.querySelector("svg, main, [class*=record-index]"))'),
    20000,
  );
  await session.settle(1500);
  if (INJECT_CSS) {
    const css = readFileSync(INJECT_CSS, 'utf8');
    await session.evaluate(`(() => {
      const el = document.createElement('style');
      el.setAttribute('data-icon-states-override', 'lane');
      el.textContent = ${JSON.stringify(css)};
      document.head.appendChild(el);
      return document.querySelectorAll('style[data-icon-states-override]').length;
    })();`);
    await session.settle(200);
  }

  const defaults = await session.evaluate(
    `(${readDefault.toString()})(${JSON.stringify(PROBES)})`,
  );

  const withStates = [];
  for (const entry of defaults) {
    if (!entry.found) {
      withStates.push(entry);
      continue;
    }
    const cx = entry.rect.x + entry.rect.w / 2;
    const cy = entry.rect.y + entry.rect.h / 2;
    const center = { type: 'mouseMoved', x: cx, y: cy };
    await session.cdp('Input.dispatchMouseEvent', { ...center, button: 'none' });
    await delay(120);
    const hover = await session.evaluate(
      `(() => {
        const hit = (${readDefault.toString()})(${JSON.stringify(PROBES)}).find((item) => item.label === ${JSON.stringify(entry.label)});
        return hit && hit.found ? { background: hit.background, color: hit.color } : null;
      })()`,
    );
    await session.cdp('Input.dispatchMouseEvent', { ...center, button: 'left', clickCount: 1, type: 'mousePressed' });
    await delay(80);
    const active = await session.evaluate(
      `(() => {
        const hit = (${readDefault.toString()})(${JSON.stringify(PROBES)}).find((item) => item.label === ${JSON.stringify(entry.label)});
        return hit && hit.found ? { background: hit.background, color: hit.color } : null;
      })()`,
    );
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: cx + 300, y: cy + 300, button: 'left' });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: cx + 300, y: cy + 300, button: 'left' });
    await delay(60);
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 1, y: 1, button: 'none' });
    await delay(80);
    withStates.push({ ...entry, hover, active });
  }

  // Keyboard-driven focus so Chrome applies the :focus-visible heuristic, then
  // read the outline the reference paints on each newly focused element.
  await session.evaluate('(() => { document.body.focus(); return true; })()');
  const focusSamples = [];
  for (let step = 0; step < 45; step += 1) {
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyDown',
      key: 'Tab',
      code: 'Tab',
      windowsVirtualKeyCode: 9,
      nativeVirtualKeyCode: 9,
    });
    await session.cdp('Input.dispatchKeyEvent', {
      type: 'keyUp',
      key: 'Tab',
      code: 'Tab',
      windowsVirtualKeyCode: 9,
      nativeVirtualKeyCode: 9,
    });
    const sample = await session.evaluate(`(() => {
      const node = document.activeElement;
      if (!node || node === document.body) return null;
      const svg = node.matches('svg') ? node : node.querySelector ? node.querySelector('svg') : null;
      const svgClass = svg ? (svg.getAttribute('class') ?? '') : '';
      if (!svg && !/button|a|input/i.test(node.tagName)) return null;
      const computed = getComputedStyle(node);
      return {
        tag: node.tagName,
        svgClass: svgClass.trim(),
        focusVisible: node.matches(':focus-visible'),
        outlineWidth: computed.outlineWidth,
        outlineStyle: computed.outlineStyle,
        outlineColor: computed.outlineColor,
        color: computed.color,
        background: computed.backgroundColor,
      };
    })()`);
    if (sample) focusSamples.push(sample);
  }

  const result = {
    label: LABEL,
    origin: ORIGIN,
    route: ROUTE,
    theme: THEME,
    authed: true,
    focusRing: focusSamples,
    states: withStates,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  await writeFile(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${LABEL} wrote ${OUT}`);
  console.log(JSON.stringify({ focusRing: result.focusRing, states: withStates.map((s) => ({ label: s.label, found: s.found, color: s.color, background: s.background, hover: s.hover, active: s.active })) }, null, 2));
} finally {
  await session.close();
}
