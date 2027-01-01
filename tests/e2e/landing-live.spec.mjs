// The landing's live parts (js/gf-home.js). The owner, 2026-12-19, verbatim: "rozvin kazdou kartu -
// vice informaci, prite mi to moc vzdusny/roztahany, malo dense, maalo interaktivni, amoo realtime".
// Every story card says its run; the stories filter by how the run ended, kept in the address; the
// steps that decide the reference run are chained with its timeline chart and play in order; the
// build the reader sees counts its age live and announces a newer deploy.
// @covers home
import { BASE, expect, fileFor, serveBuild, test } from './fixtures.mjs';

for (const home of ['', 'en/']) {
  test(`every story card says its run, and each mark of its strip leads to its own step: ${home || 'cs'}`, async ({ page }) => {
    await page.goto(BASE + home);
    const cards = page.locator('#stories [data-persona]');
    const n = await cards.count();
    expect(n).toBeGreaterThan(5);
    for (let i = 0; i < n; i++) {
      const run = cards.nth(i).locator('[data-run]');
      await expect(run).toHaveCount(1);
      expect(Number(await run.getAttribute('data-run-steps'))).toBeGreaterThan(1);
      const marks = await run.locator('[data-run-strip] a').evaluateAll((l) => l.map((a) => ({ href: a.href, name: a.getAttribute('aria-label') })));
      expect(marks).toHaveLength(Number(await run.getAttribute('data-run-steps')));
      marks.forEach(({ href, name }, k) => {
        expect(href).toMatch(new RegExp(`\\?view=flow&step=${k + 1}#s${k + 1}$`));
        expect(name).toMatch(new RegExp(`^${k + 1}\\. .+`));
      });
      expect(fileFor(marks[0].href), marks[0].href).not.toBeNull();
      await expect(run.locator('[data-run-state]')).not.toBeEmpty();
    }
  });
}

