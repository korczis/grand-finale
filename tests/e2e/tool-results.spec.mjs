// Every tool of the API page gives a result a person can read (I0540, rule
// project.public-data-has-an-api, js/gf-answer.js). The tools, their examples and their schemas come
// from the published tools.json, so a new tool is judged here without a word.
import { BASE, expect, siteText, test } from './fixtures.mjs';

const PAGES = { cs: 'api/', en: 'en/api/' };
const json = (rel) => JSON.parse(siteText(rel));
const toolsOf = (lang) => json(`api/v1/${lang}/tools.json`).tools.filter((t) => t.exposure.includes('console'));
const card = (page, name) => page.locator(`[data-tool="${name}"]`);
const run = async (page, name) => {
  await card(page, name).locator('[data-run]').click();
  await expect(card(page, name).locator('[data-result]')).toBeVisible();
  return JSON.parse(await card(page, name).locator('[data-raw]').textContent());
};
const fill = async (page, name, values) => {
  for (const [k, v] of Object.entries(values)) await card(page, name).locator(`[name=${k}]`).fill(typeof v === 'string' ? v : JSON.stringify(v));
};
// What a reader sees under "Result" besides its heading and a closed details.
const seen = (result) => result.evaluate((el) => {
  const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const out = [];
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const p = n.parentElement;
    const closed = p.closest('details:not([open])');
    if (p.closest('h4') || p.closest('summary') || closed || !n.data.trim()) continue;
    if (p.checkVisibility({ visibilityProperty: true })) out.push(n.data.trim());
  }
  return out.join(' ');
});
const sideways = (page) => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

for (const [lang, path] of Object.entries(PAGES)) {
  for (const width of [390, 1280]) {
    test(`api ${lang}: every tool shows a readable result at ${width} px`, async ({ page }) => {
      test.slow();
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + path);
      const tools = toolsOf(lang);
      expect(tools.length).toBeGreaterThan(0);
      const silent = [];
      const refused = [];
      const unnamed = [];
      for (const t of tools) {
        const answer = await run(page, t.name);
        const said = await seen(card(page, t.name).locator('[data-result]'));
        if (said.length < 10) silent.push(t.name);
        // An example shows what the tool is good for, not how it refuses an empty document.
        if ((answer.ok ?? answer.valid) === false) refused.push(t.name);
        // A field no record names would show the program's name for it.
        const raw = await card(page, t.name).locator('[data-view] > * > dl > [data-answer] > dt').evaluateAll((all) => all.map((e) => e.textContent).filter((x) => x.includes('_')));
        unnamed.push(...raw);
      }
      expect.soft(silent, 'tools whose result says nothing').toEqual([]);
      expect.soft(refused, 'tools whose example is refused').toEqual([]);
      expect.soft(unnamed, 'fields without words').toEqual([]);
      expect(await sideways(page), 'no sideways scroll').toBeLessThanOrEqual(0);
      const small = await page.locator('[data-view] :is(a, button)').evaluateAll((els) => els
        .filter((e) => e.getClientRects().length && e.getBoundingClientRect().height < 44).map((e) => e.outerHTML.slice(0, 120)));
      expect(small, 'targets a finger misses').toEqual([]);
      expect(page.consoleErrors).toEqual([]);
    });
  }

  test(`api ${lang}: a plan is told in sentences, each once`, async ({ page }) => {
    await page.goto(BASE + path);
    const told = await run(page, 'describe_plan');
    const view = card(page, 'describe_plan').locator('[data-view]');
    for (const s of told.sections) {
      await expect(view.getByText(s.title, { exact: true })).toBeVisible();
      for (const l of s.lines) await expect(view.getByText(l.text, { exact: true }).first()).toBeVisible();
    }
    await expect(view.locator('[data-verdict=true]')).toContainText('✓');
  });
}

