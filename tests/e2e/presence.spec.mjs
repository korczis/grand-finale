// Where each feature can be seen (xtask/src/presence.rs, rule project.every-feature-is-present):
// the Features page lists every feature with its surfaces, and each number is exactly what the
// reader finds behind it. Features are read from the built site, never listed here.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const features = (hub) => sitemapUrls().filter((u) => u.startsWith(`${BASE}${hub}`) && u !== `${BASE}${hub}`);

for (const [lang, hub] of [['cs', 'funkce/'], ['en', 'en/features/']]) {
  test(`the matrix names every feature and leads to its surfaces (${lang})`, async ({ page }) => {
    await page.goto(BASE + hub);
    const rows = page.locator('[data-presence] tbody tr');
    const named = await rows.evaluateAll((ls) => ls.map((l) => l.querySelector('th[scope=row] a').href));
    expect(named.sort()).toEqual(features(hub).sort());
    const surfaces = await rows.evaluateAll((ls) => ls.map((l) => [...l.querySelectorAll('[data-surface]')].map((a) => a.dataset.surface).join(' ')));
    expect(new Set(surfaces).size, 'every feature has the same surfaces').toBe(1);
    for (const width of [390, 768, 1280, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      const cut = await page.locator('[data-surface] a').evaluateAll((as) => as.filter((x) => x.scrollWidth > x.clientWidth).map((x) => x.textContent));
      expect(cut, `${width} px: every name and number fits its cell`).toEqual([]);
    }
    await rows.first().locator('[data-surface=rules] a').click();
    await expect(page).toHaveURL(/\/#rules$/);
    await expect(page.locator('#rules')).toBeInViewport();
  });

  for (const url of features(hub)) {
    test(`every number is what the reader finds there: ${url.slice(BASE.length)}`, async ({ page }) => {
      await page.goto(url);
      const cells = await page.locator('[data-presence] [data-surface]').evaluateAll((tds) => tds.map((td) => ({
        surface: td.dataset.surface, href: td.querySelector('a').href, count: Number(td.dataset.sort),
      })));
      for (const { surface, href, count } of cells) {
        expect(count, `${url} ${surface}`).toBeGreaterThan(0);
        if (surface === 'docs') {
          const id = new URL(href).hash.slice(1);
          expect(siteText(`api/v1/${lang}/features/${id}.json`), `${url} names itself in the wiki`).toBeTruthy();
        } else if (surface === 'data') {
          expect(JSON.parse(siteText(href.slice(BASE.length))).url).toBe(url);
        } else {
          const section = page.locator(`section:has(> #${new URL(href).hash.slice(1)}), section#${new URL(href).hash.slice(1)}`).first();
          const items = surface === 'moments' ? '[data-moment-of]' : 'ul > li';
          expect(await section.locator(items).count(), `${url} ${surface}`).toBe(count);
        }
      }
    });
  }
}
