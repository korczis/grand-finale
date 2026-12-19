// How it works (atlas mission 4B): one plan, every situation the engine has run on it. Choosing a
// situation, a moment, a step or a node of the graph moves all of them together; what the page
// shows is checked against the engine's own trace, never against typed numbers.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const PAGES = [['cs', 'jak-to-funguje/'], ['en', 'en/how-it-works/']];
// A situation as this page shows it: on the graph of the whole plan, not on its own flowchart.
const kase = (id, lang) => {
  const c = JSON.parse(readFileSync(path.join(ROOT, `site/static/gen/cases/${id}.${lang}.json`), 'utf8'));
  return { ...c, ...c.plan, steps: c.steps.map((s, i) => ({ ...s, node: c.plan.nodes[i], edge: c.plan.edges[i], node_name: c.plan.names[i] })) };
};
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
  'channel-outage': 'paused', 'friend-confirms-contact': 'confirmed', 'friends-disagree': 'confirmed', 'conflicting-attestations': 'paused',
  'no-agreement': 'paused', 'cancel-during-hold': 'cancelled', 'early-stand-down': 'cancelled', 'partition-recovery': 'effected',
};

const REFERENCE = 'journalist';
const ON_PLAN = readdirSync(path.join(ROOT, 'fixtures/scenarios')).filter((f) => f.endsWith('.scenario.json'))
  .map((f) => JSON.parse(readFileSync(path.join(ROOT, 'fixtures/scenarios', f), 'utf8')))
  .filter((s) => s.plan === REFERENCE).map((s) => s.id).sort();

