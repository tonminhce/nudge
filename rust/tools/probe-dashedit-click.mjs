import { openSession } from './ui-parity-cdp.mjs';

const creds = JSON.parse(
  (await import('node:fs')).readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'),
);
const session = await openSession({
  port: Number(process.env.CDP ?? 9379),
  width: 1440,
  height: 900,
});
const logs = [];
session.onMessage?.((msg) => {
  if (msg.method === 'Runtime.consoleAPICalled') {
    logs.push(
      msg.params.type + ': ' + (msg.params.args ?? []).map((a) => a.value ?? a.description ?? '').join(' ').slice(0, 200),
    );
  }
  if (msg.method === 'Runtime.exceptionThrown') {
    logs.push(
      'EXCEPTION: ' + JSON.stringify(msg.params.exceptionDetails?.exception?.description ?? msg.params.exceptionDetails?.text).slice(0, 300),
    );
  }
});
await session.goto(`${creds.origin}/welcome`);
await session.evaluate(`(() => {
  document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';
  return true;
})()`);
await session.storage?.({ 'nudge.token': creds.accessToken, 'nudge.workspaceId': creds.workspaceId }).catch(() => {});
await session.goto(`${creds.origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.settle(9000);
const before = await session.evaluate(`(() => ({
  actions: Boolean(document.querySelector('.dashboard-layout-actions')),
  buttons: [...document.querySelectorAll('.dashboard-layout-actions button')].map((n) => n.textContent.trim()),
  gridAttrs: document.querySelector('.page-layout-grid')?.getAttributeNames?.() ?? null,
  items: document.querySelectorAll('.react-grid-item').length,
}))()`);
console.log('before:', JSON.stringify(before));
const clicked = await session.evaluate(`(() => {
  const node = [...document.querySelectorAll('button')].find((n) => n.textContent.trim() === 'Edit');
  if (!node) return 'no-button';
  node.click();
  return 'clicked';
})()`);
await session.settle(2500);
const after = await session.evaluate(`(() => ({
  gridAttrs: document.querySelector('.page-layout-grid')?.getAttributeNames?.() ?? null,
  gridEditing: document.querySelector('.page-layout-grid')?.getAttribute('data-editing') ?? null,
  cells: document.querySelectorAll('.page-layout-grid-cell').length,
  handles: document.querySelectorAll('.widget-card-resize-handle').length,
  grip: document.querySelectorAll('.drag-handle').length,
  actions: [...document.querySelectorAll('.dashboard-layout-actions button')].map((n) => n.textContent.trim()),
  tablist: Boolean(document.querySelector('.page-layout-tab-list')),
  newtab: Boolean(document.querySelector('.page-layout-tab-new')),
}))()`);
console.log('clicked:', clicked, 'after:', JSON.stringify(after));
console.log('logs:', logs.slice(-8).join(' || '));
await session.close();
