import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:net';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const appRoot = join(root, 'crates/front-app');
const appPort = 4187;
const appUrl = 'http://127.0.0.1:' + appPort + '/gallery';
const chromeCandidates = [
  process.env.CHROME_BIN,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'google-chrome',
  'chromium',
].filter(Boolean);
let chromePath = chromeCandidates.find((path) => path.startsWith('/') && existsSync(path));
if (!chromePath) {
  const command = chromeCandidates.find((path) => !path.startsWith('/'));
  if (command) {
    try {
      chromePath = execFileSync('which', [command], { encoding: 'utf8' }).trim();
    } catch {}
  }
}
assert.ok(chromePath, 'Set CHROME_BIN or install Chrome/Chromium');

const portServer = createServer();
await new Promise((resolveListen, rejectListen) => {
  portServer.once('error', rejectListen);
  portServer.listen(0, '127.0.0.1', resolveListen);
});
const cdpPort = portServer.address().port;
await new Promise((resolveClose, rejectClose) => {
  portServer.close((error) => error ? rejectClose(error) : resolveClose());
});

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-animation-chrome-'));
const trunk = spawn('trunk', ['serve', '--address', '127.0.0.1', '--port', String(appPort)], {
  cwd: appRoot,
  stdio: 'ignore',
});
let chrome;
let socket;

const delay = (milliseconds) => new Promise((resolveDelay) => setTimeout(resolveDelay, milliseconds));
const waitFor = async (condition, label, timeoutMs = 180000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await condition()) return;
    await delay(100);
  }
  throw new Error('Timed out waiting for ' + label);
};

