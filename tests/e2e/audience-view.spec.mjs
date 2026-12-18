// Every page says whom it is for and which view it is, and the home page sends each audience to
// its scenario in the view that audience starts with (I0044, rule project.presentation-doctrine,
// line 1). The views come from registry/audiences.toml and the page declares what was derived.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const VIEWS = ['story', 'a4', 'flow', 'timeline', 'decisions', 'audit', 'legal', 'developer'];
const declared = (html) => html.match(/<main id="main"[^>]*? data-audience="([^"]*)" data-page-view="([^"]*)"/)?.slice(1) ?? [];
const audiences = new Set([...siteText('en/index.html').matchAll(/data-persona="([^"]+)"/g)].map((m) => m[1]));

test('every page declares whom it is for and which view it is', () => {
  expect(audiences.size).toBeGreaterThan(10);
  const wrong = []; const seen = new Set();
  for (const url of sitemapUrls()) {
    const rel = url.slice(BASE.length);
    const [who = '', view = ''] = declared(siteText(`${rel}index.html`));
    const ids = who.split(' ').filter(Boolean);
    if (!ids.length || !ids.every((id) => id === 'everyone' || audiences.has(id)) || (ids.length > 1 && ids.includes('everyone'))) wrong.push(`${rel}: for "${who}"`);
    if (![...VIEWS, 'overview', 'reference'].includes(view)) wrong.push(`${rel}: view "${view}"`);
    ids.forEach((id) => seen.add(id));
  }
  expect(wrong).toEqual([]);
  expect([...audiences].filter((id) => !seen.has(id)), 'an audience no page is for').toEqual([]);
  // A page that names nobody is for everyone, whatever view it is; the API is for those who run it.
  for (const rel of ['', 'en/', 'jak-to-funguje/', 'en/how-it-works/']) expect(declared(siteText(`${rel}index.html`))[0], rel).toBe('everyone');
  expect(declared(siteText('en/api/index.html'))[0]).toBe('self-hosters maintainers-founders');
  // The only built page outside the sitemap.
  expect(declared(siteText('404.html'))).toEqual(['everyone', 'overview']);
});

for (const [lang, home] of [['cs', ''], ['en', 'en/']]) {
  test(`each home card opens its audience's scenario in that audience's view (${lang})`, async ({ page }) => {
    test.slow();
    await page.goto(BASE + home);
    const cards = await page.locator('[data-persona]').evaluateAll((all) => all.map((c) => {
      const a = c.querySelector('[data-opens-view]');
      return { id: c.dataset.persona, story: c.querySelector('[data-read-story]').href, href: a?.href, view: a?.dataset.opensView, text: a?.textContent };
    }));
    expect(cards.length).toBe(audiences.size);
    expect(new Set(cards.map((c) => c.view)).size, 'audiences start in different views').toBeGreaterThan(3);
    for (const c of cards) {
      expect(new URL(c.href).searchParams.get('view'), c.id).toBe(c.view);
      await page.goto(c.href);
      await expect(page.locator(`[data-view="${c.view}"]`), c.id).toBeVisible();
      await expect(page.locator('[data-view]:visible'), c.id).toHaveCount(1);
      const tab = (await page.locator(`[data-tab="${c.view}"]`).textContent()).trim();
      expect(c.text, c.id).toContain(tab);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the whole card leads to the story, and the link to the view keeps its own place on it', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${BASE}en/`);
  const card = page.locator('[data-personas] [data-persona]').first();
  const story = await card.locator('[data-read-story]').getAttribute('href');
  const view = card.locator('[data-opens-view]');
  const opens = await view.getAttribute('href');
  expect((await view.boundingBox()).height).toBeGreaterThanOrEqual(44);
  await view.click();
  await expect(page).toHaveURL((u) => u.href.endsWith(opens));
  await page.goBack();
  await card.click({ position: { x: 60, y: 60 } }); // on the photo
  await expect(page).toHaveURL((u) => u.href.endsWith(story));
  // The audience's own page offers the same view.
  await expect(page.locator('[data-opens-view]')).toHaveAttribute('href', opens);
});
