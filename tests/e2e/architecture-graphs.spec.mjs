// I0073: every architecture page draws its own topology from its graph JSON, with each part's
// status and source, every connection linking both ends, and no page reusing another's graph.
import { BASE, expect, test } from './fixtures.mjs';

const PAGES = {
  cs: ['model-planu', 'rust-rhai-wasm', 'distribuovana-koordinace', 'model-hrozeb', 'majordomus-prismatic-algoglyph', 'samohostovane-kontroly'],
  en: ['plan-model', 'rust-rhai-wasm', 'distributed-coordination', 'threat-model', 'majordomus-prismatic-algoglyph', 'self-hosted-check-ins'],
};

for (const [lang, slugs] of Object.entries(PAGES)) {
  test(`each ${lang} architecture page has its own connected graph`, async ({ page }) => {
    test.slow(); // walks a whole section of the site
    test.setTimeout(90000);
    const seen = new Map();
    for (const s of slugs) {
      const url = `${BASE}${lang === 'en' ? 'en/architecture' : 'architektura'}/${s}/`;
      await page.goto(url);
      const section = page.locator('[data-arch-graph]');
      await expect(section, url).toHaveCount(1);
      const nodes = await section.locator('[data-node]').evaluateAll((els) => els.map((e) => e.dataset.node));
      expect(nodes.length, url).toBeGreaterThanOrEqual(3);
      const key = [...nodes].sort().join(',');
      expect(seen.has(key), `${url} repeats ${seen.get(key)}`).toBe(false);
      seen.set(key, s);
      for (const href of await section.locator('[data-edge] a').evaluateAll((as) => as.map((a) => a.getAttribute('href')))) {
        await expect(section.locator(href), `${url} ${href}`).toHaveCount(1);
      }
      const first = section.locator('[data-edge] a').first();
      await first.click();
      const target = await first.getAttribute('href');
      await expect(page).toHaveURL(new RegExp(`${target}$`));
      const json = await section.locator('[data-graph-json]').getAttribute('href');
      // Fetched by the page, so the run's routing serves this build's copy.
      const [status, g] = await page.evaluate(async (u) => {
        const r = await fetch(u);
        return [r.status, r.ok ? await r.json() : null];
      }, json);
      expect(status, json).toBe(200);
      expect(g.schema).toBe('grand-finale.graph/v1');
      expect(g.lang).toBe(lang);
      expect(g.nodes.map((n) => n.id).sort().join(',')).toBe(key);
      // Drawn by the one graph component, from the same projection.
      const fig = page.locator('[data-graph]');
      await expect(fig, url).toHaveCount(1);
      await fig.scrollIntoViewIfNeeded();
      await expect(fig).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
      const drawn = await page.evaluate(() => {
        const { cy } = document.querySelector('[data-graph-canvas]').__gf;
        return { nodes: cy.nodes('.node').map((n) => n.id()).sort().join(','), edges: cy.edges().length };
      });
      expect(drawn, url).toEqual({ nodes: key, edges: g.edges.length });
      for (const n of g.nodes) {
        await page.evaluate((id) => document.querySelector('[data-graph-canvas]').__gf.pick(id, false), n.id);
        const inspector = page.locator('[data-graph-inspector]');
        await expect(inspector).toContainText(n.sub);
        await expect(inspector).toContainText(n.status_label);
        await expect(inspector).toContainText(n.kind_text);
        if (n.source_url) await expect(inspector.locator('[data-part-source]')).toHaveAttribute('href', n.source_url);
        else await expect(inspector.locator('[data-part-source]')).toBeHidden();
      }
    }
  });
}

test('each use of AlgoGlyph leads to its algorithm (I0228)', async ({ page }) => {
  for (const path of ['architektura', 'en/architecture']) {
    const url = `${BASE}${path}/majordomus-prismatic-algoglyph/`;
    await page.goto(url);
    const links = await page.locator('[data-algorithm]').evaluateAll((as) => as.map((a) => [a.dataset.algorithm, a.href, a.textContent.trim()]));
    expect(new Set(links.map(([id]) => id)).size, url).toBeGreaterThanOrEqual(3);
    for (const [id, href, text] of links) {
      expect(href, url).toBe(`https://korczis.github.io/algoglyph/#/p/${id}`);
      expect(text, url).not.toBe('');
    }
    // A part that uses no algorithm has no such link.
    await expect(page.locator('[data-node="majordomus"] [data-algorithm]')).toHaveCount(0);
  }
});
