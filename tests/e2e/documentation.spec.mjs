// I0530: the documentation in both languages. The index leads to every chapter; a chapter has its
// contents, numbered sections, sources and structured data; the page of the benchmarks shows a report
// of the very commit the site was built from, or says why it was refused or that there is none.
import fs from 'node:fs';
import { parse } from 'smol-toml';
import { BASE, expect, test } from './fixtures.mjs';

const { chapter: CHAPTERS } = parse(fs.readFileSync('registry/documentation.toml', 'utf8'));
const DIR = { cs: 'dokumentace/', en: 'en/documentation/' };
const at = (c, lang) => `${DIR[lang]}${c[`slug_${lang}`]}/`;
const other = { cs: 'en', en: 'cs' };

for (const lang of ['cs', 'en']) {
  test(`documentation ${lang}: the index leads to every chapter`, async ({ page }) => {
    await page.goto(BASE + DIR[lang]);
    for (const c of CHAPTERS) {
      await expect(page.locator(`main a[href$="/${at(c, lang)}"]`).first(), c.id).toBeVisible();
    }
    await page.locator(`main a[href$="/${at(CHAPTERS[0], lang)}"]`).first().click();
    await expect(page).toHaveURL(BASE + at(CHAPTERS[0], lang));
  });

  for (const c of CHAPTERS) {
    test(`documentation ${lang}: ${c.id} has its contents, sections and data`, async ({ page }) => {
      await page.goto(BASE + at(c, lang));
      const main = page.locator('[data-paper]');
      expect(await main.textContent()).not.toMatch(/\{\{|\[\[|undefined/);
      for (const h of await page.locator('[data-paper-toc] a').evaluateAll((as) => as.map((a) => a.hash))) {
        await expect(page.locator(h), h).toHaveCount(1);
      }
      const heads = await main.locator('article h2').allTextContents();
      expect(heads.map((h) => parseInt(h, 10))).toEqual(heads.map((_, i) => i + 1));
      await expect(page.locator('#limits')).toHaveCount(1);
      await expect(page.locator('link[rel=alternate][hreflang=' + other[lang] + ']'))
        .toHaveAttribute('href', new RegExp(`${at(c, other[lang])}$`));
      const types = await page.locator('script[type="application/ld+json"]').allTextContents();
      expect(types.join()).toContain('BreadcrumbList');
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(wide).toBeLessThanOrEqual(0);
    });
  }

  test(`documentation ${lang}: a cited source is in the list and leads out`, async ({ page }) => {
    await page.goto(BASE + at(CHAPTERS.find((c) => c.shows === 'figure'), lang));
    const cited = await page.locator('article a[href^="#ref-"]').evaluateAll((as) => as.map((a) => a.hash));
    expect(cited.length).toBeGreaterThan(0);
    for (const h of cited) await expect(page.locator(`${h} a[href^="https://"]`), h).toHaveCount(1);
    await expect(page.locator('[data-paper-figure]')).toHaveCount(1);
  });

  test(`documentation ${lang}: the figures are of this commit, or the page says why there are none`, async ({ page, request }) => {
    await page.goto(BASE + at(CHAPTERS.find((c) => c.shows === 'results'), lang));
    const { commit } = await (await request.get(`${BASE}build.json`)).json();
    const benches = page.locator('[data-bench-of]');
    await expect(benches).toHaveCount(2);
    for (const b of await benches.all()) {
      if (await b.locator('[data-bench-missing], [data-bench-refused] li[data-why]').count()) {
        await expect(b.locator('table')).toHaveCount(0);
        continue;
      }
      await expect(b.locator('[data-bench-standing=diagnostic]')).toBeVisible();
      await expect(b.locator('[data-bench-commit]')).toHaveAttribute('data-bench-commit', commit);
      expect(await b.locator('tbody tr').count()).toBeGreaterThan(5);
    }
  });
}
