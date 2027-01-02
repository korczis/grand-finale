// The maintainer and founder path (I0090): the audience page in each language is linked from the
// audiences index, shows the plan template's persona, its status (simulated: nothing is sent),
// every plan node's plain step text and the way into the simulation that replays the template's
// plan, and fits a phone without sideways scrolling. Texts and ids come from the emitted
// sim/templates.json, never typed here.
import { BASE, expect, linkTo, siteText, test } from './fixtures.mjs';

const template = (audience) =>
  JSON.parse(siteText('sim/templates.json')).templates.find((t) => t.audience === audience);

for (const [lang, index, path, simulate] of [
  ['cs', 'pro-koho/', 'pro-koho/spravci-a-zakladatele/', 'simulace/'],
  ['en', 'en/for/', 'en/for/maintainers-and-founders/', 'en/simulate/'],
]) {
  test(`maintainers and founders ${lang}: linked from the index, persona, steps, simulation`, async ({ page }) => {
    const t = template('maintainers-founders');
    expect(t.plan).toBe('maintainer-founder');
    await page.setViewportSize({ width: 390, height: 900 });
    expect((await page.goto(BASE + index)).status()).toBe(200);
    await page.locator(`main [data-list-item] a >> ${linkTo(BASE + path)}`).first().click();
    await expect(page).toHaveURL(BASE + path);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    const portrait = page.locator('header img').first();
    await expect.poll(() => portrait.evaluate((e) => e.complete && e.naturalWidth > 0)).toBe(true);

    const section = page.locator(`[data-template="${t.id}"]`);
    await expect(section.locator('[data-template-persona]')).toHaveText(t.persona[lang]);
    await expect(section.locator('[data-status="simulated"]')).toBeVisible();
    await expect(section.locator('[data-template-status]')).toBeVisible();
    await expect(section.locator('[data-template-steps] li')).toHaveCount(Object.keys(t.steps).length);
    for (const [node, text] of Object.entries(t.steps)) {
      await expect(section.locator(`[data-node="${node}"]`)).toContainText(text[lang]);
    }
    for (const width of [390, 768, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    }

    // The simulation it links replays the template's fixture, and the engine in the browser
    // reaches the digest the native engine recorded.
    await section.locator('[data-template-sim]').click();
    await expect(page).toHaveURL(new RegExp(`/${simulate}[a-z0-9-]+/$`));
    await expect(page.locator('[data-scenario]')).toHaveText(t.fixture.replace(/^sim\/|\.json$/g, ''));
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    expect(page.consoleErrors).toEqual([]);
  });
}

test('every template names a plan, its simulation file and a step text in both languages', async () => {
  const all = JSON.parse(siteText('sim/templates.json'));
  expect(all.schema).toBe('grand-finale.templates/v1');
  expect(all.templates.length).toBeGreaterThan(0);
  for (const t of all.templates) {
    expect(() => JSON.parse(siteText(t.fixture))).not.toThrow();
    expect(JSON.parse(siteText(t.fixture)).plan.id).toBe(t.plan);
    for (const text of [t.persona, ...Object.values(t.steps)]) {
      expect(text.cs.trim()).not.toBe('');
      expect(text.en.trim()).not.toBe('');
    }
  }
});
