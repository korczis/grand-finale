// The call for design partners (I0093, ADR 0013): the landing and the maintainers' page lead to an issue
// form that exists in this repository, in the reader's language, and say that it is public. The site
// posts no form and keeps nothing.
import fs from 'node:fs';
import { BASE, expect, sitemapUrls, siteText, test } from './fixtures.mjs';

const htmlOf = (url) => siteText(`${url.slice(BASE.length)}index.html`);

const CALLS = [['', 'design-partner-cs.yml', 'uvidí každý'], ['pro-koho/spravci-a-zakladatele/', 'design-partner-cs.yml', 'uvidí každý'],
  ['en/', 'design-partner.yml', 'Everyone can read'], ['en/for/maintainers-and-founders/', 'design-partner.yml', 'Everyone can read']];

for (const [path, form, warning] of CALLS) {
  test(`${path || 'the landing'} calls for design partners and opens ${form}`, async ({ page }) => {
    await page.goto(`${BASE}${path}`);
    const call = page.locator('[data-partner]');
    await expect(call).toBeVisible();
    await expect(call).toContainText(warning);
    // The heading and the button lead to the one form.
    const leads = await call.locator('a').evaluateAll((all) => all.map((x) => x.href));
    expect(leads).toEqual(Array(2).fill(`https://github.com/korczis/grand-finale/issues/new?template=${form}`));
    expect(fs.existsSync(new URL(`../../.github/ISSUE_TEMPLATE/${form}`, import.meta.url))).toBe(true);
    expect(await page.evaluate(() => [document.cookie, sessionStorage.length])).toEqual(['', 0]);
  });
}

test('only these pages call, and no page of the site posts a form', () => {
  const called = sitemapUrls().filter((u) => htmlOf(u).includes('data-partner'));
  expect(called.map((u) => u.slice(BASE.length)).sort()).toEqual(CALLS.map(([p]) => p).sort());
  for (const url of sitemapUrls()) expect(/<form[^>]+(?:action|method="?post)/i.test(htmlOf(url)), url).toBe(false);
});
