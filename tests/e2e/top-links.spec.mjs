// The reference links of the top bar (registry/navigation.toml, [[top]]): side by side where they
// fit, one labelled disclosure where they do not, in the drawer on a phone. One of the three is
// there at every width, whole, in one line and 44 px tall, in both languages.
import { BASE, expect, siteText, test, widerFont } from './fixtures.mjs';

const HOME = { cs: '', en: 'en/' };
const links = (lang) => JSON.parse(siteText(`gen/nav/top.${lang}.json`));
// The widths of the design, both sides of each breakpoint (640, 1024, 1280), and what 200 % zoom
// leaves of 1280, 1024 and 780.
const WIDTHS = [390, 480, 512, 639, 640, 768, 1023, 1024, 1279, 1280, 1536];
const shownAt = (w) => (w >= 1280 ? 'bar' : w >= 640 ? 'menu' : 'drawer');

/** Opens whatever holds the links at this width and returns them. */
async function reveal(page, width) {
  const where = shownAt(width);
  if (where === 'menu') await page.locator('[data-top-links="menu"] summary').click();
  if (where === 'drawer') {
    await page.locator('[data-drawer-toggle="sidebar"]').click();
    await expect(page.locator('#sidebar')).toHaveAttribute('aria-modal', 'true');
  }
  return page.locator(`[data-top-links="${where}"] [data-top-link]`);
}

/** What of the bar is cut, wrapped, too small or lies over its neighbour. */
const faults = (page) => page.evaluate(() => {
  const nav = document.querySelector('nav.fixed');
  const seen = [...nav.querySelectorAll('a, button, summary')].filter((e) => e.checkVisibility() && !e.closest('dialog'));
  const out = [];
  const boxes = seen.map((e) => [e, e.getBoundingClientRect()]);
  for (const [e, r] of boxes) {
    const name = e.textContent.trim().slice(0, 20) || e.getAttribute('aria-label');
    if (r.width < 44 || r.height < 44) out.push(`${name}: ${r.width}x${r.height}`);
    if (r.left < 0 || r.right > window.innerWidth) out.push(`${name}: outside the window`);
    if (e.scrollWidth > e.clientWidth + 1) out.push(`${name}: cut`);
    if (r.height > 64) out.push(`${name}: wrapped`);
    for (const [f, q] of boxes) {
      const apart = r.right <= q.left + 0.5 || q.right <= r.left + 0.5 || r.bottom <= q.top + 0.5 || q.bottom <= r.top + 0.5;
      if (e !== f && !apart) out.push(`${name}: over ${f.textContent.trim().slice(0, 20)}`);
    }
  }
  if (document.documentElement.scrollWidth > window.innerWidth) out.push('the page scrolls sideways');
  return out;
});

for (const [lang, home] of Object.entries(HOME)) {
  // One test a width: all of them in one walk took 27 to 32 s of its 30 on a slow hosted runner.
  for (const [wide, width] of [false, true].flatMap((f) => WIDTHS.map((w) => [f, w]))) {
    test(`top links ${lang} at ${width} px${wide ? ', a wide font' : ''}: whole and reachable`, async ({ page }) => {
      await page.setViewportSize({ width, height: 800 });
      await page.goto(BASE + home);
      if (wide) await widerFont(page);
      expect(await faults(page)).toEqual([]);
      const shown = await reveal(page, width);
      await expect(shown).toHaveCount(links(lang).length);
      for (const [n, t] of links(lang).entries()) {
        await expect(shown.nth(n)).toBeVisible();
        await expect(shown.nth(n)).toHaveText(t.title);
        await expect(shown.nth(n)).toLinkTo(t.url ?? BASE + t.path);
        const box = await shown.nth(n).boundingBox();
        expect(Math.min(box.width, box.height), t.title).toBeGreaterThanOrEqual(44);
        expect(box.height, `${t.title} stays on one line`).toBeLessThan(60);
        expect(box.x + box.width).toBeLessThanOrEqual(width);
      }
    });
  }

  test(`top links ${lang}: the disclosure works from the keyboard and closes`, async ({ page }) => {
    await page.setViewportSize({ width: 1024, height: 800 });
    await page.goto(BASE + home);
    const menu = page.locator('[data-top-links="menu"]');
    const name = menu.locator('summary');
    await name.focus();
    await page.keyboard.press('Enter');
    await expect(menu).toHaveAttribute('open', '');
    await page.keyboard.press('Tab');
    await expect(menu.locator('[data-top-link]').first()).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(menu).not.toHaveAttribute('open', '');
    await expect(name).toBeFocused();
    await page.keyboard.press('Enter');
    await page.mouse.click(700, 600);
    await expect(menu).not.toHaveAttribute('open', '');
    await name.focus();
    await page.keyboard.press('Enter');
    for (let i = 0; i <= links(lang).length; i += 1) await page.keyboard.press('Tab');
    await expect(menu, 'leaving it by Tab closes it').not.toHaveAttribute('open', '');
    expect(page.consoleErrors).toEqual([]);
  });
}

test('top links: the page a link leads to is marked as the current one', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  const own = links('en').filter((t) => t.path);
  expect(own.length).toBeGreaterThan(1);
  for (const t of own) {
    await page.goto(BASE + t.path);
    await expect(page.locator('[data-top-links="bar"] [aria-current="page"]')).toHaveText(t.title);
  }
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false, viewport: { width: 800, height: 800 } });
  test('top links: the disclosure still opens', async ({ page }) => {
    await page.goto(`${BASE}en/`);
    await page.locator('[data-top-links="menu"] summary').click();
    await expect(page.locator('[data-top-links="menu"] [data-top-link]').first()).toBeVisible();
  });
});