try {
  await waitFor(async () => {
    try {
      return (await fetch(appUrl)).ok;
    } catch {
      return false;
    }
  }, 'Trunk gallery');

  chrome = spawn(chromePath, [
    '--headless=new',
    '--no-sandbox',
    '--disable-gpu',
    '--disable-dev-shm-usage',
    '--disable-background-networking',
    '--disable-extensions',
    '--remote-allow-origins=*',
    '--remote-debugging-port=' + cdpPort,
    '--user-data-dir=' + profileDir,
    appUrl,
  ], { stdio: 'ignore' });

  await waitFor(async () => {
    try {
      return (await fetch('http://127.0.0.1:' + cdpPort + '/json/version')).ok;
    } catch {
      return false;
    }
  }, 'Chrome DevTools protocol');

  const targets = await (await fetch('http://127.0.0.1:' + cdpPort + '/json/list')).json();
  const target = targets.find((entry) => entry.type === 'page' && entry.url.includes('/gallery'));
  assert.ok(target, 'Chrome opened the gallery page');
  socket = new WebSocket(target.webSocketDebuggerUrl);
  let commandId = 0;
  const pending = new Map();
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (!message.id || !pending.has(message.id)) return;
    const request = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) request.reject(new Error(message.error.message));
    else request.resolve(message.result);
  };
  await new Promise((resolveOpen, rejectOpen) => {
    socket.onopen = resolveOpen;
    socket.onerror = rejectOpen;
  });

  const send = (method, params = {}) => new Promise((resolveCommand, rejectCommand) => {
    const id = ++commandId;
    pending.set(id, { resolve: resolveCommand, reject: rejectCommand });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
    return result.result.value;
  };
  const waitSelector = async (selector, present = true) => {
    await waitFor(
      () => evaluate('Boolean(document.querySelector(' + JSON.stringify(selector) + '))').then((found) => found === present),
      selector + (present ? ' present' : ' removed'),
      10000,
    );
  };
  const mousePoint = async (selector, text) => {
    const textMatch = text === undefined ? 'true' : 'element.textContent.includes(' + JSON.stringify(text) + ')';
    const point = await evaluate('(() => { const element=[...document.querySelectorAll('
      + JSON.stringify(selector)
      + ')].find(element => '
      + textMatch
      + '); if (!element) return null; const rect=element.getBoundingClientRect(); return {x:rect.left+rect.width/2,y:rect.top+rect.height/2}; })()');
    assert.ok(point, 'Found ' + selector + (text ? ' containing ' + text : ''));
    return point;
  };
  const click = async (selector, text) => {
    const textMatch = text === undefined ? 'true' : 'element.textContent.includes(' + JSON.stringify(text) + ')';
    const clicked = await evaluate('(() => { const element=[...document.querySelectorAll('
      + JSON.stringify(selector)
      + ')].find(element => '
      + textMatch
      + '); if (!element) return false; element.click(); return true; })()');
    assert.equal(clicked, true, 'Clicked ' + selector + (text ? ' containing ' + text : ''));
  };
  const style = async (selector) => evaluate('(() => { const element=document.querySelector(' + JSON.stringify(selector) + '); if (!element) return null; const value=getComputedStyle(element); return {state:element.dataset.state, starting:element.hasAttribute("data-starting-style"), ending:element.hasAttribute("data-ending-style"), inBody:document.body.contains(element), insideGallery:Boolean(element.closest(".gallery")), transitionProperty:value.transitionProperty, transitionDuration:value.transitionDuration, transitionDelay:value.transitionDelay, transitionTimingFunction:value.transitionTimingFunction, animationName:value.animationName, animationDuration:value.animationDuration, animationDelay:value.animationDelay, animationTimingFunction:value.animationTimingFunction, animationFillMode:value.animationFillMode, animationPlayState:value.animationPlayState, transform:value.transform, transformOrigin:value.transformOrigin, opacity:value.opacity, pointerEvents:value.pointerEvents, width:value.width, zIndex:value.zIndex, position:value.position, inert:element.inert, hidden:element.hidden}; })()');
  const frame = () => evaluate('new Promise(requestAnimationFrame)');
  const watchLifecycle = (className) => evaluate(`(() => {
    const probe = { starting: false, ending: false };
    const mark = (node) => {
      if (node.nodeType !== 1 || !node.classList || !node.classList.contains(${JSON.stringify(className)})) return;
      if (node.hasAttribute('data-starting-style')) probe.starting = true;
      if (node.hasAttribute('data-ending-style')) probe.ending = true;
    };
    const observer = new MutationObserver((records) => {
      for (const record of records) {
        if (record.type === 'childList') {
          for (const node of record.addedNodes) {
            mark(node);
            if (node.querySelectorAll) node.querySelectorAll('[data-starting-style],[data-ending-style]').forEach(mark);
          }
        } else {
          mark(record.target);
        }
      }
    });
    observer.observe(document.body, {
      attributes: true,
      attributeFilter: ['data-starting-style', 'data-ending-style'],
      childList: true,
      subtree: true,
    });
    window.__lifecycleProbe = { probe, observer };
    return true;
  })()`);
  const lifecycle = () => evaluate('window.__lifecycleProbe.probe');
  const stopLifecycleWatch = () => evaluate('window.__lifecycleProbe.observer.disconnect()');

  await send('Emulation.setDeviceMetricsOverride', {
    width: 1280,
    height: 900,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
  });
  await send('Page.navigate', { url: appUrl });
  await waitSelector('.gallery-page');

  const evidence = {
    browser: (await (await fetch('http://127.0.0.1:' + cdpPort + '/json/version')).json()).Browser,
    viewport: [1280, 900],
    normalMotion: {},
  };
  evidence.normalMotion.skeletonShimmer = await evaluate('(() => { const style=getComputedStyle(document.querySelector(".light.gallery .skeleton[data-animated]"),"::after"); return {animationName:style.animationName, animationDuration:style.animationDuration, animationTimingFunction:style.animationTimingFunction, animationIterationCount:style.animationIterationCount, transform:style.transform}; })()');
  assert.equal(evidence.normalMotion.skeletonShimmer.animationName, '_skeletonShimmer_17v1i_1');
  assert.equal(evidence.normalMotion.skeletonShimmer.animationDuration, '1.5s');
  assert.equal(evidence.normalMotion.skeletonShimmer.animationTimingFunction, 'ease-in-out');
  await evaluate('(() => { const item=[...document.querySelectorAll(".light.gallery .t-toast-item")].find(element=>element.textContent.includes("Auto dismiss")); item.querySelector(".t-toast-dismiss").focus(); })()');
  await waitFor(() => evaluate('(() => { const item=[...document.querySelectorAll(".light.gallery .t-toast-item")].find(element=>element.textContent.includes("Auto dismiss")); return Boolean(item && item.querySelector(".t-toast-countdown").hasAttribute("data-paused")); })()'), 'toast countdown focus pause');
  const pausedToast = await evaluate('(() => { const item=[...document.querySelectorAll(".light.gallery .t-toast-item")].find(element=>element.textContent.includes("Auto dismiss")); const bar=item.querySelector(".t-toast-countdown"); const style=getComputedStyle(bar); return {visible:item.isConnected, exiting:item.hasAttribute("data-exiting"), paused:bar.hasAttribute("data-paused"), playState:style.animationPlayState, duration:style.animationDuration}; })()');
  assert.equal(pausedToast.paused, true);
  assert.equal(pausedToast.playState, 'paused');
  assert.equal(pausedToast.duration, '1s');
  const pauseStart = await evaluate('performance.now()');
  await delay(1200);
  assert.equal(await evaluate('Boolean([...document.querySelectorAll(".light.gallery .t-toast-item")].find(element=>element.textContent.includes("Auto dismiss")))'), true);
  const pausedDuration = await evaluate('performance.now() - ' + pauseStart);
  await evaluate('document.querySelector(".light.gallery .t-button").focus()');
  await waitFor(() => evaluate('(() => { const item=[...document.querySelectorAll(".light.gallery .t-toast-item")].find(element=>element.textContent.includes("Auto dismiss")); return Boolean(item && !item.querySelector(".t-toast-countdown").hasAttribute("data-paused")); })()'), 'toast countdown resume');
  const resumeStart = await evaluate('performance.now()');
  await waitFor(() => evaluate('![...document.querySelectorAll(".light.gallery .t-toast-item")].some(element=>element.textContent.includes("Auto dismiss"))'), 'monotonic toast timeout');
  const resumedDuration = await evaluate('performance.now() - ' + resumeStart);
  assert.ok(pausedDuration >= 1200 && resumedDuration < 2000, 'paused elapsed time must not consume toast duration before its 500 ms exit: ' + JSON.stringify({ pausedDuration, resumedDuration }));
  evidence.normalMotion.toastCountdown = { style: pausedToast, pausedDuration, resumedDuration };

  await click('.light.gallery .t-button', 'Menu');
  await delay(80);
  const menuState = await evaluate('(() => ({trigger:[...document.querySelectorAll(".light.gallery .t-button")].map(element=>({text:element.textContent,expanded:element.getAttribute("aria-expanded")})),menus:[...document.querySelectorAll(".t-menu-root")].map(element=>({state:element.dataset.state,hidden:element.hidden}))}))()');
  assert.ok(menuState.menus.some((element) => element.state === 'open'), 'Menu opened: ' + JSON.stringify(menuState));
  const menuOpen = await style('.light.gallery .t-menu-root');
  assert.equal(menuOpen.transitionProperty, 'opacity');
  assert.equal(menuOpen.transitionDuration, '0.15s');
  evidence.normalMotion.menuOpen = menuOpen;
  await click('.light.gallery .t-button', 'Menu');
  await delay(75);
  const menuExit = await style('.light.gallery .t-menu-root');
  assert.equal(menuExit.ending, true);
  assert.equal(menuExit.pointerEvents, 'none');
  await delay(100);
  assert.equal(await evaluate('document.querySelector(".light.gallery .t-menu-root").hidden'), true);
  evidence.normalMotion.menuExit75ms = menuExit;

  await click('.light.gallery .t-select-trigger', 'Pick a status');
  await waitSelector('.t-select-popup[data-state="open"]');
  await waitFor(() => evaluate('getComputedStyle(document.querySelector(".t-select-popup")).position === "fixed"'), 'select positioned portal');
  const selectOpen = await style('.t-select-popup');
  assert.equal(selectOpen.position, 'fixed');
  assert.equal(selectOpen.inBody, true);
  assert.equal(selectOpen.insideGallery, false);
  assert.equal(selectOpen.zIndex, '2147483647');
  assert.equal(selectOpen.transitionDuration, '0.15s');
  evidence.normalMotion.selectPortalOpen = selectOpen;
  await click('.light.gallery .t-select-trigger', 'Pick a status');
  await delay(75);
  const selectExit = await style('.t-select-popup');
  assert.equal(selectExit.ending, true);
  assert.equal(selectExit.pointerEvents, 'none');
  await waitSelector('.t-select-popup', false);
  evidence.normalMotion.selectExit75ms = selectExit;

  await evaluate('document.querySelector(".light.gallery .t-tooltip-trigger button").focus()');
  await waitSelector('.t-tooltip-popup[data-open]');
  await waitFor(() => evaluate('getComputedStyle(document.querySelector(".t-tooltip-popup")).position === "fixed"'), 'tooltip positioned portal');
  const tooltipOpen = await style('.t-tooltip-popup');
  assert.equal(tooltipOpen.position, 'fixed');
  assert.equal(tooltipOpen.inBody, true);
  assert.equal(tooltipOpen.insideGallery, false);
  assert.equal(tooltipOpen.transitionDuration, '0.15s, 0.15s');
  evidence.normalMotion.tooltipPortalOpen = tooltipOpen;
  await evaluate('document.querySelector(".light.gallery .t-button").focus()');
  await frame();
  const tooltipExit = await style('.t-tooltip-popup');
  assert.equal(tooltipExit.ending, true);
  assert.equal(tooltipExit.transitionDuration, '0.15s');
  await waitSelector('.t-tooltip-popup', false);

  await click('.light.gallery .t-popover-trigger', 'Actions');
  await waitSelector('.t-popover-content[data-state="open"]');
  const popover = await style('.t-popover-content');
  assert.equal(popover.position, 'fixed');
  assert.equal(popover.inBody, true);
  assert.equal(popover.insideGallery, false);
  assert.equal(popover.transitionDuration, '0.15s');
  evidence.normalMotion.popoverPortalOpen = popover;
  await click('.light.gallery .t-popover-trigger', 'Actions');
  await waitSelector('.t-popover-content', false);

  const collapsibleId = await evaluate('document.querySelector(".light.gallery .t-collapsible-trigger").getAttribute("aria-controls")');
  await click('.light.gallery .t-collapsible-trigger', 'Details');
  await frame();
  const collapsibleExit = await style('#' + collapsibleId);
  assert.equal(collapsibleExit.transitionProperty, 'height, opacity');
  assert.equal(collapsibleExit.transitionDuration, '0.3s, 0.3s');
  assert.equal(collapsibleExit.transitionTimingFunction, 'ease-in-out, ease-in-out');
  await delay(325);
  assert.equal(await evaluate('document.getElementById(' + JSON.stringify(collapsibleId) + ').hidden'), true);
  evidence.normalMotion.collapsibleExit = collapsibleExit;

  await click('.light.gallery .t-button', 'Open side panel');
  await waitSelector('.light.gallery .t-sidePanel-wrapper[data-open]');
  await delay(150);
  const sidePanelOpen = await style('.light.gallery .t-sidePanel-wrapper');
  assert.equal(sidePanelOpen.transitionProperty, 'width');
  assert.equal(sidePanelOpen.transitionDuration, '0.3s');
  assert.ok(parseFloat(sidePanelOpen.width) > 0 && parseFloat(sidePanelOpen.width) < 400);
  await click('.light.gallery .t-button', 'Close side panel');
  await delay(150);
  const sidePanelExit = await style('.light.gallery .t-sidePanel-wrapper');
  assert.equal(sidePanelExit.inert, true);
  assert.ok(parseFloat(sidePanelExit.width) > 0 && parseFloat(sidePanelExit.width) < 400);
  await delay(175);
  assert.equal(parseFloat((await style('.light.gallery .t-sidePanel-wrapper')).width), 0);
  evidence.normalMotion.sidePanel = { open150ms: sidePanelOpen, close150ms: sidePanelExit };

  await click('.light.gallery .t-button', 'Toggle navigation drawer');
  await delay(150);
  const drawerExpansion = await style('.light.gallery .t-navigationDrawer');
  assert.equal(drawerExpansion.transitionProperty, 'width');
  assert.equal(drawerExpansion.transitionDuration, '0.3s');
  assert.ok(parseFloat(drawerExpansion.width) > 48 && parseFloat(drawerExpansion.width) < 220);
  evidence.normalMotion.drawerExpansion150ms = drawerExpansion;

  await evaluate('document.querySelector(".light.gallery .t-toast-dismiss").focus()');
  await waitFor(() => evaluate('document.querySelector(".light.gallery .t-toast-countdown").hasAttribute("data-paused")'), 'toast focus pause');
  const pausedCountdown = await style('.light.gallery .t-toast-countdown');
  assert.equal(pausedCountdown.animationName, '_toastCountdown_1vuo8_1');
  assert.equal(pausedCountdown.animationDuration, '5s');
  assert.equal(pausedCountdown.animationTimingFunction, 'linear');
  assert.equal(pausedCountdown.animationPlayState, 'paused');
  evidence.normalMotion.toastPause = pausedCountdown;
  const toastItemBefore = await style('.light.gallery .t-toast-item');
  assert.equal(toastItemBefore.transitionDuration, '0.5s, 0.5s, 0.5s');
  await click('.light.gallery .t-toast-dismiss');
  const toastExit = await style('.light.gallery .t-toast-item');
  const focusState = await evaluate('(() => { const item=document.querySelector(".light.gallery .t-toast-item"); const viewport=document.querySelector(".light.gallery .t-toast-viewport"); return {inert:item.inert, ariaHidden:item.getAttribute("aria-hidden"), viewportFocused:document.activeElement===viewport}; })()');
  assert.equal(toastExit.pointerEvents, 'none');
  assert.equal(toastExit.inert, true);
  assert.equal(focusState.inert, true);
  assert.equal(focusState.ariaHidden, 'true');
  assert.equal(focusState.viewportFocused, true);
  await waitSelector('.light.gallery .t-toast-item', false);
  evidence.normalMotion.toastExit = { style: toastExit, focus: focusState };

  await watchLifecycle('t-dialog-popup');
  await click('.light.gallery .t-button', 'Open modal');
  await waitSelector('.t-dialog-popup');
  await waitFor(() => evaluate('getComputedStyle(document.querySelector(".t-dialog-popup")).opacity === "1"'), 'modal enter fade complete');
  const dialogEntering = await lifecycle();
  assert.equal(dialogEntering.starting, true, 'modal rendered a starting-style frame before fading in');
  const dialogBackdrop = await mousePoint('.t-dialog-backdrop');
  const dialogHitTest = await evaluate(`(() => {
    const viewport = document.querySelector('.t-dialog-viewport');
    const backdrop = document.querySelector('.t-dialog-backdrop');
    const popup = document.querySelector('.t-dialog-popup');
    const outside = document.elementFromPoint(2, 2);
    const box = popup.getBoundingClientRect();
    const centre = document.elementFromPoint(
      Math.round(box.left + box.width / 2),
      Math.round(box.top + box.height / 2),
    );
    const rect = (element) => { const r = element.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
    return {
      viewportRect: rect(viewport),
      backdropRect: rect(backdrop),
      viewportPointerEvents: getComputedStyle(viewport).pointerEvents,
      backdropPrecedesViewport: backdrop.parentElement === viewport.parentElement
        && Boolean(backdrop.compareDocumentPosition(viewport) & Node.DOCUMENT_POSITION_FOLLOWING),
      outsideHitsViewport: outside === viewport,
      centreInsidePopup: popup.contains(centre),
      centreTag: centre ? centre.nodeName + '.' + (centre.className || '') : 'null',
    };
  })()`);
  assert.equal(dialogHitTest.backdropPrecedesViewport, true, 'the backdrop must precede the viewport as a sibling so it cannot paint over the popup: ' + JSON.stringify(dialogHitTest));
  assert.equal(dialogHitTest.outsideHitsViewport, true, 'the outside point must land on the dismissable viewport surface: ' + JSON.stringify(dialogHitTest));
  assert.equal(dialogHitTest.centreInsidePopup, true, 'the popup centre must stay above the backdrop: ' + JSON.stringify(dialogHitTest));
  const dialogOpen = await style('.t-dialog-popup');
  assert.equal(dialogOpen.opacity, '1');
  assert.equal(dialogOpen.starting, false);
  assert.equal(dialogOpen.ending, false);
  assert.equal(dialogOpen.transitionDuration, '0.3s');
  assert.equal(dialogOpen.transitionTimingFunction, 'ease-out');
  assert.equal(dialogOpen.pointerEvents, 'auto');
  assert.equal(dialogOpen.inBody, true);
  assert.equal(dialogOpen.insideGallery, false);
  evidence.normalMotion.dialogEnter = { lifecycle: dialogEntering, settled: dialogOpen, hitTest: dialogHitTest, backdropPoint: dialogBackdrop };
  const popupCentre = await mousePoint('.t-dialog-popup');
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: popupCentre.x, y: popupCentre.y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: popupCentre.x, y: popupCentre.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: popupCentre.x, y: popupCentre.y, button: 'left', clickCount: 1 });
  await frame();
  const dialogAfterInsideClick = await style('.t-dialog-popup');
  assert.equal(dialogAfterInsideClick.ending, false, 'a click inside the popup must not dismiss the dialog');
  assert.equal(dialogAfterInsideClick.opacity, '1');
  evidence.normalMotion.dialogInsideClick = dialogAfterInsideClick;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 2, y: 2 });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 2, y: 2, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 2, y: 2, button: 'left', clickCount: 1 });
  await delay(150);
  const dialogExit = await style('.t-dialog-popup');
  assert.equal(dialogExit.ending, true);
  assert.equal(dialogExit.pointerEvents, 'none');
  assert.ok(Number(dialogExit.opacity) > 0 && Number(dialogExit.opacity) < 1, JSON.stringify(dialogExit));
  await waitSelector('.t-dialog-popup', false);
  const dialogLifecycle = await lifecycle();
  assert.equal(dialogLifecycle.ending, true, 'modal rendered an ending-style frame while fading out');
  await stopLifecycleWatch();
  evidence.normalMotion.dialogExit150ms = { style: dialogExit, lifecycle: dialogLifecycle, closePoint: dialogBackdrop };

  await click('.light.gallery .t-button', 'Open backdrop-less modal');
  await waitSelector('.t-dialog-popup');
  await waitFor(() => evaluate('getComputedStyle(document.querySelector(".t-dialog-popup")).opacity === "1"'), 'backdrop-less modal enter fade complete');
  const backdropless = await evaluate(`(() => {
    const viewport = document.querySelector('.t-dialog-viewport');
    const popup = document.querySelector('.t-dialog-popup');
    const box = popup.getBoundingClientRect();
    const centre = document.elementFromPoint(
      Math.round(box.left + box.width / 2),
      Math.round(box.top + box.height / 2),
    );
    return {
      backdropCount: document.querySelectorAll('.t-dialog-backdrop').length,
      backdropHiddenAttr: viewport.getAttribute('data-backdrop-hidden'),
      viewportPointerEvents: getComputedStyle(viewport).pointerEvents,
      popupPointerEvents: getComputedStyle(popup).pointerEvents,
      outsideHitsViewport: document.elementFromPoint(2, 2) === viewport,
      outsideTag: (() => { const e = document.elementFromPoint(2, 2); return e ? e.nodeName + '.' + (e.className || '') : 'null'; })(),
      centreInsidePopup: popup.contains(centre),
      centreTag: centre ? centre.nodeName + '.' + (centre.className || '') : 'null',
    };
  })()`);
  assert.equal(backdropless.backdropCount, 0, 'a backdrop-less modal must omit the backdrop element: ' + JSON.stringify(backdropless));
  assert.equal(backdropless.backdropHiddenAttr, 'true', JSON.stringify(backdropless));
  assert.equal(backdropless.viewportPointerEvents, 'none', 'the full-bleed viewport must let clicks through: ' + JSON.stringify(backdropless));
  assert.equal(backdropless.popupPointerEvents, 'auto', 'the popup must stay clickable: ' + JSON.stringify(backdropless));
  assert.equal(backdropless.outsideHitsViewport, false, 'an outside point must reach the page, not the viewport: ' + JSON.stringify(backdropless));
  assert.equal(backdropless.centreInsidePopup, true, JSON.stringify(backdropless));
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 2, y: 2 });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 2, y: 2, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 2, y: 2, button: 'left', clickCount: 1 });
  await frame();
  const backdroplessAfterOutsideClick = await style('.t-dialog-popup');
  assert.equal(backdroplessAfterOutsideClick.ending, false, 'a click through the viewport must not dismiss a backdrop-less dialog');
  assert.equal(backdroplessAfterOutsideClick.opacity, '1');
  for (const type of ['keyDown', 'keyUp']) {
    await send('Input.dispatchKeyEvent', {
      type,
      key: 'Escape',
      code: 'Escape',
      windowsVirtualKeyCode: 27,
      nativeVirtualKeyCode: 27,
    });
  }
  await delay(150);
  const backdroplessAfterEscape = await style('.t-dialog-popup');
  assert.equal(backdroplessAfterEscape.ending, true, 'Escape must dismiss a backdrop-less dialog');
  await waitSelector('.t-dialog-popup', false);
  evidence.normalMotion.dialogBackdropless = {
    hitTest: backdropless,
    afterOutsideClick: backdroplessAfterOutsideClick,
    afterEscape: backdroplessAfterEscape,
  };

  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  await send('Page.navigate', { url: appUrl });
  await waitSelector('.gallery-page');
  await evaluate('document.querySelector(".light.gallery .t-tooltip-trigger button").focus()');
  await waitSelector('.t-tooltip-popup[data-open]');
  evidence.reducedMotion = await evaluate('(() => ({ preference:matchMedia("(prefers-reduced-motion: reduce)").matches, buttonTransition:getComputedStyle(document.querySelector(".light.gallery .t-button")).transitionProperty, switchThumbTransition:getComputedStyle(document.querySelector(".light.gallery .t-switch-thumb")).transitionProperty, toastTransition:getComputedStyle(document.querySelector(".light.gallery .t-toast-item")).transitionProperty, toastCountdownDisplay:getComputedStyle(document.querySelector(".light.gallery .t-toast-countdown")).display, tooltipTransition:getComputedStyle(document.querySelector(".t-tooltip-popup")).transitionProperty, collapsibleDuration:getComputedStyle(document.querySelector(".light.gallery .t-collapsible-content")).transitionDuration, skeletonShimmerDisplay:getComputedStyle(document.querySelector(".light.gallery .skeleton[data-animated]"),"::after").display }))()');
  assert.equal(evidence.reducedMotion.preference, true);
  assert.equal(evidence.reducedMotion.buttonTransition, 'none');
  assert.equal(evidence.reducedMotion.switchThumbTransition, 'none');
  assert.equal(evidence.reducedMotion.toastTransition, 'none');
  assert.equal(evidence.reducedMotion.toastCountdownDisplay, 'none');
  assert.equal(evidence.reducedMotion.tooltipTransition, 'none');
  assert.equal(evidence.reducedMotion.collapsibleDuration, '0s');
  assert.equal(evidence.reducedMotion.skeletonShimmerDisplay, 'none');

  await send('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
  });
  await send('Page.navigate', { url: appUrl });
  await waitSelector('.light.gallery .t-toast-viewport');
  evidence.mobileToastViewport = await evaluate('(() => { const element=document.querySelector(".light.gallery .t-toast-viewport"); const style=getComputedStyle(element); const collect=rules=>rules.flatMap(rule=>{ if (rule.style) return rule.selectorText?.includes(".t-toast-viewport") ? [rule] : []; if (!rule.cssRules || rule.conditionText && !matchMedia(rule.conditionText).matches) return []; return collect([...rule.cssRules]); }); const rules=[...document.styleSheets].flatMap(sheet=>{ try { return [...sheet.cssRules]; } catch { return []; } }); const rule=collect(rules).at(-1); const rect=element.getBoundingClientRect(); return {width:innerWidth, height:innerHeight, offset:style.getPropertyValue("--toaster-offset").trim(), insetBlockStart:style.insetBlockStart, insetBlockEnd:style.insetBlockEnd, insetInlineStart:style.insetInlineStart, insetInlineEnd:style.insetInlineEnd, box:{top:rect.top, left:rect.left, right:rect.right}, mobileRule:rule ? {insetBlockEnd:rule.style.getPropertyValue("inset-block-end"), insetBlockStart:rule.style.getPropertyValue("inset-block-start"), insetInline:rule.style.getPropertyValue("inset-inline"), offset:rule.style.getPropertyValue("--toaster-offset")} : null}; })()');
  assert.equal(evidence.mobileToastViewport.offset, '-40px');
  assert.equal(evidence.mobileToastViewport.insetBlockStart, '0px');
  assert.equal(evidence.mobileToastViewport.mobileRule.insetBlockEnd, 'auto');
  assert.equal(evidence.mobileToastViewport.mobileRule.insetInline, '0px');
  assert.equal(evidence.mobileToastViewport.mobileRule.offset, '-40px');
  assert.equal(evidence.mobileToastViewport.box.top, 0);
  assert.equal(evidence.mobileToastViewport.box.left, 0);
  assert.ok(evidence.mobileToastViewport.box.right <= evidence.mobileToastViewport.width);
  assert.ok(evidence.mobileToastViewport.box.right >= evidence.mobileToastViewport.width - 20);

  const evidenceJson = JSON.stringify(evidence, null, 2) + '\n';
  await writeFile(join(root, 'parity/ui/animation-browser-evidence.json'), evidenceJson);
  process.stdout.write(evidenceJson);
} finally {
  socket?.close();
  for (const child of [chrome, trunk]) {
    if (!child || child.exitCode !== null) continue;
    child.kill('SIGTERM');
    await Promise.race([once(child, 'exit'), delay(5000)]);
    if (child.exitCode === null) {
      child.kill('SIGKILL');
      await Promise.race([once(child, 'exit'), delay(1000)]);
    }
  }
  await delay(500);
  for (let attempt = 0; attempt < 5; attempt += 1) {
    try {
      await rm(profileDir, { recursive: true, force: true });
      break;
    } catch (error) {
      if (attempt === 4) throw error;
      await delay(200);
    }
  }
}
