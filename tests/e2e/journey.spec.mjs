// The reader's path in each language: home -> a need -> an audience -> its use case -> a rule it
// rests on -> the simulation step where that rule decided.
import { BASE, expect, test } from './fixtures.mjs';

for (const [lang, home] of [['cs', BASE], ['en', `${BASE}en/`]]) {
  test(`journey ${lang}: home, audience, use case, rule, simulation step`, async ({ page }) => {
    await page.goto(home);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    // The hero's second button leads to the needs (I0432), and a need to the story of a person.
    await page.locator('[data-hero-choose]').click();
    await expect(page.locator('#needs')).toBeInViewport();
    await page.locator('[data-need-person]').first().click();
    const audience = page.url();
    await expect(page.locator('#decision')).toBeVisible();
    await expect(page.locator('[data-consequence]')).toHaveCount(3);
    await page.locator('section[aria-labelledby=use-case] a').first().click();
    expect(page.url()).not.toBe(audience);
    // The decisions are one of the scenario's views; its links below stay whichever view is open.
    await page.locator('[data-tab="decisions"]').click();
    await expect(page.locator('#view-decisions table')).toBeVisible();
    await page.locator('section[aria-labelledby=rules] li a').first().click();
    await expect(page.locator('#engine code').first()).toBeVisible();
    await page.locator('#applied a[href*="step="]').first().click();
    await expect(page).toHaveURL(/[?&]step=\d+/);
    // Read in the page: page.url() may still name the page before, until Playwright hears of the move.
    const step = await page.evaluate(() => new URLSearchParams(location.search).get('step'));
    expect(Number(step)).toBeGreaterThan(0);
    await expect(page.locator(`#s${step}`)).toHaveClass(/ring/);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the next step offers the simulation beside the pilot in both languages', async ({ page }) => {
  for (const home of [BASE, `${BASE}en/`]) {
    await page.goto(home);
    await page.locator('[data-pilot] [data-pilot-request] ~ a').click();
    await expect(page.locator('#editor')).toHaveCount(1);
  }
});
