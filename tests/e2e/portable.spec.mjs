// The same build works under any host and any path (I0490). On 2026-12-19 the site moved to the
// custom domain ifever.dev: every stylesheet and script was still named by its absolute
// korczis.github.io address, GitHub answered each with a 301 to http://ifever.dev/..., and the
// browser blocked them as mixed content, so readers saw the site without a style. Every link and
// asset is now relative (scripts/relativize.mjs); these tests serve the build where it was never
// built for, and read production as a reader's browser does.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, LIVE, PUBLIC, expect, test } from './fixtures.mjs';

const MIRROR = 'https://mirror.invalid/somewhere/else/';
const PAGES = ['', 'pravidla/', 'en/rules/', 'jak-to-funguje/'];

/** Serves site/public under MIRROR, and refuses (and records) any request that leaves it. */
async function mirror(context) {
  const strays = [];
  await context.route('**/*', (route) => {
    const url = route.request().url();
    if (!url.startsWith(MIRROR)) {
      strays.push(url);
      return route.abort();
    }
    let f = path.join(PUBLIC, decodeURIComponent(new URL(url).pathname).slice(new URL(MIRROR).pathname.length));
    if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, 'index.html');
    if (!f.startsWith(PUBLIC) || !fs.existsSync(f)) return route.fulfill({ status: 404, body: 'not found' });
    const type = { '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml' }[path.extname(f)];
    return route.fulfill({ status: 200, contentType: type ?? 'application/octet-stream', body: fs.readFileSync(f) });
  });
  return strays;
}

/** Records each stylesheet and script a page asks for (every hop of a redirect, each refusal) and
 * each console line about mixed content. A redirect hop and a request the browser blocks never
 * produce a 'response' event of their own, so the record starts from the request. */
function watchAssets(page) {
  const seen = { assets: [], mixed: [] };
  const byRequest = new Map();
  const kind = (r) => r.resourceType() === 'stylesheet' || r.resourceType() === 'script';
  page.on('request', (r) => {
    if (!kind(r)) return;
    const a = { url: r.url(), status: 0, redirected: Boolean(r.redirectedFrom()) };
    byRequest.set(r, a);
    seen.assets.push(a);
  });
  page.on('response', (res) => {
    const a = byRequest.get(res.request());
    if (a) a.status = res.status();
  });
  page.on('console', (m) => { if (/mixed content/i.test(m.text())) seen.mixed.push(m.text()); });
  return seen;
}

/** The stylesheets and scripts that did not come from `origin` over https in one answer: a request
 * to another origin, over http, after a redirect, refused, or answered other than 200. */
const foreign = (assets, origin) => assets.filter((a) =>
  new URL(a.url).origin !== origin || new URL(a.url).protocol !== 'https:' || a.redirected || a.status !== 200);

/** What a reader sees of the page's style and scripts. */
const styled = (page) => page.evaluate(() => ({
  css: [...document.styleSheets].filter((s) => s.href && /\/css\/app\.css/.test(s.href) && s.cssRules.length > 0).length,
  alpine: typeof window.Alpine === 'object',
  // Tailwind's antialiased class on <body> exists only when app.css applied.
  smoothing: getComputedStyle(document.body).webkitFontSmoothing,
  base: document.body.dataset.base,
}));

