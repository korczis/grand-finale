// A scenario page shows one engine run in eight views (I0046, I0193). Every view is checked against the
// run's own files, and the view and the step are both in the address.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const VIEWS = ['story', 'a4', 'flow', 'timeline', 'decisions', 'audit', 'legal', 'developer'];
const ARCHIVE = { cs: 'scenare/predani-digitalniho-archivu/', en: 'en/use-cases/digital-archive-handover/' };
const pages = (dir, en) => readdirSync(path.join(ROOT, 'site/content', dir))
  .filter((f) => f.endsWith('.md') && !f.startsWith('_') && f.endsWith('.en.md') === en)
  .map((f) => `${en ? 'en/' : ''}${dir}/${f.replace(/(\.en)?\.md$/, '')}/`);
const ALL = [...pages('scenare', false), ...pages('use-cases', true)];

const open = async (page, url) => {
  await page.goto(BASE + url);
  await expect(page.locator('[data-scenario-views] [data-source]')).toBeVisible();
};
const shown = (page) => page.locator('[data-view]').evaluateAll((all) => all.filter((x) => x.getClientRects().length).map((x) => x.dataset.view));
const step = (page) => page.evaluate(() => document.querySelector('[data-scenario-views]').parentElement._x_dataStack[0].step);
const query = (page, key) => new URL(page.url()).searchParams.get(key);

test('the scenario pages are all here', () => { expect(ALL.length).toBeGreaterThanOrEqual(24); });

for (const url of ALL) {
  test(`a scenario page offers the same views of one run: ${url}`, async ({ page }) => {
    await open(page, url);
    expect(await shown(page), url).toEqual(['story']);
    await expect(page.getByRole('tab'), url).toHaveCount(VIEWS.length);
    const steps = await page.locator('#view-audit [data-record-step]').count();
    expect(steps, url).toBeGreaterThan(0);
    await expect(page.locator('#view-timeline [data-step]'), url).toHaveCount(steps);
    await expect(page.locator('#view-flow [data-step]'), url).toHaveCount(steps);
    // Every row says how the engine ended it; an unproved claim never reaches the page.
    for (const end of await page.locator('[data-engine-end]').allTextContents()) expect(end.trim(), url).not.toBe('');
    expect(page.consoleErrors).toEqual([]);
  });
}

for (const [lang, url] of Object.entries(ARCHIVE)) {
  test(`each view shows the same run the engine gives in the browser and in the command line (${lang})`, async ({ page }) => {
    await open(page, url);
    const cli = JSON.parse(execFileSync(process.env.GF_CLI || 'target/debug/grand-finale',
      ['simulate', 'fixtures/scenarios/family-archive-handover.scenario.json', '--json'], { cwd: ROOT, encoding: 'utf8' }));
    const digest = cli.trace_digest ?? cli.trace.digest;
    const events = (cli.trace ?? cli).events;
    await expect(page.locator('[data-source] code')).toHaveAttribute('title', digest);
    await expect(page.locator('#view-audit [data-record-step]')).toHaveCount(events.length);
    for (const v of VIEWS) {
      await page.locator(`[data-tab="${v}"]`).click();
      await expect.poll(() => shown(page), v).toEqual([v]);
      // The first view is the page itself; only a change of view goes to the address.
      expect(query(page, 'view') ?? 'story').toBe(v);
      await expect(page.locator(`[data-tab="${v}"]`)).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator(`#view-${v}`)).toHaveAttribute('role', 'tabpanel');
      await expect(page.locator(`#view-${v} h2`)).toBeVisible();
    }
    await page.locator('#view-developer [data-run]').click();
    await expect(page.locator('body')).toHaveAttribute('data-sim-digest', digest);
    await expect(page.locator('[data-match=true]')).toBeVisible();
    // What the run documents is what was accepted and what went out, nothing more.
    await page.locator('[data-tab="legal"]').click();
    const accepted = events.filter((e) => e.kind === 'accepted').length;
    await expect(page.locator('[data-legal-shows] li')).toHaveCount(accepted + 1);
    await expect(page.locator('[data-legal-not] li')).toHaveCount(4);
    await expect(page.locator('[data-legal-advice]')).toBeVisible();
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the decision table shows how the engine ended each exception', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=decisions`);
  const rows = page.locator('#view-decisions [data-row]');
  const end = (text) => rows.filter({ hasText: text }).locator('[data-engine-end]');
  await expect(rows).toHaveCount(4);
  await expect(end('Two of the three channels')).toHaveText('The system stops and waits for a person');
  await expect(end('Only one friend confirms')).toHaveText('The system stops and waits for a person');
  // Before the window ends an answer confirms, after it the same answer stops the plan.
  await expect(end('Jana answers any time')).toHaveText('The cycle closes calmly / Stopped in time, nothing goes out');
  await open(page, 'en/use-cases/regular-check-in/?view=decisions');
  await expect(end('Only activity')).toHaveText('The cycle keeps running');
});

