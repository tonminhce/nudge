import { writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const REFERENCE = process.env.REFERENCE_PARITY_ORIGIN ?? 'http://127.0.0.1:3001';

const probe = `(async () => {
  const pick = (node) => {
    if (!node) return null;
    const s = getComputedStyle(node);
    return {
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
    };
  };
  const byText = (tag, re) => [...document.querySelectorAll(tag)].find((n) => re.test(n.textContent || ''));
  const email = document.querySelector('input[type="email"], input[autocomplete="email"], input[name="email"]');
  const anyInput = document.querySelector('form input');
  const submit = document.querySelector('button[type="submit"]') ?? byText('button', /sign in|continue|next|log in/i);
  const logo = document.querySelector('a[href*="welcome"], a[href="/"]');
  const hover = (node) => {
    if (!node) return null;
    node.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
    node.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
    node.dispatchEvent(new MouseEvent('pointerover', { bubbles: true }));
    return pick(node);
  };
  const focusState = (node) => {
    if (!node) return null;
    node.focus();
    return pick(node);
  };
  const root = getComputedStyle(document.documentElement);
  const tok = (n) => root.getPropertyValue(n).trim();
  return {
    tokens: {
      instant: tok('--t-animation-duration-instant'),
      fast: tok('--t-animation-duration-fast'),
      normal: tok('--t-animation-duration-normal'),
      slow: tok('--t-animation-duration-slow'),
    },
    email: pick(email),
    emailFocused: focusState(email ?? anyInput),
    anyInput: pick(anyInput),
    submit: pick(submit),
    submitHover: hover(submit),
    logoHover: hover(logo),
    url: location.href,
  };
})()`;

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9470) });
await session.goto(REFERENCE + '/welcome');
await session.wait('Boolean(document.querySelector("form input"))', 30000);
await session.settle(1200);
const result = await session.evaluate(probe);
await session.close().catch(() => {});
const out = process.env.OUT ?? 'parity/ui/reference-welcome-transition-2026-12-01.json';
writeFileSync(out, JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
