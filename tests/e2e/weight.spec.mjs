// What a page loads before anyone touches it (I0068): the graph libraries only where a graph is
// drawn, the engine never, and the scripts of both kinds of page inside a byte budget. Sizes are
// the bodies compressed here, so the build and production are judged alike.
import { gzipSync } from 'node:zlib';
import { BASE, expect, sitemapUrls, test } from './fixtures.mjs';

const KB = 1024;
// Measured on 2026-12-18: 54 KB without a graph, 685 KB with one (the ELK worker alone is 467 KB).
const PLAIN = 64 * KB;
const WITH_GRAPH = 750 * KB;
const GRAPH = /\/(cytoscape|elk-|gf-graph)[^/]*\.js/;
// The timeline chart's library loads only where a run's timeline is drawn and in view, and has a
// budget of its own (ECharts' common build, 234 KB compressed on 2026-12-19).
const CHART = /\/vendor\/echarts[^/]*\.js/;
const CHART_BUDGET = 250 * KB;

// One page of every section, from the sitemap, so a new section is judged without a word here.
const sections = [...new Set(sitemapUrls().map((u) => u.replace(BASE, '').split('/'))
  .filter((p) => p[0] === 'en').map((p) => (p[1] ? `en/${p[1]}/` : 'en/')))];
const known = new Set(sitemapUrls().map((u) => u.replace(BASE, '')));
const pages = [...sections.filter((s) => known.has(s)), 'en/simulate/contact-outage/'];

for (const url of pages) {
  test(`first load stays light: ${url}`, async ({ page }) => {
    const scripts = [];
    page.on('response', (r) => {
      if (/\.(js|wasm)(\?|$)/.test(r.url())) scripts.push(r.body().then((b) => [r.url(), gzipSync(b).length]));
    });
    await page.goto(BASE + url, { waitUntil: 'networkidle' });
    // To the end of the page too: a drawing loads when it comes near, a page without one never does.
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await page.waitForLoadState('networkidle');
    const loaded = await Promise.all(scripts);
    const names = loaded.map(([u]) => new URL(u).pathname);
    const drawn = await page.locator('[data-graph]').count() > 0;
    expect(names.length, 'the page runs its own scripts').toBeGreaterThan(0);
    expect(names.filter((n) => n.endsWith('.wasm')), 'the engine waits for a reader').toEqual([]);
    if (!drawn) expect(names.filter((n) => GRAPH.test(n)), 'no graph here, no graph library').toEqual([]);
    const charted = await page.locator('[data-timeline-chart]').count() > 0;
    if (!charted) expect(names.filter((n) => CHART.test(n)), 'no timeline here, no chart library').toEqual([]);
    const chart = loaded.filter(([u]) => CHART.test(u)).reduce((sum, [, n]) => sum + n, 0);
    expect(chart, 'bytes of the chart library').toBeLessThan(CHART_BUDGET);
    expect(loaded.reduce((sum, [, n]) => sum + n, 0) - chart, 'bytes of scripts').toBeLessThan(drawn ? WITH_GRAPH : PLAIN);
  });
}

test('the walk holds a page that draws a graph and pages that do not', async ({ page }) => {
  expect(pages.length).toBeGreaterThan(10);
  await page.goto(`${BASE}en/simulate/contact-outage/`);
  await expect(page.locator('[data-graph]').first()).toBeAttached();
  await page.goto(`${BASE}en/faq/`);
  await expect(page.locator('[data-graph]')).toHaveCount(0);
});
