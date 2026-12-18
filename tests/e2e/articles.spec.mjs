// The long text of every page family in registry/articles/skeletons.toml (rule
// project.long-texts-follow-a-skeleton), one test a page, generated from the contract the generator
// writes (articles.contract.json): a new page is tested the moment it exists. What a reader gets on
// a phone and on a desktop is compared with what the registry says: the parts in the order of the
// one layout, headings, checklist, questions, length, links, and the way back from each cited page.
import fs from 'node:fs';
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const contract = JSON.parse(fs.readFileSync(new URL('./articles.contract.json', import.meta.url), 'utf8'));
const listed = new Set(sitemapUrls());

test('every page of a family is in the contract, in both languages', () => {
  expect(contract.pages.length).toBeGreaterThan(0);
  for (const p of contract.pages) {
    expect(listed.has(BASE + p.path), p.path).toBe(true);
    expect(contract.pages.find((x) => x.path === p.twin)?.twin, p.path).toBe(p.path);
  }
  expect(new Set(contract.pages.map((p) => p.family))).toEqual(new Set(Object.keys(contract.bar)));
});

for (const c of contract.pages) {
  test(`the article of ${c.path} says what the registry says`, async ({ page }) => {
    const bar = contract.bar[c.family];
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(BASE + c.path);
    const parts = await page.locator('[data-skeleton] [data-part]').evaluateAll((es) => es.map((e) => e.dataset.part));
    expect(parts).toEqual(['hero', 'body', 'article', 'links']);
    const article = page.locator('[data-article]');
    await expect(article).toHaveCount(1);
    await expect(article).toBeVisible();
    const heads = article.locator('[data-article-section] h3');
    expect(await heads.allInnerTexts()).toEqual(c.titles);
    expect(await heads.evaluateAll((hs) => hs.map((h) => h.id))).toEqual(c.ids);
    await expect(article.locator('[data-article-checklist] > li')).toHaveCount(c.steps);
    expect(c.steps).toBeGreaterThanOrEqual(bar.steps);
    expect(await article.locator('[data-article-questions] dt').allInnerTexts()).toEqual(c.questions);
    expect(c.questions.length).toBeGreaterThanOrEqual(bar.questions);

    // What a reader really gets: the paragraphs, lists and answers, not the headings.
    const read = (await article.locator('.gf-article').allInnerTexts()).join('\n');
    expect(read.length, 'characters on the page').toBeGreaterThanOrEqual(bar.characters * 0.97);
    expect(read, 'no Markdown is left unread').not.toMatch(/\]\(|\*\*|undefined/);

    // Every link of the registry stands in the text and leads to a page of the same language.
    const hrefs = new Set(await article.locator('a').evaluateAll((as) => as.map((a) => a.href.split('#')[0])));
    expect(new Set(c.links).size).toBeGreaterThanOrEqual(bar.links);
    for (const l of c.links) {
      expect(hrefs.has(BASE + l), `links ${l}`).toBe(true);
      expect(listed.has(BASE + l), `${l} is a page`).toBe(true);
      expect(l.startsWith('en/'), `${l} speaks ${c.lang}`).toBe(c.lang === 'en');
    }
    if (bar.outside) expect(c.outside.length).toBeGreaterThan(0);
    for (const u of c.outside) expect(await article.locator(`a[href="${u}"]`).count(), u).toBeGreaterThan(0);
    const wide = () => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(await wide(), 'a phone never scrolls sideways').toBeLessThanOrEqual(0);

    // The contents open each part; on a desktop they stay beside the text.
    await article.locator('nav a').last().click();
    await expect(article.locator('#article-questions')).toBeInViewport();
    await page.setViewportSize({ width: 1280, height: 800 });
    await article.locator('[data-article-section] h3').nth(2).scrollIntoViewIfNeeded();
    await expect(article.locator('nav a').first()).toBeInViewport();
    expect(await wide(), 'nor does a desktop').toBeLessThanOrEqual(0);
    expect(page.consoleErrors).toEqual([]);
  });
}

// Eight cited pages a test, so one more page adds work to the workers, not to one test's time.
test('the articles cite pages of this site', () => expect(contract.backlinks.length).toBeGreaterThan(20));
for (let i = 0; i < contract.backlinks.length; i += 8) {
  const some = contract.backlinks.slice(i, i + 8);
  test(`a cited page leads back to its articles: ${some[0].path} and ${some.length - 1} more`, async ({ page }) => {
    for (const b of some) {
      await page.goto(BASE + b.path);
      const back = new Set(await page.locator('#read-in + ul a').evaluateAll((as) => as.map((a) => a.href)));
      for (const by of b.by) expect(back.has(BASE + by), `${b.path} -> ${by}`).toBe(true);
    }
  });
}
