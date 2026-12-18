// How it works (atlas mission 4B): one plan, every situation the engine has run on it. Choosing a
// situation, a moment, a step or a node of the graph moves all of them together; what the page
// shows is checked against the engine's own trace, never against typed numbers.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const PAGES = [['cs', 'jak-to-funguje/'], ['en', 'en/how-it-works/']];
const kase = (id, lang) => JSON.parse(readFileSync(path.join(ROOT, `site/static/gen/cases/${id}.${lang}.json`), 'utf8'));
const graph = (page) => page.evaluate(() => {
  const g = document.querySelector('[data-graph-canvas]').__gf;
  return { node: g.cy.nodes('.now').map((n) => n.id()), edge: g.cy.edges('.now').map((e) => e.id()), traced: g.fig.dataset.traced || '' };
});
// The nodes the situation's own run went through: what the graph marks from the start.
const reached = (c) => new Set(c.path.cycles.flatMap((x) => x.path.map((p) => p.node))).size;
const ready = async (page) => {
  await page.locator('[data-narration] [data-now]').waitFor();
  await page.waitForSelector('[data-graph][data-dir]');
};
const inView = (page) => page.evaluate(() => {
  const g = document.querySelector('[data-graph-canvas]').__gf;
  const b = g.cy.nodes('.now').renderedBoundingBox({ includeUnderlays: false });
  return b.y1 >= -1 && b.y2 <= g.cy.height() + 1 && b.x1 >= -1 && b.x2 <= g.cy.width() + 1;
});

// The situations the mission names for this page, by the scenario that proves each.
const MISSION = {
  'timely-confirmation': 'confirmed', 'late-confirmation': 'cancelled', 'forged-and-replayed': 'paused',
  'channel-outage': 'paused', 'friend-confirms-contact': 'confirmed', 'conflicting-attestations': 'paused',
  'no-agreement': 'paused', 'cancel-during-hold': 'cancelled', 'partition-recovery': 'effected',
};

// One test per situation: the runner's time limit then bounds a situation, not their number.
for (const [lang, url] of PAGES) {
  for (const [id, end] of Object.entries(MISSION)) {
    test(`a situation plays in step: graph, timeline, explanation and rule (${lang}, ${id})`, async ({ page }) => {
      await page.setViewportSize({ width: 1440, height: 1000 });
      await page.goto(BASE + url);
      await ready(page);
      const c = kase(id, lang);
      expect(c.end, id).toBe(end);
      await page.locator(`[data-case="${id}"]`).click();
      await expect(page.locator('[data-case-title]')).toHaveText(c.title);
      await expect(page.locator(`[data-case="${id}"]`)).toHaveAttribute('aria-current', 'true');
      for (const s of c.steps) {
        await expect(page.locator('[data-now]')).toHaveText(s.label);
        await expect(page.locator('[data-gate]')).toHaveAttribute('data-gate', s.gate);
        await expect(page.locator('[data-gate]')).toContainText(s.gate_label);
        await expect(page.locator('[data-intervene]')).toHaveText(s.intervene);
        await expect(page.locator('[data-moment][aria-current=step]')).toContainText(s.offset);
        if (s.rule) await expect(page.locator('[data-rule-link]')).toHaveAttribute('href', new RegExp(`${s.rule.path}$`));
        const g = await graph(page);
        expect(g.node, `${id} step ${s.n}`).toEqual([s.node]);
        expect(g.edge, `${id} step ${s.n}`).toEqual(s.edge ? [s.edge] : []);
        await expect.poll(() => inView(page), `${id} step ${s.n} in view`).toBe(true);
        if (s.n < c.steps.length) await page.keyboard.press('ArrowRight');
      }
      expect(new URL(page.url()).searchParams.get('case')).toBe(id);
      expect(page.consoleErrors).toEqual([]);
    });
  }
}

