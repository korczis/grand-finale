// The API page and its tools (I0065, I0080, rule project.public-data-has-an-api): the console
// drives every tool by hand, a browser with WebMCP is offered the same tools on every page, one
// without loads nothing for them, and the digest a reader sees is the engine's own.
import { BASE, expect, linkTo, readAhead, resolveHref, siteText, test } from './fixtures.mjs';

const PAGES = { cs: 'api/', en: 'en/api/' };
const json = (rel) => JSON.parse(siteText(rel));
const tools = json('api/v1/en/tools.json').tools;
const scenario = tools.find((t) => t.name === 'simulate_scenario').example.scenario;
const published = json(`sim/${scenario}.json`).expect.trace_digest;

// WebMCP as the draft of 2026-12-16 defines it: window.toolManager, whose registerTool resolves,
// and refuses a name it already holds.
const fakeWebMcp = (refuse = false) => {
  const held = new Map();
  window.webmcp = { held, waited: 0 };
  Object.defineProperty(window, 'toolManager', { value: {
    waitForToolsUntil(p) { window.webmcp.waited += 1; p.catch(() => {}); },
    async registerTool(tool) {
      if (refuse) throw new DOMException('tools are not allowed here', 'NotAllowedError');
      const { description, inputSchema, outputSchema } = tool.naturalLanguageProperties;
      if (held.has(tool.name) || !description || !inputSchema || !outputSchema) throw new DOMException(tool.name, 'InvalidStateError');
      held.set(tool.name, tool);
    },
  } });
};
const card = (page, name) => page.locator(`[data-tool="${name}"]`);
const run = async (page, name) => {
  await card(page, name).locator('[data-run]').click();
  await expect(card(page, name).locator('[data-result]')).toBeVisible();
  // The box of the last answer is hidden a frame after its answer is dropped: wait for the new one.
  await expect(card(page, name).locator('[data-raw]')).not.toHaveText('null');
  return JSON.parse(await card(page, name).locator('[data-raw]').textContent());
};

