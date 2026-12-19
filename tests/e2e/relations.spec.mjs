// Relations derived from the registry, walked both ways: a FAQ answer links the rules and features
// that answer it and each of those pages links the question back; an architecture page links the
// rules it enforces and the other technical questions. Nothing here is typed per page. A term an
// answer links to the glossary is not a source; tests/e2e/glossary.spec.mjs walks those.
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const listed = new Set(urls);
const faqs = [`${BASE}otazky/`, `${BASE}en/faq/`];
const arch = urls.filter((u) => /\/(architektura|en\/architecture)\/[^/]+\/$/.test(u.slice(BASE.length - 1)));

for (const faq of faqs) {
  test(`every question of ${faq.slice(BASE.length)} leads on, and is linked back`, async ({ page }) => {
    await page.goto(faq);
    const items = page.locator('dl > div[id]');
    const n = await items.count();
    expect(n).toBeGreaterThan(3);
    const back = new Map();
    for (let i = 0; i < n; i += 1) {
      const id = await items.nth(i).getAttribute('id');
      const hrefs = await items.nth(i).locator('dd[data-faq-sources] a').evaluateAll((as) => as.map((a) => a.href));
      expect(hrefs.length, `#${id}`).toBeGreaterThan(0);
      for (const h of hrefs) {
        expect(listed.has(h), `#${id} -> ${h}`).toBe(true);
        back.set(h, [...(back.get(h) || []), id]);
      }
    }
    const [target, ids] = [...back.entries()][0];
    await page.goto(target);
    const questions = await page.locator('#questions + ul a').evaluateAll((as) => as.map((a) => a.href));
    for (const id of ids) expect(questions, `${target} -> #${id}`).toContain(`${faq}#${id}`);
  });
}

test('every architecture page links its siblings and only listed pages', async ({ page }) => {
  test.slow(); // walks a whole section of the site
  expect(arch.length).toBeGreaterThan(3);
  for (const url of arch) {
    await page.goto(url);
    const more = await page.locator('#arch-more + ul a').evaluateAll((as) => as.map((a) => a.href));
    const mine = arch.filter((u) => u !== url && u.startsWith(`${BASE}en/`) === url.startsWith(`${BASE}en/`));
    expect(more.sort(), url).toEqual(mine.sort());
    for (const h of await page.locator('#arch-rules + ul a, #arch-features + ul a').evaluateAll((as) => as.map((a) => a.href))) {
      expect(listed.has(h), `${url} -> ${h}`).toBe(true);
    }
  }
});


for (const journey of [
  {
    lang: 'cs', width: 390, home: '', feature: 'funkce/pravidelne-vyzvy/',
    connector: 'konektory/detekce/podepsany-git-commit/',
    scenario: 'scenare/bezne-potvrzeni/', simulation: 'simulace/bezne-potvrzeni/',
  },
  {
    lang: 'en', width: 1440, home: 'en/', feature: 'en/features/regular-check-ins/',
    connector: 'en/connectors/detection/signed-git-commit/',
    scenario: 'en/use-cases/regular-check-in/', simulation: 'en/simulate/regular-check-in/',
  },
]) {
  const { lang, width, home, feature, connector, scenario, simulation } = journey;
  test(`${lang}: sidebar → feature → connector → scenario → WASM playback → source pages`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(BASE + home);
    const sidebar = page.locator('#sidebar');
    const openSidebar = async () => {
      if (width < 1024) await page.locator('[data-drawer-toggle=sidebar]').click();
    };
    await openSidebar();
    await sidebar.locator('[data-sidebar-section="features"] > details > summary').click();
    await sidebar.locator('[data-sidebar-group="features-set-up"] > details > summary').click();
    await sidebar.locator(`a[href="${BASE + feature}"]`).click();
    await expect(page).toHaveURL(BASE + feature);
    await openSidebar();
    const current = sidebar.locator('[aria-current="page"]');
    await expect(current).toHaveCount(1);
    await expect(current).toHaveAttribute('href', BASE + feature);
    await expect(current).toBeInViewport();

    if (width < 1024) await page.keyboard.press('Escape');
    await page.locator('#scenario-connectors ~ details > summary').click();
    await page.locator(`#scenario-connectors ~ details a[href="${BASE + connector}"]`).click();
    await expect(page).toHaveURL(BASE + connector);
    await openSidebar();
    await expect(current).toHaveAttribute('href', BASE + connector);
    await expect(current).toBeInViewport();
    await expect(sidebar.locator('[data-sidebar-section="connectors_detection"] > details')).toHaveJSProperty('open', true);
    if (width < 1024) await page.keyboard.press('Escape');
    await expect(page.locator(`#scenario-features + ul a[href="${BASE + feature}"]`)).toBeVisible();

    const cases = page.locator('#use-cases + ul');
    await expect(cases.locator(`a[data-scenario-simulation][href^="${BASE + simulation}?step="]`)).toBeVisible();
    // The card's title leads to the scenario, and so does its last link.
    await expect(cases.locator(`a[href="${BASE + scenario}"]`)).toHaveCount(2);
    await cases.locator(`h3 a[href="${BASE + scenario}"]`).click();
    await expect(page).toHaveURL(BASE + scenario);
    await page.locator(`main header a[href="${BASE + simulation}"]`).click();
    await expect(page).toHaveURL(BASE + simulation);
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match="true"]')).toBeVisible();
    await expect(page.locator(`#features + ul a[href="${BASE + feature}"]`)).toBeVisible();
    await expect(page.locator(`[data-use-case-link][href="${BASE + scenario}"]`)).toBeVisible();
    await page.locator('#scenario-connectors ~ details > summary').click();
    await page.locator(`#scenario-connectors ~ details a[href="${BASE + connector}"]`).click();
    await expect(page).toHaveURL(BASE + connector);
    expect(page.consoleErrors).toEqual([]);
  });
}
