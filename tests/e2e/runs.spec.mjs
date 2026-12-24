// Every simulation is its own (rule project.every-simulation-is-its-own): it draws the flowchart
// of its own run, whole, and no other page draws the same one. The pages come from the sitemap and
// the runs from the generated files, so a new scenario is walked without a change here.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, simulationUrls, sitemapUrls, siteText, test } from './fixtures.mjs';

const SIMULATIONS = simulationUrls();
const name = (u) => u.slice(BASE.length);
const json = (f) => JSON.parse(readFileSync(path.join(ROOT, 'site/static', f), 'utf8'));
const drawn = (page) => page.evaluate(() => {
  const fig = document.querySelector('#player [data-graph]');
  const g = fig.querySelector('[data-graph-canvas]').__gf;
  if (!g || g.state !== 'ready') return null;
  const at = fig.querySelector('[data-graph-canvas]').getBoundingClientRect();
  const box = (n) => n.renderedBoundingBox({ includeUnderlays: false });
  const now = g.cy.nodes('.node.now');
  const bar = document.querySelector('#player [data-scrubber]').getBoundingClientRect();
  return {
    src: fig.getAttribute('x-data').match(/gfGraph\('([^']+)'/)[1],
    nodes: g.cy.nodes('.node').map((n) => n.id()).sort(),
    edges: g.cy.edges().map((e) => e.id()).sort(),
    on: g.cy.nodes('.node.on').map((n) => n.id()).sort(),
    now: now.map((n) => n.id()),
    zoom: g.cy.zoom(),
    inside: g.cy.nodes('.node').every((n) => { const b = box(n); return b.x1 >= -1 && b.y1 >= -1 && b.x2 <= at.width + 1 && b.y2 <= at.height + 1; }),
    // The controls stand above the drawing or beside it, never over it (owner, 2026-12-19: "ten
    // player je rozhaprovanej je fixed"), so the step only has to be on the screen.
    seen: now.nonempty() && at.top + box(now).y1 >= 0 && at.top + box(now).y2 <= innerHeight + 1 && (bar.bottom <= at.top + box(now).y1 || bar.left >= at.right),
    line: (() => { const l = document.querySelector('[data-timeline=play] [aria-current=step]').getBoundingClientRect(); return l.bottom <= innerHeight + 1 && l.top >= (bar.left >= at.right ? bar.bottom : 0) - 1; })(),
    top: Object.fromEntries(g.cy.nodes('.node').map((n) => [n.id(), n.position('y')])),
    pan: g.cy.pan(),
  };
});
const still = async (page) => {
  let last;
  await expect.poll(async () => {
    const d = await drawn(page);
    const same = d && last && JSON.stringify(d) === JSON.stringify(last);
    last = d;
    return same;
  }).toBe(true);
  return last;
};

test('no two simulations draw the same flowchart', () => {
  expect(SIMULATIONS.length).toBeGreaterThan(2);
  const srcs = new Set();
  const pictures = new Set();
  for (const url of SIMULATIONS) {
    const html = siteText(`${url.slice(BASE.length)}index.html`);
    const src = html.slice(html.indexOf('id="player"')).match(/gfGraph\('([^']+)'/)[1];
    const g = json(src);
    // A card says who spoke once: before the words, not after them again.
    for (const n of g.nodes) expect(n.sub, src).not.toMatch(/^([^:]+): .*\(\1\)$/i);
    srcs.add(src);
    pictures.add(JSON.stringify([g.nodes.map((n) => [n.kind, n.sub]), g.edges.map((e) => [e.from_label, e.outcome, e.to_label])]));
  }
  expect(srcs.size, 'one file each').toBe(SIMULATIONS.length);
  expect(pictures.size, 'one picture each').toBe(SIMULATIONS.length);
});