for (const [lang, path] of Object.entries(PAGES)) {
  test(`api ${lang}: every kind has its count and its list, and the files exist`, async ({ page }) => {
    await page.goto(BASE + path);
    const index = json(`api/v1/${lang}/index.json`);
    for (const k of index.kinds) {
      const box = page.locator(`[data-kind="${k.kind}"]`);
      await expect(box.locator('[data-count]')).toHaveText(String(k.count));
      await expect(box.locator(`a >> ${linkTo(k.api)}`)).toHaveCount(1);
    }
    await expect(page.locator('[data-kind]')).toHaveCount(index.kinds.length);
    for (const file of ['openapi', 'index', 'tools']) {
      const href = await page.locator(`[data-file="${file}"]`).evaluate((a) => a.href);
      expect(() => json(href.slice(BASE.length)), href).not.toThrow();
    }
    expect(JSON.parse(await page.locator('[data-config]').textContent()).mcpServers['grand-finale'].args).toContain(lang);
    await expect(page.locator(`main a >> ${linkTo(`${BASE}${lang === 'cs' ? 'pravidla' : 'en/rules'}/`, '^=')}`).first()).toBeVisible();
    // Reached from the navigation of every page: the sidebar and the footer.
    for (const part of ['#sidebar [data-sidebar-section]', 'footer']) await expect(page.locator(`${part} a >> ${linkTo(BASE + path)}`)).toHaveCount(1);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`api ${lang}: without WebMCP the page says so and the tools run by hand`, async ({ page }) => {
    const asked = [];
    page.on('request', (r) => asked.push(r.url()));
    await page.goto(BASE + path);
    await expect(page.locator('[data-webmcp]')).toHaveAttribute('data-webmcp', 'webmcp_off');
    await page.waitForLoadState('load');
    expect(asked.filter((u) => /gf-webmcp|gf-tools|gf_wasm|api\/v1/.test(u)), 'nothing is fetched before a tool runs').toEqual([]);
    const listed = await run(page, 'list_entities');
    expect(listed.items).toEqual(json(`api/v1/${lang}/${listed.kind}/index.json`).items);
    await expect(card(page, 'list_entities').locator('[data-result] li a')).toHaveCount(listed.count);
    const doc = await run(page, 'get_entity');
    expect(doc).toEqual(json(`api/v1/${lang}/${doc.kind}/${doc.id}.json`));
    expect((await run(page, 'search_site')).count).toBeGreaterThan(0);
    const told = await run(page, 'explain_run');
    await expect(card(page, 'explain_run').locator('ul[data-answer=steps] > li')).toHaveCount(told.steps.length);
    expect(told.trace_digest).toBe(published);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the console plays a scenario to the published digest, and a cut run says it is cut', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'simulate_scenario');
  expect((await run(page, 'simulate_scenario')).trace_digest).toBe(published);
  await expect(box.locator('[data-digest]')).toHaveAttribute('data-digest', 'same');
  await expect(box.locator('[data-answer=state] dd')).toHaveText('Waiting for the next cycle or evidence');
  await expect(box.locator('[data-answer=trace_digest] dd')).toHaveText(published);
  await box.locator('[name=until]').fill('1d12h');
  await run(page, 'simulate_scenario');
  await expect(box.locator('[data-digest]')).toHaveAttribute('data-digest', 'partial');
  await expect(page).toHaveURL(new RegExp(`\\?tool=simulate_scenario&scenario=${scenario}&until=1d12h#tool-simulate_scenario$`));
  // The address runs the same call again.
  await page.reload();
  await expect(box.locator('[data-digest]')).toHaveAttribute('data-digest', 'partial');
  await box.locator('[name=until]').fill('soon');
  await box.locator('[data-run]').click();
  await expect(box.locator('[data-error]')).toContainText('until must match');
  await expect(box.locator('[data-result]')).toBeHidden();
});

test('a run that differs from the published one is shown as different and is not explained', async ({ page }) => {
  await page.route(`**/sim/${scenario}.json`, (route) => route.fulfill({
    json: { ...json(`sim/${scenario}.json`), expect: { trace_digest: 'sha256:other' } },
  }));
  await page.goto(BASE + PAGES.en);
  await run(page, 'simulate_scenario');
  await expect(card(page, 'simulate_scenario').locator('[data-digest]')).toHaveAttribute('data-digest', 'differs');
  await card(page, 'explain_run').locator('[data-run]').click();
  await expect(card(page, 'explain_run').locator('[data-error]')).toContainText('its explanation does not apply');
});

test('a document a tool can do without may stay empty in its form', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'statement_text');
  await expect(box.locator('textarea[name=plan]')).toHaveAttribute('required', '');
  const evidence = box.locator('textarea[name=evidence]');
  await expect(evidence).toHaveValue('');
  await expect(evidence).not.toHaveAttribute('required', '');
  await expect(box.locator('[data-sample]')).toHaveCount(0);
  await expect(card(page, 'evaluate_plan').locator('[data-sample]')).toHaveCount(0);
  await expect(card(page, 'draw_plan').locator('[data-sample]')).toHaveCount(1);
  expect(await run(page, 'statement_text')).toMatchObject({ digest: expect.stringMatching(/^sha256:[0-9a-f]{64}$/), text: expect.any(String) });
  // An answer that is no list does not say that nothing matches.
  await expect(box.locator('[data-none]')).toHaveCount(0);
});

test('a plan is checked in the browser and never enters the address', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'validate_plan');
  await box.locator('textarea').fill('{}');
  expect((await run(page, 'validate_plan')).ok).toBe(false);
  await expect(box.locator('ul[data-answer=errors] > li').first()).toBeVisible();
  await box.locator('[data-sample]').click();
  await expect(box.locator('textarea')).toHaveValue(/"id": "journalist"/);
  const checked = await run(page, 'validate_plan');
  expect(checked).toMatchObject({ ok: true, authorization: 'valid' });
  // The least time to each effect comes with a question another server can answer (I0227).
  expect(checked.soonest.length).toBeGreaterThan(0);
  for (const s of checked.soonest) expect(s.second_opinion).toMatchObject({ tool: 'algoglyph_graph_dijkstra', arguments: { params: { target: s.action } } });
  // So does the claim that no route goes around silence and the friends (I0499).
  expect(checked.routes.effects.map((e) => e.action).sort()).toEqual(checked.soonest.map((s) => s.action).sort());
  expect(checked.routes.second_opinion.tool).toBe('algoglyph_dag-path-labels');
  await expect(page).toHaveURL(/\?tool=validate_plan#tool-validate_plan$/);
  await box.locator('textarea').fill('{"mine": true}');
  await run(page, 'validate_plan');
  await page.reload();
  await expect(box.locator('textarea'), 'the example again, not the document that was checked').toHaveValue(/"id": "journalist"/);
  await expect(box.locator('[data-result]')).toBeHidden();
});

