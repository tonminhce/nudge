import { readFileSync } from 'node:fs';

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const pointOf = (elExpr) => `(() => {
  const el = ${elExpr};
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return JSON.stringify({ label: (el.textContent || el.getAttribute('aria-label') || el.placeholder || el.type || '').replace(/\\s+/g, ' ').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

export async function clickExpr(session, desc) {
  const raw = await session.evaluate(desc);
  if (!raw) return null;
  const { label, x, y } = JSON.parse(raw);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
  return label;
}

export async function clickSelector(session, selector) {
  return clickExpr(session, pointOf(`([...document.querySelectorAll(${JSON.stringify(selector)})]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 4 && r.height > 4; })
    .sort((a, b) => (a.getBoundingClientRect().width * a.getBoundingClientRect().height)
      - (b.getBoundingClientRect().width * b.getBoundingClientRect().height))[0])`));
}

export async function clickText(session, matcher) {
  return clickExpr(session, pointOf(`(() => {
    const rx = new RegExp(${JSON.stringify(matcher)}, 'i');
    return [...document.querySelectorAll('button,[role="button"],a,div,span,th,td')]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 6 && r.height > 6; })
      .filter((el) => {
        const label = (el.getAttribute('aria-label') || el.textContent || '').replace(/\\s+/g, ' ').trim();
        return label.length < 60 && rx.test(label);
      })
      .sort((a, b) => (a.getBoundingClientRect().width * a.getBoundingClientRect().height)
        - (b.getBoundingClientRect().width * b.getBoundingClientRect().height))[0];
  })()`));
}

export async function pressKey(session, key, code, vk, modifiers) {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', {
      type, key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers,
      ...(type === 'keyDown' && key === 'Enter' ? { text: '\r' } : {}),
    });
  }
  await settle(400);
}

export async function typeText(session, value) {
  await session.insertText(value);
  await settle(900);
}

export async function authenticate(session, config, landingPath = '/objects/people') {
  await session.goto(config.origin + '/welcome');
  await session.wait('document.readyState === "complete"', 40000);
  await settle(2200);
  if (config.mode === 'port') {
    const seeded = JSON.parse(readFileSync(config.token, 'utf8'));
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? config.origin,
    });
  } else {
    const creds = JSON.parse(readFileSync(config.creds, 'utf8'));
    if (await clickText(session, '^continue$')) await settle(2000);
    await session.wait('Boolean(document.querySelector("input"))', 40000);
    await clickExpr(session, pointOf('([...document.querySelectorAll("input")].find((i) => /email/i.test(i.placeholder || "")) || document.querySelector("input"))'));
    await session.insertText(creds.email);
    await settle(800);
    await clickText(session, '^sign in$|^continue$|^log in$');
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
    await clickExpr(session, pointOf('document.querySelector("input[type=password]")'));
    await session.insertText(creds.password);
    await settle(800);
    await clickText(session, '^sign in$|^continue$|^log in$');
    await session.wait('!location.pathname.startsWith("/welcome")', 90000);
    await settle(2500);
  }
  await session.goto(config.origin + landingPath);
  await session.wait('Boolean(document.querySelector("input, [class*=search], table"))', 60000);
  await settle(6000);
  return {
    url: await session.evaluate('location.href'),
    theme: await session.evaluate('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor'),
  };
}
