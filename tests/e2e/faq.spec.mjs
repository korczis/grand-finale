// What the FAQ says about the law (I0092, ADR 0013): the answers stand on the page in both languages,
// each links the text of the law or the authority it speaks of, and none shows an unresolved source.
import { BASE, expect, test } from './fixtures.mjs';

const pages = [['otazky/', ['Ne.', 'Ne.', 'Samotné nařízení ne']], ['en/faq/', ['No.', 'No.', 'The regulation itself does not']]];

for (const [path, starts] of pages) {
  test(`${path} says what Grand Finale is not, and where the law says so`, async ({ page }) => {
    await page.goto(`${BASE}${path}`);
    for (const [i, id] of ['will', 'advance-declaration', 'deceased-data'].entries()) {
      const answer = page.locator(`#${id} dd.format`);
      expect((await answer.innerText()).startsWith(starts[i]), id).toBe(true);
      const sources = await answer.locator('a').evaluateAll((as) => as.map((a) => a.href));
      expect(sources.filter((h) => /^https:\/\/(www\.zakonyprolidi\.cz|www\.nkcr\.cz|gdpr-text\.com)\//.test(h)).length, id).toBeGreaterThan(0);
    }
    await expect(page.locator('#hosting dd.format')).toContainText('MIT');
    await expect(page.locator('dl')).not.toContainText('out:');
    await page.locator('#will dt a').click();
    await expect(page).toHaveURL(`${BASE}${path}#will`);
  });
}