// I0511: the connectors answer in the console, in both languages.
for (const [lang, path] of Object.entries(PAGES)) {
  test(`api ${lang}: a connector is described, and its settings are checked and never enter the address`, async ({ page }) => {
    await page.goto(BASE + path);
    // Every connector it counted is shown and leads to its page; the filter is a choice, not typed.
    const list = card(page, 'list_connectors');
    const { count, connectors } = await run(page, 'list_connectors');
    expect(count).toBeGreaterThan(0);
    await expect(list.locator('[data-result] ul a')).toHaveCount(count);
    await expect(list.locator('[data-result] ul a').first()).toHaveAttribute('href', connectors[0].url);
    await expect(list.locator('[data-none][data-answer=connectors]')).toHaveCount(0);
    await list.locator('select[name="state"]').selectOption('declined');
    await list.locator('select[name="direction"]').selectOption('outbound');
    expect((await run(page, 'list_connectors')).count).toBe(0);
    await expect(list.locator('[data-none][data-answer=connectors]')).toBeVisible();
    expect(await run(page, 'describe_connector')).toMatchObject({ id: 'email-check-in', state: 'built', example: { binding: { connector: 'email-check-in' } } });
    await expect(card(page, 'describe_connector').locator('[data-result] [data-view] > div > p a')).toHaveAttribute('href', json(`api/v1/${lang}/connectors/email-check-in.json`).url);
    const box = card(page, 'check_connector_binding');
    for (const name of ['plan', 'binding']) await box.locator(`textarea[name="${name}"]`).fill('{}');
    expect((await run(page, 'check_connector_binding')).ok).toBe(false);
    await expect(box.locator('ul[data-answer=problems] > li').first()).toBeVisible();
    await expect(box.locator('[data-verdict]')).toContainText('✕');
    await box.locator('[data-sample]').click();
    await expect(box.locator('textarea[name="binding"]')).toHaveValue(/"grand-finale\.binding\/v1"/);
    expect(await run(page, 'check_connector_binding')).toEqual({ ok: true, connector: 'email-check-in' });
    await expect(box.locator('[data-verdict]')).toContainText('✓');
    await expect(page).toHaveURL(/\?tool=check_connector_binding#tool-check_connector_binding$/);
  });
}

// The second opinion (I0501): AlgoGlyph's server runs in the page, only when asked, from our own host.
for (const [lang, path] of Object.entries(PAGES)) {
  test(`api ${lang}: AlgoGlyph checks a plan in the browser, when asked`, async ({ page }) => {
    const asked = [];
    page.on('request', (r) => asked.push(r.url()));
    await page.goto(BASE + path);
    const box = card(page, 'validate_plan');
    const opinion = box.locator('[data-opinion]');
    await box.locator('textarea').fill('{}');
    await run(page, 'validate_plan');
    await expect(opinion, 'a refused empty plan has nothing to ask').toBeHidden();
    await box.locator('[data-sample]').click();
    await expect(box.locator('textarea')).toHaveValue(/"id": "journalist"/);
    const checked = await run(page, 'validate_plan');
    expect(asked.filter((u) => /algoglyph/.test(u)), 'nothing of AlgoGlyph before the reader asks').toEqual([]);
    await opinion.locator('[data-ask]').click();
    await expect(opinion).toHaveAttribute('data-verdict', 'agrees');
    await expect(opinion.getByText(lang === 'cs' ? 'AlgoGlyph došel ke stejnému výsledku.' : 'AlgoGlyph reached the same result.')).toBeVisible();
    await expect(opinion.locator('[data-claim=routes][data-agrees=true]')).toHaveCount(checked.routes.effects.length);
    await expect(opinion.locator('[data-claim=soonest][data-agrees=true]')).toHaveCount(checked.soonest.length);
    await expect(opinion.locator('[data-claim=soonest]').first()).toContainText(checked.soonest[0].at_least);
    expect(asked.filter((u) => !u.startsWith(BASE) && !u.startsWith('blob:')), 'the plan leaves for nowhere').toEqual([]);
    // A plan with a route around the silence is refused by both.
    const plan = json('sim/plan.json');
    const shortcut = { from: plan.edges[0].from, to: checked.soonest[0].action, on: plan.edges[0].on };
    await box.locator('textarea').fill(JSON.stringify({ ...plan, edges: [...plan.edges, shortcut] }));
    const refused = await run(page, 'validate_plan');
    expect(refused.errors.map((e) => e.code)).toContain('unsafe_path');
    await expect(opinion.locator('[data-claim]'), 'a new result forgets the old opinion').toHaveCount(0);
    await opinion.locator('[data-ask]').click();
    await expect(opinion.locator('[data-claim=routes]').first()).toHaveAttribute('data-agrees', 'true');
    await expect(opinion.locator('[data-claim=routes]').first()).toContainText(/(^|\s)(vede k němu nedovolená|a forbidden route leads)/, { useInnerText: true });
    await expect(opinion).toHaveAttribute('data-verdict', 'partial');
    await expect(opinion.getByText(lang === 'cs' ? 'Zbytek se neporovnával.' : 'The rest was not compared.')).toBeVisible();
    await expect(opinion.locator('[data-claim=soonest]').first()).toHaveAttribute('data-agrees', 'null');
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(wide, 'no sideways scroll').toBeLessThanOrEqual(0);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a second opinion that cannot load says so, is asked again, and a late one is dropped', async ({ page }) => {
  let hold = null;
  let down = true;
  await page.route('**/wasm/algoglyph_lab.wasm', async (route) => {
    if (down) return route.fulfill({ status: 503, body: '' });
    await hold;
    return route.fallback();
  });
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'validate_plan');
  const opinion = box.locator('[data-opinion]');
  await box.locator('[data-sample]').click();
  await expect(box.locator('textarea')).toHaveValue(/"id": "journalist"/);
  await run(page, 'validate_plan');
  await opinion.locator('[data-ask]').click();
  await expect(opinion.locator('[data-opinion-error]')).toContainText('algoglyph_lab.wasm: HTTP 503');
  down = false;
  let release;
  hold = new Promise((r) => { release = r; });
  await opinion.locator('[data-ask]').click();
  await expect(opinion.locator('[data-ask]')).toBeDisabled();
  await run(page, 'validate_plan');
  release();
  await expect(opinion.locator('[data-ask]')).toBeEnabled();
  await expect(opinion.locator('[data-claim]')).toHaveCount(0);
  await opinion.locator('[data-ask]').click();
  await expect(opinion).toHaveAttribute('data-verdict', 'agrees');
});

test('a second opinion that differs is shown as a difference', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'validate_plan');
  await box.locator('[data-sample]').click();
  await expect(box.locator('textarea')).toHaveValue(/"id": "journalist"/);
  await run(page, 'validate_plan');
  // The engine's claim changed under the comparison: AlgoGlyph still finds the real time.
  await box.evaluate((el) => { window.Alpine.$data(el).result.soonest[0].at_least = '1h30m'; });
  const opinion = box.locator('[data-opinion]');
  await opinion.locator('[data-ask]').click();
  await expect(opinion).toHaveAttribute('data-verdict', 'disagrees');
  await expect(opinion.getByText("The engine's result stands, but")).toBeVisible();
  await expect(opinion.locator('[data-claim=soonest][data-agrees=false]')).toContainText('by the engine 5400 s', { useInnerText: true });
});

