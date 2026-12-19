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
      await page.goto(MIRROR + p, { waitUntil: 'networkidle' });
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

test.describe('production as a reader opens it', () => {
  test.skip(!LIVE, 'production only');

  test('the home page applies its style and loads nothing over http', async ({ page }) => {
    const insecure = [];
    page.on('request', (r) => { if (r.url().startsWith('http:')) insecure.push(r.url()); });
    await page.goto(BASE, { waitUntil: 'networkidle' });
    const s = await styled(page);
    expect(s.css, 'app.css applied').toBe(1);
    expect(s.alpine).toBe(true);
    expect(insecure).toEqual([]);
  });
});