for (const url of SIMULATIONS) {
  test(`${name(url)} draws its own run, whole, and follows its steps`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(url);
    const run = await page.evaluate(() => {
      const [data, total, nodes, , edges] = new Function('gfSim', `return ${document.querySelector('[data-story]').getAttribute('x-data')}`)((...a) => a);
      return { data, total, nodes, edges };
    });
    await page.locator('#player').scrollIntoViewIfNeeded();
    const first = await still(page);
    const g = json(first.src);
    const trace = JSON.parse(readFileSync(path.join(ROOT, 'site/static', run.data.slice(run.data.indexOf('sim/'))), 'utf8'));
    expect(first.src).toContain(`run-${trace.scenario.id}.`);
    expect(first.nodes, 'every part is drawn').toEqual(g.nodes.map((n) => n.id).sort());
    expect(first.edges, 'every connection is drawn').toEqual(g.edges.map((e) => e.id).sort());
    expect(first.nodes, 'and only what happened').toEqual([...new Set(run.nodes)].sort());
    expect(first.inside, 'the whole run is inside its box').toBe(true);
    expect(first.zoom, 'at a size that reads').toBeGreaterThanOrEqual(0.72);
    // Evidence stands below the decision it followed.
    for (const n of g.nodes.filter((x) => x.after)) expect(first.top[n.id], n.id).toBeGreaterThan(first.top[n.after] - 1);
    for (let n = 1; n <= run.total; n += 1) {
      if (n > 1) await page.keyboard.press('ArrowRight');
      const want = [...new Set(run.nodes.slice(0, n))].sort();
      await expect.poll(async () => (await drawn(page)).on, `step ${n}`).toEqual(want);
      await expect.poll(async () => { const d = await drawn(page); return [d.seen, d.line]; }, `step ${n} is on the screen, in the graph and on the timeline`).toEqual([true, true]);
      expect((await drawn(page)).now).toEqual([run.nodes[n - 1]]);
    }
    // The engine in the browser agrees, and its trace does not disturb the drawing.
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    expect((await drawn(page)).on).toEqual([...new Set(run.nodes)].sort());
    expect(page.consoleErrors).toEqual([]);
  });
}

// The toolbar of a wide player lies over the drawing's corner. A short run lies left to right and
// filled the width, so its first card stood under the buttons (/simulace/vypadek-kontaktu/, I0504).
// Every page with such a player is looked at, because the same run is drawn in a narrower box in a
// lesson than in its simulation. 1280 px is the narrowest width the toolbar lies over.
const PLAYERS = sitemapUrls().filter((url) => siteText(`${name(url)}index.html`).includes('xl:absolute xl:start-2'));
const uncovered = (page) => page.evaluate(() => {
  const fig = [...document.querySelectorAll('[data-graph]')].find((f) => f.offsetParent);
  const g = fig?.querySelector('[data-graph-canvas]').__gf;
  if (g?.state !== 'ready' || !fig.dataset.dir) return 'not drawn';
  const at = fig.querySelector('[data-graph-canvas]').getBoundingClientRect();
  const buttons = [...fig.querySelectorAll('[role=toolbar] button')].map((b) => b.getBoundingClientRect());
  if (!buttons.length || buttons.some((b) => !b.width)) return 'no toolbar';
  const covered = g.cy.nodes('.node').filter((n) => {
    const b = n.renderedBoundingBox();
    return buttons.some((t) => at.left + b.x1 < t.right && at.left + b.x2 > t.left && at.top + b.y1 < t.bottom && at.top + b.y2 > t.top);
  });
  return { covered: covered.map((n) => n.id()), reads: g.cy.zoom() >= 0.72 };
});
test('every player is walked for its toolbar', () => {
  expect(PLAYERS.map(name)).toEqual(expect.arrayContaining([...SIMULATIONS.map(name), 'akademie/ticho-a-nejistota/']));
});
for (const url of PLAYERS) {
  test(`${name(url)} keeps every card clear of the toolbar`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width: 1280, height: 900 });
    // A scenario shows its player in the flow view; any other page shows it at once.
    await page.goto(`${url}?view=flow`);
    await page.locator('[data-graph]:visible').first().scrollIntoViewIfNeeded();
    await expect.poll(() => uncovered(page)).toEqual({ covered: [], reads: true });
  });
}

