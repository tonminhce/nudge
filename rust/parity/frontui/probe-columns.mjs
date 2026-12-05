import { readFileSync } from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(process.argv.slice(2).reduce((pairs, token, index, list) => {
  if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
  return pairs;
}, []));

const origin = args.origin;
const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
if (!origin || !creds.email) throw new Error('--origin and --creds are required');

const session = await openSession({ port: Number(args.port ?? 9488) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);
const clickSubmit = () => session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((n) => /sign in|continue|next/i.test(n.textContent ?? ''));
  button?.click();
  return Boolean(button);
})();`);

await session.goto(`${origin}/welcome`);
await wait('Boolean(document.querySelector("input"))');
await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
await session.settle(500);
await clickSubmit();
await wait('Boolean(document.querySelector("input[type=password]"))');
await session.fill('input[type="password"]', creds.password);
await session.settle(500);
await clickSubmit();
await wait('!location.pathname.startsWith("/welcome")');
await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.body) && ((document.body.innerText || "").includes("Created by") || document.querySelectorAll("[class*=table-cell],[class*=record-table-row]").length > 4)');
await session.settle(2500);

const dump = await session.evaluate(`(() => {
  const headers = [...document.querySelectorAll('[class*=header-cell]')].map((n) => ({
    cls: String(n.className).slice(0, 90),
    text: (n.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 40),
  }));
  const rowNodes = [...document.querySelectorAll('[class*=record-table-column-field]')]
    .filter((n) => !String(n.className).includes('header-cell')).slice(0, 24).map((n) => ({
      cls: String(n.className).slice(0, 90),
      text: (n.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 40),
      chip: Boolean(n.querySelector('span[class*=_root_], [class*=avatar], [class*=chip]')),
      nth: n.parentElement ? [...n.parentElement.children].indexOf(n) + 1 : -1,
      display: (() => { const d = n.querySelector('.record-table-cell-display'); return d ? (d.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 30) : null; })(),
    }));
  const rowChildren = [...document.querySelectorAll('[class*=record-table-row], [class*=table-row]')]
    .filter((r) => r.children.length > 3).slice(0, 1).map((r) => [...r.children].map((c, i) =>
      i + 1 + ':' + String(c.className).replace(/\\s+/g, '.').slice(0, 46) + '="' + (c.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 18) + '"'))
    .flat();
  return { landedUrl: location.pathname, headers, rowNodes, rowChildren };
})()`);

console.log(JSON.stringify(dump, null, 1));
await session.close?.();
process.exit(0);
