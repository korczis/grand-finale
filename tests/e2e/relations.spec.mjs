// Relations derived from the registry, walked both ways: a FAQ answer links the rules and features
// that answer it and each of those pages links the question back; an architecture page links the
// rules it enforces and the other technical questions. Nothing here is typed per page. A term an
// answer links to the glossary is not a source; tests/e2e/glossary.spec.mjs walks those.
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const listed = new Set(urls);
const faqs = [`${BASE}otazky/`, `${BASE}en/faq/`];
const arch = urls.filter((u) => /\/(architektura|en\/architecture)\/[^/]+\/$/.test(u.slice(BASE.length - 1)));

for (const faq of faqs) {
  test(`every question of ${faq.slice(BASE.length)} leads on, and is linked back`, async ({ page }) => {
    await page.goto(faq);
    const items = page.locator('dl > div[id]');
    const n = await items.count();
    expect(n).toBeGreaterThan(3);
    const back = new Map();
    for (let i = 0; i < n; i += 1) {
      const id = await items.nth(i).getAttribute('id');
      const hrefs = await items.nth(i).locator('dd[data-faq-sources] a').evaluateAll((as) => as.map((a) => a.href));
      expect(hrefs.length, `#${id}`).toBeGreaterThan(0);
      for (const h of hrefs) {
        expect(listed.has(h), `#${id} -> ${h}`).toBe(true);
        back.set(h, [...(back.get(h) || []), id]);
      }
    }
    const [target, ids] = [...back.entries()][0];
    await page.goto(target);
    const questions = await page.locator('#questions + ul a').evaluateAll((as) => as.map((a) => a.href));
    for (const id of ids) expect(questions, `${target} -> #${id}`).toContain(`${faq}#${id}`);
  });
}

test('every architecture page links its siblings and only listed pages', async ({ page }) => {
  expect(arch.length).toBeGreaterThan(3);
  for (const url of arch) {
    await page.goto(url);
    const more = await page.locator('#arch-more + ul a').evaluateAll((as) => as.map((a) => a.href));
    const mine = arch.filter((u) => u !== url && u.startsWith(`${BASE}en/`) === url.startsWith(`${BASE}en/`));
    expect(more.sort(), url).toEqual(mine.sort());
    for (const h of await page.locator('#arch-rules + ul a, #arch-features + ul a').evaluateAll((as) => as.map((a) => a.href))) {
      expect(listed.has(h), `${url} -> ${h}`).toBe(true);
    }
  }
});
