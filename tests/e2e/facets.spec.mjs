// Every facet value of the connector atlas is a page (rule project.every-facet-value-is-a-page):
// every facet and value of the public inventory is a page in both languages, in the sitemap; a
// value page lists exactly its connectors and leads into the explorer filtered to it; a facet
// page lists every value, one without connectors unlinked; the explorer's facet labels, its
// browse section (without JavaScript too) and a connector page's badges reach the value pages.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const inventory = JSON.parse(siteText('data/connectors.json'));
const all = inventory.connectors;
const facets = inventory.facets;
const having = (family, facet, value) => all.filter((c) => c.family === family && c[facet] === value);
const facetOf = (family, facet) => facets.find((f) => f.family === family && f.facet === facet);
const valueUrl = (family, facet, value, lang = 'en') =>
  facetOf(family, facet).values.find((v) => v.value === value).url[lang];
const values = facets.flatMap((f) => f.values.filter((v) => v.url).map((v) => ({ ...v, family: f.family, facet: f.facet })));
const hrefs = (locator) => locator.evaluateAll((as) => as.map((a) => a.href));

test('every facet and value of the inventory is a page in both languages', () => {
  const urls = new Set(sitemapUrls());
  expect(facets.map((f) => f.family)).toEqual(expect.arrayContaining(['detection', 'release']));
  for (const f of facets) {
    for (const lang of ['cs', 'en']) expect(urls.has(f.url[lang]), f.url[lang]).toBe(true);
    for (const v of f.values) {
      expect(v.count, `${f.family}/${f.facet}=${v.value}`).toBe(having(f.family, f.facet, v.value).length);
      if (!v.count) {
        expect(v.url).toBeUndefined();
        continue;
      }
      for (const lang of ['cs', 'en']) expect(urls.has(v.url[lang]), v.url[lang]).toBe(true);
    }
  }
  // The owner's example, ?group=channels, has a route of its own in both languages.
  expect(valueUrl('detection', 'group', 'channels', 'cs')).toBe(`${BASE}konektory/detekce/skupina/komunikacni-kanaly/`);
  expect(valueUrl('detection', 'group', 'channels')).toBe(`${BASE}en/connectors/detection/group/channels/`);
});

for (const v of values) {
  test(`value page ${v.family}/${v.facet}=${v.value} lists its connectors and filters the explorer`, async ({ page }) => {
    const want = having(v.family, v.facet, v.value);
    await page.goto(v.url.en);
    await expect(page.locator('[data-meaning]')).toBeVisible();
    expect(await hrefs(page.locator('[data-facet-items] li a'))).toEqual(want.map((c) => c.url.en));
    await expect(page.locator('[data-hub]')).toHaveAttribute('href', facetOf(v.family, v.facet).url.en);
    await page.locator('[data-explore]').click();
    await expect(page).toHaveURL(`${BASE}en/connectors/${v.family}/?${v.facet}=${v.value}`);
    await expect(page.locator('[data-atlas-count]')).toHaveText(String(want.length));
    await expect(page.locator(`[data-facet="${v.facet}"] input[value="${v.value}"]`)).toBeChecked();
    expect(page.consoleErrors).toEqual([]);
  });
}

for (const f of facets) {
  test(`facet page ${f.family}/${f.facet} lists every value with its count`, async ({ page }) => {
    await page.goto(f.url.en);
    await expect(page.locator('[data-facet-values] > ul > li')).toHaveCount(f.values.length);
    for (const v of f.values) {
      const card = page.locator(`[data-value="${v.value}"]`);
      await expect(card.locator('[data-count]')).toHaveAttribute('data-count', String(v.count));
      if (v.url) await expect(card.locator('h3 a')).toHaveAttribute('href', v.url.en);
      // A value no connector has has no page: its name leads to its own place (rule v3).
      else await expect(card.locator('a')).toHaveAttribute('href', `#value-${v.value}`);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a filter is chosen by its name, and every value page is one link away', async ({ page }) => {
  await page.goto(`${BASE}en/connectors/detection/`);
  const label = page.locator('[data-browse-facet="group"] [data-browse-value="channels"]');
  await expect(label).toHaveAttribute('href', valueUrl('detection', 'group', 'channels'));
  await page.locator('[data-facet-open="status"]').click();
  // The words beside the box tick it; they never leave the catalogue.
  await page.locator('[data-facet="status"] label', { hasText: 'simulated' }).locator('span').first().click();
  await expect(page).toHaveURL(/\?status=simulated$/);
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(having('detection', 'status', 'simulated').length));
  const uc = page.locator('[data-browse-facet="use_case"] [data-browse-value]').first();
  await expect(uc).toHaveAttribute('href', /\/en\/use-cases\/[^/]+\/$/);
  await page.keyboard.press('Escape');
  await label.click();
  await expect(page).toHaveURL(valueUrl('detection', 'group', 'channels'));
  await expect(page.locator('h1')).toContainText('Communication channels');
  expect(page.consoleErrors).toEqual([]);
});

test('a connector page links every badge to its value page', async ({ page }) => {
  for (const id of ['git-signed-commit', 'recovery-codes']) {
    const c = all.find((x) => x.id === id);
    await page.goto(c.url.en);
    const names = ['status', 'group', 'role', 'sensitivity', ...(c.family === 'release' ? ['visibility', 'reversibility'] : [])];
    await expect(page.locator('[data-facet-badge]')).toHaveCount(names.length);
    for (const f of names) {
      await expect(page.locator(`[data-facet-badge="${f}"]`)).toHaveAttribute('href', valueUrl(c.family, f, c[f]));
    }
  }
  await page.locator('[data-facet-badge="group"]').click();
  await expect(page).toHaveURL(valueUrl('release', 'group', 'secrets'));
  await expect(page.locator('[data-facet-items] a[href$="/recovery-codes/"]')).toBeVisible();
});

test('a value page switches language to its counterpart', async ({ page }) => {
  await page.goto(valueUrl('release', 'visibility', 'public', 'cs'));
  await expect(page.locator('html')).toHaveAttribute('lang', 'cs');
  await page.locator('nav [data-lang-switch]').first().click();
  await expect(page).toHaveURL(valueUrl('release', 'visibility', 'public'));
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the explorer browse section leads to every value page', async ({ page }) => {
    await page.goto(`${BASE}en/connectors/release/`);
    const browse = page.locator('[data-browse]');
    await expect(browse).toBeVisible();
    for (const f of facets.filter((x) => x.family === 'release')) {
      const want = f.values.filter((v) => v.url).map((v) => v.url.en);
      expect(await hrefs(browse.locator(`[data-browse-facet="${f.facet}"] li a`))).toEqual(want);
    }
    await browse.locator('[data-browse-facet="reversibility"] [data-browse-value="irreversible"]').click();
    await expect(page).toHaveURL(valueUrl('release', 'reversibility', 'irreversible'));
    await expect(page.locator('[data-facet-items] li')).toHaveCount(having('release', 'reversibility', 'irreversible').length);
  });
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('facet and value pages fit, with 44 px targets', async ({ page }) => {
    for (const u of [facetOf('release', 'role').url.cs, valueUrl('detection', 'role', 'attestation', 'cs')]) {
      await page.goto(u);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      const small = await page.evaluate(() => [...document.querySelectorAll('main a')]
        .filter((e) => e.offsetParent !== null)
        .map((e) => [e.textContent.trim(), e.getBoundingClientRect()])
        .filter(([, r]) => r.height < 44).map(([t]) => t));
      expect(small, u).toEqual([]);
    }
  });
});
