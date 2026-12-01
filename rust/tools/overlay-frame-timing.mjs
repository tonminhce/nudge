import { readFileSync } from 'node:fs';
import { mkdir, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, ...rest] = arg.replace(/^--/, '').split('=');
    return [flag, rest.join('=')];
  }),
);

const ORIGIN = args.origin ?? 'http://127.0.0.1:3131';
const MODE = args.mode ?? 'port';
const TOKEN = args.token ?? '/tmp/nudge-token-shell-e2e.json';
const CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const REPEATS = Number(args.repeats ?? 5);
const WINDOW_MS = Number(args.window ?? 1200);
const DIR = args.dir ?? 'rust/parity/overlays';
const OUT = args.out ?? 'release-frame-times';

const SURFACES = {
  port: [
    { name: 'menu', panel: '.t-menu-root', trigger: '^\\s*options\\s*$', close: 'escape' },
    { name: 'workspace-popover', panel: '.t-popover-content', trigger: 'workspace$', close: 'escape' },
    { name: 'command-menu', panel: '.command-menu-panel', trigger: '^command menu$|^search', close: 'escape' },
    { name: 'side-panel', panel: '.record-side-panel-shell, .record-side-panel', trigger: ':row', close: 'escape' },
  ],
  ref: [
    { name: 'menu', panel: '[role="menu"]', trigger: '^\\s*options\\s*$', close: 'escape' },
    { name: 'popover', panel: '[role="dialog"]', trigger: '^\\s*sort\\s*$', close: 'escape' },
    { name: 'dialog', panel: '.sobflnn [role="dialog"], [data-side-panel] [role="dialog"]', trigger: '^\\s*add new\\s*$', close: 'escape' },
    { name: 'command-menu', panel: '[data-side-panel]', trigger: '^command menu$', close: 'escape' },
    { name: 'side-panel', panel: '[data-side-panel]', trigger: ':row', close: 'escape' },
  ],
};

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const clickAt = async (session, matcher) => {
  const raw = await session.evaluate(`(() => {
    if (${JSON.stringify(matcher)} === ':row') {
      const row = [...document.querySelectorAll('tbody tr, [role="row"]')]
        .find((e) => (e.textContent || '').trim().length > 2 && !e.querySelector('th'));
      if (!row) return null;
      const r = row.getBoundingClientRect();
      return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
    }
    const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
    const el = [...document.querySelectorAll('button,[role="button"],th,tr,[role="row"]')].find((e) => {
      const r = e.getBoundingClientRect();
      if (r.width < 6 || r.height < 6) return false;
      const label = (e.getAttribute('aria-label') || e.textContent || '').replace(/\\s+/g, ' ').trim();
      return label.length < 60 && rx.test(label);
    });
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  if (!raw) return false;
  const { x, y } = JSON.parse(raw);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
  return true;
};

const pressEscape = async (session) => {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', {
      type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27,
    });
  }
};

const sampler = (panel, windowMs) => `new Promise((resolve) => {
  const t0 = performance.now();
  const frames = [];
  const events = [];
  const mutations = [];
  const now = () => Math.round((performance.now() - t0) * 10) / 10;
  const observer = new MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) if (node.nodeType === 1 && node.matches(${JSON.stringify(panel)})) mutations.push({ t: now(), kind: 'added' });
      for (const node of record.removedNodes) if (node.nodeType === 1 && node.matches(${JSON.stringify(panel)})) mutations.push({ t: now(), kind: 'removed' });
    }
  });
  observer.observe(document.body, { childList: true, subtree: true });
  const onEvent = (event) => {
    if (event.target instanceof Element && event.target.matches(${JSON.stringify(panel)})) {
      events.push({ t: now(), type: event.type, property: event.propertyName ?? event.animationName ?? null, elapsed: Math.round(event.elapsedTime * 1000) });
    }
  };
  for (const type of ['transitionstart', 'transitionend', 'transitioncancel', 'animationstart', 'animationend']) {
    document.addEventListener(type, onEvent, true);
  }
  const tick = () => {
    const el = document.querySelector(${JSON.stringify(panel)});
    const sample = { t: now() };
    if (el) {
      const st = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      sample.opacity = st.opacity;
      sample.transform = st.transform;
      sample.visibility = st.visibility;
      sample.display = st.display;
      sample.h = Math.round(r.height * 10) / 10;
      sample.w = Math.round(r.width * 10) / 10;
      sample.paint = r.width > 40 && r.height > 24 && st.visibility !== 'hidden' && parseFloat(st.opacity) > 0.01;
      const animations = el.getAnimations ? el.getAnimations().map((a) => ({
        state: a.playState,
        duration: a.effect?.getTiming?.().duration ?? null,
        currentTime: Math.round((a.currentTime ?? 0) * 10) / 10,
      })) : [];
      if (animations.length) sample.animations = animations;
    } else {
      sample.paint = false;
      sample.opacity = null;
    }
    frames.push(sample);
    if (performance.now() - t0 < ${String(windowMs)}) {
      requestAnimationFrame(tick);
    } else {
      observer.disconnect();
      for (const type of ['transitionstart', 'transitionend', 'transitioncancel', 'animationstart', 'animationend']) {
        document.removeEventListener(type, onEvent, true);
      }
      resolve({ frames, events, mutations });
    }
  };
  requestAnimationFrame(tick);
})`;

function stats(result) {
  const times = result.frames.map((frame) => frame.t);
  const intervals = times.slice(1).map((t, i) => Math.round((t - times[i]) * 10) / 10).filter((d) => d > 0);
  const sorted = [...intervals].sort((a, b) => a - b);
  const painted = result.frames.filter((frame) => frame.paint);
  const firstPaint = painted.length ? painted[0].t : null;
  const lastPaint = painted.length ? painted[painted.length - 1].t : null;
  const pick = (q) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] : null);
  return {
    frames: result.frames.length,
    paintedFrames: painted.length,
    windowMs: times.length ? times[times.length - 1] : 0,
    intervalMin: sorted[0] ?? null,
    intervalMedian: pick(0.5) ?? null,
    intervalP95: pick(0.95) ?? null,
    intervalMax: sorted[sorted.length - 1] ?? null,
    over16_7ms: intervals.filter((d) => d > 16.7).length,
    over33_3ms: intervals.filter((d) => d > 33.3).length,
    firstPaintMs: firstPaint,
    lastPaintMs: lastPaint,
    transitionEvents: result.events,
    mountMutations: result.mutations,
    opacityTrack: result.frames.filter((f) => f.opacity !== null).map((f) => [f.t, f.opacity]).slice(0, 40),
  };
}

async function main() {
  const surfaces = SURFACES[MODE];
  const session = await openSession({ width: WIDTH, height: HEIGHT, port: Number(args.port ?? 9570) });
  const report = {
    origin: ORIGIN,
    mode: MODE,
    viewport: { width: WIDTH, height: HEIGHT, deviceScaleFactor: 2 },
    headless: 'chrome-for-testing --headless=new',
    build: MODE === 'port'
      ? { bundle: ORIGIN, note: 'trunk build --release bundle served by NUDGE_FRONTEND_DIST' }
      : { bundle: ORIGIN, note: 'production reference build' },
    windowMs: WINDOW_MS,
    repeats: REPEATS,
    capturedAt: new Date().toISOString(),
    surfaces: {},
  };
  try {
    await session.goto(ORIGIN + '/objects/people');
    await session.wait('document.readyState === "complete"', 40000);
    await settle(2000);
    if (MODE === 'port') {
      const seeded = JSON.parse(readFileSync(TOKEN, 'utf8'));
      await session.storage({
        'nudge.token': seeded.token,
        'nudge.workspaceId': seeded.workspaceId,
        'nudge.serverUrl': seeded.origin ?? ORIGIN,
      });
      await session.reload();
    } else {
      const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
      const pointOf = (elExpr) => `(() => { const el = ${elExpr}; if (!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`;
      const clickExpr = async (desc) => {
        const raw = await session.evaluate(desc);
        if (!raw) return;
        const { x, y } = JSON.parse(raw);
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
      };
      await clickExpr(pointOf(`([...document.querySelectorAll('button,a,div,span,p')].filter((e) => /^continue$/i.test((e.textContent || '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`));
      await settle(2000);
      await session.wait('Boolean(document.querySelector("input"))', 40000);
      await clickExpr(pointOf('([...document.querySelectorAll("input")].find((i) => /email/i.test(i.placeholder || "")) || document.querySelector("input"))'));
      await session.insertText(creds.email);
      await settle(700);
      await clickExpr(pointOf(`([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent || '')))`));
      await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
      await clickExpr(pointOf('document.querySelector("input[type=password]")'));
      await session.insertText(creds.password);
      await settle(700);
      await clickExpr(pointOf(`([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent || '')))`));
      await session.wait('!location.pathname.startsWith("/welcome")', 90000);
      await session.goto(ORIGIN + '/objects/people');
    }
    await session.wait('Boolean(document.querySelector("input, [class*=search]"))', 60000);
    await settle(7000);
    report.theme = await session.evaluate('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');

    for (const surface of surfaces) {
      const enter = [];
      const exit = [];
      for (let repeat = 0; repeat < REPEATS; repeat += 1) {
        const enterPromise = session.evaluate(sampler(surface.panel, WINDOW_MS));
        await settle(60);
        const opened = await clickAt(session, surface.trigger);
        enter.push(stats(await enterPromise));
        if (!opened) break;
        await settle(300);
        const exitPromise = session.evaluate(sampler(surface.panel, WINDOW_MS));
        await settle(60);
        await pressEscape(session);
        exit.push(stats(await exitPromise));
        await settle(400);
        const stuck = await session.evaluate(`(() => { const el = document.querySelector(${JSON.stringify(surface.panel)}); if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 24 && getComputedStyle(el).visibility !== 'hidden'; })()`);
        if (stuck) {
          await pressEscape(session);
          await settle(400);
        }
      }
      report.surfaces[surface.name] = {
        panel: surface.panel,
        enter: aggregate(enter),
        exit: aggregate(exit),
        samples: { enter, exit },
      };
      process.stdout.write(`${surface.name} enter frames=${report.surfaces[surface.name].enter.meanFrames} p95=${report.surfaces[surface.name].enter.p95IntervalMs} firstPaint=${report.surfaces[surface.name].enter.meanFirstPaintMs} | exit p95=${report.surfaces[surface.name].exit.p95IntervalMs} unmount=${report.surfaces[surface.name].exit.meanUnmountMs}\n`);
    }
    await mkdir(DIR, { recursive: true });
    await writeFile(`${DIR}/${OUT}.json`, JSON.stringify(report, null, 2));
    process.stdout.write(`${DIR}/${OUT}.json\n`);
  } finally {
    await session.close();
  }
}

function aggregate(list) {
  if (!list.length) return { runs: 0 };
  const mean = (values) => Math.round((values.reduce((a, b) => a + b, 0) / values.length) * 10) / 10;
  const max = (values) => values.reduce((a, b) => (b > a ? b : a), -Infinity);
  const p95 = (values) => [...values].sort((a, b) => a - b)[Math.min(values.length - 1, Math.floor(values.length * 0.95))];
  const num = (key) => list.map((item) => item[key]).filter((v) => typeof v === 'number');
  const unmounts = list.map((item) => item.mountMutations.find((m) => m.kind === 'removed')?.t ?? null).filter((v) => v !== null);
  const mounts = list.map((item) => item.mountMutations.find((m) => m.kind === 'added')?.t ?? null).filter((v) => v !== null);
  const transitions = list.flatMap((item) => item.transitionEvents);
  return {
    runs: list.length,
    meanFrames: mean(num('frames')),
    meanPaintedFrames: mean(num('paintedFrames')),
    medianIntervalMs: mean(num('intervalMedian')),
    p95IntervalMs: p95(num('intervalP95')),
    maxIntervalMs: max(num('intervalMax')),
    meanFirstPaintMs: list.some((item) => item.firstPaintMs === null) ? null : mean(num('firstPaintMs')),
    meanLastPaintMs: list.some((item) => item.lastPaintMs === null) ? null : mean(num('lastPaintMs')),
    over16_7Total: num('over16_7ms').reduce((a, b) => a + b, 0),
    over33_3Total: num('over33_3ms').reduce((a, b) => a + b, 0),
    meanMountMs: mounts.length ? mean(mounts) : null,
    meanUnmountMs: unmounts.length ? mean(unmounts) : null,
    transitionDurationsSeen: [...new Set(transitions.map((e) => `${e.type}:${e.property}:${e.elapsed}`))].slice(0, 12),
  };
}

await main();