test('on a phone the step asked for is on the screen, above the controls', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 390, height: 844 });
  for (const url of SIMULATIONS.slice(0, 4)) {
    await page.goto(`${url}?step=3`);
    await expect.poll(async () => (await drawn(page))?.seen, url).toBe(true);
    await page.keyboard.press('ArrowRight');
    await expect.poll(async () => (await drawn(page)).seen, url).toBe(true);
    expect(await page.evaluate(() => document.scrollingElement.scrollWidth <= innerWidth), url).toBe(true);
  }
});

test('a page that plays runs never draws the graph of the whole plan', () => {
  const whole = sitemapUrls().filter((url) => [...siteText(`${name(url)}index.html`).matchAll(/gfGraph\('([^']+)'/g)].some(([, src]) => json(src).plan_digest)).map(name);
  expect(whole, 'the page about the plan does').toContain('jak-to-funguje/');
  // No run exists before the reader signs, so the walk with the reader's own keys draws its plan.
  expect(whole.filter((u) => /^(simulace|scenare|akademie|en\/(simulate|scenarios|academy))\/[^/]+\/$/.test(u)).sort()).toEqual(['en/simulate/own-keys/', 'simulace/vlastni-klice/']);
});

test('the walk with the reader\'s own keys stands among the simulations and is found', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/own-keys/`);
  const here = page.locator('#sidebar [aria-current=page]');
  await expect(here).toLinkTo(`${BASE}en/simulate/own-keys/`);
  for (const [lang, at] of [['cs', 'simulace/vlastni-klice/'], ['en', 'en/simulate/own-keys/']]) {
    const { entries } = json(`gen/nav/search.${lang}.json`);
    expect(entries.filter((e) => e.path === at).map((e) => e.t), lang).toEqual(['simulation']);
  }
});

test('the plan walked with the reader\'s own keys is drawn whole on a desktop', async ({ page }) => {
  for (const width of [1440, 1024]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`${BASE}en/simulate/own-keys/`);
    await page.locator('[data-own-keys] [data-graph]').scrollIntoViewIfNeeded();
    await expect.poll(() => page.evaluate(() => {
      const { cy } = document.querySelector('[data-graph-canvas]').__gf || {};
      if (!cy || cy.nodes('.node').empty()) return 'not drawn';
      const b = cy.nodes('.node').renderedBoundingBox();
      return b.x1 >= -1 && b.y1 >= -1 && b.x2 <= cy.width() + 1 && b.y2 <= cy.height() + 1;
    }), `${width} px`).toBe(true);
  }
});

// A page's own diagram has no player beside it, so nothing may limit its box: on 2026-12-18 a 620 px
// box cut 56 of these drawings on a desktop while only the simulations were measured.
const DIAGRAM = /gfGraph\('[^']*(gen\/graph\/(?:feature|rule|connector|guide)-[^']+)'/;
const DIAGRAMS = sitemapUrls().map((url) => [url, siteText(`${name(url)}index.html`).match(DIAGRAM)?.[1]]).filter(([, src]) => src);

test('the pages with a diagram of their own are found', () => {
  expect(new Set(DIAGRAMS.map(([, src]) => src.match(/graph\/([a-z]+)-/)[1]))).toEqual(new Set(['feature', 'rule', 'connector', 'guide']));
});

for (const [url, src] of DIAGRAMS) {
  test(`${name(url)} shows its own diagram whole`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(url);
    const figure = page.locator(`[data-graph][x-data*="${src}"]`);
    await figure.scrollIntoViewIfNeeded();
    await expect.poll(() => figure.locator('[data-graph-canvas]').evaluate((el) => {
      const { cy } = el.__gf || {};
      if (!cy || cy.nodes('.node').empty()) return 'not drawn';
      const b = cy.nodes('.node').renderedBoundingBox();
      return Math.max(0, Math.round(Math.max(-b.x1, -b.y1, b.x2 - cy.width(), b.y2 - cy.height())) - 1);
    })).toBe(0);
  });
}
