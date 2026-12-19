// The people of the guide are photographs of invented people (I0452). The list in each language
// shows every role's card photograph inside the card that leads to the role, and says that the
// people are invented and the photographs made with AI; every role's page opens with its detail
// photograph and the caption of its scene; no drawn person is left on any of them. The roles, the
// files, the captions and the pages come from the emitted data/images.json and the guide API, never
// typed here.
import { BASE, expect, siteText, test } from './fixtures.mjs';

const assets = JSON.parse(siteText('data/images.json')).assets;
const roles = Object.entries(assets).flatMap(([asset, a]) => a.entities
  .filter((e) => e.startsWith('people-'))
  .map((e) => ({ asset, a, id: e.slice('people-'.length) })));
const entry = (lang, id) => JSON.parse(siteText(`api/v1/${lang}/guide/${id}.json`));

/** Whether an image has arrived and the browser could decode it. */
const loaded = (img) => img.evaluate((e) => e.complete && e.naturalWidth > 0);

test('every person of the guide has a photograph of their own', () => {
  expect(roles.length).toBeGreaterThan(1);
  expect(new Set(roles.map((r) => r.id)).size).toBe(roles.length);
  expect(new Set(roles.map((r) => r.asset)).size).toBe(roles.length);
});

for (const lang of ['cs', 'en']) {
  test(`people ${lang}: the list shows each role's photograph and says the people are invented`, async ({ page }) => {
    const list = entry(lang, roles[0].id).data.kind_url;
    await page.setViewportSize({ width: 390, height: 900 });
    expect((await page.goto(list)).status()).toBe(200);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    const note = page.locator('[data-photo-note]');
    await expect(note).toHaveCount(1);
    await expect(note).toBeVisible();
    await expect(note).toContainText('AI');
    for (const r of roles) {
      const e = entry(lang, r.id);
      expect(e.data.kind_url, r.id).toBe(list);
      const img = page.locator(`a[href="${e.url}"] img`);
      await expect(img).toHaveAttribute('src', BASE + r.a.slots.card.src);
      await img.scrollIntoViewIfNeeded();
      await expect.poll(() => loaded(img), { message: r.id }).toBe(true);
    }
    expect(await page.content()).not.toContain('gen/person-');
    for (const width of [390, 1280]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    }
  });

  test(`people ${lang}: every role's page opens with its photograph and the caption of its scene`, async ({ page }) => {
    for (const r of roles) {
      const e = entry(lang, r.id);
      expect(e.data.portrait, r.id).toBe(BASE + r.a.slots.detail.src);
      expect(e.data.photo_caption, r.id).toBe(r.a.caption[lang]);
      expect((await page.goto(e.url)).status()).toBe(200);
      const img = page.locator('[data-hero-picture] img');
      await expect(img).toHaveAttribute('src', e.data.portrait);
      await expect.poll(() => loaded(img), { message: r.id }).toBe(true);
      await expect(page.locator('header [data-photo-note]')).toHaveText(r.a.caption[lang]);
      expect(await page.content(), r.id).not.toContain('gen/person-');
    }
  });
}
