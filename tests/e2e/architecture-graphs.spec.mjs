// I0073: every architecture page draws its own topology from its graph JSON, with each part's
// status and source, every connection linking both ends, and no page reusing another's graph.
import { BASE, expect, test } from './fixtures.mjs';

const PAGES = {
  cs: ['model-planu', 'rust-rhai-wasm', 'distribuovana-koordinace', 'model-hrozeb', 'majordomus-prismatic-algoglyph', 'samohostovane-kontroly'],
  en: ['plan-model', 'rust-rhai-wasm', 'distributed-coordination', 'threat-model', 'majordomus-prismatic-algoglyph', 'self-hosted-check-ins'],
};

for (const [lang, slugs] of Object.entries(PAGES)) {
  test(`each ${lang} architecture page has its own connected graph`, async ({ page }) => {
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
      const shared = page.locator('main img[src$="gen/plan.svg"]');
      await expect(shared, url).toHaveCount(s === 'model-planu' || s === 'plan-model' ? 1 : 0);
    }
  });
}
