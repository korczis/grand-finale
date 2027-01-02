// The defensive family D01-D20 (ADR 0019, xtask/src/defense.rs, gf/parts/defense.html): every use
// case page that carries a defense block shows it at a phone, a tablet and two desktop widths, in
// light and dark: its code, its honest status (simulated, derived from the engine and the adapter
// registry), its editorial photograph loaded in the manifest's crop, a duress reply's sealed track
// with what the person's device shows beside where the track ends and the limit that the reply is
// not undetectable, the pinned runs, and no sideways scroll. The refused run's link opens that run
// in the plan editor, which replays it with the same engine. The pages are read from the build, so
// a new defensive use case is walked without a change here.
// @covers use_case
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const htmlOf = (url) => siteText(`${url.slice(BASE.length)}index.html`);
const pages = sitemapUrls().filter((url) => htmlOf(url).includes('data-defense-code'));
const WIDTHS = [320, 390, 768, 1440];
const SCHEMES = ['light', 'dark'];

test('the build has every defensive use case in each language but D18, which is not built (I0542)', () => {
  const codes = (lang) => pages
    .filter((u) => (lang === 'en') === u.startsWith(`${BASE}en/`))
    .map((u) => /data-defense="(D\d\d)"/.exec(htmlOf(u))[1])
    .sort();
  const want = Array.from({ length: 20 }, (_, i) => `D${String(i + 1).padStart(2, '0')}`).filter((c) => c !== 'D18');
  expect(codes('cs')).toEqual(want);
  expect(codes('en')).toEqual(want);
});

for (const url of pages) {
  test(`defense ${url.slice(BASE.length)}`, async ({ page }) => {
    const en = url.startsWith(`${BASE}en/`);
    await page.goto(url);
    const panel = page.locator('[data-defense]');
    await expect(panel).toHaveAttribute('data-defense-status', 'simulated');
    await expect(panel.locator('[data-defense-status-label]')).toContainText(en ? 'simulated' : 'simul');
    // A plan with an effect on each of two paths says so: a run takes one path, never both.
    const effects = await panel.locator('[data-defense-effect] dt').allTextContents();
    expect(effects.length).toBeGreaterThan(0);
    const path = en ? 'one of its paths' : 'jedné z cest';
    for (const t of effects) expect(t.includes(path)).toBe(effects.length > 1);
    const duress = (await panel.locator('[data-defense-track]').count()) === 1;
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 });
      for (const colorScheme of SCHEMES) {
        await page.emulateMedia({ colorScheme });
        const at = `${width}px ${colorScheme}`;
        await expect(panel, at).toBeVisible();
        const photo = page.locator('[data-defense-photo] img');
        await photo.scrollIntoViewIfNeeded();
        await expect.poll(() => photo.evaluate((i) => i.complete && i.naturalWidth > 0), { message: at }).toBe(true);
        expect(await photo.getAttribute('alt'), at).toBeTruthy();
        // The manifest's focal point, never the browser's default centre.
        expect(await photo.evaluate((i) => i.style.objectPosition), at).toMatch(/%/);
        if (duress) {
          const track = panel.locator('[data-defense-track]');
          await expect(track.locator('[data-defense-track-principal]'), at).toBeVisible();
          await expect(track.locator('[data-defense-track-end]'), at).toBeVisible();
          await expect(track.locator('[data-defense-track-limit]'), at).toContainText(en ? 'not undetectable' : 'není nezjistitelná');
        }
        // A run's name reads as a line of words, never a column of one word each.
        const narrow = await panel.locator('[data-defense-run-label]').evaluateAll((ls) => ls.map((l) => l.getBoundingClientRect().width).filter((w) => w < 150));
        expect(narrow, `${at}: a run's name is squeezed`).toEqual([]);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        expect(overflow, `${at}: the page scrolls sideways`).toBeLessThanOrEqual(0);
        const wide = await panel.evaluate((p) => [...p.querySelectorAll('*')].filter((e) => e.getBoundingClientRect().right > p.getBoundingClientRect().right + 1).map((e) => e.outerHTML.slice(0, 80)));
        expect(wide, `${at}: something runs past the defense panel`).toEqual([]);
      }
    }
    // A duress run's sealed track: the device shows what a confirmation shows, and the track ends
    // where the engine ended it.
    if (duress) {
      const track = panel.locator('[data-defense-track]');
      expect(await track.locator('[data-defense-track-principal]').getAttribute('data-defense-track-principal')).toBe('confirmed');
      expect(await track.getAttribute('data-defense-track')).toBe(await track.locator('[data-defense-track-end]').getAttribute('data-defense-track-end'));
    }
    // The refused run never ends in an effect, and its link opens it in the editor.
    const refused = panel.locator('[data-defense-refused-run]');
    await expect(refused).toHaveCount(1);
    expect(await refused.getAttribute('data-ended')).not.toBe('effected');
    const scenario = await refused.getAttribute('data-defense-run');
    const href = await refused.locator('[data-defense-run-open]').getAttribute('href');
    expect(href).toContain(`?template=${scenario}#editor`);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(new URL(href, url).href);
    const editor = page.locator('#editor');
    await editor.scrollIntoViewIfNeeded();
    await expect(editor.locator('[data-editor="template"]')).toBeVisible();
    await expect(editor.locator('select[data-editor="scenario"]')).toHaveValue(scenario, { timeout: 30000 });
  });
}