test('the description of the API is said, never taken for an empty search', async ({ page }) => {
  for (const lang of ['cs', 'en']) {
    await page.goto(BASE + PAGES[lang]);
    const api = await run(page, 'describe_api');
    const said = card(page, 'describe_api').locator('[data-view]');
    await expect(said.locator('[data-answer=version]')).toContainText(api.info.version);
    await expect(said.locator('[data-answer=paths]')).toContainText(`: ${Object.keys(api.paths).length}`);
    await expect(card(page, 'describe_api').locator('[data-none]')).toHaveCount(0);
  }
});

test('a search narrows by kind and number, and nothing found is said', async ({ page }) => {
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'search_site');
  await box.locator('[name=query]').fill('plan');
  await box.locator('[name=kind]').selectOption('connectors');
  await box.locator('[name=limit]').fill('3');
  const found = await run(page, 'search_site');
  expect(found.items.map((i) => i.kind)).toEqual(['connectors', 'connectors', 'connectors']);
  expect(JSON.parse(await box.locator('[data-call]').textContent()).arguments.limit).toBe(3);
  await box.locator('[name=query]').fill('zzzz qqqq');
  await run(page, 'search_site');
  await expect(box.locator('[data-none]')).toBeVisible();
  const entity = card(page, 'get_entity');
  await entity.locator('[name=id]').fill('no-such-entry');
  await entity.locator('[data-run]').click();
  await expect(entity.locator('[data-error]')).toContainText("there is no 'no-such-entry'");
});

