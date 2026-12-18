// The bar every "who it is for" page meets (rule project.audience-pages-meet-the-bar), walked over
// every audience page the sitemap lists, in both languages: the story's parts, a way into the
// simulation, similar situations, rules and features, and every link inside the page leading to a
// page that exists. The hub links every audience. Nothing here is typed per page.
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const listed = new Set(urls);
const isAudience = (u) => /\/(pro-koho|en\/for)\/[^/]+\/$/.test(u.slice(BASE.length - 1));
const audiences = urls.filter(isAudience);
const isSimulation = (u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u.slice(BASE.length - 1));
const bare = (href) => href.split('#')[0];

test('both languages list the same number of audience pages', () => {
  const cs = audiences.filter((u) => !u.startsWith(`${BASE}en/`));
  const en = audiences.filter((u) => u.startsWith(`${BASE}en/`));
  expect(cs.length).toBeGreaterThan(3);
  expect(en.length).toBe(cs.length);
});

for (const url of audiences) {
  test(`audience ${url.slice(BASE.length)} meets the bar`, async ({ page }) => {
    await page.goto(url);
    await expect(page.locator('h1')).toHaveCount(1);
    for (const id of ['helps', 'story', 'decision', 'cons']) {
      await expect(page.locator(`#${id}`), `${url} #${id}`).toHaveCount(1);
    }
    await expect(page.locator('[data-consequence]')).toHaveCount(3);
    expect((await page.locator('#story').locator('..').innerText()).split(/\s+/).length).toBeGreaterThan(40);

    const cta = await page.locator('header a.bg-brand').first().getAttribute('href');
    expect(isSimulation(cta), `${url} CTA ${cta}`).toBe(true);
    expect(listed.has(cta), `${url} CTA ${cta}`).toBe(true);

    const similar = await page.locator('#related-audiences + ul a').evaluateAll((as) => as.map((a) => a.href));
    expect(similar.length, `${url} similar situations`).toBeGreaterThan(0);
    for (const s of similar) expect(isAudience(s) && listed.has(s) && s !== url, `${url} -> ${s}`).toBe(true);
    for (const reason of await page.locator('#related-audiences + ul a span:nth-child(2)').allInnerTexts()) {
      expect(reason, `${url} similar situation without its reason`).toMatch(/^(Sdílí|Shares): \S/);
    }
    expect(await page.locator('#rules + ul a').count(), `${url} rules`).toBeGreaterThan(1);
    expect(await page.locator('#features + ul a').count(), `${url} features`).toBeGreaterThan(0);
    const limits = page.locator('[data-limit]');
    expect(await limits.count(), `${url} limits`).toBeGreaterThan(0);
    for (const text of await limits.locator('dd').allInnerTexts()) expect(text.trim().length, url).toBeGreaterThan(20);

    const internal = await page.locator('main a[href]').evaluateAll((as, base) =>
      as.map((a) => a.href).filter((h) => h.startsWith(base)), BASE);
    for (const h of internal) expect(listed.has(bare(h)), `${url} links to ${h}`).toBe(true);

    const twin = await page.locator('link[rel=alternate][hreflang]:not([hreflang="x-default"])')
      .evaluateAll((ls, u) => ls.map((l) => l.href).filter((h) => h !== u), url);
    expect(twin.some((h) => audiences.includes(h)), `${url} twin`).toBe(true);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the hub links every audience page of its language', async ({ page }) => {
  for (const hub of [`${BASE}pro-koho/`, `${BASE}en/for/`]) {
    await page.goto(hub);
    const hrefs = new Set(await page.locator('main a[href]').evaluateAll((as) => as.map((a) => a.href)));
    const mine = audiences.filter((u) => u.startsWith(`${BASE}en/`) === hub.startsWith(`${BASE}en/`));
    for (const u of mine) expect(hrefs.has(u), `${hub} -> ${u}`).toBe(true);
  }
});

test('an audience page reads on a phone without sideways scrolling', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const url of [audiences[0], audiences[audiences.length - 1]]) {
    await page.goto(url);
    const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(over, url).toBeLessThanOrEqual(0);
  }
});
