import fs from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const embed = JSON.parse(fs.readFileSync('/tmp/dmmono/embed.json', 'utf8'));

const chars = ['{', '"', 'm', 'p', 'S', ' '];
const sample = '"mcpServers"';

const html = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:"DM Mono Ref";font-style:normal;font-display:swap;font-weight:400;src:url(data:font/woff2;base64,${embed.b400})format("woff2");}
@font-face{font-family:"DM Mono Ref";font-style:normal;font-display:swap;font-weight:500;src:url(data:font/woff2;base64,${embed.b500})format("woff2");}
@font-face{font-family:"DM Mono";font-style:normal;font-display:swap;font-weight:400;src:url(data:font/woff2;base64,${embed.b400})format("woff2");}
@font-face{font-family:"DM Mono";font-style:normal;font-display:swap;font-weight:500;src:url(data:font/woff2;base64,${embed.b500})format("woff2");}
body{margin:0;background:#fff;color:#000}
.tok{font-weight:400;font-size:12px;line-height:18px;white-space:pre;display:inline;}
</style><body>
<div id="after"><span class="tok" style="font-family:'DM Mono',Menlo,Monaco,'Courier New',monospace">${sample}</span></div>
<div id="refbytes"><span class="tok" style="font-family:'DM Mono Ref',Menlo,Monaco,'Courier New',monospace">${sample}</span></div>
<div id="before"><span class="tok" style="font-family:'__NoMonoInstalled__',Menlo,Monaco,'Courier New',monospace">${sample}</span></div>
<div id="grid"></div>
<script>
(async () => {
  try { await document.fonts.load('400 12px "DM Mono"'); await document.fonts.load('500 12px "DM Mono"'); } catch (e) {}
  await document.fonts.ready;
  const measure = (id) => {
    const s = document.querySelector('#' + id + ' .tok');
    const r = s.getBoundingClientRect();
    const cs = getComputedStyle(s);
    return { id, w: +r.width.toFixed(3), h: Math.round(r.height), advancePerChar: +(r.width / ${sample.length}).toFixed(3),
      loaded: document.fonts.check('400 12px ' + JSON.stringify(id === 'refbytes' ? 'DM Mono Ref' : id === 'after' ? 'DM Mono' : '__NoMonoInstalled__')),
      resolvedFirst: cs.fontFamily.split(',')[0] };
  };
  const perChar = {};
  for (const c of ${JSON.stringify(chars)}) {
    const d = document.createElement('span');
    d.className = 'tok';
    d.style.fontFamily = "'DM Mono',Menlo,Monaco,'Courier New',monospace";
    d.textContent = c;
    document.getElementById('grid').appendChild(d);
    perChar[JSON.stringify(c)] = +d.getBoundingClientRect().width.toFixed(3);
  }
  window.__RESULT = JSON.stringify({ sample: ${JSON.stringify(sample)}, sampleLen: ${sample.length},
    states: ['after', 'refbytes', 'before'].map(measure), perCharWidthDMMono: perChar });
})();
</script></body>`;

fs.writeFileSync('/tmp/dmmono/page.html', html);
const session = await openSession({ port: Number(process.argv[2] || 9461) });
try {
  await session.goto('file:///tmp/dmmono/page.html');
  await session.wait('!!window.__RESULT', 15000);
  await session.settle(500);
  const result = JSON.parse(await session.evaluate('window.__RESULT'));
  fs.writeFileSync(new URL('./capture.json', import.meta.url), JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
} finally {
  await session.close();
}