test('a plan is drawn by the one graph component, loaded only then, and read-only', async ({ page }) => {
  const asked = [];
  page.on('request', (r) => asked.push(r.url()));
  const libs = () => asked.filter((u) => /cytoscape|elk-/.test(u));
  await page.goto(BASE + PAGES.en);
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await page.waitForLoadState('networkidle');
  expect(libs(), 'no drawing library before a plan is drawn').toEqual([]);
  const box = card(page, 'draw_plan');
  const plan = await run(page, 'draw_plan');
  await box.locator('[data-graph-canvas]').scrollIntoViewIfNeeded();
  await expect(box.locator('[data-graph-fit]')).toBeVisible();
  const drawn = () => box.locator('[data-graph-canvas]').evaluate((c) => c.__gf.cy.nodes('.node').map((n) => n.id()).sort());
  expect(await drawn()).toEqual(plan.nodes.map((n) => n.id).sort());
  await expect(box.locator('[data-parts-count]')).toHaveText(String(plan.nodes.length));
  // Another plan replaces it, in the drawing, its counts and its text version.
  const other = json('sim/plan.json');
  await fill(page, 'draw_plan', { plan: other });
  const next = await run(page, 'draw_plan');
  expect(next.plan).not.toBe(plan.plan);
  await expect.poll(drawn).toEqual(next.nodes.map((n) => n.id).sort());
  await expect(box.locator('[data-parts-count]')).toHaveText(String(next.nodes.length));
  await expect(box.locator('[data-links-count]')).toHaveText(String(next.edges.length));
  // The file of the example is not the source of another plan.
  for (const gone of ['[data-parts-file]', '[data-graph-json]', '[data-shared]']) await expect(box.locator(gone)).toBeHidden();
  await box.locator('[data-look=tree], [data-tab=tree]').first().click();
  await expect(box.locator('[data-parts-live] > [data-node]')).toHaveCount(next.nodes.length);
  await box.locator('[data-parts-live] [data-locate]').first().click();
  await expect(box.locator('[data-graph-inspector]')).toBeVisible();
  await expect(box.locator('[data-graph-edit]')).toHaveCount(0);
  expect(page.consoleErrors).toEqual([]);
});

test('a statement is copied whole with its digest beside it, and a refused clipboard selects it', async ({ page, context }) => {
  await page.goto(BASE + PAGES.en);
  const { text, digest } = await run(page, 'statement_text');
  const view = card(page, 'statement_text').locator('[data-view]');
  await expect(view.locator('pre')).toHaveText(text, { useInnerText: false });
  await expect(view.locator('[data-answer=digest]')).toContainText(digest);
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await view.locator('[data-copy]').click();
  await expect(view.locator('[data-copy]')).toHaveText('Copied');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(text);
  await page.evaluate(() => { navigator.clipboard.writeText = () => Promise.reject(new Error('refused')); });
  await view.locator('[data-copy]').click();
  await expect(view.locator('[data-copy]')).toHaveText('Selected, copy it by hand');
  expect(await page.evaluate(() => getSelection().toString())).toBe(text);
});

test('a refusal says what is wrong and where, and a run marks the step that decided', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  await fill(page, 'validate_plan', { plan: '{}' });
  const { errors } = await run(page, 'validate_plan');
  const box = card(page, 'validate_plan').locator('[data-view]');
  await expect(box.locator('[data-verdict=false]')).toContainText('✕');
  await expect(box.locator('ul[data-answer=errors] > [data-item]')).toHaveCount(errors.length);
  await expect(box.locator('ul[data-answer=errors]')).toContainText(errors[0].message);
  const told = await run(page, 'explain_run');
  const steps = card(page, 'explain_run').locator('ul[data-answer=steps]');
  await expect(steps.locator('[data-item]')).toHaveCount(told.steps.length);
  await expect(steps.locator('[data-told=decided]')).toHaveCount(1);
  await expect(steps.locator('[data-told=decided]')).toContainText(told.decided.what);
  await expect(steps.locator('[data-told=decided] a')).toHaveAttribute('href', told.decided.rule.url);
});

// An answer the view cannot put in words: only its size is said, so the whole reply stands open.
test('an answer without a readable part opens the whole reply', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const said = await page.evaluate(async () => {
    const { answer } = await import(new URL('js/gf-answer.js', new URL(document.body.dataset.base || './', document.baseURI)).href);
    const words = { names: {}, values: {}, entries_in: 'entries:' };
    const deep = answer({ properties: { odd: { type: 'object' } } }, { odd: { a: [[1]], b: {} } }, words);
    return [deep.said, deep.view.textContent, answer({}, {}, words).said];
  });
  expect(said).toEqual([false, 'odd:entries: 2', false]);
  const box = card(page, 'describe_api');
  await run(page, 'describe_api');
  await expect(box.locator('[data-raw]')).toBeHidden();
  await box.evaluate((el) => { window.Alpine.$data(el).said = false; });
  await expect(box.locator('[data-raw]')).toBeVisible();
});
