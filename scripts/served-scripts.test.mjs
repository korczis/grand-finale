// The check of what production serves (I0495), in a real browser against a local server that adds
// Cloudflare's beacon to one page and leaves the others as built.
import assert from 'node:assert/strict';
import http from 'node:http';
import test from 'node:test';
import { chromium } from '@playwright/test';
import { PAGES, added, foreign } from './served-scripts.mjs';

const BEACON = 'https://static.cloudflareinsights.com/beacon.min.js/v1';
const POLICY = '<meta http-equiv="Content-Security-Policy" content="script-src \'self\'">';

test('only another origin is foreign, each address once and without its query', () => {
  const base = 'https://ifever.dev/en/';
  assert.deepEqual(foreign(base, ['/js/a.js', 'https://ifever.dev/b.js', 'data:text/js,1',
    'blob:https://ifever.dev/1']), []);
  assert.deepEqual(foreign(base, [`${BEACON}?a=1`, `${BEACON}?a=2`]), [BEACON]);
});

test('a script a proxy added is named by page, blocked or not, and an empty page is refused', async () => {
  const own = '<script src="/js/site.js"></script>';
  const served = {
    '/': own,
    '/en/': `${own}<script defer src="${BEACON}"></script>`,
    '/js/site.js': '',
    '/bare/': '',
  };
  // First: a browser that is not installed must fail the test, not leave a server open for ever.
  const browser = await chromium.launch();
  const server = http.createServer((q, r) => {
    const body = served[q.url];
    r.writeHead(body === undefined ? 404 : 200, {
      'content-type': q.url.endsWith('.js') ? 'text/javascript' : 'text/html',
    });
    r.end(q.url.endsWith('.js') ? body : `<!doctype html><meta charset="utf-8">${POLICY}${body}`);
  });
  await new Promise((done) => { server.listen(0, '127.0.0.1', done); });
  const base = `http://127.0.0.1:${server.address().port}/`;
  try {
    assert.deepEqual(await added(base, browser, ['', 'en/', 'bare/']), [
      `${base}en/ was served with ${BEACON}, which we do not ship`,
      `${base}bare/ loads no script at all: this is not the page we ship`,
    ]);
  } finally {
    await browser.close();
    server.close();
  }
  assert.ok(PAGES.includes('') && PAGES.includes('en/'));
});