// One test per situation, so they run side by side. Each starts at the situation before it, so the
// change from one to the next is played too.
for (const [lang, url] of PAGES) {
  Object.entries(MISSION).forEach(([id, end], i, all) => {
    test(`${id} plays in step: graph, timeline, explanation and rule (${lang})`, async ({ page }) => {
      await page.setViewportSize({ width: 1440, height: 1000 });
      await page.goto(`${BASE}${url}?case=${all.at(i - 1)[0]}`);
      await ready(page);
      const c = kase(id, lang);
      expect(c.end, id).toBe(end);
      await page.locator('[data-case-select]').selectOption(id);
      await expect(page.locator('[data-case-title]')).toHaveText(c.title);
      await expect(page.locator('[data-case-select]')).toHaveValue(id);
      for (const s of c.steps) {
        await expect(page.locator('[data-now]')).toHaveText(s.label);
        await expect(page.locator('[data-now-node]')).toHaveText(s.node_name);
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
  });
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

// The whole plan and everything that drives it are on one screen (owner, 2026-12-18: the drawing
// was cut, its controls stood below it and a second menu beside it).
for (const [lang, url] of PAGES) {
  for (const [width, height] of [[1280, 800], [1440, 900], [1920, 1080]]) {
    test(`the whole plan and its controls are on one screen at ${width} px (${lang})`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await page.goto(`${BASE}${url}?case=silent-release&step=9`);
      await ready(page);
      const seen = () => page.evaluate(() => {
        const g = document.querySelector('[data-graph-canvas]').__gf;
        const r = document.querySelector('[data-graph-canvas]').getBoundingClientRect();
        const b = g.cy.elements().renderedBoundingBox();
        const tools = [...document.querySelectorAll('[data-graph] [role=toolbar] button')].map((e) => e.getBoundingClientRect()).filter((t) => t.width);
        const covered = g.cy.nodes('.node').filter((n) => {
          const n0 = n.renderedBoundingBox();
          return tools.some((t) => t.left - r.left < n0.x2 && t.right - r.left > n0.x1 && t.top - r.top < n0.y2 && t.bottom - r.top > n0.y1);
        }).map((n) => n.id());
        return { whole: b.x1 >= 0 && b.y1 >= 0 && b.x2 <= r.width && b.y2 <= r.height, canvas: r.bottom <= innerHeight && r.top >= 0, readable: g.cy.zoom() >= 0.72, covered };
      });
      await expect.poll(seen).toEqual({ whole: true, canvas: true, readable: true, covered: [] });
      for (const q of ['[data-scrubber]', '[data-case-select]', '[data-now]']) await expect(page.locator(q), q).toBeInViewport({ ratio: 1 });
      const [graphBox, bar] = [await page.locator('[data-graph-canvas]').boundingBox(), await page.locator('[data-scrubber]').boundingBox()];
      expect(bar.x, 'the controls stand beside the drawing').toBeGreaterThanOrEqual(graphBox.x + graphBox.width);
      // One way to choose a situation, with each of them once.
      const offered = await page.locator('#player option').evaluateAll((all) => all.map((o) => o.value).sort());
      expect(offered).toEqual(ON_PLAN);
      await expect(page.locator('#player nav')).toHaveCount(0);
    });
  }
}

// The player of one run (a simulation, a story) stands the same way.
test('a simulation shows its whole plan with its controls beside it', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}simulace/bezne-potvrzeni/`);
  await page.waitForSelector('[data-graph][data-dir]');
  const at = () => page.evaluate(() => {
    const g = document.querySelector('[data-graph-canvas]').__gf;
    const r = document.querySelector('[data-graph-canvas]').getBoundingClientRect();
    const b = g.cy.elements().renderedBoundingBox();
    const c = document.querySelector('[data-scrubber]').getBoundingClientRect();
    return { whole: b.y1 >= 0 && b.y2 <= r.height, fits: r.height <= innerHeight, beside: c.left >= r.right && c.top < r.top + 200 };
  });
  await expect.poll(at).toEqual({ whole: true, fits: true, beside: true });
});

test('a window made lower lays the plan out for its new height', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1100 });
  await page.goto(`${BASE}jak-to-funguje/?case=silent-release&step=9`);
  await ready(page);
  const bottom = () => page.locator('[data-graph-canvas]').evaluate((e) => Math.round(e.getBoundingClientRect().height));
  const tall = await bottom();
  await page.setViewportSize({ width: 1440, height: 820 });
  await expect.poll(bottom).toBeLessThan(tall);
});

test('the drawing, its text and the inspector name outcomes in the language of the page', async ({ page }) => {
  for (const [lang, url] of PAGES) {
    const g = JSON.parse(readFileSync(path.join(ROOT, `site/static/gen/graph/journalist.${lang}.json`), 'utf8'));
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(BASE + url);
    await ready(page);
    const drawn = await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.port').map((n) => n.data('text')).filter(Boolean));
    // Only the outcomes that lead somewhere are drawn, each in words.
    expect(drawn.sort()).toEqual(g.edges.map((e) => e.outcome_name).sort());
    await page.locator('[data-graph-text] summary').click();
    const text = page.locator('[data-graph-text]');
    await expect(text).toContainText(g.edges.find((e) => e.outcome === 'elapsed').outcome_name);
    if (lang === 'cs') for (const id of ['elapsed', 'confirmed', 'unknown', 'escalate', 'unmet']) await expect(text).not.toContainText(id);
    await text.locator('button', { hasText: g.nodes.find((n) => n.id === 'window').kind_name }).click();
    await expect(page.locator('[data-graph-inspector]')).toContainText(g.edges.find((e) => e.id === 'window:elapsed').outcome_name);
  }
});

test('the scrollbars and the slider follow the theme, and the slider shows what was played', async ({ page }) => {
  for (const theme of ['dark', 'light']) {
    await page.addInitScript((t) => localStorage.setItem('color-theme', t), theme);
    await page.goto(`${BASE}jak-to-funguje/?case=silent-release&step=1`);
    await ready(page);
    const root = await page.evaluate(() => { const s = getComputedStyle(document.documentElement); return [s.colorScheme, s.scrollbarWidth]; });
    expect(root).toEqual([theme, 'thin']);
    const fill = () => page.locator('[data-scrubber] input').evaluate((e) => Number.parseFloat(e.style.getPropertyValue('--fill')));
    expect(await fill()).toBe(0);
    await page.locator('[data-scrubber] input').press('End');
    await expect.poll(fill).toBe(100);
  }
});

// One select chooses the situation at every width.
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
    // The step that differs from the address comes back too (HOW-07).
    await page.goto(`${BASE}jak-to-funguje/?case=forged-and-replayed&step=10`);
    await ready(page);
    await page.locator('[data-case-select]').evaluate((el) => el.dispatchEvent(new Event('change')));
    await expect(page.locator('[data-now]')).toHaveText(c.steps[0].label);
    await page.goBack();
    await expect(page.locator('[data-now]')).toHaveText(c.steps[9].label);
    await expect(page.locator('[data-adjusted]')).toHaveCount(0);
  });

  test('an address that names nothing here shows the nearest view, says so and is put right', async ({ page }) => {
    const first = kase('silent-release', 'en');
    const timely = kase('timely-confirmation', 'en');
    for (const [query, c, n] of [
      ['case=no-such-case&step=999', first, first.steps.length], ['case=no-such-case', first, 1],
      ['case=timely-confirmation&step=2.5', timely, 2], ['case=timely-confirmation&step=-3', timely, 1],
      ['case=timely-confirmation&step=abc', timely, 1],
    ]) {
      await page.goto(`${BASE}en/how-it-works/?${query}`);
      await ready(page);
      await expect(page.locator('[data-now]'), query).toHaveText(c.steps[n - 1].label);
      await expect(page.locator('[data-adjusted]'), query).toBeVisible();
      await expect(page, query).toHaveURL(new RegExp(`case=${c.id}&step=${n}$`));
      await page.keyboard.press('ArrowRight');
      await expect(page.locator('[data-now]'), query).toHaveText(c.steps[Math.min(n, c.steps.length - 1)].label);
    }
    await expect(page.locator('[data-adjusted]')).toHaveCount(0);
    expect(page.consoleErrors).toEqual([]);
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
    await expect(page.locator('[role=alert] [data-case-error]')).toContainText('503');
    await expect(page.locator('[data-scrubber]')).toBeHidden();
    expect((await graph(page)).node, 'the graph keeps no place of the situation before').toEqual([]);
    const asked = page.url();
    await page.keyboard.press('ArrowRight');
    expect(page.url(), 'a hidden player does not step').toBe(asked);
    await page.locator('[data-graph-full]').click();
    for (const b of await page.locator('[data-full-steps] button').all()) await expect(b).toBeDisabled();
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('gf:go', { detail: { by: 1 } })));
    expect(page.url(), 'nor does its full screen').toBe(asked);
    await page.keyboard.press('Escape');
    await page.unroute('**/gen/cases/channel-outage.en.json');
    await page.locator('[data-retry]').click();
    await expect(page.locator('[data-case-title]')).toHaveText(kase('channel-outage', 'en').title);
    await pick.selectOption('no-agreement');
    await pick.selectOption('late-confirmation');
    await expect(page.locator('[data-case-error]')).toHaveCount(0);
    await page.waitForTimeout(1000);
    await expect(page.locator('[data-case-title]')).toHaveText(kase('late-confirmation', 'en').title);
  });


  test('while a situation loads, nothing of the one before can be stepped or proved', async ({ page }) => {
    let release;
    const held = new Promise((ok) => { release = ok; });
    await page.route('**/gen/cases/channel-outage.en.json', async (r) => { await held; await r.fallback(); });
    await page.goto(`${BASE}en/how-it-works/?case=silent-release&step=5`);
    await ready(page);
    await page.locator('[data-case-select]').selectOption('channel-outage');
    await expect(page.locator('[data-run]')).toBeDisabled();
    await expect(page.locator('#player')).toHaveAttribute('aria-busy', 'true');
    const asked = page.url();
    await page.evaluate(() => document.activeElement.blur());
    await page.keyboard.press('ArrowRight');
    expect(page.url()).toBe(asked);
    // Play is asked for before the data is here: no digest of the situation before may appear.
    await page.locator('[data-play-small]').click();
    release();
    const c = kase('channel-outage', 'en');
    await expect(page.locator('[data-case-title]')).toHaveText(c.title);
    await page.locator('[data-run]').click();
    await expect(page.locator('body')).toHaveAttribute('data-sim-digest', c.trace_digest);
    await expect(page.locator('[data-match=true]')).toBeVisible();
  });

  test('keys move the player only where the reader is looking at it', async ({ page }) => {
    await page.setViewportSize({ width: 700, height: 800 });
    await page.goto(`${BASE}en/how-it-works/?case=silent-release&step=3`);
    await ready(page);
    const step = () => new URL(page.url()).searchParams.get('step');
    await page.locator('[data-compare] [role=region]').focus();
    await page.keyboard.press('ArrowRight');
    expect(await step(), 'the table scrolls by the arrows').toBe('3');
    await page.evaluate(() => { document.activeElement.blur(); window.scrollTo(0, document.body.scrollHeight); });
    await page.keyboard.press('Space');
    await expect(page.locator('[data-play-small]')).toHaveAttribute('aria-label', 'Play');
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.keyboard.press('ArrowRight');
    expect(await step()).toBe('4');
  });

  test('full screen keeps the steps and closes the page behind it', async ({ page }) => {
    await page.goto(`${BASE}en/how-it-works/?case=silent-release&step=3`);
    await ready(page);
    const c = kase('silent-release', 'en');
    await page.locator('[data-graph-full]').click();
    const fig = page.locator('[data-graph]');
    await expect(fig).toHaveAttribute('role', 'dialog');
    expect(await page.locator('[data-scrubber]').evaluate((el) => el.inert || !!el.closest('[inert]'))).toBe(true);
    const bar = page.locator('[data-full-steps]');
    await bar.getByRole('button', { name: 'Next step' }).click();
    await expect(bar).toContainText(c.steps[3].label);
    // The drawing is laid out again for the screen; the mark returns with it.
    await expect.poll(async () => (await graph(page)).node).toEqual([c.steps[3].node]);
    await bar.getByRole('button', { name: 'Previous step' }).click();
    await expect(bar).toContainText(c.steps[2].label);
    await bar.getByRole('button', { name: 'Next step' }).focus();
    await page.keyboard.press('Escape');
    await expect(bar).toBeHidden();
    await expect(page.locator('[data-graph-full]'), 'the focus returns to what opened it').toBeFocused();
    expect(await page.locator('[inert]').count()).toBe(0);
    await expect(page.locator('[data-now]')).toHaveText(c.steps[2].label);
  });

  test('in full screen a node the situation never reaches stays explained', async ({ page }) => {
    await page.goto(`${BASE}en/how-it-works/?case=timely-confirmation`);
    await ready(page);
    await page.locator('[data-graph-full]').click();
    await page.locator('[data-graph-text] summary').click();
    await page.locator('[data-graph-text] button', { hasText: 'Friends agree' }).click();
    await expect(page.locator('[data-graph-inspector]')).toBeVisible();
    // The inspector takes room from the canvas, which lays the drawing out again.
    await page.waitForTimeout(600);
    await expect(page.locator('[data-graph-inspector]')).toBeVisible();
    expect(await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.selected.id)).toBe('quorum');
  });

  test('the inspector lets go when the step moves elsewhere, and the text version works without the drawing', async ({ page, context }) => {
    await page.goto(`${BASE}en/how-it-works/?case=silent-release`);
    await ready(page);
    await page.locator('[data-graph-text] summary').click();
    await page.locator('[data-graph-text] button', { hasText: 'Friends agree' }).click();
    await expect(page.locator('[data-graph-inspector]')).toBeVisible();
    for (let i = 0; i < 4; i++) await page.getByRole('group', { name: 'Simulation controls' }).getByRole('button', { name: 'Next step' }).click();
    await expect(page.locator('[data-graph-inspector]')).toBeHidden();
    await context.route('**/vendor/cytoscape*', (r) => r.fulfill({ status: 503, body: '' }));
    await page.goto(`${BASE}en/how-it-works/?case=silent-release`);
    await expect(page.locator('[data-graph-error]')).toBeVisible();
    await page.locator('[data-graph-text] summary').click();
    await page.locator('[data-graph-text] button', { hasText: 'Friends agree' }).click();
    const c = kase('silent-release', 'en');
    await expect(page.locator('[data-now]')).toHaveText(c.steps.find((s) => s.node === 'quorum').label);
  });

  test('the view is shared by a copied link, or the reader is told where the link is', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto(`${BASE}en/how-it-works/?case=late-confirmation&step=4`);
    await ready(page);
    await page.locator('[data-share]').click();
    await expect(page.locator('[data-copied]')).toContainText('copied');
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(page.url());
    await page.evaluate(() => { navigator.clipboard.writeText = () => Promise.reject(new Error('denied')); });
    await page.locator('[data-share]').click();
    await expect(page.locator('[data-copied]')).toContainText('address');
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
    // What happens now is said in the controls, on the same screen as the drawing (HOW-15).
    const now = page.locator('[data-bar-now]');
    await expect(now).toContainText(kase('friend-confirms-contact', 'cs').steps[5].label);
    await expect(now).toBeInViewport();
    // The controls stand above the drawing and never over it (owner, 2026-12-19: "ten player je
    // rozhaprovanej je fixed"), and the timeline strip shows the moment it is at, also
    // on a small phone and at the end of a long run.
    for (const [query, size] of [['case=friend-confirms-contact&step=6', [390, 844]], ['case=no-agreement&step=18', [390, 844]], ['case=no-agreement&step=18', [375, 667]], ['case=no-agreement&step=18', [844, 390]]]) {
      await page.setViewportSize({ width: size[0], height: size[1] });
      await page.goto(`${BASE}jak-to-funguje/?${query}`);
      await ready(page);
      const box = (q) => page.locator(q).evaluate((el) => { const r = el.getBoundingClientRect(); return { top: r.top, bottom: r.bottom, left: r.left, right: r.right }; });
      await expect.poll(async () => { const [c, b] = [await box('[data-graph-canvas]'), await box('[data-scrubber]')]; return b.bottom <= c.top; }, `${query} ${size}`).toBe(true);
      await expect.poll(async () => { const c = await box('[data-moment][aria-current=step]'); return c.left >= 0 && c.right <= size[0]; }, `${query} ${size}`).toBe(true);
      await expect.poll(() => inView(page), `${query} ${size}`).toBe(true);
    }
  });
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the comparison and the reference run carry every fact', async ({ page }) => {
    for (const [lang, url] of PAGES) {
      await page.goto(BASE + url);
      const rows = page.locator('[data-compare-row]');
      // Every situation the engine plays on the plan this page explains.
      expect((await rows.evaluateAll((all) => all.map((r) => r.dataset.compareRow))).sort()).toEqual(ON_PLAN);
      for (const id of Object.keys(MISSION)) {
        const c = kase(id, lang);
        const row = page.locator(`[data-compare-row="${id}"]`);
        await expect(row).toContainText(c.title);
        await expect(row).toContainText(c.end_label);
        await expect(row).toContainText(c.decided.label);
        if (c.story) await expect(row.locator('a')).toHaveAttribute('href', new RegExp(`${c.story.path}$`));
      }
      await expect(page.locator('[data-reference] [data-step]')).toHaveCount(kase('silent-release', lang).steps.length);
    }
  });
});

// A drawing that no player moves has nothing to bring its hidden part into view.
for (const width of [390, 768, 1024, 1440]) {
  test(`the plan beside one's own keys is never cut at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${BASE}simulace/vlastni-klice/`);
    const canvas = page.locator('[data-own-keys] [x-ref=canvas]');
    await canvas.scrollIntoViewIfNeeded();
    await page.waitForSelector('[data-graph][data-dir]');
    await expect.poll(() => canvas.evaluate((el) => {
      const b = el.__gf.cy.elements().renderedBoundingBox();
      return [b.x1 >= -1, b.y1 >= -1, b.x2 <= el.clientWidth + 1, b.y2 <= el.clientHeight + 1];
    })).toEqual([true, true, true, true]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  });
}

// The drawing of the whole plan has each step once and a run may pass it in several cycles, so the
// way back has to look for the earlier time, not for the next one.
for (const id of ['timely-confirmation', 'early-stand-down', 'forged-and-replayed']) {
  test(`P on the drawing never moves the run forward: ${id}`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.goto(`${BASE}en/how-it-works/?case=${id}`);
    await ready(page);
    const c = kase(id, 'en');
    const canvas = page.locator('[data-graph-canvas]').first();
    const at = () => page.evaluate(() => window.Alpine.$data(document.querySelector('[data-cases]')).step);
    await page.evaluate((n) => window.Alpine.$data(document.querySelector('[data-cases]')).go(n), c.steps.length);
    expect(await at()).toBe(c.steps.length);
    await canvas.evaluate((el) => el.__gf.select(el.__gf.graph.nodes.at(-1).id, false));
    await canvas.focus();
    const back = [await at()];
    const ids = await canvas.evaluate((el) => el.__gf.graph.nodes.map((n) => n.id));
    for (const chosen of ids.slice(0, -1).reverse()) {
      await page.keyboard.press('p');
      const now = await at();
      if (c.steps[back.at(-1) - 1].node === chosen) expect(now, `already on ${chosen}`).toBe(back.at(-1));
      back.push(now);
    }
    expect(back, 'only back or still').toEqual([...back].sort((a, b) => b - a));
    expect(back.at(-1), 'and it did move').toBeLessThan(back[0]);
    expect(page.consoleErrors).toEqual([]);
  });
}