test('the tabs follow the keyboard and never move the simulation', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=flow&step=3`);
  await page.locator('[data-tab="flow"]').focus();
  for (const [key, v] of [['ArrowRight', 'timeline'], ['ArrowLeft', 'flow'], ['ArrowLeft', 'a4'], ['ArrowLeft', 'story'], ['ArrowLeft', 'developer'], ['Home', 'story'], ['End', 'developer'], ['x', 'developer']]) {
    await page.keyboard.press(key);
    await expect(page.locator(`[data-tab="${v}"]`), key).toBeFocused();
    await expect.poll(() => shown(page), key).toEqual([v]);
  }
  expect(await step(page)).toBe(3);
  expect(query(page, 'step')).toBe('3');
});

test('back and forward walk the views, and an address opens its view, step or record', async ({ page }) => {
  await open(page, ARCHIVE.en);
  for (const v of ['flow', 'audit']) await page.locator(`[data-tab="${v}"]`).click();
  await page.goBack();
  await expect.poll(() => shown(page)).toEqual(['flow']);
  await page.goBack();
  await expect.poll(() => shown(page)).toEqual(['story']);
  await page.goForward();
  await expect.poll(() => shown(page)).toEqual(['flow']);
  // Choosing the view already shown adds nothing to the history.
  const entries = await page.evaluate(() => history.length);
  await page.locator('[data-tab="flow"]').click();
  expect(await page.evaluate(() => history.length)).toBe(entries);
  await open(page, `${ARCHIVE.en}?view=no-such-view`);
  expect(await shown(page)).toEqual(['story']);
  expect(query(page, 'view'), 'a view nobody knows leaves the address').toBeNull();
  await page.goto('about:blank');
  await open(page, `${ARCHIVE.en}#s3`);
  expect(await shown(page), 'a link to a step of the record opens the record').toEqual(['audit']);
  await expect(page.locator('#s3')).toBeInViewport();
  await page.goto('about:blank');
  await open(page, `${ARCHIVE.en}?view=flow&step=99`);
  await expect(page.locator('[data-adjusted]')).toBeVisible();
  expect(await step(page)).toBe(await page.locator('#view-timeline [data-step]').count());
});

test('a step without a view opens where steps are played, also when the run has no such step', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?step=5`);
  expect(await shown(page)).toEqual(['flow']);
  await expect(page.locator('#view-flow [data-step="5"]')).toBeVisible();
  await page.goto('about:blank');
  await open(page, `${ARCHIVE.en}?step=99`);
  expect(await shown(page)).toEqual(['flow']);
  await expect(page.locator('[data-adjusted]')).toBeVisible();
});

test('the arrow keys and the space bar drive the flow', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=flow&step=3`);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#view-flow [data-step="4"]')).toBeVisible();
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('#view-flow [data-step="3"]')).toBeVisible();
  await page.keyboard.press(' ');
  await expect(page.locator('[data-play-small]')).toHaveAttribute('aria-label', 'Pause');
});

