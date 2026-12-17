// The guide (registry/catalog/*.toml, xtask/src/catalog.rs): every kind is in the sidebar's guide
// group and in the kind tabs with its count; every entry page carries its motives, consequences,
// on-page navigation and related links, and every related link is shown back on its target.
// Kinds and entries are read from the built site's own markup, never typed here.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();

// The guide's list pages, read from the sidebar of the Czech and English home pages.
function guideLists(lang) {
  const html = siteText(lang === 'en' ? 'en/index.html' : 'index.html');
  const group = html.split('data-guide')[1]?.split('</ul>')[0] ?? '';
  return [...group.matchAll(/href="([^"]+)"/g)].map((m) => m[1]);
}

for (const lang of ['cs', 'en']) {
  test(`${lang}: the guide group lists every kind and each list links its entries`, async ({ page }) => {
    const lists = guideLists(lang);
    expect(lists.length).toBeGreaterThanOrEqual(5);
    for (const list of lists) {
      expect(urls, list).toContain(list);
      await page.goto(list);
      const tabs = page.locator('nav[aria-label] ul a[aria-current=page]');
      await expect(tabs).toHaveCount(1);
      const count = Number(await tabs.locator('span').textContent());
      const cards = page.locator('main a[href^="' + list + '"]').filter({ hasNot: page.locator('[aria-current]') });
      const hrefs = [...new Set(await cards.evaluateAll((as) => as.map((a) => a.href)))].filter((h) => h !== list);
      expect(hrefs.length, list).toBe(count);
      for (const h of hrefs) expect(urls, h).toContain(h);
    }
  });
}

test('an entry page explains itself and its related links are shown back', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const [people] = guideLists('en').filter((u) => u.endsWith('/people/'));
  await page.goto(people);
  const first = page.locator(`main a[href^="${people}"]:not([href="${people}"])`).first();
  const entry = await first.evaluate((a) => a.href);
  await first.click();
  await expect(page).toHaveURL(entry);
  await expect(page.locator('#motives li')).not.toHaveCount(0);
  expect(await page.locator('#motives li').count()).toBeGreaterThanOrEqual(2);
  expect(await page.locator('#consequences li').count()).toBeGreaterThanOrEqual(2);
  // On-page navigation reaches every section it lists.
  const anchors = await page.locator('aside nav a').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
  for (const a of anchors) await expect(page.locator(a)).toHaveCount(1);
  await page.locator('aside nav a[href="#consequences"]').click();
  await expect(page).toHaveURL(`${entry}#consequences`);
  // A question opens.
  const q = page.locator('#faq details').first();
  if (await q.count()) {
    await q.locator('summary').click();
    await expect(q).toHaveAttribute('open', '');
  }
  // Every related guide link leads to a page that links back.
  const related = await page.locator('section:has(> h2[id^=related-]) a').evaluateAll((as) => as.map((a) => a.href));
  expect(related.length).toBeGreaterThan(0);
  const guide = guideLists('en').map((u) => new URL(u).pathname);
  for (const r of related.filter((h) => guide.some((g) => new URL(h).pathname.startsWith(g)))) {
    const html = siteText(new URL(r).pathname.slice(new URL(BASE).pathname.length) + 'index.html');
    expect(html.includes(`href="${entry}"`) || html.includes(`href="${new URL(entry).pathname}"`), `${r} -> ${entry}`).toBe(true);
  }
});

test('the guide group marks the current kind in the sidebar', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const [academy] = guideLists('cs').slice(0, 1);
  await page.goto(academy);
  await expect(page.locator(`#sidebar [data-guide] a[href="${academy}"]`)).toHaveAttribute('aria-current', 'page');
});

for (const lang of ['cs', 'en']) {
  test(`${lang}: the landing page offers every kind of the guide with its count`, async ({ page }) => {
    await page.goto(lang === 'en' ? `${BASE}en/` : BASE);
    const tiles = page.locator('section[aria-labelledby=guide-h] li a');
    const hrefs = await tiles.evaluateAll((as) => as.map((a) => a.href));
    expect(hrefs).toEqual(guideLists(lang));
    await tiles.first().click();
    await expect(page).toHaveURL(hrefs[0]);
    const count = Number(await page.locator('nav[aria-label] ul a[aria-current=page] span').textContent());
    expect(count).toBeGreaterThan(0);
  });
}

test('every rule page shows the guide pages that explain it, and they link back', async ({ page }) => {
  const rules = urls.filter((u) => u.startsWith(`${BASE}en/rules/`) && u !== `${BASE}en/rules/`);
  expect(rules.length).toBeGreaterThan(5);
  for (const r of rules) {
    const html = siteText(r.slice(BASE.length) + 'index.html');
    expect(html, r).toContain('id="guide-links"');
  }
  await page.goto(rules[0]);
  const lesson = page.locator('section[aria-labelledby=guide-links] a').first();
  const href = await lesson.evaluate((a) => a.href);
  await lesson.click();
  await expect(page).toHaveURL(href);
  await expect(page.locator(`section:has(> h2[id^=related-]) a[href="${rules[0]}"]`)).not.toHaveCount(0);
});

test('previous and next walk a kind in a circle', async ({ page }) => {
  const [academy] = guideLists('en').filter((u) => u.endsWith('/academy/'));
  await page.goto(academy);
  const first = await page.locator(`main a[href^="${academy}"]:not([href="${academy}"])`).first().evaluate((a) => a.href);
  await page.goto(first);
  const seen = new Set([first]);
  for (;;) {
    await page.locator('a[rel=next]').click();
    if (page.url() === first) break;
    expect(seen.has(page.url()), page.url()).toBe(false);
    seen.add(page.url());
  }
  await page.locator('a[rel=prev]').click();
  expect(seen.has(page.url())).toBe(true);
  expect(seen.size).toBeGreaterThan(1);
});
