// Swagger UI on the API page: nothing of it is fetched before the reader's click, what the click
// costs stays in a budget, it reads the site's own files with GET and nothing else, under the
// policy every page has. These run on the build before it is deployed, so a failure stops it.
import { createRequire } from 'node:module';
import fs from 'node:fs';
import { gzipSync } from 'node:zlib';
import { DIRECTIVES } from '../../scripts/csp.mjs';
import { BASE, expect, siteText, test } from './fixtures.mjs';

const PAGES = { cs: 'api/', en: 'en/api/' };
const PARTS = /swagger|gf-explorer|openapi\.json|css\/explorer/;
const KB = 1024;
// Measured on 2026-12-30, compressed: 502 KB, of which the package's script is 465 KB.
const BUDGET = 560 * KB;
const AXE = fs.readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const spec = JSON.parse(siteText('api/v1/openapi.json'));
const operations = Object.values(spec.paths).flatMap((p) => Object.keys(p).filter((m) => /^(get|put|post|delete|options|head|patch|trace)$/.test(m)));

const ui = (page) => page.locator('#explorer-ui');
async function open(page, path = PAGES.en) {
  await page.goto(BASE + path);
  await page.locator('[data-explorer-open]').click();
  await expect(ui(page).locator('.opblock-tag').first()).toBeVisible({ timeout: 20_000 });
}
/** Every group unfolded, so each operation is in the page. */
async function unfold(page) {
  for (const tag of await ui(page).locator('.opblock-tag').all()) await tag.click();
}

test('explorer: the API offers only GET', () => {
  expect(operations.length).toBeGreaterThan(0);
  expect(new Set(operations)).toEqual(new Set(['get']));
});

for (const [lang, path] of Object.entries(PAGES)) {
  test(`explorer ${lang}: not a byte before the click, a budget after it`, async ({ page }) => {
    const bytes = [];
    page.on('response', (r) => { if (PARTS.test(r.url())) bytes.push(r.body().then((b) => [new URL(r.url()).pathname, gzipSync(b).length])); });
    await page.goto(BASE + path, { waitUntil: 'networkidle' });
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await page.waitForLoadState('networkidle');
    expect(await Promise.all(bytes), 'nothing before the click').toEqual([]);
    await page.locator('[data-explorer-open]').click();
    await expect(ui(page).locator('.opblock-tag').first()).toBeVisible({ timeout: 20_000 });
    const loaded = await Promise.all(bytes);
    const total = loaded.reduce((sum, [, n]) => sum + n, 0);
    expect(total, JSON.stringify(loaded)).toBeLessThan(BUDGET);
    expect(total, 'the explorer itself was measured').toBeGreaterThan(100 * KB);
    await unfold(page);
    await expect(ui(page).locator('.opblock')).toHaveCount(operations.length);
    await expect(ui(page).locator('.opblock:not(.opblock-get)')).toHaveCount(0);
    expect(page.consoleErrors, 'the policy refused nothing').toEqual([]);
  });
}