test('back brings the step of that address, not only its view', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=flow&step=5`);
  await page.locator('[data-tab="timeline"]').click();
  // The tabs own the arrows while one has focus, and the keys work where the step is in sight.
  await page.evaluate(() => document.activeElement.blur());
  await page.locator('#view-timeline [aria-current=step]').scrollIntoViewIfNeeded();
  for (let i = 0; i < 3; i += 1) await page.keyboard.press('ArrowRight');
  expect(await step(page)).toBe(8);
  await page.goBack();
  await expect.poll(() => shown(page)).toEqual(['flow']);
  await expect.poll(() => step(page)).toBe(5);
  await expect(page.locator('#view-flow [data-step="5"]')).toBeVisible();
});

test('a tab leaves the keys of the browser alone', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=flow`);
  const left = await page.locator('[data-tab="flow"]').evaluate((el) => ['altKey', 'ctrlKey', 'metaKey', 'shiftKey'].map((k) => el.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', [k]: true, bubbles: true, cancelable: true }))));
  expect(left, 'none of them is taken').toEqual([true, true, true, true]);
  expect(await shown(page)).toEqual(['flow']);
});

test('an engine that cannot start is said in every view', async ({ page }) => {
  await page.route('**/*.wasm', (r) => r.abort());
  await open(page, ARCHIVE.en);
  await page.getByRole('button', { name: 'Play', exact: false }).first().click();
  await expect(page.locator('[data-view-error]')).toBeVisible();
  await page.locator('[data-tab="audit"]').click();
  await expect(page.locator('[data-view-error]')).toBeVisible();
  page.consoleErrors.length = 0;
});

for (const url of ALL) {
  test(`the record is the trace of the command line, step by step: ${url}`, async ({ page }) => {
    await page.goto(BASE + url);
    const id = (await page.locator('#view-developer [data-scenario]').textContent()).trim();
    const { events } = JSON.parse(execFileSync(process.env.GF_CLI || 'target/debug/grand-finale',
      ['simulate', `fixtures/scenarios/${id}.scenario.json`, '--json'], { cwd: ROOT, encoding: 'utf8' })).trace;
    const said = await page.locator('#view-audit [data-record-step]').evaluateAll((all) => all.map((tr) => [tr.dataset.rule, tr.querySelector('[data-at]').dateTime]));
    expect(said, url).toEqual(events.map((e) => [e.rule, e.at]));
    // The timeline has the same steps at the same times, in the words of the record.
    const line = await page.locator('#view-timeline [data-step]').evaluateAll((all) => all.map((li) => [li.closest('[data-when]').querySelector('time').dateTime, li.querySelector('[data-step-label]').textContent.trim()]));
    const words = await page.locator('#view-audit [data-record-step]').evaluateAll((all) => all.map((tr) => [Number(tr.dataset.recordStep), tr.querySelector('[data-at]').dateTime, tr.querySelector('[data-record-label]').textContent.trim()]));
    // Only the pause after failed rounds is told later than it was recorded, and the page says so.
    const told = words.map(([n]) => n);
    const moved = told.some((n, i) => n !== i + 1);
    expect([...told].sort((a, b) => a - b), url).toEqual(words.map((_, i) => i + 1));
    expect(moved, url).toBe(events.some((e, i) => e.rule === 'coordination.pause' && i < events.length - 1));
    await expect(page.locator('[data-record-note]')).toHaveCount(moved ? 1 : 0);
    words.forEach(([n, at, label], i) => {
      const late = events[i].rule === 'coordination.pause';
      expect(line[n - 1][1], `${url} ${n}`).toBe(label);
      if (late) expect(n, `${url}: the pause ends the run`).toBe(line.length);
      else expect(line[n - 1][0], `${url} ${n}`).toBe(at);
    });
  });
}

