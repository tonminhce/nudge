import { readFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
const minted = JSON.parse(readFileSync('/tmp/ref-token-dashedit.json', 'utf8'));
const token = minted.token;
const origin = creds.origin;

const session = await openSession({ port: 9413, width: 1440, height: 900 });
await session.goto(`${origin}/welcome`);
await session.evaluate(`(() => {
  document.cookie = 'accessToken=${token}; path=/; max-age=3600';
  return true;
})()`);
const signedIn = await session.evaluate(`(() => [
  location.href,
  Boolean(document.querySelector('nav, aside, [class*=sidebar], [class*=SideBar]')),
].join(' | '))()`);
console.log('after token seed:', signedIn);
await session.goto(`${origin}/object/company/5ce57075-dffa-4c86-9703-1b6cf6c5fdf7`);
await new Promise((resolve) => setTimeout(resolve, 12000));
console.log('record page:', await session.evaluate(`(() => [
  location.href,
  document.body.innerText.slice(0, 200).replace(/\\n/g, ' | '),
  [...document.querySelectorAll('[class*=Tab], [role=tab]')].map((n) => n.className.toString()).slice(0, 6).join(' ; '),
  Boolean(document.querySelector('[class*=page-layout]')),
].join(' || '))()`));
process.exit(0);
