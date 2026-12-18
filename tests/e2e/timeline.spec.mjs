// A run is shown by one timeline (rule project.a-run-is-one-timeline). The owner rejected sixteen
// cards of 250 px that repeated the same facts (2026-12-18); this keeps them from coming back.
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, sitemapUrls, test, wideInter } from './fixtures.mjs';

// One's own keys (vlastni-klice) is a form, not a recorded run.
const SIMS = sitemapUrls().filter((u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u) && !/\/(vlastni-klice|own-keys)\/$/.test(u));
const ready = (page) => page.waitForSelector('[data-graph][data-dir]');

test('one component renders the steps of a run, and one table its raw record', () => {
  const root = path.join(ROOT, 'site/templates');
  const files = readdirSync(root, { recursive: true }).filter((f) => f.endsWith('.html'));
  const having = (re) => files.filter((f) => re.test(readFileSync(path.join(root, f), 'utf8'))).map((f) => path.basename(f)).sort();
  expect(having(/data-step="\{\{ s\.n/)).toEqual(['timeline.html']);
  expect(having(/data-record-step=/)).toEqual(['record_table.html']);
  // An anchor of a step is written by those two only, so a list of cards has nowhere to start.
  expect(having(/id="s\{\{/)).toEqual(['record_table.html', 'timeline.html']);
});

for (const url of SIMS) {
  test(`the run fits its reader: ${url.slice(BASE.length)}`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(url);
    await ready(page);
    const line = page.locator('[data-timeline=play]');
    const seen = await line.evaluate((el) => ({
      height: el.getBoundingClientRect().height,
      moments: el.querySelectorAll('[data-when]').length,
      open: [...el.querySelectorAll('[data-moment-body]')].filter((b) => b.getClientRects().length).length,
      rows: [...el.querySelectorAll('[data-step]')].filter((r) => r.getClientRects().length && !r.classList.contains('sr-only') && !r.ariaCurrent).map((r) => r.getBoundingClientRect().height),
      heads: [...el.querySelectorAll('[data-when] > a')].map((a) => a.getBoundingClientRect().height),
      who: [...el.querySelectorAll('[data-who]')].map((p) => p.textContent.trim()),
    }));
    expect(seen.open, 'only the current moment is open').toBe(1);
    expect(Math.max(...seen.heads), 'a moment is a line or two').toBeLessThanOrEqual(80);
    for (const h of seen.rows) expect(h, 'a step is one row').toBeLessThanOrEqual(72);
    expect(seen.height, 'the whole run is about one screen').toBeLessThanOrEqual(260 + seen.moments * 104);
    for (let i = 1; i < seen.who.length; i++) expect(seen.who[i], 'a fact is not said twice in a row').not.toBe(seen.who[i - 1]);
  });
}

// One test per page: a walk over all of them ran out of its time on the Linux runner (I0205).
for (const url of SIMS) {
  test(`a moment is a line or two in a wide font: ${url.slice(BASE.length)}`, async ({ page }) => {
    await wideInter(page);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(url);
    await ready(page);
    const high = await page.locator('[data-timeline=play] [data-when] > a').evaluateAll((as) => as.filter((a) => a.getBoundingClientRect().height > 80).map((a) => a.querySelector('strong').innerText));
    expect(high).toEqual([]);
  });
}

test('the timeline, the graph, the keys and the address are on one step', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}simulace/predani-digitalniho-archivu/?step=1#s1`);
  await ready(page);
  // The link opens on the player, not on a card far below it.
  await expect(page.locator('#player')).toBeInViewport();
  await expect(page.locator('[data-graph-canvas]')).toBeInViewport({ ratio: 0.9 });
  const open = page.locator('[data-when]').filter({ has: page.locator('[data-moment-body][data-open]') });
  await expect(open).toHaveAttribute('data-when', '1');
  await page.locator('[data-when="3"] > a').click();
  await expect(open).toHaveAttribute('data-when', '3');
  await expect(page).toHaveURL(/\?step=3#s3$/);
  await expect(page.locator('#s3')).toHaveAttribute('aria-current', 'step');
  // The rule that decided the step is offered at that step only.
  await expect(page.locator('#s3 a[href*="/pravidla/"]')).toBeVisible();
  await expect(page.locator('#s4 a[href*="/pravidla/"]')).toBeHidden();
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#s4')).toHaveAttribute('aria-current', 'step');
  await expect(page.locator('[data-now]')).toContainText('4/16');
  await expect(page.locator('[data-when="3"] [data-gap]')).toHaveText('7 dní bez události');
});

test('two people who say the same are told apart, and a refusal shows on a closed moment', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  await ready(page);
  await expect(page.locator('[data-when="7"] > a')).toContainText('(Ana)');
  await expect(page.locator('[data-when="8"] > a')).toContainText('(Ben)');
  await page.goto(`${BASE}simulace/podvrzene-odpovedi/`);
  await ready(page);
  const closed = page.locator('[data-when]').filter({ hasText: 'něco bylo odmítnuto' }).filter({ hasNot: page.locator('[data-moment-body][data-open]') });
  await expect(closed.first().locator('> a')).toBeVisible();
});

test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('a phone reads the run in two screens, with 44 px targets', async ({ page }) => {
    await page.goto(`${BASE}simulace/predani-digitalniho-archivu/`);
    await ready(page);
    const line = page.locator('[data-timeline=play]');
    expect(await line.evaluate((e) => e.getBoundingClientRect().height)).toBeLessThanOrEqual(844 * 1.3);
    const small = await line.evaluate((el) => [...el.querySelectorAll('a')].filter((a) => a.getClientRects().length && !a.classList.contains('sr-only')).map((a) => a.getBoundingClientRect()).filter((r) => r.height < 44).length);
    expect(small).toBe(0);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.locator('[data-engineers] summary').first().click();
    expect(await page.evaluate(() => document.documentElement.scrollWidth), 'the record of the engine too').toBeLessThanOrEqual(390);
  });
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('every moment is open and every step readable', async ({ page }) => {
    await page.goto(`${BASE}simulace/predani-digitalniho-archivu/`);
    const line = page.locator('[data-timeline=play]');
    const n = await line.locator('[data-when]').count();
    expect(n).toBe(7);
    for (const b of await line.locator('[data-moment-body]').all()) await expect(b).toBeVisible();
    await expect(line.locator('[data-step]')).toHaveCount(16);
  });
});
