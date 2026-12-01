import { readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { openSession } from './ui-parity-cdp.mjs';

const { values: args } = parseArgs({
  options: {
    origin: { type: 'string' },
    creds: { type: 'string' },
    out: { type: 'string' },
    label: { type: 'string' },
    route: { type: 'string' },
  },
  required: ['origin', 'creds', 'out'],
});

const EMAIL_INPUT = 'input[autocomplete="email"], input[type="email"], input';

const clickSubmit = (session) => session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
  if (!button) throw new Error('MISSING_SUBMIT');
  button.click();
  return true;
})();`);

async function signIn(session, creds, origin) {
  await session.goto(origin + '/welcome');
  await session.wait('Boolean(document.querySelector("input"))', 30000);
  await session.fill(EMAIL_INPUT, creds.email);
  await session.settle(400);
  if (await session.evaluate('Boolean(document.querySelector("input[type=password]"))')) {
    await session.fill('input[type="password"]', creds.password);
    await session.settle(400);
    await clickSubmit(session);
  } else {
    await clickSubmit(session);
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
    await session.fill('input[type="password"]', creds.password);
    await session.settle(400);
    await clickSubmit(session);
  }
  await session.wait('Boolean(document.querySelector(".record-table-row"))', 30000);
}

const state = `(() => {
  const rows = [...document.querySelectorAll('.record-table-row')];
  const active = document.activeElement;
  const activeRow = active ? active.closest('.record-table-row') : null;
  return JSON.stringify({
    rowCount: rows.length,
    checked: rows.filter((row) => {
      const box = row.querySelector('input[type="checkbox"]');
      return box ? box.checked : false;
    }).length,
    activeRowIndex: activeRow ? rows.indexOf(activeRow) : null,
    sidePanelOpen: Boolean(document.querySelector('.record-side-panel[data-state="open"]')),
    createFormPresent: Boolean(document.querySelector('#record-create-form')),
  });
})();`;

const press = ({ key, ctrl = false, meta = false, shift = false, alt = false, rowIndex = 0 }) =>
  `(() => {
    const rows = [...document.querySelectorAll('.record-table-row')];
    const row = rows[${rowIndex}];
    if (!row) return 'NO_ROW';
    row.focus();
    row.dispatchEvent(new KeyboardEvent('keydown', {
      key: ${JSON.stringify(key)}, bubbles: true, cancelable: true,
      ctrlKey: ${ctrl}, metaKey: ${meta}, shiftKey: ${shift}, altKey: ${alt},
    }));
    return 'DISPATCHED';
  })();`;

async function main() {
  const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
  const session = await openSession();
  const evidence = { label: args.label ?? 'nudge', origin: args.origin, capturedAt: new Date().toISOString(), steps: [] };
  try {
    await signIn(session, creds, args.origin);
    if (args.route) {
      await session.goto(args.origin + args.route);
      await session.wait('document.querySelectorAll(".record-table-row").length > 1', 30000);
      await session.settle(500);
    }
    const record = async (action, expr) => {
      await session.evaluate(expr ?? 'true');
      await session.settle(300);
      const result = JSON.parse(await session.evaluate(state));
      evidence.steps.push({ action, result });
      return result;
    };
    await record('initial');
    await record('x-row0', press({ key: 'x' }));
    await record('x-row1', press({ key: 'x', rowIndex: 1 }));
    await record('shift-x-row2', press({ key: 'X', shift: true, rowIndex: 2 }));
    await record('ctrl-a', press({ key: 'a', ctrl: true }));
    await record('escape', press({ key: 'Escape' }));
    await record('j-down', press({ key: 'j' }));
    await record('j-down-again', press({ key: 'j' }));
    await record('k-up', press({ key: 'k' }));
    await record('arrow-down', press({ key: 'ArrowDown' }));
    await record('arrow-up', press({ key: 'ArrowUp' }));
    const { writeFile } = await import('node:fs/promises');
    await writeFile(args.out, JSON.stringify(evidence, null, 2));
    try {
      const png = await session.screenshot();
      evidence.screenshotBytes = png.length;
      await writeFile(args.out.replace(/\.json$/, '.png'), Buffer.from(png, 'base64'));
    } catch (shotError) {
      evidence.screenshotError = shotError && shotError.message ? shotError.message : String(shotError);
      await writeFile(args.out, JSON.stringify(evidence, null, 2));
    }
    console.log(JSON.stringify({ ok: true, out: args.out, steps: evidence.steps.length }));
  } catch (error) {
    console.error('CAPTURE_FAILED', error && error.message ? error.message : String(error));
    process.exitCode = 1;
  } finally {
    await session.close();
  }
}

main();
