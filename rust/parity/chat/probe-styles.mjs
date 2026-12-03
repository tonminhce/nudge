import { mkdirSync, writeFileSync } from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const i = arg.indexOf('=');
    return i < 0 ? [arg, '1'] : [arg.slice(0, i).replace(/^--/, ''), arg.slice(i + 1)];
  }),
);

const origin = (args.origin ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001').replace(/\/$/, '');
const route = args.route ?? '/chat';
const out = args.out ?? 'rust/parity/chat/reference/style-probe-light.json';
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (cond, label, timeoutMs = 90000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await cond()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('timed out waiting for ' + label);
};

const session = await openSession({ width: 1440, height: 900 });
const { evaluate } = session;
const creds = JSON.parse(process.env.NUDGE_CHAT_CREDS ?? 'null');
if (!creds) throw new Error('NUDGE_CHAT_CREDS required');

try {
  await session.goto(origin + '/welcome');
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  await delay(2500);
  const gate = `([...document.querySelectorAll('button, a, div, span, p')]
    .filter((el) => /^continue$/i.test((el.textContent ?? '').trim()))
    .sort((a, b) => a.children.length - b.children.length)[0])`;
  if (await evaluate(`Boolean(${gate})`)) {
    await evaluate(`(${gate})?.click()`);
    await delay(2000);
  }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'email input');
  const submit = () =>
    evaluate(`(() => {
      const b = [...document.querySelectorAll('button')].find((x) => /sign in|continue|log in/i.test(x.textContent ?? ''));
      if (b) b.click();
      return Boolean(b);
    })()`);
  await evaluate(`(() => {
    const i = [...document.querySelectorAll('input')].find((x) => /email/i.test(x.placeholder ?? '')) ?? document.querySelector('input');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(creds.email)});
    i.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await delay(800);
  await submit();
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field', 30000);
  await evaluate(`(() => {
    const i = document.querySelector('input[type=password]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(creds.password)});
    i.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await delay(800);
  await submit();
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app');
  await delay(3000);
  await session.goto(origin + route);
  await waitFor(async () => (await evaluate("document.body?.innerText ?? ''")).includes('New chat'), 'chat ready');
  await delay(2500);

  const probe = await evaluate(`(() => {
    const props = ['display','flexDirection','gap','alignItems','justifyContent','paddingTop','paddingRight','paddingBottom','paddingLeft','marginBottom','borderBottomWidth','borderBottomColor','backgroundColor','borderTopWidth','borderTopColor','borderRadius','height','width','minHeight','position','top','left','overflowY','boxSizing','flexGrow','flexShrink','maxWidth','textAlign','flex','color','fontSize','fontWeight','lineHeight','fontFamily'];
    const box = (el) => { const r = el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map((v) => Math.round(v)); };
    const chain = (el) => {
      const out = [];
      let node = el;
      while (node) {
        const s = getComputedStyle(node);
        out.push({
          tag: node.tagName.toLowerCase(),
          cls: (node.getAttribute('class') ?? '').slice(0, 70),
          attrs: Object.fromEntries([...node.attributes].filter((a) => a.name !== 'class').map((a) => [a.name, a.value.slice(0, 70)])),
          rect: box(node),
          style: Object.fromEntries(props.map((p) => [p, s[p]])),
        });
        node = node.parentElement;
      }
      return out;
    };
    const byText = (tag, re) => [...document.querySelectorAll(tag)].find((el) => re.test(el.textContent ?? ''));
    const editor = document.querySelector('.tiptap');
    const placeholder = document.querySelector('.tiptap p');
    const promptButton = byText('button', /Create a workflow/);
    const banner = document.querySelector('[data-status="error"]');
    const title = byText('div', /^New chat$/);
    const composer = promptButton ? promptButton.closest('div').parentElement.parentElement : null;
    const send = [...document.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Send message');
    const tier = [...document.querySelectorAll('button')].find((b) => /Fast|Standard|Pro/.test(b.getAttribute('aria-label') ?? ''));
    const spans = (re) => [...document.querySelectorAll('span')].filter((el) => re.test(el.className ?? '')).map((el) => {
      const s = getComputedStyle(el);
      return { cls: (el.getAttribute('class') ?? '').slice(0, 40), attrs: Object.fromEntries([...el.attributes].map((a) => [a.name, a.value.slice(0, 60)])), rect: box(el), maskImage: s.maskImage, backgroundColor: s.backgroundColor, borderRadius: s.borderRadius, width: s.width, height: s.height, position: s.position, animationName: s.animationName, animationDuration: s.animationDuration, display: s.display };
    });
    return {
      editorChain: editor ? chain(editor) : null,
      placeholderBefore: placeholder ? Object.fromEntries(['content','color','position','float','height','width','pointerEvents','opacity','top','left','display'].map((p) => [p, getComputedStyle(placeholder, '::before')[p]])) : null,
      placeholderP: placeholder ? { attrs: Object.fromEntries([...placeholder.attributes].map((a) => [a.name, a.value])), style: Object.fromEntries(['display','height','width','lineHeight','fontSize','color','margin'].map((p) => [p, getComputedStyle(placeholder)[p]])) } : null,
      h2: (() => { const el = document.querySelector('h2'); if (!el) return null; const s = getComputedStyle(el); return { text: el.textContent, rect: box(el), margin: [s.marginTop, s.marginRight, s.marginBottom, s.marginLeft], padding: [s.paddingTop, s.paddingRight, s.paddingBottom, s.paddingLeft], fontSize: s.fontSize, fontWeight: s.fontWeight, lineHeight: s.lineHeight, letterSpacing: s.letterSpacing, textAlign: s.textAlign, display: s.display, color: s.color, fontFamily: s.fontFamily }; })(),
      avatar: spans(/_root_1qqt5_|_body_1qqt5_|_face_1qqt5_|_root_15z29_|_eye_15z29_/),
      promptButton: promptButton ? { rect: box(promptButton), style: Object.fromEntries(['display','gap','alignItems','justifyContent','paddingInline','borderRadius','backgroundColor','borderTopWidth','borderTopColor','color','fontSize','fontWeight','height','boxShadow','cursor'].map((p) => [p, getComputedStyle(promptButton)[p]])), outer: [...promptButton.attributes].map((a) => a.name + '=' + a.value), inner: [...promptButton.querySelectorAll('span,svg')].map((el) => ({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') ?? '').slice(0, 40), rect: box(el), style: Object.fromEntries(['width','height','gap','fontSize','color'].map((p) => [p, getComputedStyle(el)[p]])) })) } : null,
      promptList: promptButton ? { rect: box(promptButton.parentElement), style: Object.fromEntries(['display','gap','alignItems','justifyContent'].map((p) => [p, getComputedStyle(promptButton.parentElement)[p]])) } : null,
      banner: banner ? { rect: box(banner), attrs: Object.fromEntries([...banner.attributes].map((a) => [a.name, a.value])), style: Object.fromEntries(['display','gap','alignItems','justifyContent','padding','borderRadius','backgroundColor','color','fontSize','fontWeight','lineHeight','minHeight','height'].map((p) => [p, getComputedStyle(banner)[p === 'padding' ? 'paddingTop' : p]])), svg: (() => { const el = banner.querySelector('svg'); return el ? { cls: el.getAttribute('class'), attrs: Object.fromEntries([...el.attributes].map((a) => [a.name, a.value])), rect: box(el) } : null; })(), textNode: (() => { const el = [...banner.querySelectorAll('div')].find((x) => !x.children.length); return el ? { rect: box(el), style: Object.fromEntries(['fontSize','fontWeight','lineHeight','color','fontFamily','textAlign'].map((p) => [p, getComputedStyle(el)[p]])) } : null; })() } : null,
      title: title ? { rect: box(title), style: Object.fromEntries(['fontSize','fontWeight','lineHeight','color','fontFamily','letterSpacing','display','gap','alignItems'].map((p) => [p, getComputedStyle(title)[p]])) } : null,
      titleChain: title ? chain(title) : null,
      composerChain: composer ? chain(composer) : null,
      send: send ? { rect: box(send), attrs: [...send.attributes].map((a) => a.name + '=' + a.value), style: Object.fromEntries(['backgroundColor','color','borderRadius','cursor','opacity','width','height','borderTopColor'].map((p) => [p, getComputedStyle(send)[p]])), disabled: send.disabled } : null,
      tier: tier ? { rect: box(tier), attrs: [...tier.attributes].map((a) => a.name + '=' + a.value), style: Object.fromEntries(['backgroundColor','color','borderRadius','cursor','width','height','gap','paddingInline'].map((p) => [p, getComputedStyle(tier)[p]])), bars: [...tier.querySelectorAll('span')].map((b) => ({ cls: (b.getAttribute('class') ?? '').slice(0, 30), rect: box(b), style: Object.fromEntries(['width','height','backgroundColor','borderRadius','gap','display','alignItems'].map((p) => [p, getComputedStyle(b)[p]])) })) } : null,
      progress: spans(/_root_14fj6_|_ring_14fj6_|_track_14fj6_|_indicator_14fj6_/).concat([...document.querySelectorAll('svg')].filter((el) => el.querySelector('circle')).map((el) => ({ tag: 'svg', cls: el.getAttribute('class') ?? '', attrs: Object.fromEntries([...el.attributes].map((a) => [a.name, a.value])), rect: box(el), circles: [...el.querySelectorAll('circle')].map((c) => ({ cls: c.getAttribute('class'), attrs: Object.fromEntries([...c.attributes].map((a) => [a.name, a.value])) })) }))),
      aiChatMaxWidth: getComputedStyle(document.documentElement).getPropertyValue('--ai-chat-content-max-width') || null,
      squircleActive: CSS.supports('corner-shape', 'squircle'),
    };
  })()`);
  mkdirSync(out.slice(0, out.lastIndexOf('/')), { recursive: true });
  writeFileSync(out, JSON.stringify(probe, null, 1));
  console.log(Object.keys(probe).join(' '));
} finally {
  await session.close();
}