test('a file that fails to load is reported, and asked for again at the next run', async ({ page }) => {
  let down = true;
  await page.route('**/wasm/gf_wasm.wasm', (route) => (down ? route.fulfill({ status: 503, body: '' }) : route.fallback()));
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'simulate_scenario');
  await box.locator('[data-run]').click();
  await expect(box.locator('[data-error]')).toContainText('503');
  down = false;
  expect((await run(page, 'simulate_scenario')).trace_digest).toBe(published);
});

test('a browser with WebMCP gets every tool, and the agent gets what a reader gets', async ({ page }) => {
  await page.addInitScript(fakeWebMcp);
  await page.goto(BASE + PAGES.en);
  await expect(page.locator('[data-webmcp]')).toHaveAttribute('data-webmcp', 'webmcp_on');
  await expect(page.locator('[data-webmcp-detail]')).toContainText(String(tools.length));
  const offered = await page.evaluate(() => [...window.webmcp.held.values()].map((t) => ({ name: t.name, ...t.naturalLanguageProperties })));
  expect(offered.map((t) => t.name)).toEqual(tools.map((t) => t.name));
  for (const [i, t] of offered.entries()) {
    expect([t.title, t.description, t.inputSchema, t.outputSchema]).toEqual([tools[i].title, tools[i].description, tools[i].inputSchema, tools[i].outputSchema]);
    expect([t.annotations.readOnlyHint, t.annotations.consequentialHint]).toEqual([true, false]);
  }
  const use = (name, args, aborted = false) => page.evaluate(async ([n, a, stop]) => {
    const signal = stop ? AbortSignal.abort() : new AbortController().signal;
    try { return await window.webmcp.held.get(n).execute(a, { signal }); } catch (e) { return `${e.name}: ${e.message}`; }
  }, [name, args, aborted]);
  for (const t of tools) expect(await use(t.name, t.example), t.name).toBeInstanceOf(Object);
  expect((await use('simulate_scenario', { scenario })).trace_digest).toBe(published);
  expect(await use('simulate_scenario', { scenario: 'release' })).toContain('scenario must be one of');
  expect(await use('list_entities', { kind: 'rules' }, true)).toContain('AbortError');
  // What no engine can read is the caller's fault by its code, made in the page as no message
  // between the test and the page would carry it.
  const unread = await page.evaluate(async () => {
    let deep = {};
    for (let i = 0; i < 200; i++) deep = { a: deep };
    const code = (name, args) => window.webmcp.held.get(name).execute(args, {}).then(() => 'answered', (e) => e.code);
    return [await code('search_site', { query: 'ab\ud800' }), await code('validate_plan', { plan: deep })];
  });
  expect(unread).toEqual(['input_invalid', 'input_invalid']);
  expect(await page.evaluate(() => window.webmcp.waited)).toBe(1);
});

test('WebMCP is offered on every page, in the language of the page', async ({ page }) => {
  await page.addInitScript(fakeWebMcp);
  await page.goto(`${BASE}pravidla/`);
  await page.waitForFunction((n) => window.webmcp.held.size === n, tools.length);
  expect(await page.evaluate(() => [...window.webmcp.held.values()][0].naturalLanguageProperties.title)).toBe(json('api/v1/cs/tools.json').tools[0].title);
});

