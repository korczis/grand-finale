// The glossary: a term opens at its own address from its first use on a technical page and leads back
// to the pages that use it.
import { BASE, expect, linkTo, test } from './fixtures.mjs';

for (const [lang, rule, glossary, counterpart] of [
  ['cs', 'pravidla/vedome-potvrzeni/', 'slovnik/', 'en/glossary/'],
  ['en', 'en/rules/deliberate-confirmation/', 'en/glossary/', 'slovnik/'],
]) {
  test(`glossary ${lang}: a term links once, opens its definition and leads back`, async ({ page }) => {
    await page.goto(BASE + rule);
    const links = page.locator(`#main a >> ${linkTo(`${BASE}${glossary}#`, '^=')}`);
    const ids = await links.evaluateAll((all) => all.map((a) => a.hash));
    expect(ids.length).toBeGreaterThan(2);
    expect(new Set(ids).size).toBe(ids.length);
    await links.first().click();
    await expect(page).toHaveURL(`${BASE}${glossary}${ids[0]}`);
    const term = page.locator(ids[0]);
    await expect(term).toBeInViewport();
    await term.locator('summary').focus();
    await page.keyboard.press('Enter');
    await term.locator(`a >> ${linkTo(BASE + rule)}`).click();
    await expect(page).toHaveURL(BASE + rule);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`glossary ${lang}: every term has a definition, a use and no raw markup`, async ({ page }) => {
    await page.goto(BASE + glossary);
    const terms = await page.locator('[data-term]').evaluateAll((all) => all.map((t) => ({
      id: t.id,
      definition: t.querySelectorAll('dd')[1].textContent.trim(),
      uses: t.querySelectorAll('details a').length,
    })));
    expect(terms.length).toBeGreaterThan(30);
    expect(terms.filter((t) => !t.definition || !t.uses || t.definition.includes('`'))).toEqual([]);
    await page.locator('nav[aria-label=Main] [data-lang-switch]').click();
    await expect(page).toHaveURL(BASE + counterpart);
    await expect(page.locator('[data-term]')).toHaveCount(terms.length);
  });
}

test.describe('glossary on a phone, without JavaScript', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, javaScriptEnabled: false });
  for (const path of ['slovnik/', 'en/glossary/', 'otazky/']) {
    test(`${path} fits and its details open`, async ({ page }) => {
      await page.goto(BASE + path);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      const details = page.locator('[data-term] details').first();
      if (await details.count()) {
        await details.locator('summary').tap();
        await expect(details.locator('a').first()).toBeVisible();
      }
    });
  }
});