test('a step keeps its place in every view, and keys move it only where a step is shown', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=timeline&step=4`);
  const now = page.locator('#view-timeline [aria-current=step]');
  await expect(now).toHaveAttribute('data-step', '4');
  await page.keyboard.press('ArrowRight');
  await expect(now).toHaveAttribute('data-step', '5');
  await page.locator('[data-tab="story"]').click();
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press('ArrowRight');
  expect(await step(page), 'the story shows no step').toBe(5);
  // A moment chosen on the timeline is shown in the graph.
  await page.locator('[data-tab="timeline"]').click();
  await page.locator('#view-timeline [data-when="7"] > a').click();
  await expect.poll(() => shown(page)).toEqual(['flow']);
  await expect(page.locator('#view-flow [data-step="7"]')).toBeVisible();
  await page.waitForSelector('[data-graph][data-dir]');
  const node = await page.evaluate(() => document.querySelector('[data-scenario-views]').parentElement._x_dataStack[0].nodes[6]);
  await expect.poll(() => page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.now').map((n) => n.id()))).toEqual([node]);
  await expect(page.locator('#player')).toBeInViewport();
});

for (const url of ALL) {
  test(`the flow draws its own run, and the step marks what has happened: ${url}`, async ({ page }) => {
    await open(page, `${url}?view=flow`);
    const run = await page.evaluate(() => {
      const el = document.querySelector('[data-scenario-views]').parentElement;
      const [, total, nodes] = new Function('gfSim', `return ${el.getAttribute('x-data')}`)((...a) => a);
      return { total, nodes };
    });
    const on = () => page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf?.cy.nodes('.node.on').map((n) => n.id()).sort());
    await expect.poll(on, url).toEqual([run.nodes[0]]);
    await page.locator('[data-scrub]').fill(String(run.total));
    await expect.poll(on, url).toEqual([...new Set(run.nodes)].sort());
    expect(await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.node').length), url).toBe(new Set(run.nodes).size);
    await expect(page.locator('[data-path-note]'), url).toBeVisible();
  });
}

test('play opens the flow and runs the engine', async ({ page }) => {
  await open(page, ARCHIVE.en);
  const play = page.getByRole('button', { name: 'Play', exact: false }).first();
  await play.click();
  await expect.poll(() => shown(page)).toEqual(['flow']);
  await expect(page.locator('[data-play-small]')).toHaveAttribute('aria-label', 'Pause');
  await expect.poll(() => step(page)).toBeGreaterThan(1);
  // The same button now says Pause, and pauses.
  const same = page.locator('header button[data-play]').last();
  await expect(same).toContainText('Pause');
  await same.click();
  await expect(page.locator('[data-play-small]')).toHaveAttribute('aria-label', 'Play');
  await expect(page.locator('body')).toHaveAttribute('data-sim-digest', /^sha256:/);
});

test('the other language opens the same view and step', async ({ page }) => {
  await open(page, `${ARCHIVE.en}?view=decisions&step=2`);
  await page.locator('header a[data-lang-switch], nav a[data-lang-switch]').first().click();
  await page.waitForURL(`**/${ARCHIVE.cs}**`);
  await expect.poll(() => shown(page)).toEqual(['decisions']);
  expect(await step(page)).toBe(2);
});

test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('one select chooses the view, a deep link opens on its step, and nothing scrolls sideways', async ({ page }) => {
    await open(page, ARCHIVE.cs);
    await expect(page.getByRole('tablist')).toBeHidden();
    for (const v of [...VIEWS].reverse()) {
      await page.locator('[data-view-select]').selectOption(v);
      await expect.poll(() => shown(page), v).toEqual([v]);
      expect(await page.evaluate(() => document.documentElement.scrollWidth), v).toBeLessThanOrEqual(390);
      const small = await page.locator(`#view-${v}`).evaluate((el) => [...el.querySelectorAll('button, select, input, a')]
        // A glossary term inside a sentence is text, not a control of its own.
        .filter((e) => e.getClientRects().length && !(e.matches('a') && getComputedStyle(e).display === 'inline')).map((e) => [e.textContent.trim().slice(0, 30), e.getBoundingClientRect().height])
        .filter(([, h]) => h < 44).map(([t]) => t));
      expect(small, v).toEqual([]);
    }
    await page.goto('about:blank');
    await open(page, `${ARCHIVE.cs}?view=flow&step=9`);
    await expect.poll(() => page.evaluate(() => Math.round(document.getElementById('player').getBoundingClientRect().top))).toBeLessThan(120);
    await expect(page.locator('[data-bar-now]')).toBeInViewport();
  });
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('every view follows the other on one page', async ({ page }) => {
    for (const url of Object.values(ARCHIVE)) {
      await page.goto(BASE + url);
      for (const v of VIEWS) await expect(page.locator(`#view-${v} h2`), `${url} ${v}`).toBeVisible();
      await expect(page.locator('[data-engine-end]').first()).toBeVisible();
      await expect(page.locator('#view-audit [data-record-step]').last()).toBeVisible();
      await expect(page.getByRole('tablist')).toBeHidden();
    }
  });
});
