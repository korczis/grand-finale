// No control of a graph stands on one of its nodes (I0217, rule project.graphs-are-responsive). A
// player on a wide screen lays the figure's buttons over the canvas; the drawing keeps clear of
// them. The pages come from the sitemap: every page with a graph, and of the pages of one section
// that draw the same graph the same way, the first. A scenario opens on another view and the plan
// editor draws once the reader is there, so the test goes there; a page whose graph was never drawn
// fails.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const WIDTHS = [390, 1024, 1280, 1440, 1920];
const LANES = 8;
const rel = (u) => u.slice(BASE.length);
const section = (u) => rel(u).split('/').slice(0, rel(u).startsWith('en/') ? 2 : 1).join('/');

/** The graphs one page draws, and whether their buttons lie over the canvas. */
const drawn = (html) => [...html.matchAll(/x-data="gfGraph\(([^)]*)\)"[\s\S]*?role="toolbar"/g)]
  .map((m) => `${m[1]} ${m[0].includes('xl:absolute')}`).join(' ');

const pages = new Map();
for (const u of sitemapUrls()) {
  const graphs = drawn(siteText(`${rel(u)}index.html`));
  if (graphs && !pages.has(`${section(u)} ${graphs}`)) pages.set(`${section(u)} ${graphs}`, u);
}
const urls = [...pages.values()];

/** The nodes of the page's first visible graph that a button stands on, cut to the canvas. */
const covered = () => {
  const fig = [...document.querySelectorAll('[data-graph]')].find((f) => f.getClientRects().length);
  const canvas = fig.querySelector('[data-graph-canvas]');
  const o = canvas.getBoundingClientRect();
  const buttons = [...fig.querySelectorAll('[role="toolbar"] button')].map((b) => b.getBoundingClientRect()).filter((b) => b.width);
  return canvas.__gf.cy.nodes('.node').map((n) => {
    const b = n.renderedBoundingBox({ includeLabels: false });
    return { id: n.id(), l: Math.max(o.left, o.left + b.x1), r: Math.min(o.right, o.left + b.x2), t: Math.max(o.top, o.top + b.y1), b: Math.min(o.bottom, o.top + b.y2) };
  }).filter((n) => n.r > n.l && n.b > n.t && buttons.some((b) => Math.min(b.right, n.r) - Math.max(b.left, n.l) > 1 && Math.min(b.bottom, n.b) - Math.max(b.top, n.t) > 1)).map((n) => n.id);
};

test('the sitemap holds graphs with their buttons over the canvas, in both languages', () => {
  const over = [...pages.keys()].filter((k) => k.endsWith('true'));
  expect(over.some((k) => k.startsWith('en/'))).toBe(true);
  expect(over.length).toBeGreaterThan(20);
});

for (let lane = 0; lane < LANES; lane++) {
  test(`no button stands on a node, at five widths (${lane + 1} of ${LANES})`, async ({ page }) => {
    const mine = urls.filter((_, i) => i % LANES === lane);
    test.setTimeout(20_000 + mine.length * 10_000);
    const found = [];
    const undrawn = [];
    for (const url of mine) {
      await page.setViewportSize({ width: WIDTHS[0], height: 900 });
      await page.goto(url);
      const shown = page.locator('[data-graph]:visible');
      if (!(await shown.count())) {
        if (await page.locator('[data-view="flow"]').count()) await page.goto(`${url}?view=flow`);
        else await page.locator('#editor').scrollIntoViewIfNeeded({ timeout: 5000 }).catch(() => {});
        await shown.first().waitFor({ timeout: 10_000 }).catch(() => {});
      }
      if (!(await shown.count())) {
        undrawn.push(rel(url));
        continue;
      }
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 900 });
        const fig = shown.first();
        await fig.scrollIntoViewIfNeeded();
        // The component says for which canvas width the drawing on the screen was laid out.
        await expect.poll(() => fig.evaluate((f) => Number(f.dataset.width) === f.querySelector('[data-graph-canvas]').clientWidth), { message: `${rel(url)} drawn at ${width}`, timeout: 15_000 }).toBe(true);
        const under = await page.evaluate(covered);
        if (under.length) found.push(`${rel(url)} at ${width} px: ${under.join(', ')}`);
      }
    }
    expect(found, 'nodes under a button').toEqual([]);
    expect(undrawn, 'pages whose graph was never drawn').toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}
