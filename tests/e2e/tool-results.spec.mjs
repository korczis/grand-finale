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
  // A second run clears the first answer, so an empty one is still on its way.
  let answer = null;
  await expect.poll(async () => { answer = JSON.parse(await card(page, name).locator('[data-raw]').textContent() || 'null'); return answer; }).not.toBeNull();
  await expect(card(page, name).locator('[data-result]')).toBeVisible();
  return answer;
};
const fill = async (page, name, values) => {
  for (const [k, v] of Object.entries(values)) {
    const field = card(page, name).locator(`[name=${k}]`);
    if (await field.evaluate((e) => e.tagName === 'SELECT')) await field.selectOption(v);
    else await field.fill(typeof v === 'string' ? v : JSON.stringify(v));
  }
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
    const words = { names: {}, values: {}, entries_in: 'entries:', fields: {}, words: {}, families: [], sentences: [], untold: [] };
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

// What the engine writes into an answer is English and its own ids; the page says it in its words
// (registry/answers.toml, xtask/src/answers.rs). The answer itself keeps the engine's text.
const walk = (v, visit, key = '') => {
  if (Array.isArray(v)) v.forEach((x) => walk(x, visit, key));
  else if (v && typeof v === 'object') Object.entries(v).forEach(([k, x]) => walk(x, visit, k));
  else if (typeof v === 'string') visit(key, v);
};
// The texts of a view outside what stands there as code, each whole.
const plain = (view) => view.evaluate((el) => {
  const nodes = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const out = [];
  while (nodes.nextNode()) if (!nodes.currentNode.parentElement.closest('code, pre')) out.push(nodes.currentNode.data.trim());
  return out.filter(Boolean);
});
// Inputs whose answers hold what no example does: refusals, several effects, an outage.
const session = () => json('sim/session-motorcycle-ride.json').session;
const MORE = [
  ['validate_plan', () => ({ plan: '{}' })],
  ['validate_plan', () => ({ plan: { ...json('sim/plan.json'), nodes: [] } })],
  ['check_session', () => ({ session: { ...session(), geofences: [] } })],
  ...['silent-release', 'channel-outage', 'no-agreement', 'maintainer-handover'].flatMap((scenario) => [
    ['simulate_scenario', () => ({ scenario })], ['explain_run', () => ({ scenario })]]),
];

test('on the Czech page no id and no sentence of the engine stands without its words', async ({ page }) => {
  test.slow();
  const { fields, sentences } = json('gen/answers.cs.json');
  const english = sentences.map(([engine]) => new RegExp(`^${engine.split(/\{\w+\}/).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('.+')}$`));
  await page.goto(BASE + PAGES.cs);
  const left = [];
  let judged = 0;
  const judge = async (name) => {
    const answer = await run(page, name);
    const said = new Set(await plain(card(page, name).locator('[data-view]')));
    walk(answer, (key, v) => {
      // A plan's own steps keep the names their author gave them.
      if (!Object.hasOwn(fields, key) || Object.hasOwn(answer, 'soonest')) return;
      judged += 1;
      // A sentence the site wrote in Czech itself (a connector's summary) is no sentence of the engine.
      if (said.has(v) && (fields[key] !== 'sentence' || english.some((e) => e.test(v)))) left.push(`${name}: ${key} = ${v}`);
    });
  };
  // The description of the API is a document in English, as every program reads it.
  for (const t of toolsOf('cs').filter((x) => x.name !== 'describe_api')) await judge(t.name);
  for (const [name, values] of MORE) {
    await fill(page, name, values());
    await judge(name);
  }
  expect(judged).toBeGreaterThan(200);
  expect([...new Set(left)]).toEqual([]);
  expect(page.consoleErrors).toEqual([]);
});

for (const [lang, path, words] of [
  ['cs', PAGES.cs, { status: 'Čeká se, až začne cyklus 0.', radius: 'Poloměr (m)', zone: 'kruh', degrees: '0,1°' }],
  ['en', PAGES.en, { status: 'Waiting for cycle 0 to open.', radius: 'Radius (m)', zone: 'circle', degrees: '0.1°' }],
]) {
  test(`api ${lang}: a reason, a rule, a zone and a position are said in words with their units`, async ({ page }) => {
    await page.goto(BASE + path);
    const view = (name) => card(page, name).locator('[data-view]');
    const status = await run(page, 'evaluate_plan');
    expect(status.status.reason, 'the answer keeps the engine\'s sentence').toBe('next cycle 0 opens');
    await expect(view('evaluate_plan')).toContainText(words.status);
    // A rule's words stand once: beside its id, or in the step's own title.
    await run(page, 'simulate_session');
    const rule = view('simulate_session').locator('code', { hasText: /^session\.start$/ }).first();
    await expect(rule).toBeVisible();
    expect((await rule.locator('..').textContent()).length).toBeGreaterThan('session.start'.length + 5);
    const { steps } = await run(page, 'explain_run');
    await expect(view('explain_run').locator('[data-answer=engine_rule] dd').first()).toHaveText(steps[0].engine_rule);
    await run(page, 'zones_from_geojson');
    await expect(view('zones_from_geojson')).toContainText(words.radius);
    await expect(view('zones_from_geojson')).toContainText(words.zone);
    await expect(view('zones_from_geojson').getByText(words.degrees, { exact: true }).first()).toBeVisible();
    const raw = await plain(view('zones_from_geojson'));
    expect(raw.filter((x) => /^[a-z]+_[a-z0-9_]+:?$/.test(x)), 'fields under the program\'s name').toEqual([]);
  });
}

test('words that do not arrive are said, and the next run asks for them again', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const words = '**/gen/answers.en.json';
  await page.route(words, (route) => route.fulfill({ status: 503, body: '' }));
  await card(page, 'list_building_blocks').locator('[data-run]').click();
  await expect(card(page, 'list_building_blocks').locator('[data-error]')).toContainText('answers.en.json: 503');
  await page.unroute(words);
  await run(page, 'list_building_blocks');
  await expect(card(page, 'list_building_blocks').locator('[data-error]')).toBeHidden();
});