test('the strip names the step under the pointer or the focus, is one tab stop, and its mark opens its step; and a card opens its whole situation', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/`);
  const card = page.locator('[data-personas] [data-persona]').first();
  await card.scrollIntoViewIfNeeded();
  const marks = card.locator('[data-run-strip] a');
  const said = card.locator('[data-run-hint]');
  const ended = card.locator('[data-run-state]');
  const name = (i) => marks.nth(i).getAttribute('aria-label');
  await expect(ended).toBeVisible();
  expect(await ended.evaluate((e) => e.scrollWidth <= e.clientWidth), 'how the run ended is not cut').toBe(true);
  await marks.nth(1).hover();
  await expect(said).toHaveText(await name(1));
  await page.mouse.move(0, 0);
  await expect(said).toBeHidden();
  await expect(ended).toBeVisible();
  // The keyboard: one stop for the whole strip, the arrows, Home and End inside it.
  const last = (await marks.count()) - 1;
  await marks.first().focus();
  await expect(said).toHaveText(await name(0));
  for (const [key, at] of [['ArrowRight', 1], ['ArrowLeft', 0], ['ArrowLeft', 0], ['End', last], ['ArrowRight', last], ['Home', 0], ['ArrowRight', 1], ['x', 1]]) {
    await page.keyboard.press(key);
    await expect(marks.nth(at), `${key} to mark ${at + 1}`).toBeFocused();
    await expect(said).toHaveText(await name(at));
    expect(await marks.evaluateAll((l) => l.filter((a) => a.tabIndex === 0).length)).toBe(1);
  }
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
  const run = await chart.evaluate((el) => el.__gfTimeline.run);
  // They start together.
  await expect.poll(() => chart.evaluate((el) => el.__gfTimeline.now)).toBe(ids[0]);
  // A step chosen here is marked on the chart and opens its rule.
  await steps.locator('li[data-step-n] a[role=button]').nth(2).click();
  await expect.poll(() => chart.evaluate((el) => el.__gfTimeline.now)).toBe(ids[2]);
  await expect(steps.locator(`li[data-step-n="${ids[2]}"]`)).toHaveAttribute('aria-current', 'step');
  await expect(steps.locator(`li[data-step-n="${ids[2]}"] a`).first()).toBeVisible();
  // The chart shows every step of the run: whichever is chosen there, it stays the marked one, and
  // the list opens the step it belongs to, so an explanation is always on the page.
  const all = await chart.evaluate((el) => el.__gfTimeline.events.map((e) => e.n));
  expect(all.length).toBeGreaterThan(ids.length);
  for (const n of all) {
    await chart.evaluate((el, x) => { el.__gfTimeline.choose(x); }, n);
    const row = steps.locator(`li[data-step-n="${ids.findLast((x) => x <= n) ?? ids[0]}"]`);
    await expect(row, `step ${n}`).toHaveAttribute('aria-current', 'step');
    await expect(row.locator('[data-step-why]')).toBeVisible();
    await expect(steps.locator('li[aria-current=step]')).toHaveCount(1);
    expect(await chart.evaluate((el) => el.__gfTimeline.now)).toBe(n);
  }
  // A step chosen in another run is not a step of this one.
  await page.evaluate(() => window.dispatchEvent(new CustomEvent('gf:go', { detail: { n: 1, run: 'sim/another.json' } })));
  await expect(steps.locator(`li[data-step-n="${ids.at(-1)}"]`)).toHaveAttribute('aria-current', 'step');
  // The keyboard opens a row in place too; with Ctrl or Cmd the browser opens the link itself.
  const row = steps.locator('li[data-step-n] a[role=button]').first();
  await row.press('Space');
  await expect(steps.locator('li[data-step-n]').first()).toHaveAttribute('aria-current', 'step');
  const left = await row.evaluate((a) => {
    let prevented = null;
    a.addEventListener('click', (ev) => { prevented = ev.defaultPrevented; ev.preventDefault(); }, { once: true });
    a.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, ctrlKey: true }));
    return prevented;
  });
  expect(left, 'the browser keeps the click').toBe(false);
  // Play walks to the last step and stops there; pressed again while playing it stops at once.
  await page.clock.install();
  await steps.locator('[data-how-play]').click();
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'true');
  await page.clock.runFor(1600 * (ids.length + 1));
  await expect(steps.locator(`li[data-step-n="${ids.at(-1)}"]`)).toHaveAttribute('aria-current', 'step');
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'false');
  // Played again after the end, it starts from the beginning and walks on.
  await steps.locator('[data-how-play]').click();
  await expect(steps.locator(`li[data-step-n="${ids[0]}"]`)).toHaveAttribute('aria-current', 'step');
  await page.clock.runFor(1700);
  await expect(steps.locator(`li[data-step-n="${ids[1]}"]`)).toHaveAttribute('aria-current', 'step');
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'true');
  await steps.locator('[data-how-play]').click();
  await expect(steps.locator('[data-how-play]')).toHaveAttribute('aria-pressed', 'false');
  // A list taken off the page stops playing.
  await steps.locator('[data-how-play]').click();
  const told = await steps.evaluateHandle((el) => {
    const list = window.Alpine.$data(el);
    const seen = { list, steps: 0 };
    window.Alpine.destroyTree(el);
    window.addEventListener('gf:step', () => { seen.steps += 1; });
    return seen;
  });
  await page.clock.runFor(5000);
  expect(await told.evaluate((t) => t.steps)).toBe(0);
  // Nor does it follow the chart any more.
  expect(await told.evaluate((t, [n, run]) => {
    const before = t.list.now;
    window.dispatchEvent(new CustomEvent('gf:go', { detail: { n, run } }));
    return t.list.now === before;
  }, [ids.at(-1), run])).toBe(true);
});

for (const home of ['', 'en/']) {
  test(`the chart, its steps and the simulation they open are one run: ${home || 'cs'}`, async ({ page }) => {
    await page.goto(BASE + home);
    const steps = page.locator('[data-how-steps]');
    const chart = steps.locator('[data-timeline-chart]');
    await expect.poll(() => chart.evaluate((el) => Boolean(el.__gfTimeline))).toBe(true);
    const here = await chart.evaluate((el) => ({ run: el.__gfTimeline.run, steps: el.__gfTimeline.events.length }));
    const hrefs = await steps.locator('li[data-step-n] > a').evaluateAll((l) => l.map((a) => a.href));
    const button = await page.locator('[data-how-simulation]').evaluateAll((l) => l.map((a) => a.href));
    const targets = new Set([...hrefs, ...button].map((h) => h.split(/[?#]/)[0]));
    expect([...targets]).toHaveLength(1);
    await page.goto([...targets][0]);
    // The run the simulation plays, by the file it is read from, and every step of it.
    expect([...new Set((await page.content()).match(/sim\/[a-z0-9-]+\.json/g))]).toEqual([here.run]);
    await expect(page.locator('main li[data-step]')).toHaveCount(here.steps);
    expect(button, 'the button under the steps').toHaveLength(1);
  });
}

test('without JavaScript the steps, their rules and every run of the demonstration are open and linked', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  await serveBuild(context);
  const page = await context.newPage();
  await page.goto(`${BASE}en/`);
  const steps = page.locator('[data-how-steps] li[data-step-n]');
  const n = await steps.count();
  expect(n).toBeGreaterThan(3);
  for (let i = 0; i < n; i += 1) {
    const step = await steps.nth(i).getAttribute('data-step-n');
    await expect(steps.nth(i).locator('a').first()).toHaveAttribute('href', new RegExp(`step=${step}#s${step}$`));
    await expect(steps.nth(i).locator('[data-step-why] a').first()).toBeVisible();
  }
  await expect(page.locator('[data-how-play]')).toBeHidden();
  await expect(page.locator('[data-timeline-chart]')).toBeHidden();
  for (const v of await page.locator('[data-demo-variant]').all()) await expect(v).toBeVisible();
  // What only a script can do is not offered, and every story is there in full.
  await expect(page.locator(':is([data-need-filter], [data-outcome-filter], [data-story-more]):visible')).toHaveCount(0);
  await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(await page.locator('#stories [data-persona]').count());
  await context.close();
});