test('a browser that refuses the tools is told, and the console still works', async ({ page }) => {
  await page.addInitScript(fakeWebMcp, true);
  await page.goto(BASE + PAGES.en);
  await expect(page.locator('[data-webmcp]')).toHaveAttribute('data-webmcp', 'webmcp_failed');
  await expect(page.locator('[data-webmcp-detail]')).toContainText('tools are not allowed here');
  expect((await run(page, 'list_entities')).count).toBeGreaterThan(0);
});

test('an entry leads to its document', async ({ page }) => {
  const doc = json('api/v1/en/rules/hold-and-stand-down.json');
  await page.goto(doc.url.replace(/^https?:\/\/[^/]+/, new URL(BASE).origin));
  await expect(page.locator('link[rel=alternate][type="application/json"]')).toHaveAttribute('href', doc.api);
  await expect(page.locator('[data-page-as-data]')).toLinkTo(doc.api);
  await page.locator('[data-page-schema]').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-page-schema]')).toBeVisible();
});

// I0079: the data of a connector and the schema it keeps are one link away from its page.
for (const lang of ['cs', 'en']) test(`every connector page links its document and its schema, and both exist: ${lang}`, async () => {
  const missing = [];
  const all = json(`api/v1/${lang}/connectors/index.json`).items;
  expect(all.length).toBeGreaterThan(50);
  const page = (c) => `${c.url.slice(BASE.length)}index.html`;
  await readAhead(all.map(page));
  const linked = all.map((c) => {
    const html = siteText(page(c));
    const at = (raw) => raw && resolveHref(raw, c.url);
    return { c, doc: at(html.match(/href="([^"]+)" data-page-as-data/)?.[1]), schema: at(html.match(/href="([^"]+)" data-page-schema/)?.[1]) };
  });
  // The live site is asked for the documents side by side; each is judged below.
  await readAhead(linked.flatMap((l) => [l.doc, l.schema]).filter((href) => href?.startsWith(BASE)).map((href) => href.slice(BASE.length)));
  for (const { c, doc, schema } of linked) {
    if (doc !== c.api || json(doc.slice(BASE.length)).id !== c.id) missing.push(`${c.url}: document ${doc}`);
    if (!schema || json(schema.slice(BASE.length)).type !== 'object') missing.push(`${c.url}: schema ${schema}`);
  }
  expect(missing).toEqual([]);
});

for (const colorScheme of ['light', 'dark']) {
  test(`on a phone in ${colorScheme} nothing overflows and every control is a fair target`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.emulateMedia({ colorScheme });
    await page.goto(BASE + PAGES.cs);
    for (const t of ['simulate_scenario', 'explain_run', 'list_entities', 'validate_plan']) await run(page, t);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    const small = await page.locator('main :is(button, input, select, textarea, summary, li a)').evaluateAll((els) => els
      .filter((e) => e.getClientRects().length && e.getBoundingClientRect().height < 44).map((e) => e.outerHTML.slice(0, 120)));
    expect(small).toEqual([]);
  });
}

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the tools are described and the files are linked', async ({ page }) => {
    await page.goto(BASE + PAGES.en);
    for (const t of tools) await expect(card(page, t.name)).toContainText(t.description);
    await expect(page.locator('[data-file=openapi]')).toBeVisible();
    await expect(page.locator('[data-file=text]')).toLinkTo(`${BASE}llms-full.txt`);
  });
});

// I0471, written by session 90751: a broken result is a defect on the browser surfaces.
test('a result outside its output schema is a defect, in the console and to the agent', async ({ page }) => {
  const index = json('api/v1/en/rules/index.json');
  await page.route('**/api/v1/en/rules/index.json', (route) => route.fulfill({ json: { ...index, count: String(index.count) } }));
  await page.addInitScript(fakeWebMcp);
  await page.goto(BASE + PAGES.en);
  const box = card(page, 'list_entities');
  await box.locator('[name=kind]').selectOption('rules');
  await box.locator('[data-run]').click();
  const said = /list_entities returned a result outside its output schema: \/count must be integer/;
  await expect(box.locator('[data-error]')).toContainText(said);
  await expect(box.locator('[data-result]')).toBeHidden();
  const agent = await page.evaluate(async () => {
    try {
      return await window.webmcp.held.get('list_entities').execute({ kind: 'rules' }, { signal: new AbortController().signal });
    } catch (e) {
      return `${e.name}: ${e.message}`;
    }
  });
  expect(agent).toMatch(said);
});
