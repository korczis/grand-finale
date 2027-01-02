// I0073: every architecture page draws its own topology from its graph JSON, with each part's
// status and source, every connection linking both ends, and no page reusing another's graph. The
// figure opens on its drawing (rule project.composition-is-one-component); its table has a row a part.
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
      // The figure opens on its drawing; its connections are links in the table, one choice away.
      await section.locator('[data-look="table"]').click();
      const nodes = await section.locator('[data-part-view="table"] [data-node]').evaluateAll((els) => els.map((e) => e.dataset.node));
      expect(nodes.length, url).toBeGreaterThanOrEqual(3);
      const key = [...nodes].sort().join(',');
      expect(seen.has(key), `${url} repeats ${seen.get(key)}`).toBe(false);
      seen.set(key, s);
      for (const href of await section.locator('[data-part-view="table"] [data-edge] a').evaluateAll((as) => as.map((a) => a.getAttribute('href')))) {
        await expect(section.locator(href), `${url} ${href}`).toHaveCount(1);
      }
      const first = section.locator('[data-part-view="table"] [data-edge] a').first();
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
      // Drawn by the one graph component, from the same projection, in the figure's drawing view.
      await section.locator('[data-look="graph"]').click();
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
    const links = await page.locator('a[data-algorithm], [data-algorithm] a').evaluateAll((as) => as.map((a) => [a.closest('[data-algorithm]').dataset.algorithm, a.href, a.textContent.trim()]));
    expect(new Set(links.map(([id]) => id)).size, url).toBeGreaterThanOrEqual(3);
    for (const [id, href, text] of links) {
      expect(href, url).toBe(`https://korczis.github.io/algoglyph/#/p/${id}`);
      expect(text, url).not.toBe('');
    }
    // A part that uses no algorithm has no such link.
    await expect(page.locator('[data-node="majordomus"] [data-algorithm]')).toHaveCount(0);
  }
});

test('every algorithm in use has its lesson, with exercises that open in AlgoGlyph (I0510)', async ({ page }) => {
  test.setTimeout(90_000);
  const texts = {};
  for (const [lang, path] of [['cs', 'architektura'], ['en', 'en/architecture']]) {
    const url = `${BASE}${path}/majordomus-prismatic-algoglyph/`;
    await page.goto(url);
    const used = new Set(await page.locator('[data-algorithm]').evaluateAll((as) => as.map((a) => a.dataset.algorithm)));
    const lessons = page.locator('[data-lesson]');
    expect(new Set(await lessons.evaluateAll((ls) => ls.map((l) => l.dataset.lesson))), url).toEqual(used);
    const json = await page.locator('[data-lessons-json]').getAttribute('href');
    const data = await page.evaluate(async (u) => (await fetch(u)).json(), json);
    expect(data.schema).toBe('grand-finale.algorithms/v1');
    for (const a of data.algorithms) {
      const lesson = page.locator(`[data-lesson="${a.id}"]`);
      await expect(lesson.getByRole('heading'), url).toHaveText(a[lang].title);
      for (const goal of a[lang].goals) await expect(lesson, url).toContainText(goal);
      // The parts that use it are one step away, on this page.
      const here = await lesson.locator('a[href^="#part-"]').evaluateAll((as) => as.map((x) => x.getAttribute('href')));
      expect(here.length, `${url} ${a.id}`).toBeGreaterThan(0);
      for (const href of here) await expect(page.locator(`${href} [data-algorithm="${a.id}"]`), href).toHaveCount(1);
    }
    // Opened by its reader, an exercise says what to do and leads to the editor with it set up.
    const first = data.algorithms[0];
    const lesson = page.locator(`[data-lesson="${first.id}"]`);
    const x = first.exercises[0];
    const open = page.locator(`[data-exercise="${first.id}/${x.id}"]`);
    await expect(open).toBeHidden();
    await lesson.locator('summary').click();
    await expect(open).toBeVisible();
    await expect(open).toHaveAttribute('href', `https://korczis.github.io/algoglyph/#/ide/${first.id}?ex=${x.id}`);
    await expect(lesson).toContainText(x[lang]);
    texts[lang] = await lesson.innerText();
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), url).toBeLessThanOrEqual(0);
  }
  expect(texts.cs).not.toBe(texts.en);
  // A page whose parts use no algorithm has no lessons.
  await page.goto(`${BASE}architektura/model-hrozeb/`);
  await expect(page.locator('[data-lessons]')).toHaveCount(0);
});

test('each algorithm in use runs in the page, is held to its reference case and is timed (I0510)', async ({ page }) => {
  test.setTimeout(90_000);
  const asked = [];
  page.on('request', (r) => asked.push(r.url()));
  for (const [path, same] of [['architektura', 'Výsledek odpovídá referenčnímu příkladu.'], ['en/architecture', 'The answer matches the reference case.']]) {
    asked.length = 0;
    await page.goto(`${BASE}${path}/majordomus-prismatic-algoglyph/`);
    const lessons = page.locator('[data-lesson-run]');
    const n = await lessons.count();
    expect(n).toBeGreaterThan(2);
    expect(asked.filter((u) => /algoglyph_lab|algorithms\.json/.test(u)), 'nothing is fetched before a reader asks').toEqual([]);
    for (let i = 0; i < n; i++) {
      const box = lessons.nth(i);
      await expect(box.getByText(same)).toBeHidden();
      await box.getByRole('button').click();
      await expect(box).toHaveAttribute('data-state', 'same');
      await expect(box.getByText(same)).toBeVisible();
      await expect(box.locator('[data-ms]')).toHaveText(/^\d+([.,]\d+)?$/);
      expect(Number(await box.locator('[data-runs]').textContent())).toBeGreaterThanOrEqual(5);
      expect(Object.keys(JSON.parse(await box.locator('[data-answer]').textContent())).length).toBeGreaterThan(0);
    }
    expect(asked.filter((u) => /algoglyph_lab/.test(u)), 'the module is fetched once').toHaveLength(1);
    expect(asked.filter((u) => !u.startsWith(BASE) && !u.startsWith('blob:')), 'only our own host is asked').toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  }
});

test('a lesson says when its answer differs and when it could not compute, and can be asked again (I0510)', async ({ page }) => {
  await page.goto(`${BASE}en/architecture/majordomus-prismatic-algoglyph/`);
  const box = page.locator('[data-lesson-run]').first();
  await page.route('**/algorithms.json', (r) => r.fulfill({ status: 503, body: '' }), { times: 1 });
  await box.getByRole('button').click();
  await expect(box).toHaveAttribute('data-state', 'failed');
  await expect(box.getByText('The computation failed: algorithms.json: HTTP 503')).toBeVisible();
  const data = await page.evaluate(async (u) => (await fetch(u)).json(), await page.locator('[data-lessons-json]').getAttribute('href'));
  data.algorithms[0].example.expect[Object.keys(data.algorithms[0].example.expect)[0]] = 'wrong';
  await page.route('**/algorithms.json', (r) => r.fulfill({ json: data }), { times: 1 });
  await box.getByRole('button').click();
  await expect(box).toHaveAttribute('data-state', 'differs');
  await expect(box.getByText('The answer differs from the reference case.')).toBeVisible();
  await expect(box.getByText('The answer matches the reference case.')).toBeHidden();
});
