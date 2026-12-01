import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname, join, normalize, resolve } from 'node:path';

const root = resolve(process.argv[2] ?? '../crates/front-app/dist');
const port = Number(process.argv[3] ?? 4188);
const cssOverride = process.argv[4] ? resolve(process.argv[4]) : null;

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.mjs': 'text/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.ttf': 'font/ttf',
  '.map': 'application/json',
};

const server = createServer(async (req, res) => {
  try {
    const url = new URL(req.url, 'http://127.0.0.1');
    let pathname = decodeURIComponent(url.pathname);
    const isPrimitives = cssOverride && /primitives-[a-z0-9]+\.css$/i.test(pathname);
    if (isPrimitives) {
      const body = await readFile(cssOverride);
      res.writeHead(200, { 'content-type': 'text/css', 'cache-control': 'no-store' });
      res.end(body);
      return;
    }
    let filePath = join(root, normalize(pathname));
    if (!filePath.startsWith(root)) {
      res.writeHead(403);
      res.end('forbidden');
      return;
    }
    let body;
    try {
      body = await readFile(filePath);
    } catch {
      body = await readFile(join(root, 'index.html'));
      filePath = join(root, 'index.html');
    }
    const type = MIME[extname(filePath)] ?? 'application/octet-stream';
    res.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' });
    res.end(body);
  } catch (error) {
    res.writeHead(500);
    res.end(String(error?.message ?? error));
  }
});

server.listen(port, '127.0.0.1', () => {
  process.stdout.write(`overlay-parity static server on http://127.0.0.1:${port} root=${root} cssOverride=${cssOverride ?? 'none'}\n`);
});