test('the live band counts the build age and announces a newer deploy', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-12-19T12:00:00Z') });
  // What the host answers, given by the test: nothing here asks production.
  const other = 'f'.repeat(40);
  let answer = null;
  let asked = 0;
  let held = null;
  await page.route('**/build.json', async (route) => {
    asked += 1;
    if (held) await held;
    return answer ? route.fulfill({ json: answer }) : route.abort();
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
  await live.evaluate(async (el) => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    await window.Alpine.$data(el).check();
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
  });
  expect(asked).toBe(0);
  const later = (days) => new Date(Date.parse(built) + days * 86400e3).toISOString();
  const minute = async (n) => {
    await page.clock.runFor(60000);
    await expect.poll(() => asked).toBe(n);
  };
  const newer = live.locator('[data-live-newer]');
  await minute(1);
  await expect(newer).toBeHidden();
  // An older build of another commit, as an edge that lags may answer, is not a newer one.
  answer = { commit: other, built_at: later(-1) };
  await minute(2);
  await expect(newer).toBeHidden();
  // While one answer is on its way no other question is asked.
  answer = { commit: other, built_at: later(1) };
  let release;
  // It is given up after 20 seconds, and the minute before the next one starts only then.
  held = new Promise((done) => { release = done; });
  await minute(3);
  await page.clock.runFor(30000);
  await page.clock.runFor(45000);
  expect(asked, 'one question at a time').toBe(3);
  await expect(newer).toBeHidden();
  release();
  held = null;
  await page.clock.runFor(15000);
  await expect.poll(() => asked).toBe(4);
  await expect(newer).toBeVisible();
  // Taken off the page, it asks no more, not even after an answer that comes late.
  held = new Promise((done) => { release = done; });
  await minute(5);
  await live.evaluate((el) => window.Alpine.destroyTree(el));
  release();
  await page.clock.runFor(180000);
  expect(asked, 'no question after it is gone').toBe(5);
  // The reload runs on a page of its own: a navigation drops the coverage of the page it leaves.
  await page.goto(`${BASE}en/`);
  await live.evaluate((el) => { window.Alpine.$data(el).newer = true; });
  await Promise.all([page.waitForEvent('load'), live.locator('[data-live-newer]').click()]);
});
