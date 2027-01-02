// The proofs: one page per invariant of formal/invariants.toml in both languages, read here from
// the record itself. What is proven in the model and what the code's tests exercise are two facts,
// a recorded gap is on the page and on the index, and the links lead both ways.
// @covers proof list-proofs
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, expect, linkTo, ROOT, siteText, test } from './fixtures.mjs';

const { invariant: ALL } = parse(fs.readFileSync(path.join(ROOT, 'formal/invariants.toml'), 'utf8'));
const LANGS = {
  cs: { index: 'dukazy/', of: (i) => ({ slug: i.slug_cs, ...i, ...i.cs }) },
  en: { index: 'en/proofs/', of: (i) => ({ slug: i.slug_en, ...i }) },
};
const json = (rel) => JSON.parse(siteText(rel));
const texts = (page, selector) => page.locator(selector).allTextContents();

for (const [lang, { index, of }] of Object.entries(LANGS)) {
  test(`proofs ${lang}: the index holds every invariant, and the open ones stand apart`, async ({ page }) => {
    await page.goto(BASE + index);
    // The cards under each group's heading, up to the next one.
    const under = await page.locator('[data-list-view="cards"] > li').evaluateAll((all) => {
      const groups = {};
      let now;
      for (const li of all) {
        if (li.hasAttribute('data-list-group')) now = groups[li.querySelector('h2').id] = [];
        else now.push(li.querySelector('a').href);
      }
      return groups;
    });
    for (const i of ALL.map(of)) {
      const card = page.locator(`[data-list-view="cards"] a >> ${linkTo(`${BASE}${index}${i.slug}/`)}`);
      await expect(card, i.id).toContainText(i.name);
      expect(under[i.gap ? 'gaps' : 'exercised'], i.id).toContain(await card.evaluate((a) => a.href));
    }
    expect(Object.values(under).flat()).toHaveLength(ALL.length);
    await expect(page.locator('[data-intro]')).toContainText('Lean');
    expect(page.consoleErrors).toEqual([]);
  });

  for (const i of ALL.map(of)) {
    test(`proofs ${lang}: ${i.id} states the proof, the tests and the gap from its record`, async ({ page }) => {
      await page.goto(`${BASE}${index}${i.slug}/`);
      await expect(page.locator('h1')).toHaveText(i.name);
      await expect(page.locator('[data-plain]')).toHaveText(i.plain);
      const proven = page.locator('[data-fact="proven"]');
      await expect(proven.locator('[data-theorem]')).toHaveText(i.theorem);
      await expect(proven.locator('[data-theorem]')).toHaveAttribute('href', /\/formal\/.*\.lean#L\d+$/);
      if (i.assumes.length) expect(await texts(page, '[data-assumes] li')).toEqual(i.assumes);
      else await expect(proven.locator('p[data-assumes]')).not.toBeEmpty();
      const run = page.locator('[data-fact="exercised"]');
      await expect(run).toHaveAttribute('data-exercised', i.rust_tests.length ? (i.gap ? 'part' : 'yes') : 'no');
      expect(await texts(page, 'ul[data-tests] a')).toEqual(i.rust_tests);
      await expect(run.locator('ul[data-runs] li')).toHaveCount(i.scenarios.length);
      if (i.gap) await expect(page.locator('[data-gap] p')).toHaveText(i.gap);
      else await expect(page.locator('[data-gap]')).toHaveCount(0);
      await expect(page.locator('[data-limit]')).toBeVisible();
      await page.locator('[data-statement] summary').click();
      await expect(page.locator('[data-statement] pre')).toContainText(`theorem ${i.theorem.split('.').pop()}`);
      // The rules it names name it back.
      const rules = await page.locator('section[aria-labelledby="rules"] li a').evaluateAll((all) => all.map((a) => a.href));
      expect(rules).toHaveLength(i.rules.length);
      for (const rule of rules) {
        await page.goto(rule);
        await expect(page.locator(`section[aria-labelledby="proofs"] a >> ${linkTo(`${BASE}${index}${i.slug}/`)}`), rule).toHaveCount(1);
      }
      expect(page.consoleErrors).toEqual([]);
    });
  }

  test(`proofs ${lang}: a scenario leads to what it shows, and back`, async ({ page }) => {
    const i = ALL.map(of).find((x) => x.scenarios.length && !x.gap);
    await page.goto(`${BASE}${index}${i.slug}/`);
    const scenario = await page.locator('[data-runs] a').first().evaluate((a) => a.href);
    await page.goto(scenario);
    await expect(page.locator(`section[aria-labelledby="proofs"] a >> ${linkTo(`${BASE}${index}${i.slug}/`)}`)).toHaveCount(1);
  });

  test(`proofs ${lang}: found by search, listed in the sitemap and published as data`, async () => {
    const found = json(`gen/nav/search.${lang}.json`).entries.map((e) => e.path);
    const listed = siteText('sitemap.xml');
    const data = json(`api/v1/${lang}/proofs/index.json`).items.map((d) => d.id);
    for (const i of ALL.map(of)) {
      expect(found).toContain(`${index}${i.slug}/`);
      expect(listed).toContain(`<loc>${BASE}${index}${i.slug}/</loc>`);
      expect(data).toContain(i.id.toLowerCase());
    }
  });
}

for (const width of [390, 1280]) {
  test(`proofs: every page fits ${width} px`, async ({ page }) => {
    test.slow(); // walks many pages
    await page.setViewportSize({ width, height: 844 });
    for (const i of ALL) {
      await page.goto(`${BASE}dukazy/${i.slug_cs}/`);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      expect(over, i.id).toBeLessThanOrEqual(0);
    }
  });
}

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('proofs: both facts, the gap and the exact statement are on the page', async ({ page }) => {
    const i = ALL.find((x) => x.gap);
    await page.goto(`${BASE}en/proofs/${i.slug_en}/`);
    await expect(page.locator('[data-fact]')).toHaveCount(2);
    await expect(page.locator('[data-gap]')).toContainText(i.gap);
    await page.locator('[data-statement] summary').click();
    await expect(page.locator('[data-statement] pre')).toBeVisible();
  });
});

for (const width of [390, 1280]) {
  test(`the drawing of every proof is readable at ${width} px and no name leaves its card`, async ({ page }) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width, height: 900 });
    for (const url of ALL.map((i) => `${BASE}en/proofs/${i.slug_en}/`)) {
      await page.goto(url);
      const canvas = page.locator('[data-graph-canvas]');
      await canvas.scrollIntoViewIfNeeded();
      await page.waitForFunction(() => document.querySelector('[data-graph-canvas]')?.__gf?.state === 'ready');
      const seen = await page.evaluate(() => {
        const { cy } = document.querySelector('[data-graph-canvas]').__gf;
        return { zoom: cy.zoom(), out: cy.nodes('.node').filter((n) => n.boundingBox({ includeNodes: false, includeEdges: false }).w > n.data('w')).map((n) => n.data('text')) };
      });
      expect(seen.zoom, `${url}: readable`).toBeGreaterThanOrEqual(width < 500 ? 0.65 : 0.8);
      expect(seen.out, `${url}: words inside their card`).toEqual([]);
    }
  });
}