test.describe('a build served where it was never built for', () => {
  test.skip(LIVE, 'the build, not production');

  for (const p of PAGES) {
    test(`loads its style and scripts from its own place: /${p}`, async ({ browser }) => {
      const context = await browser.newContext();
      const strays = await mirror(context);
      const page = await context.newPage();
      const seen = watchAssets(page);
      await page.goto(MIRROR + p, { waitUntil: 'networkidle' });
      expect(seen.assets.length, 'stylesheets and scripts loaded').toBeGreaterThan(0);
      expect(foreign(seen.assets, new URL(MIRROR).origin)).toEqual([]);
      expect(seen.mixed).toEqual([]);
      const s = await styled(page);
      expect(s.css, 'app.css applied').toBe(1);
      expect(s.alpine, 'Alpine started').toBe(true);
      expect(s.smoothing).toBe('antialiased');
      expect(s.base.startsWith('http'), `data-base ${s.base} is relative`).toBe(false);
      // Every link of the page leads under the mirror, never to the address it was built for.
      const hrefs = await page.$$eval('a[href]', (as) => as.map((a) => a.href));
      const home = new URL(BASE).host;
      expect(hrefs.filter((h) => new URL(h).host === home)).toEqual([]);
      expect(strays.filter((u) => new URL(u).host === home || u.startsWith('http:'))).toEqual([]);
      await context.close();
    });
  }

  test('a click on a link stays under the mirror, and the search index loads from it', async ({ browser }) => {
    const context = await browser.newContext();
    await mirror(context);
    const page = await context.newPage();
    await page.goto(`${MIRROR}pravidla/`, { waitUntil: 'networkidle' });
    const link = page.locator('main a[href]').filter({ hasNot: page.locator('[href^="http"]') }).first();
    const href = await link.getAttribute('href');
    expect(href.startsWith('http') || href.startsWith('/'), `${href} is page-relative`).toBe(false);
    await link.click();
    await page.waitForLoadState('networkidle');
    expect(page.url().startsWith(MIRROR)).toBe(true);
    // site.js resolves data-base against the page: the absolute address it fetches is the mirror's.
    const base = await page.evaluate(() => new URL(document.body.dataset.base || './', document.baseURI).href);
    expect(base).toBe(MIRROR);
    await context.close();
  });

  test('the 404 page names its files from the root, as it is served at any depth', async () => {
    const html = fs.readFileSync(path.join(PUBLIC, '404.html'), 'utf8');
    const root = new URL(BASE).pathname;
    const refs = [...html.matchAll(/<(?:link|script)\b[^>]*(?:href|src)="([^"]+)"/g)].map((m) => m[1])
      .filter((r) => !/^https?:/.test(r) || !r.startsWith(BASE));
    expect(refs.length).toBeGreaterThan(0);
    for (const r of refs.filter((x) => /\.(css|js)(\?|$)/.test(x))) expect(r.startsWith(root), r).toBe(true);
  });
});

test('the asset check refuses what broke production on 2026-12-19', () => {
  const origin = 'https://ifever.dev';
  const ok = { url: 'https://ifever.dev/css/app.css', status: 200, redirected: false };
  expect(foreign([ok], origin)).toEqual([]);
  const moved = { url: 'https://korczis.github.io/grand-finale/css/app.css', status: 301, redirected: false };
  const insecure = { url: 'http://ifever.dev/css/app.css', status: 200, redirected: true };
  const plain = { url: 'http://ifever.dev/js/site.js', status: 200, redirected: false };
  const missing = { url: 'https://ifever.dev/js/gone.js', status: 404, redirected: false };
  const followed = { url: 'https://ifever.dev/js/site.js', status: 200, redirected: true };
  expect(foreign([moved, insecure, plain, missing, followed], origin)).toHaveLength(5);
});

test.describe('production as a reader opens it', () => {
  test.skip(!LIVE, 'production only');

  // The outage of 2026-12-19 in one check: every stylesheet and script went old address -> 301 ->
  // http://ifever.dev/..., and the browser blocked each as mixed content.
  for (const p of PAGES) {
    test(`/${p} takes every stylesheet and script from its own origin over https, unredirected`, async ({ page }) => {
      const insecure = [];
      page.on('request', (r) => { if (r.url().startsWith('http:')) insecure.push(r.url()); });
      const seen = watchAssets(page);
      // 'load': every stylesheet and script of the document is fetched or refused by then; a broken
      // page may never fall network-idle, and the finding, not a timeout, is what should fail.
      await page.goto(BASE + p, { waitUntil: 'load' });
      expect(seen.assets.length, 'stylesheets and scripts loaded').toBeGreaterThan(0);
      // A script the page starts by itself (the graph's libraries) may be asked for just before
      // 'load' and still be on its way: status 0 is judged once it had time to be answered. One the
      // browser blocks never is, so it still fails.
      await expect.poll(() => foreign(seen.assets, new URL(BASE).origin), { timeout: 15_000 }).toEqual([]);
      expect(seen.mixed, 'no Mixed Content in the console').toEqual([]);
      expect(insecure).toEqual([]);
      const s = await styled(page);
      expect(s.css, 'app.css applied').toBe(1);
      expect(s.alpine).toBe(true);
    });
  }

});
