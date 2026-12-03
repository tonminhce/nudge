# Browser capture blocked (2026-12-03)

The two-sided DOM leg for #271 was not produced. Chrome-for-Testing on this host
completes `file://` navigations but never completes an `http(s)://` navigation, so
`rust/tools/capture-date-timezone.mjs` wedges on `/welcome` for both targets.

## Observations, in the order they were taken

1. Both capture processes sat on `/welcome` with no stdout for 9-11 minutes
   (`/tmp/reltz-ref-capture.log`, `/tmp/reltz-port-capture.log` contain only the
   per-leg header line). `Runtime.evaluate` against their CDP endpoints
   (ports 9744 / 9704) timed out at 25 s.
2. The servers answer instantly over HTTP:
   `GET http://127.0.0.1:3000/objects/people` → 200 in 0.0007 s, and all 26 assets
   referenced by that document return 200 in under 25 ms, including the
   5,722,056-byte `nudge-front-app-e976b38d02ee8622_bg.wasm` (24 ms).
   `GET http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/welcome` → 200 in 0.31 s.
3. Bisect (`/tmp/reltz-bisect.mjs`, same `openSession` the harness uses):
   `after-open` answers on `about:blank`, `after-tz-override` answers,
   `Page.navigate` → `NAV_TIMEOUT`, every later `Runtime.evaluate` → `TIMEOUT`.
   So the command stream dies at the navigation, before any application code runs.
4. `--headless=new --dump-dom file:///tmp/ctrlsrv/index.html` dumps the DOM and the
   inline script ran (`<h1 id="h">ok</h1>`).
5. `--headless=new --dump-dom http://127.0.0.1:8899/index.html` (a plain
   `python3 -m http.server`, verified 200 by curl) produced an empty document and
   did not exit within 120 s. `https://example.com` likewise never completed.
6. `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` →
   `Firewall is disabled. (State = 0)`. `scutil --proxy` → no HTTP/HTTPS proxy,
   `ExceptionsList` `*.local`. `NO_PROXY` is set for shell tools only.
7. At write time 12 orphaned `--remote-debugging-port` Chrome parents had `ppid=1`,
   ages 19 minutes to 16 h 31 m, i.e. other lanes' capture sessions died the same way.

## Reference API side

`/private/tmp/nudge-ref-token.json` returns `UNAUTHENTICATED` / `Token invalid.` on a
read-only `people` query, and `mutation signIn(email, password)` against
`POST /metadata` answers HTTP 200 with no `data` key, so the reference wire row was
not re-obtained either.

## To finish the DOM leg once browser HTTP works

```sh
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/relative-tz
export CHROME_BIN="/Users/tonminh-mac/.cache/puppeteer/chrome/mac_arm-158.0.8127.107/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
CAPTURE_TARGET=nudge CAPTURE_ORIGIN=http://127.0.0.1:3000 \
  CAPTURE_TOKEN_FILE=/tmp/relative-tz-port-token.json \
  CAPTURE_TZ=Asia/Tokyo CAPTURE_ROW="Bob Diaz" CAPTURE_COLUMNS="Creation date" \
  CAPTURE_OUT=rust/parity/relative-tz/port-people-Asia_Tokyo.json \
  node rust/tools/capture-date-timezone.mjs
```

and the reference twin with `CAPTURE_TARGET=reference`,
`CAPTURE_ORIGIN` from `/private/tmp/nudge-ref-token.json`, `CAPTURE_CREDS=/tmp/nudge-ref-creds.json`.
The port fixture is `8136c07b-d9fe-4972-ba5e-a44ae47ae287` with
`createdAt = 2026-11-28T16:44:12.635Z` (see `port-row-wire.json`).
