// The verification of this version (ADR 0023): the page is built with every result open, and
// `cargo xtask verify publish` fills the results in after the browser suite. This spec holds in both
// states, and the state is the one the page's own data names: a result that is not collected is
// never told as a pass, and a collected one is told the same by the page and by the data.
// @covers verification
import { BASE, expect, LIVE, siteText, test } from './fixtures.mjs';

const DATA = JSON.parse(siteText('verification/report.json'));
const OPEN = DATA.state === 'not_collected';
// Where the results must stand: in the job that filled them in, and on production.
const FILLED = LIVE || process.env.GF_FILLED === '1';
const LANGS = {
  cs: { at: 'overeni/', pending: 'zatím nesebráno', passed: 'prošel', rule: 'pravidla/aktivita-neni-potvrzeni/' },
  en: { at: 'en/verification/', pending: 'not collected yet', passed: 'passed', rule: 'en/rules/activity-is-not-confirmation/' },
};
const cells = (page, prefix = '') => page.locator(prefix ? `[data-fill^="${prefix}"]` : '[data-fill]');

for (const [lang, { at, pending, passed, rule }] of Object.entries(LANGS)) {
  test(`verification ${lang}: the page tells the state its data names, without a script too`, async ({ page }) => {
    await page.goto(BASE + at);
    if (FILLED) expect(DATA.state).toBe('passed');
    if (process.env.GF_DIGEST) expect(DATA.digest).toBe(process.env.GF_DIGEST);
    const told = await cells(page).allTextContents();
    expect(told.length).toBeGreaterThan(20);
    const html = siteText(`${at}index.html`);
    const escaped = (t) => t.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    for (const t of told) expect(html).toContain(escaped(t));
    if (OPEN) {
      expect(told.filter((t) => t === pending)).toHaveLength(told.length - 1);
      expect(DATA.checks).toEqual([]);
    } else {
      expect(DATA.state).toBe('passed');
      expect(told).not.toContain(pending);
      await expect(cells(page, 'commit')).toHaveText(siteText('revision.txt').trim());
      await expect(cells(page, 'digest')).toHaveText(process.env.GF_DIGEST || DATA.digest);
      expect(await cells(page, 'check:').count()).toBe(DATA.checks.length);
      expect(await cells(page, 'producer:').count()).toBe(DATA.producers.length);
      const ok = DATA.checks.filter((c) => c.outcome === 'passed').length;
      expect((await cells(page, 'check:').allTextContents()).filter((t) => t === passed)).toHaveLength(ok);
    }
    const code = await page.locator('[data-table="checks"] th a').evaluateAll((all) => all.map((a) => a.href));
    expect(code.filter((href) => !href.includes(`/blob/${DATA.commit}/`))).toEqual([]);
    expect(DATA.commit).toBe(siteText('revision.txt').trim());
    expect(page.consoleErrors).toEqual([]);
  });

  test(`verification ${lang}: a rule leads to the row of its own test`, async ({ page }) => {
    await page.goto(BASE + rule);
    await page.locator('[data-check-result]').click();
    const row = page.locator('tr:target');
    await expect(row).toHaveCount(1);
    await expect(row).toBeInViewport();
    await expect(row.locator('[data-fill^="check:"]')).toBeVisible();
  });

  test(`verification ${lang}: the checks are searched and sorted by their result`, async ({ page }) => {
    await page.goto(BASE + at);
    const table = page.locator('[data-table="checks"]');
    const rows = table.locator('[data-table-row]:visible');
    const all = await rows.count();
    await table.locator('[data-table-search]').fill('outage');
    await expect.poll(() => rows.count()).toBeLessThan(all);
    for (const t of await rows.allTextContents()) expect(t.toLowerCase()).toContain('outage');
    await table.locator('[data-table-clear]').click();
    await expect(rows).toHaveCount(all);
    await table.locator('[data-sort-by="result"]').click();
    await expect(table.locator('th[data-col="result"]')).toHaveAttribute('aria-sort', 'ascending');
    const told = await table.locator('[data-fill]').allTextContents();
    expect(told).toEqual([...told].sort((a, b) => a.localeCompare(b, lang)));
  });

  for (const width of [390, 1280]) {
    test(`verification ${lang}: fits ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + at);
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    });
  }
}
