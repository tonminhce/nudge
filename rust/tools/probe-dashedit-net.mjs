import { readFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const token = JSON.parse(readFileSync('/tmp/nudge-token-dashedit.json', 'utf8')).token;
const origin = creds.origin;

const session = await openSession({ port: 9412, width: 1440, height: 900 });
const events = [];
session.onMessage((message) => {
  const method = message.method;
  if (method === 'Network.requestWillBeSent') {
    const post = message.params.request.postData ?? '';
    if (/mutation/i.test(post)) {
      events.push({ kind: 'request', url: message.params.request.url, post: post.slice(0, 900) });
    }
  }
  if (method === 'Network.loadingFailed') {
    events.push({ kind: 'failed', id: message.params.requestId, error: message.params.errorText });
  }
  if (method === 'Runtime.consoleAPICalled') {
    const text = (message.params.args ?? [])
      .map((arg) => arg.value ?? arg.description ?? arg.unserializableValue ?? '')
      .join(' ');
    events.push({ kind: 'console', type: message.params.type, text: text.slice(0, 400) });
  }
});
await session.cdp('Runtime.enable');
await session.cdp('Network.enable');
await session.goto(`${origin}/welcome`);
await session.evaluate(`(() => {
  document.cookie = 'accessToken=${token}; path=/; max-age=3600';
  return true;
})()`);
await session.storage({ 'nudge.token': token, 'nudge.workspaceId': creds.workspaceId ?? '' });
await session.goto(`${origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.wait('Boolean(document.querySelector(".page-layout-grid"))', 45000);

const click = async (sel) => {
  const box = await session.evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(sel)});
    if (!node) return null;
    const r = node.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  if (!box) return false;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: +box.x.toFixed(1), y: +box.y.toFixed(1), button: 'none', buttons: 0, clickCount: 0 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: +box.x.toFixed(1), y: +box.y.toFixed(1), button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: +box.x.toFixed(1), y: +box.y.toFixed(1), button: 'left', buttons: 0, clickCount: 1 });
  return true;
};

const grip = await session.evaluate(`(() => {
  const node = document.querySelector('.react-grid-item:has(.widget .drag-handle) .drag-handle');
  if (!node) return null;
  const r = node.getBoundingClientRect();
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
})()`);

await click('.dashboard-layout-actions button');
await new Promise((resolve) => setTimeout(resolve, 1500));
console.log('edit mode:', await session.evaluate('document.querySelector(".page-layout-grid")?.getAttribute("data-editing")'));
const editGrip = grip ?? await session.evaluate(`(() => {
  const node = document.querySelector('.react-grid-item:has(.widget .drag-handle) .drag-handle');
  if (!node) return null;
  const r = node.getBoundingClientRect();
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
})()`);
await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: editGrip.x, y: editGrip.y, button: 'none', buttons: 0 });
await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: editGrip.x, y: editGrip.y, button: 'left', buttons: 1, clickCount: 1 });
for (let frame = 1; frame <= 10; frame += 1) {
  await session.cdp('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: +(editGrip.x - 15 * frame).toFixed(1),
    y: +(editGrip.y + 19 * frame).toFixed(1),
    button: 'left',
    buttons: 1,
  });
  await new Promise((resolve) => setTimeout(resolve, 40));
}
await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: editGrip.x - 150, y: editGrip.y + 190, button: 'left', buttons: 0, clickCount: 1 });
await new Promise((resolve) => setTimeout(resolve, 1200));
events.length = 0;
await click('.dashboard-layout-actions button');
await new Promise((resolve) => setTimeout(resolve, 5000));

const state = await session.evaluate(`(() => [
  document.querySelector('.page-layout-grid')?.getAttribute('data-editing'),
  document.querySelector('.record-error')?.textContent.trim() ?? null,
  [...document.querySelectorAll('.react-grid-item')].map((n) => getComputedStyle(n).gridColumnStart + ':' + getComputedStyle(n).gridRowStart).join(','),
].join(' | '))()`);
console.log('after save click:', state);
console.log('events:', JSON.stringify(events, null, 1).slice(0, 4000));
process.exit(0);
