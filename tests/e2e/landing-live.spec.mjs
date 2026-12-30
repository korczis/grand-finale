// The landing's live parts (js/gf-home.js). The owner, 2026-12-19, verbatim: "rozvin kazdou kartu -
// vice informaci, prite mi to moc vzdusny/roztahany, malo dense, maalo interaktivni, amoo realtime".
// Every story card says its run; the stories filter by how the run ended, kept in the address; the
// steps that decide the reference run are chained with its timeline chart and play in order; the
// build the reader sees counts its age live and announces a newer deploy.
// @covers home
import { BASE, expect, test } from './fixtures.mjs';

for (const home of ['', 'en/']) {
  test(`every story card says its run, and its strip opens the run's flow: ${home || 'cs'}`, async ({ page }) => {
    await page.goto(BASE + home);
    const cards = page.locator('#stories [data-persona]');
    const n = await cards.count();
    expect(n).toBeGreaterThan(5);
    for (let i = 0; i < n; i++) {
      const run = cards.nth(i).locator('[data-run]');
      await expect(run).toHaveCount(1);
      expect(Number(await run.getAttribute('data-run-steps'))).toBeGreaterThan(1);
      await expect(run.locator('[data-run-strip] > span')).toHaveCount(Number(await run.getAttribute('data-run-steps')));
      await expect(run.locator('[data-run-strip]')).toHaveAttribute('href', /view=flow$/);
      await expect(run.locator('[data-run-state]')).not.toBeEmpty();
    }
  });
}

test('the strip names the step under the pointer, and a card opens its whole situation', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/`);
  const card = page.locator('[data-personas] [data-persona]').first();
  await card.scrollIntoViewIfNeeded();
  const mark = card.locator('[data-run-strip] > span').nth(1);
  await mark.hover();
  await expect(card.locator('[data-run] p span').first()).toHaveText(await mark.getAttribute('data-label'));
  await page.mouse.move(0, 0);
  const text = card.locator('p.text-sm').first();
  await expect(text).toHaveClass(/line-clamp-3/);
  await card.locator('[data-story-more]').click();
  await expect(text).not.toHaveClass(/line-clamp-3/);
  await expect(card.locator('[data-story-more]')).toHaveAttribute('aria-expanded', 'true');
});

test('the stories filter by how their run ended, and the address keeps it', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  const all = await page.locator('#stories [data-persona]').count();
  const chip = page.locator('[data-outcome-filter] button[data-outcome]:not([data-outcome=""])').first();
  const state = await chip.getAttribute('data-outcome');
  const count = Number((await chip.locator('span').textContent()).trim());
  await chip.click();
  await expect(chip).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(count);
  expect(new URL(page.url()).searchParams.get('outcome')).toBe(state);
  await page.reload();
  await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(count);
  // The same chip again, or "all", shows every story.
  await page.locator(`[data-outcome-filter] button[data-outcome="${state}"]`).click();
  await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(all);
  expect(new URL(page.url()).searchParams.get('outcome')).toBeNull();
  await chip.click();
  await page.locator('[data-outcome-filter] button[data-outcome=""]').click();
  await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(all);
});

test('the deciding steps are chained with the chart both ways, and play walks them', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/`);
  const steps = page.locator('[data-how-steps]');
  await steps.scrollIntoViewIfNeeded();
  const chart = steps.locator('[data-timeline-chart]');
  await expect(chart).toHaveAttribute('data-ready', '');
  const ids = await steps.locator('li[data-step-n]').evaluateAll((l) => l.map((x) => Number(x.dataset.stepN)));
  // A step chosen here is marked on the chart and opens its rule.
  await steps.locator('li[data-step-n] button').nth(2).click();
  await expect.poll(() => chart.evaluate((el) => el.__gfTimeline.now)).toBe(ids[2]);
  await expect(steps.locator(`li[data-step-n="${ids[2]}"]`)).toHaveAttribute('aria-current', 'step');
  await expect(steps.locator(`li[data-step-n="${ids[2]}"] a`).first()).toBeVisible();
  // A mark chosen on the chart chooses its step here.
  await chart.evaluate((el, n) => el.__gfTimeline.choose(n), ids[4]);
  await expect(steps.locator(`li[data-step-n="${ids[4]}"]`)).toHaveAttribute('aria-current', 'step');
  // The keys of the chart move by one step.
  await page.evaluate(() => window.dispatchEvent(new CustomEvent('gf:go', { detail: { by: -1 } })));
  await expect(steps.locator(`li[data-step-n="${ids[3]}"]`)).toHaveAttribute('aria-current', 'step');
  // Play walks to the last step and stops there; pressed again while playing it stops at once.
  await page.clock.install();
  await steps.locator('[data-how-play]').click();
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'true');
  await page.clock.runFor(1600 * (ids.length + 1));
  await expect(steps.locator(`li[data-step-n="${ids.at(-1)}"]`)).toHaveAttribute('aria-current', 'step');
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'false');
  await steps.locator('[data-how-play]').click();
  await steps.locator('[data-how-play]').click();
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'false');
});

test('the live band counts the build age and announces a newer deploy', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-12-19T12:00:00Z') });
  let commit = null;
  await page.route('**/build.json', async (route) => {
    if (commit === 'offline') return route.abort();
    const res = await route.fetch();
    const b = await res.json();
    return route.fulfill({ json: { ...b, commit: commit ?? b.commit } });
  });
  await page.goto(`${BASE}en/`);
  const live = page.locator('[data-live]');
  await expect(live.locator('[data-live-ago]')).toHaveText(/ago|minute|hour|day|now/);
  const built = await live.locator('[data-live-ago]').getAttribute('datetime');
  // Its words follow the time: minutes, hours, days.
  const said = await live.evaluate((el, t) => {
    const c = window.Alpine.$data(el);
    const at = Date.parse(t);
    return [c.tick(at + 5 * 60e3).ago, c.tick(at + 3 * 3600e3).ago, c.tick(at + 2 * 86400e3).ago];
  }, built);
  expect(said).toEqual(['5 minutes ago', '3 hours ago', '2 days ago']);
  await expect(live.locator('[data-live-newer]')).toBeHidden();
  // A check while the tab is hidden asks nothing; offline it keeps quiet; a new commit is told.
  await live.evaluate((el) => { Object.defineProperty(document, 'hidden', { value: true, configurable: true }); return window.Alpine.$data(el).check(); });
  await live.evaluate((el) => { Object.defineProperty(document, 'hidden', { value: false, configurable: true }); });
  commit = 'offline';
  await page.clock.runFor(60000);
  await expect(live.locator('[data-live-newer]')).toBeHidden();
  commit = 'f'.repeat(40);
  await page.clock.runFor(60000);
  await expect(live.locator('[data-live-newer]')).toBeVisible();
  // The reload runs on a page of its own: a navigation drops the coverage of the page it leaves.
  await page.goto(`${BASE}en/`);
  await live.evaluate((el) => { window.Alpine.$data(el).newer = true; });
  await Promise.all([page.waitForEvent('load'), live.locator('[data-live-newer]').click()]);
});
