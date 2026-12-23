// Every page the sitemap lists answers, renders one H1, logs no error, names itself canonical,
// carries its Open Graph card and draws a picture beside its heading only through the masthead;
// every hreflang pair is reciprocal; the 404 speaks both languages.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();

test('the sitemap lists both languages under the subdirectory', () => {
  expect(urls.length).toBeGreaterThan(100);
  for (const u of urls) expect(u.startsWith(BASE)).toBe(true);
  expect(urls).toContain(BASE);
  expect(urls).toContain(`${BASE}en/`);
});

for (const url of urls) {
  test(`page ${url.slice(BASE.length) || '/'}`, async ({ page }) => {
    const res = await page.goto(url);
    expect(res.status()).toBe(200);
    await expect(page.locator('h1')).toHaveCount(1);
    expect(await page.locator('link[rel=canonical]').getAttribute('href')).toBe(url);
    const og = await page.locator('meta[property="og:image"]').getAttribute('content');
    expect(og).toMatch(/^https?:\/\/.+\.png\?v=[0-9a-f]{16}$/);
    expect(await page.locator('meta[property="og:image:alt"]').getAttribute('content')).toBeTruthy();
    expect(await page.locator('script[type="application/ld+json"]').count()).toBeGreaterThan(0);
    // A picture beside the heading comes from gf/parts/masthead.html (rule
    // project.masthead-picture-fills-its-edge); the landing's full-width hero is its own version.
    const byHand = await page.evaluate(() => {
      const head = document.querySelector('h1')?.closest('header, [data-hero]');
      return head ? [...head.querySelectorAll('img, picture')]
        .filter((e) => !e.closest('[data-hero-picture], .gf-hero')).map((e) => e.getAttribute('src') || e.tagName) : [];
    });
    expect(byHand, 'a picture beside the heading that the masthead did not draw').toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('every hreflang pair is reciprocal', () => {
  const heads = new Map();
  for (const url of urls) {
    const html = siteText(url.slice(BASE.length) + (url.endsWith('/') ? 'index.html' : ''));
    const alts = Object.fromEntries([...html.matchAll(/<link rel="alternate" hreflang="([^"]+)" href="([^"]+)">/g)].map((m) => [m[1], m[2]]));
    heads.set(url, alts);
  }
  let pairs = 0;
  for (const [url, alts] of heads) {
    expect(alts.cs, url).toBeTruthy();
    expect(alts.en, url).toBeTruthy();
    expect(alts['x-default'], url).toBe(alts.cs);
    const self = url.startsWith(`${BASE}en/`) ? 'en' : 'cs';
    const other = self === 'en' ? 'cs' : 'en';
    expect(alts[self], url).toBe(url);
    expect(heads.get(alts[other])?.[self], `${alts[other]} -> ${url}`).toBe(url);
    pairs++;
  }
  expect(pairs).toBeGreaterThan(100);
});

test('an unknown path answers 404 in both languages', async ({ page }) => {
  const res = await page.goto(`${BASE}no-such-page/`);
  expect(res.status()).toBe(404);
  await expect(page.locator('main div[lang=cs] h1')).toBeVisible();
  await expect(page.locator('main div[lang=en] h1')).toBeVisible();
  await page.locator('main div[lang=en] a').first().click();
  await expect(page).toHaveURL(`${BASE}en/`);
});