test('explorer: the page keeps the policy every page has', async ({ page }) => {
  await open(page);
  const policy = await page.locator('meta[http-equiv="Content-Security-Policy"]').getAttribute('content');
  const have = policy.split('; ').map((d) => d.replace(/ 'sha256-[^']+'/g, ''));
  expect(have).toEqual(DIRECTIVES.map((d) => d.join(' ')));
});

test('explorer: a file is read with GET from this site, and the answer is shown', async ({ page }) => {
  const asked = [];
  await open(page);
  page.on('request', (r) => asked.push([r.method(), r.url()]));
  await unfold(page);
  const one = ui(page).locator('.opblock').first();
  await one.locator('.opblock-summary-control').click();
  await one.locator('.try-out__btn').click();
  await one.locator('.btn.execute').click();
  await expect(one.locator('.live-responses-table tbody .response-col_status').first()).toContainText('200');
  expect(asked.length).toBeGreaterThan(0);
  for (const [method, url] of asked) {
    expect(method).toBe('GET');
    expect(url.startsWith(`${BASE}api/v1/`), url).toBe(true);
  }
});

test('explorer: anything but a GET of this site is refused, and no address can name another file', async ({ page }) => {
  await page.goto(`${BASE + PAGES.en}?url=https://example.com/other.json`);
  await page.locator('[data-explorer-open]').click();
  await expect(ui(page).locator('.opblock-tag').first()).toBeVisible({ timeout: 20_000 });
  const said = await page.evaluate(async (src) => {
    const { guard, own, here } = await import(src);
    const refused = (f) => { try { f(); return null; } catch (e) { return e.message; } };
    return {
      post: refused(() => guard({ method: 'POST', url: '/api/v1/index.json' })),
      far: refused(() => guard({ url: 'https://example.com/a.json' })),
      ref: refused(() => here({ a: [{ $ref: 'https://example.com/s.json' }] }, own('/api/v1/openapi.json'))),
      near: guard({ url: '/api/v1/index.json' }).url,
      plain: here({ jsonSchemaDialect: 'x', n: null, r: { $ref: '#/x' } }, own('/api/v1/openapi.json')),
    };
  }, `${BASE}js/gf-explorer.js`);
  expect(said).toEqual({
    post: 'refused: POST',
    far: 'refused: https://example.com',
    ref: 'refused: https://example.com',
    near: new URL('/api/v1/index.json', BASE).href,
    plain: { n: null, r: { $ref: '#/x' }, servers: [{ url: new URL('/api/v1', BASE).href }] },
  });
  expect(page.consoleErrors).toEqual([]);
});

for (const scheme of ['light', 'dark']) {
  test(`explorer: axe finds nothing in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await open(page);
    await unfold(page);
    const one = ui(page).locator('.opblock').first();
    await one.locator('.opblock-summary-control').click();
    await one.locator('.try-out__btn').click();
    await one.locator('.btn.execute').click();
    await expect(one.locator('.live-responses-table tbody .response-col_status').first()).toContainText('200');
    await page.evaluate(AXE);
    const found = await page.evaluate(() => window.axe.run('#explorer-section', { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }));
    expect(found.passes.length).toBeGreaterThan(5);
    expect(found.violations.map((v) => `${v.id}: ${v.nodes.slice(0, 3).map((n) => `${n.target} ${n.any[0]?.message ?? ''}`).join(' | ')}`)).toEqual([]);
  });
}

test('explorer: opened and used from the keyboard', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  await page.locator('[data-explorer-open]').focus();
  await page.keyboard.press('Enter');
  await expect(ui(page)).toBeFocused();
  await page.keyboard.press('Tab');
  const reached = () => page.evaluate(() => document.activeElement.closest('.opblock-tag-section') !== null);
  for (let i = 0; i < 4 && !(await reached()); i += 1) await page.keyboard.press('Tab');
  expect(await reached(), 'the first group takes the focus').toBe(true);
  await page.keyboard.press('Enter');
  await expect(ui(page).locator('.opblock').first()).toBeVisible();
});

test('explorer: fits a phone, with targets a finger can hit', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, PAGES.cs);
  await unfold(page);
  await ui(page).locator('.opblock-summary-control').first().click();
  await expect(ui(page).locator('.opblock-body').first()).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
  const small = await ui(page).locator('button, select, input').evaluateAll((all) => all
    .filter((e) => e.checkVisibility()).map((e) => [e.className, e.getBoundingClientRect()])
    .filter(([, r]) => r.width < 44 || r.height < 44).map(([c, r]) => `${c} ${r.width}x${r.height}`));
  expect(small).toEqual([]);
});

test('explorer: a file that does not come is said, and the reader can try again', async ({ page }) => {
  let broken = true;
  await page.route(`${BASE}api/v1/openapi.json`, (route) => (broken ? route.fulfill({ status: 500, body: '' }) : route.fallback()));
  await page.goto(BASE + PAGES.en);
  await page.locator('[data-explorer-open]').click();
  await expect(page.locator('[data-explorer-error]')).toContainText('500');
  broken = false;
  await page.locator('[data-explorer-open]').click();
  await expect(ui(page).locator('.opblock-tag').first()).toBeVisible({ timeout: 20_000 });
  await expect(page.locator('[data-explorer-error]')).toBeHidden();
});

for (const part of ['swagger-ui-bundle.js', 'explorer.css']) {
  test(`explorer: ${part} that does not load is said`, async ({ page }) => {
    await page.route(`**/${part}*`, (route) => route.abort());
    await page.goto(BASE + PAGES.en);
    await page.locator('[data-explorer-open]').click();
    await expect(page.locator('[data-explorer-error]')).toContainText(part);
  });
}

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('explorer: the endpoints and the file are still there', async ({ page }) => {
    await page.goto(BASE + PAGES.en);
    await expect(page.locator('[data-explorer-open]')).toBeHidden();
    await expect(page.locator('[data-kinds] li').first()).toBeVisible();
    await expect(page.locator('[data-file="openapi"]')).toBeVisible();
  });
});
