// A user-facing landing must remain a genuine entry point, not just a set of pretty cards.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, test } from './fixtures.mjs';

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
      await expect(landingAcademy).toHaveAttribute('href', BASE + academy);
      const face = await portrait.getAttribute('src');
      await first.locator('a[data-read-story]').click();
      await expect(page).toHaveURL(BASE + audience);
      await expect(page.locator('#story')).toBeVisible();
      await expect(page.locator(`header img[src="${face}"]`), 'the story shows the person of the card').toBeVisible();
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

// I0085: no dark band in the light theme, no white button in the dark one, and the words of the hero
// are read on the photograph itself: each stands on the pixels that are really behind it.
for (const [home, locale] of [['', 'cs'], ['en/', 'en']]) {
  for (const width of [390, 768, 1440]) {
    for (const theme of ['light', 'dark']) {
      test(`the landing keeps one theme: ${locale}, ${width}px, ${theme}`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await page.addInitScript((t) => localStorage.setItem('color-theme', t), theme);
        await page.goto(BASE + home);
        await expect(page.locator('html')).toHaveClass(theme === 'dark' ? /(^| )dark( |$)/ : /^((?!dark).)*$/);
        const odd = await page.evaluate((dark) => {
          const cx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
          return [...document.querySelectorAll('main *')].filter((el) => {
            const box = el.getBoundingClientRect();
            if (el.closest('svg') || box.width < 16 || box.height < 16) return false;
            cx.clearRect(0, 0, 1, 1);
            cx.fillStyle = getComputedStyle(el).backgroundColor;
            cx.fillRect(0, 0, 1, 1);
            const [r, g, b, a] = cx.getImageData(0, 0, 1, 1).data;
            const light = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
            return a > 200 && (dark ? light > 0.75 : light < 0.2);
          }).map((el) => `${el.tagName} ${el.textContent.trim().slice(0, 40)}`);
        }, theme === 'dark');
        expect(odd).toEqual([]);

        await expect.poll(() => page.locator('.gf-hero-picture img').evaluate((e) => e.complete && e.naturalWidth > 0)).toBe(true);
        const words = await page.evaluate(() => [...document.querySelectorAll('.gf-hero :is(.gf-hero-kicker, .gf-hero-title, .gf-hero-lead, .gf-hero-note, .gf-hero-secondary)')].map((el) => {
          const range = document.createRange();
          range.selectNodeContents(el);
          const lines = [...range.getClientRects()].filter((r) => r.width > 20).map((r) => [r.x, r.y, r.width, r.height]);
          return { name: el.className.match(/gf-hero-\w+/)[0], ink: getComputedStyle(el).color, large: parseFloat(getComputedStyle(el).fontSize) >= 24, lines };
        }));
        expect(words.length).toBe(5);
        await page.addStyleTag({ content: '.gf-hero-body { color: transparent !important } .gf-hero-body * { color: transparent !important; transition: none !important }' });
        const shot = (await page.screenshot({ scale: 'css' })).toString('base64');
        const worst = await page.evaluate(async ({ png, all }) => {
          const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
          const cx = new OffscreenCanvas(img.width, img.height).getContext('2d', { willReadFrequently: true });
          cx.drawImage(img, 0, 0);
          const lum = (r, g, b) => [r, g, b].map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
          const dot = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
          return all.map(({ name, ink, large, lines }) => {
            dot.fillStyle = ink;
            dot.fillRect(0, 0, 1, 1);
            const text = lum(...dot.getImageData(0, 0, 1, 1).data);
            let ratio = 21;
            for (const [x, y, w, h] of lines.filter(([, y, , h]) => y + h < img.height)) {
              const { data } = cx.getImageData(x, y, w, h);
              for (let i = 0; i < data.length; i += 4) {
                const back = lum(data[i], data[i + 1], data[i + 2]);
                ratio = Math.min(ratio, (Math.max(text, back) + 0.05) / (Math.min(text, back) + 0.05));
              }
            }
            return { name, ratio: Number(ratio.toFixed(2)), enough: ratio >= (large ? 3 : 4.5) };
          });
        }, { png: shot, all: words });
        expect(worst.filter((w) => !w.enough)).toEqual([]);
      });
    }
  }
}