test('a handover is shown only after friends and servers agreed and the hold ended', async () => {
  const all = JSON.parse(readFileSync(path.join(ROOT, 'site/static/gen/graph/journalist.en.json'), 'utf8'));
  const edges = new Set(all.edges.map((e) => e.id));
  for (const id of [...Object.keys(MISSION), 'silent-release', 'cancel-after-effect', 'automated-activity', 'forged-attestations', 'malformed-and-duplicates']) {
    const c = kase(id, 'en');
    for (const s of c.steps) if (s.edge) expect(edges.has(s.edge), `${id}: ${s.edge} is an edge of the plan`).toBe(true);
    const released = c.steps.filter((s) => s.gate === 'released');
    if (!released.length) {
      expect(c.released, id).toEqual([]);
      continue;
    }
    const before = c.steps.filter((s) => s.n < released[0].n).map((s) => s.engine_rule);
    expect(before, id).toContain('quorum.met');
    expect(before, id).toContain('coordination.agreed');
    expect(c.steps.some((s) => s.gate === 'stopped'), id).toBe(false);
  }
});

// Below 1280 px the situations are one select; from there on they are a list beside the graph.
test.describe('one select', () => {
  test.use({ viewport: { width: 1024, height: 900 } });

  test('the browser runs the chosen situation and the command line agrees', async ({ page }) => {
    await page.goto(`${BASE}en/how-it-works/?case=cancel-during-hold`);
    await ready(page);
    const c = kase('cancel-during-hold', 'en');
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    await expect(page.locator('body')).toHaveAttribute('data-sim-digest', c.trace_digest);
    await expect.poll(async () => (await graph(page)).traced).not.toBe('');
    // Another situation brings its own path and takes the proof back.
    await page.locator('[data-case-select]').selectOption('channel-outage');
    await expect(page.locator('[data-case-title]')).toHaveText(kase('channel-outage', 'en').title);
    await expect(page.locator('[data-match=true]')).toBeHidden();
    expect((await graph(page)).traced).toBe(String(reached(kase('channel-outage', 'en'))));
    if (process.env.GF_CLI) {
      for (const id of Object.keys(MISSION)) {
        const out = JSON.parse(execFileSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${id}.scenario.json`), '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 }));
        const k = kase(id, 'en');
        expect(out.trace.trace_digest, id).toBe(k.trace_digest);
        expect(out.trace.events.length, id).toBe(k.steps.length);
      }
    }
  });

  test('a node moves to its step, and one the situation never reaches says which do', async ({ page }) => {
    await page.goto(`${BASE}en/how-it-works/?case=timely-confirmation`);
    await ready(page);
    const c = kase('timely-confirmation', 'en');
    await page.locator('[data-graph-text] summary').click();
    await page.locator('[data-graph-text] button', { hasText: 'Time to reply' }).click();
    await expect(page.locator('[data-now]')).toHaveText(c.steps.find((s) => s.node === 'window').label);
    await expect(page.locator('[data-unreached]')).toBeHidden();
    await page.locator('[data-graph-text] button', { hasText: 'A pre-approved effect' }).click();
    const unreached = page.locator('[data-unreached]');
    await expect(unreached).toBeVisible();
    await expect(unreached.locator('button', { hasText: c.title })).toHaveCount(0);
    await unreached.locator('button', { hasText: kase('partition-recovery', 'en').title }).click();
    await expect(unreached).toBeHidden();
    await expect(page.locator('[data-case-title]')).toHaveText(kase('partition-recovery', 'en').title);
  });

  test('the address restores the view; back returns; a plain anchor leaves it alone', async ({ page }) => {
    await page.goto(`${BASE}jak-to-funguje/?case=forged-and-replayed&step=10`);
    await ready(page);
    const c = kase('forged-and-replayed', 'cs');
    await expect(page.locator('[data-now]')).toHaveText(c.steps[9].label);
    await page.locator('[data-moment]').nth(1).click();
    await expect(page.locator('[data-now]')).toHaveText(c.steps[c.moments[1].first - 1].label);
    await page.locator('[data-case-select]').selectOption('no-agreement');
    await expect(page).toHaveURL(/case=no-agreement&step=1$/);
    await page.goBack();
    await expect(page.locator('[data-case-title]')).toHaveText(c.title);
    await page.evaluate(() => { location.hash = 'kinds'; });
    await expect(page.locator('[data-case-title]')).toHaveText(c.title);
    await page.goto(`${BASE}jak-to-funguje/?case=no-such-case&step=999`);
    await ready(page);
    const first = kase('silent-release', 'cs');
    await expect(page.locator('[data-now]')).toHaveText(first.steps.at(-1).label);
  });

  test('play runs on through a change of situation, at the chosen pace', async ({ page }) => {
    await page.goto(`${BASE}en/how-it-works/?case=friend-confirms-contact`);
    await ready(page);
    await page.locator('[data-speed]').click();
    await page.locator('[data-speed]').click();
    await page.locator('[data-play-small]').click();
    await expect(page.locator('[data-now]')).not.toHaveText(kase('friend-confirms-contact', 'en').steps[0].label);
    await page.locator('[data-case-select]').selectOption('channel-outage');
    const c = kase('channel-outage', 'en');
    await expect(page.locator('[data-now]')).toHaveText(c.steps.at(-1).label, { timeout: 15000 });
    await expect(page.locator('[data-play-small]')).toHaveAttribute('aria-label', 'Play');
  });

  test('a situation that cannot be read says so, and the next one works', async ({ page }) => {
    await page.route('**/gen/cases/channel-outage.en.json', (r) => r.fulfill({ status: 503, body: '' }));
    // A slow answer for a situation the reader already left changes nothing.
    await page.route('**/gen/cases/no-agreement.en.json', async (r) => { await new Promise((d) => setTimeout(d, 800)); await r.fallback(); });
    await page.goto(`${BASE}en/how-it-works/`);
    await ready(page);
    const pick = page.locator('[data-case-select]');
    await pick.selectOption('channel-outage');
    await expect(page.locator('[data-case-error]')).toContainText('503');
    await expect(page.locator('[data-scrubber]')).toBeHidden();
    await pick.selectOption('no-agreement');
    await pick.selectOption('late-confirmation');
    await expect(page.locator('[data-case-error]')).toBeHidden();
    await page.waitForTimeout(1000);
    await expect(page.locator('[data-case-title]')).toHaveText(kase('late-confirmation', 'en').title);
  });

});

test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('a deep link opens on the player with 44 px controls and no sideways scroll', async ({ page }) => {
    await page.goto(`${BASE}jak-to-funguje/?case=friend-confirms-contact&step=6`);
    await ready(page);
    await expect.poll(() => page.evaluate(() => Math.round(document.getElementById('player').getBoundingClientRect().top))).toBeLessThan(120);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const small = await page.locator('#player').evaluate((el) => [...el.querySelectorAll('button, select, input, a')]
      .filter((e) => e.offsetParent !== null).map((e) => [e.textContent.trim().slice(0, 30), e.getBoundingClientRect()])
      .filter(([, r]) => r.height < 44 || r.width < 44).map(([t]) => t));
    expect(small).toEqual([]);
    await expect.poll(() => inView(page)).toBe(true);
  });
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the comparison and the reference run carry every fact', async ({ page }) => {
    for (const [lang, url] of PAGES) {
      await page.goto(BASE + url);
      const rows = page.locator('[data-compare-row]');
      await expect(rows).toHaveCount(14);
      for (const id of Object.keys(MISSION)) {
        const c = kase(id, lang);
        const row = page.locator(`[data-compare-row="${id}"]`);
        await expect(row).toContainText(c.title);
        await expect(row).toContainText(c.end_label);
        await expect(row).toContainText(c.decided.label);
        if (c.story) await expect(row.locator('a')).toHaveAttribute('href', new RegExp(`${c.story.path}$`));
      }
      await expect(page.locator('#ref ~ ol > li')).toHaveCount(kase('silent-release', lang).steps.length);
    }
  });
});
