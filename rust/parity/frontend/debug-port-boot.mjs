import { readFileSync } from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const ORIGIN = process.env.DEBUG_ORIGIN ?? 'http://127.0.0.1:3077';
const ROUTE = process.env.DEBUG_ROUTE ?? '/workflows';
const TOKEN = process.env.DEBUG_TOKEN ?? '/tmp/nudge-stub-port-token.json';
const THEME = process.env.DEBUG_THEME ?? 'light';
const WAIT = Number(process.env.DEBUG_WAIT ?? 30000);

const file = JSON.parse(readFileSync(TOKEN, 'utf8'));
const token = file.token ?? file.accessToken;

const session = await openSession({ port: 9372, width: 1440, height: 900 });
await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: THEME }],
});
const logs = [];
session.onMessage((message) => {
  if (message.method === 'Runtime.consoleAPICalled') {
    logs.push(message.params.type + ' ' + (message.params.args ?? []).map((a) => a.value ?? a.description ?? '').join(' ').slice(0, 300));
  }
  if (message.method === 'Runtime.exceptionThrown') {
    logs.push('EXCEPTION ' + JSON.stringify(message.params.exceptionDetails?.exception?.description ?? message.params.text).slice(0, 400));
  }
});
await session.goto(ORIGIN + '/welcome');
await session.settle(4000);
await session.evaluate(`(() => {
  document.cookie = 'accessToken=${token}; path=/; max-age=3600';
  return true;
})()`);
await session.goto(ORIGIN + '/welcome');
await session.settle(6000);
await session.evaluate(`(() => {
  localStorage.setItem('nudge.token', ${JSON.stringify(token)});
  localStorage.setItem('nudge.workspaceId', ${JSON.stringify(file.workspaceId ?? '')});
  localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)});
  return true;
})()`);
await session.goto(ORIGIN + ROUTE);
await new Promise((resolve) => setTimeout(resolve, WAIT));
const dump = await session.evaluate(`(() => ({
  url: location.href,
  title: document.title,
  text: (document.body.innerText ?? '').replace(/\\s+/g, ' ').slice(0, 500),
  rootChildren: document.querySelector('#root, #app, body > div')?.children.length ?? -1,
  html: document.documentElement.outerHTML.length,
}))()`);
console.log(JSON.stringify(dump, null, 1));
console.log(logs.slice(0, 20).join('\n'));
await session.close().catch(() => {});
