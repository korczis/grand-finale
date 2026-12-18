// The shell every page shares, seen as a reader sees it: each sidebar entry draws its icon, and a
// dark page shows the dark twin of every generated illustration. Pages come from the sitemap.
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const stories = sitemapUrls().filter((u) => /^(simulace|en\/simulate)\/[^/]+\/$/.test(u.slice(BASE.length)));

test('every sidebar entry has an icon that draws something', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const url of [BASE, `${BASE}en/`]) {
    await page.goto(url);
    const entries = await page.locator('#sidebar li a').evaluateAll((as) =>
      as.map((a) => ({ name: a.textContent.trim(), drawn: a.querySelectorAll('svg path').length })));
    expect(entries.length, url).toBeGreaterThan(5);
    expect(entries.filter((e) => e.drawn === 0), url).toEqual([]);
  }
});

for (const scheme of ['light', 'dark']) {
  test(`a ${scheme} simulation page shows the ${scheme} illustration`, async ({ page }) => {
    expect(stories.length).toBeGreaterThan(1);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1440, height: 900 });
    let pictured = 0;
    for (const url of stories) {
      await page.goto(url);
      // A simulation of no particular person carries no illustration.
      if (!await page.locator('main img[src*="gen/audience-"]').count()) continue;
      pictured += 1;
      const shown = await page.locator('main img[src*="gen/audience-"]:visible').evaluateAll((is) =>
        is.map((i) => i.getAttribute('src')));
      expect(shown.length, url).toBeGreaterThan(0);
      expect(shown.filter((s) => s.endsWith('-dark.svg') !== (scheme === 'dark')), url).toEqual([]);
    }
    expect(pictured).toBeGreaterThan(0);
  });
}
