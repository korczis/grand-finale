// Prose is readable in both themes (I0027). The answers on the questions page were the one prose
// block without its dark form, so their links were dark grey on near black; the site audit found
// it. Every page is read for such a block, and the answers are measured in a browser.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

test('every block of prose has its dark form', () => {
  const missing = [];
  let seen = 0;
  for (const url of sitemapUrls()) {
    const rel = url.slice(BASE.length);
    for (const [, names] of siteText(`${rel}index.html`).matchAll(/ class="([^"]*)"/g)) {
      const all = names.split(/\s+/);
      if (!all.includes('format')) continue;
      seen += 1;
      if (!all.includes('dark:format-invert')) missing.push(`${rel}: ${names}`);
    }
  }
  expect(seen).toBeGreaterThan(20);
  expect([...new Set(missing)]).toEqual([]);
});

for (const at of ['otazky/', 'en/faq/']) {
  for (const theme of ['light', 'dark']) {
    test(`the answers and their links are readable (${at}, ${theme})`, async ({ page }) => {
      await page.addInitScript((t) => localStorage.setItem('color-theme', t), theme);
      await page.goto(BASE + at);
      await expect(page.locator('html')).toHaveClass(theme === 'dark' ? /dark/ : /^((?!dark).)*$/);
      const { links, weak } = await page.locator('main').first().evaluate((main) => {
        const cx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
        const pixel = (colour) => {
          cx.clearRect(0, 0, 1, 1);
          cx.fillStyle = colour;
          cx.fillRect(0, 0, 1, 1);
          return [...cx.getImageData(0, 0, 1, 1).data];
        };
        const light = (colour) => {
          const [r, g, b] = pixel(colour).slice(0, 3).map((v) => v / 255)
            .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const behind = (el) => {
          for (let x = el; x; x = x.parentElement) {
            const colour = getComputedStyle(x).backgroundColor;
            if (pixel(colour)[3] === 255) return colour;
          }
          return 'white';
        };
        const parts = [...main.querySelectorAll('dd.format, dd.format *')];
        return {
          links: parts.filter((x) => x.tagName === 'A').length,
          weak: parts.map((x) => {
            const [a, b] = [light(getComputedStyle(x).color), light(behind(x))];
            return [x.tagName, x.textContent.trim().slice(0, 40), (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)];
          }).filter(([, , ratio]) => ratio < 4.5),
        };
      });
      expect(links).toBeGreaterThan(5);
      expect(weak).toEqual([]);
    });
  }
}
