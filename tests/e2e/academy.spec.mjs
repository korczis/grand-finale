// The Academy uses the same localized routes and synthetic scenarios as the rest of the atlas.
// Exercise the index, lesson self-check, reversible language pairing and the lesson's practice.
import { BASE, expect, test } from './fixtures.mjs';

for (const [lang, index, first, simulation, counterpart] of [
  ['cs', 'akademie/', 'akademie/plan-predem/', 'simulace/predani-digitalniho-archivu/', 'en/academy/plan-ahead/'],
  ['en', 'en/academy/', 'en/academy/plan-ahead/', 'en/simulate/digital-archive-handover/', 'akademie/plan-predem/'],
]) {
  test(`academy ${lang}: progression and applied lesson`, async ({ page }) => {
    await page.goto(BASE + index);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    const lessonLinks = page.locator('[data-academy-lesson]');
    expect(await lessonLinks.count()).toBeGreaterThan(1);
    await page.locator('[data-academy-start]').click();
    await expect(page).toHaveURL(BASE + first);
    await expect(page.locator('[data-academy-article] h2')).toHaveCount(3);
    for (const heading of await page.locator('[data-academy-article] h2 .zola-anchor').all()) {
      await expect(heading).toHaveCSS('opacity', '1');
      // The heading's own text names its link (WCAG 2.5.3), and it is a 44 px tap target.
      await expect(heading).not.toHaveAttribute('aria-label', /.*/);
      expect((await heading.boundingBox()).height).toBeGreaterThanOrEqual(44);
    }
    const details = page.locator('[data-academy-self-check] details');
    await expect(details.locator('p')).toBeHidden();
    await details.locator('summary').click();
    await expect(details.locator('p')).toBeVisible();
    await page.locator('[data-academy-next]').click();
    expect(page.url()).not.toBe(BASE + first);
    await page.goto(BASE + first);
    await page.locator('nav[aria-label=Main] [data-lang-switch]').click();
    await expect(page).toHaveURL(BASE + counterpart);
    await page.goto(BASE + first);
    await page.locator('section[aria-labelledby=lesson-connectors] a').first().click();
    await expect(page.locator('#related-academy')).toBeVisible();
    await page.locator('section[aria-labelledby=related-academy] a').first().click();
    await expect(page).toHaveURL(BASE + first);
    await page.locator('[data-academy-simulation]').first().click();
    await expect(page).toHaveURL(BASE + simulation);
    await expect(page.locator('#related-academy')).toBeVisible();
    await page.locator('section[aria-labelledby=related-academy] a').first().click();
    await expect(page).toHaveURL(BASE + first);
    expect(page.consoleErrors).toEqual([]);
  });
}

test.describe('academy on a phone without JavaScript', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, javaScriptEnabled: false });
  test('the complete learning path remains navigable and readable', async ({ page }) => {
    await page.goto(BASE + 'akademie/');
    const links = page.locator('[data-academy-lesson]');
    const count = await links.count();
    expect(count).toBeGreaterThan(1);
    for (let i = 0; i < count; i++) {
      await page.goto(BASE + 'akademie/');
      await links.nth(i).click();
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      await expect(page.locator('[data-academy-article]')).toBeVisible();
      await page.locator('[data-academy-self-check] summary').click();
      await expect(page.locator('[data-academy-self-check] details p')).toBeVisible();
      await expect(page.locator('[data-academy-simulation]').first()).toBeVisible();
    }
  });
});
