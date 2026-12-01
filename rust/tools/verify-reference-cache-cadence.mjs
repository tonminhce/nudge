import { readFile, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const CREDS_PATH = process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json';
const EVIDENCE_PATH = new URL('../parity/reference-cache-cadence-evidence.json', import.meta.url);
const DEBUG_PORT = Number(process.env.NUDGE_REF_PORT ?? 9336);
const IDLE_MS = Number(process.env.NUDGE_REF_IDLE_MS ?? 6000);

const creds = JSON.parse(await readFile(CREDS_PATH, 'utf8'));
const origin = (creds.origin ?? '').replace(/\/$/, '');
if (!origin) throw new Error('reference origin missing');

const classify = (postData) => {
  if (!postData) return 'other';
  if (/FindManyPeople|query People|people\(paging/.test(postData)) return 'recordRows';
  if (/FindOneConnection|aggregate|totalCount/.test(postData)) return 'aggregate';
  if (/currentUser|CurrentUser/.test(postData)) return 'currentUser';
  if (/getViews|Find.*Views|viewFields/.test(postData)) return 'views';
  if (/objects\(|ObjectMetadata|.metadata|core\.|fieldsList/.test(postData)) return 'metadata';
  if (/commandMenu|CommandMenu/.test(postData)) return 'commandMenu';
  return 'other';
};

const nativeSet = `(() => { const s=Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype,'value').set; return function(el,v){s.call(el,v); el.dispatchEvent(new Event('input',{bubbles:true}));}; })()`;

async function main() {
  const session = await openSession({ port: DEBUG_PORT });
  const requests = [];

  session.onMessage((message) => {
    if (message.method !== 'Network.requestWillBeSent') return;
    const { request } = message.params;
    if (request.method !== 'POST') return;
    if (!/\/graphql|\/metadata|\/rest\//.test(request.url)) return;
    requests.push({
      t: Math.round(message.params.timestamp * 1000),
      url: request.url.replace(origin, ''),
      category: classify(request.postData),
      phase: null,
    });
  });

  const markPhase = (phase) => { for (const e of requests) if (e.phase === null) e.phase = phase; };
  const countPhase = (phase) => {
    const inPhase = requests.filter((e) => e.phase === phase);
    const byCategory = {};
    for (const e of inPhase) byCategory[e.category] = (byCategory[e.category] ?? 0) + 1;
    return { total: inPhase.length, byCategory };
  };

  const evidence = { generatedAt: new Date().toISOString(), origin, email: creds.email, steps: [] };

  try {
    await session.goto(`${origin}/welcome`);
    await session.wait(`document.readyState === 'complete'`);
    await session.settle(1500);

    const emailFilled = await session.evaluate(`(() => {
      const s = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
      const el = document.querySelector('input[type=email], input[name*=mail i], input[placeholder*=mail i]');
      if (!el) return false;
      s.call(el, ${JSON.stringify(creds.email)}); el.dispatchEvent(new Event('input', { bubbles: true })); return true;
    })()`);
    await session.evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>/continue|next|sign in/i.test(x.textContent||'')); if(b) b.click(); return Boolean(b); })()`);
    await session.settle(2000);
    await session.evaluate(`(() => {
      const s = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
      const el = document.querySelector('input[type=password]');
      if (el) { s.call(el, ${JSON.stringify(creds.password)}); el.dispatchEvent(new Event('input', { bubbles: true })); }
      return Boolean(el);
    })()`);
    await session.evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>/sign in|log in|continue/i.test(x.textContent||'')); if(b) b.click(); return Boolean(b); })()`);

    const loggedIn = await session.wait(`!location.pathname.includes('/welcome') && !location.pathname.includes('/sign')`, 25000);
    evidence.steps.push({ step: 'login', emailFilled, loggedIn });

    markPhase('appBoot');
    await session.goto(`${origin}/objects/people`);
    const gridByRole = await session.wait(`document.querySelectorAll('[role="row"]').length > 1`, 15000);
    await session.settle(2500);
    markPhase('initial');
    const initial = countPhase('initial');

    await session.settle(IDLE_MS);
    markPhase('idle');
    const idle = countPhase('idle');

    const gridRendered = Boolean(gridByRole) || (initial.byCategory.recordRows ?? 0) > 0;
    evidence.loginWorked = Boolean(loggedIn);
    evidence.gridRendered = gridRendered;
    evidence.phases = { initial, idle };
    evidence.requests = requests;
    evidence.assertions = {
      logged_into_reference: Boolean(loggedIn),
      reference_loaded_people_query: (initial.byCategory.recordRows ?? 0) > 0,
      reference_idle_no_record_refetch:
        Boolean(loggedIn) && (idle.byCategory.recordRows ?? 0) === 0 && idle.total <= 2,
    };

    await writeFile(EVIDENCE_PATH, `${JSON.stringify(evidence, null, 2)}\n`);
    console.log(JSON.stringify(evidence.assertions, null, 2));
    console.log('phases', JSON.stringify(evidence.phases, null, 2));
  } catch (error) {
    evidence.failure = { message: error.message };
    try { evidence.failure.diag = await session.evaluate(`(() => ({ url: location.href, title: document.title, body: document.body.innerText.slice(0,400) }))()`); } catch {}
    await writeFile(EVIDENCE_PATH, `${JSON.stringify(evidence, null, 2)}\n`);
    throw error;
  } finally {
    await session.close();
  }
}

await main();
