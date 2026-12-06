// Why did the port's /welcome render no email input? Reads the DOM the way the probe does and reports the
// text plus the network state, without printing any credential or token value.
import { openSession } from '../../../tools/ui-parity-cdp.mjs';

const origin = process.argv[2] ?? 'http://localhost:3093';
const session = await openSession({ port: 9567, width: 1280, height: 900 });
const errors = [];
const page = session.tab;
if (page?.on) page.on('runtime.exceptionThrown', (e) => errors.push(String(e?.exceptionDetails?.text ?? '').slice(0, 120)));
await session.goto(`${origin}/welcome`);
await session.settle(4000);
const snap = await session.evaluate(`(() => {
  const inputs = [...document.querySelectorAll('input')].map((n) => n.type || n.getAttribute('name') || 'text');
  const buttons = [...document.querySelectorAll('button')].map((n) => (n.textContent ?? '').trim().slice(0, 28)).filter(Boolean);
  return JSON.stringify({
    url: location.href,
    title: document.title,
    bodyChars: (document.body?.innerText ?? '').length,
    text: (document.body?.innerText ?? '').replace(/\\s+/g, ' ').slice(0, 260),
    inputs, buttons,
    rootChildren: document.querySelector('#app, #root, main')?.children.length ?? null,
    wasmTag: !!document.querySelector('script[src*="wasm"], link[rel="modulepreload"]'),
    scriptCount: document.querySelectorAll('script').length,
  });
})();`);
console.log('SNAP=' + snap);
const probe = await session.evaluate(`(() => JSON.stringify({
  hasLocalStorage: Object.keys(localStorage).length,
  lsKeys: Object.keys(localStorage),
}))()`);
console.log('LS=' + probe);
console.log('EXC=' + JSON.stringify(errors.slice(0, 4)));
await session.close();
process.exit(0);
