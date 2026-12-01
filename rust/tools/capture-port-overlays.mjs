import { mkdir, writeFile } from 'node:fs/promises';
import { openSession, captureSurface, saveCapture, formatDiff, diffSurfaces } from './ui-parity-cdp.mjs';

const URL = process.env.PORT_URL ?? 'http://127.0.0.1:4188/gallery';
const OUT = process.env.OUT ?? 'parity/overlays';
const STAGE = process.env.STAGE ?? 'before';

const PORT_SELECTORS = {
  backdrop: '.t-dialog-backdrop',
  dialogViewport: '.t-dialog-viewport',
  dialog: '.t-dialog-popup',
  dialogHeader: '.t-dialog-header',
  dialogTitle: '.t-dialog-title',
  dialogDescription: '.t-dialog-description',
  dialogBody: '.t-dialog-body',
  dialogFooter: '.t-dialog-footer',
  popover: '.t-popover-content',
  popoverItem: '.t-popover-content .t-list-item',
  menu: '.t-menu-root',
  menuContent: '.t-menu-content',
  menuItem: '.t-menu-item',
  menuSeparator: '.t-menu-separator',
  tabList: '.t-tabs-list',
  tab: '.t-tabs-tab',
  tabIndicator: '.t-tabs-indicator',
};

const clickText = (source, flags = 'i') => `(() => { const rx = new RegExp(${JSON.stringify(source)}, ${JSON.stringify(flags)}); const b=[...document.querySelectorAll('button,.t-button,[role="button"]')].find(x=>rx.test((x.textContent||'').trim())); if(b){b.click();return true;} return false; })()`;
const pressEscape = () => `(() => { const el=document.activeElement||document.body; ['keydown','keyup'].forEach(t=>el.dispatchEvent(new KeyboardEvent(t,{key:'Escape',code:'Escape',bubbles:true}))); return true; })()`;

const session = await openSession({ width: 1280, height: 800, port: 9510 });
try {
  await session.goto(URL);
  await session.wait('Boolean(document.querySelector(".gallery-page"))', 40000);
  await session.settle(1500);
  const res = { url: URL, opened: {}, captures: {} };

  // Tabs (already visible)
  res.captures.tabs = await captureSurface(session.tab, {
    tabList: PORT_SELECTORS.tabList, tab: PORT_SELECTORS.tab, tabIndicator: PORT_SELECTORS.tabIndicator,
  }, { settleMs: 400, screenshot: false });

  // Menu
  res.opened.menu = await session.evaluate(clickText('^menu$'));
  await session.settle(700);
  res.captures.menu = await captureSurface(session.tab, {
    menu: PORT_SELECTORS.menu, menuContent: PORT_SELECTORS.menuContent, menuItem: PORT_SELECTORS.menuItem, menuSeparator: PORT_SELECTORS.menuSeparator,
  }, { settleMs: 300 });

  // Popover ("Actions")
  await session.evaluate(`(()=>{const t=document.querySelector('.t-popover-trigger'); if(t)t.click();})()`);
  await session.settle(700);
  res.captures.popover = await captureSurface(session.tab, {
    popover: PORT_SELECTORS.popover, popoverItem: PORT_SELECTORS.popoverItem,
  }, { settleMs: 300 });

  // Modal ("Open modal")
  await session.evaluate(pressEscape());
  await session.settle(300);
  res.opened.modal = await session.evaluate(clickText('^Open modal$'));
  await session.settle(900);
  res.captures.dialog = await captureSurface(session.tab, {
    backdrop: PORT_SELECTORS.backdrop, dialogViewport: PORT_SELECTORS.dialogViewport, dialog: PORT_SELECTORS.dialog,
    dialogHeader: PORT_SELECTORS.dialogHeader, dialogTitle: PORT_SELECTORS.dialogTitle, dialogBody: PORT_SELECTORS.dialogBody, dialogFooter: PORT_SELECTORS.dialogFooter,
  }, { settleMs: 300 });

  await mkdir(OUT, { recursive: true });
  const strip = (c) => { const { screenshot, ...rest } = c; return rest; };
  await writeFile(`${OUT}/port-gallery-${STAGE}.json`, JSON.stringify({ url: URL, opened: res.opened, ...Object.fromEntries(Object.entries(res.captures).map(([k, v]) => [k, strip(v)])) }, null, 2));
  if (res.captures.dialog.screenshot) await writeFile(`${OUT}/port-gallery-dialog-${STAGE}.png`, res.captures.dialog.screenshot);
  if (res.captures.menu.screenshot) await writeFile(`${OUT}/port-gallery-menu-${STAGE}.png`, res.captures.menu.screenshot);
  if (res.captures.popover.screenshot) await writeFile(`${OUT}/port-gallery-popover-${STAGE}.png`, res.captures.popover.screenshot);

  // console report of key overlay styles
  for (const [surface, cap] of Object.entries(res.captures)) {
    process.stdout.write(`\n== ${surface} ==\n`);
    for (const [name, n] of Object.entries(cap.selectors)) {
      if (!n.found) { process.stdout.write(`  ${name}: NOT FOUND (${n.matchCount})\n`); continue; }
      const s = n.style;
      process.stdout.write(`  ${name}: radius=${s.borderRadius} border=${s.border} shadow=${(s.boxShadow||'').slice(0,46)} bg=${(s.backgroundColor||'').slice(0,34)} backdrop=${(s.backdropFilter||'').slice(0,26)} transition=${(s.transition||'').slice(0,42)} fs=${s.fontSize} fw=${s.fontWeight} color=${(s.color||'').slice(0,26)} padding=${s.padding} minW=${s.minWidth} rect=${n.rect.width}x${n.rect.height}\n`);
    }
  }
  process.stdout.write(`\nwrote ${OUT}/port-gallery-${STAGE}.json\n`);
} finally {
  await session.close();
}
