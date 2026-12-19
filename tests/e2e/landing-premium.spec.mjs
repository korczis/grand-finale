// A user-facing landing must remain a genuine entry point, not just a set of pretty cards.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, linkTo, test } from './fixtures.mjs';

// One persona per audience of the registry, counted rather than typed.
const REGISTRY = fs.readFileSync(path.join(ROOT, 'registry/audiences.toml'), 'utf8').split(/^\[\[audience\]\]$/m).slice(1);
const AUDIENCES = REGISTRY.length;
// The large card belongs to the registry's first audience.
const field = (key) => new RegExp(`^${key}\\s*=\\s*"([^"]+)"`, 'm').exec(REGISTRY[0])[1];
const FEATURED = field('id');

for (const [locale, home, audience, academy] of [
  ['cs', '', `pro-koho/${field('slug_cs')}/`, 'akademie/'],
  ['en', 'en/', `en/for/${field('slug_en')}/`, 'en/academy/'],
]) {
  for (const width of [320, 390, 768, 1440]) {
    test(`premium landing ${locale} ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      expect((await page.goto(BASE + home)).status()).toBe(200);
      await expect(page.locator('html')).toHaveAttribute('lang', locale);
      await expect(page.locator('main h1')).toHaveCount(1);
      const hero = page.locator('.gf-hero-picture img');
      await expect(hero).toBeVisible();
      await expect.poll(() => hero.evaluate(e => e.complete && e.naturalWidth > 0)).toBe(true);
      const source = await hero.evaluate(e => e.currentSrc);
      expect(source).toContain(width < 640 ? 'continuity-hero-mobile.webp' : width < 1024 ? 'continuity-hero-medium.webp' : 'continuity-hero.webp');
      await expect(page.locator('[data-hero-actions] a')).toHaveCount(2);
      await expect(page.locator('.gf-hero-note')).toBeVisible();
      const first = page.locator(`[data-persona="${FEATURED}"]`);
      const portrait = first.locator('img');
      await first.scrollIntoViewIfNeeded();
      await expect.poll(() => portrait.evaluate(e => e.complete && e.naturalWidth > 0)).toBe(true);
      const image = await portrait.boundingBox();
      const detail = await first.locator('.gf-featured-content').boundingBox();
      if (width >= 1024) expect(image.x).toBeLessThan(detail.x);
      else expect(image.y).toBeLessThan(detail.y);
      await expect(page.locator('[data-persona]')).toHaveCount(AUDIENCES);
      for (const photo of await page.locator('[data-personas] img').all()) {
        await photo.scrollIntoViewIfNeeded();
        await expect.poll(() => photo.evaluate(e => e.complete && e.naturalWidth > 0)).toBe(true);
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
      expect(page.consoleErrors).toEqual([]);
      const landingAcademy = page.locator('[data-home-academy]');
      await expect(landingAcademy).toLinkTo(BASE + academy);
      const face = await portrait.evaluate((e) => e.src);
      await first.locator('a[data-read-story]').click();
      await expect(page).toHaveURL(BASE + audience);
      await expect(page.locator('#story')).toBeVisible();
      await expect(page.locator(`header img >> ${linkTo(face)}`), 'the story shows the person of the card').toBeVisible();
    });
  }
  test(`premium landing ${locale} dark mode and language switch`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(BASE + home);
    await page.locator('nav[aria-label=Main] button[x-data="theme"]').click();
    await expect(page.locator('html')).toHaveClass(/dark/);
    await expect(page.locator('#hero-h')).toBeVisible();
    await page.locator('nav a[data-lang-switch]').click();
    await expect(page.locator('html')).toHaveAttribute('lang', locale === 'cs' ? 'en' : 'cs');
    await expect(page.locator('[data-home-academy]')).toBeVisible();
  });
}
