// The plan editor: load the reference plan, save, reload, edit (the signature goes stale),
// re-sign with the public test key, simulate, export and import; bad input is reported.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, choosePart, expect, siteText, test, widerFont } from './fixtures.mjs';

const KEY = 'grand-finale.editor.plan/v1';

async function openEditor(page) {
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
}

test('save, reload, edit, re-sign and simulate', async ({ page }) => {
  await openEditor(page);
  await expect(page.locator('[data-editor=status]')).toContainText('valid');
  await page.locator('[data-editor=save]').click();
  expect(await page.evaluate((k) => !!localStorage.getItem(k), KEY)).toBe(true);

  await page.reload();
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');

  await page.locator('[data-field="window.duration"]').fill('8d');
  await page.locator('[data-field="window.duration"]').press('Tab');
  await expect(page.locator('[data-editor=auth]')).toContainText('invalid');
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');

  await page.locator('[data-editor=save]').click();
  await page.reload();
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('8d');
  await page.locator('[data-editor=load]').click();
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('8d');

  // Only scenarios written for the plan in the editor are offered.
  await expect(page.locator('[data-editor=scenario] option[value=family-archive-handover]')).toHaveCount(0);
  await page.locator('[data-editor=scenario]').selectOption('friend-confirms-contact');
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=state]')).not.toBeEmpty();
  expect(await page.locator('[data-editor=result] li').count()).toBeGreaterThan(3);

  await page.locator('[data-editor=reset]').click();
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('7d');
  expect(page.consoleErrors).toEqual([]);
});

test('list fields, export, import and invalid input', async ({ page }, info) => {
  await openEditor(page);
  const list = page.locator('[data-field="challenge.channels"]');
  await expect(list).toHaveValue(/,/);
  await list.fill('ch.email');
  await list.press('Tab');
  await expect(page.locator('[data-editor=status]')).toBeVisible();

  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('[data-editor=export]').click()]);
  const file = info.outputPath('plan.json');
  await download.saveAs(file);
  const plan = JSON.parse(fs.readFileSync(file, 'utf8'));
  expect(plan.nodes.find((n) => n.id === 'challenge').spec.channels).toEqual(['ch.email']);

  await page.locator('[data-editor=import]').setInputFiles({ name: 'bad.json', mimeType: 'application/json', buffer: Buffer.from('{not json') });
  await expect(page.locator('[data-editor=status]')).toContainText(/JSON/);

  const other = structuredClone(plan);
  other.id = 'another-plan';
  await page.locator('[data-editor=import]').setInputFiles({ name: 'other.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(other)) });
  // No scenario was written for an imported plan of another id: nothing to run.
  await expect(page.locator('[data-editor=scenario] option')).toHaveCount(0);
  await expect(page.locator('[data-editor=simulate]')).toBeDisabled();

  await page.locator('[data-editor=reset]').click();
  // Reset reloads the reference plan: its scenarios return once it has landed.
  await expect(page.locator('[data-editor=scenario] option').first()).toBeAttached();
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('7d');
  await page.locator('[data-field="window.duration"]').fill('P8D');
  await page.locator('[data-field="window.duration"]').press('Tab');
  await expect(page.locator('[data-editor=status]')).toContainText('bad_span');
  // The engine refuses to simulate an invalid plan; await the component's own call.
  await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).simulate());
  await expect(page.locator('[data-editor=result]')).toBeHidden();
  await expect(page.locator('[data-editor=status]')).toContainText(/span/);

  await page.evaluate(() => {
    const el = document.querySelector('[data-editor=import]');
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.evaluate((k) => localStorage.setItem(k, '{broken'), KEY);
  await page.reload();
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
});

for (const lang of ['cs', 'en']) {
  test(`the editor fits a phone, in a wider font too (${lang})`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/?template=maintainer-handover#editor`);
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    const reach = () => page.evaluate(() => document.scrollingElement.scrollWidth);
    expect(await reach()).toBeLessThanOrEqual(390);
    await widerFont(page);
    expect(await reach()).toBeLessThanOrEqual(390);
  });
}

test('the engine failing is reported in the editor', async ({ page, context }) => {
  await context.route('**/wasm/gf_wasm.wasm', (r) => r.fulfill({ status: 500, body: '' }));
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=status]')).toContainText('HTTP 500');
  // Nothing was checked, so the page neither calls the plan invalid nor draws another one.
  await expect(page.locator('[data-editor=status]')).not.toContainText('The plan is invalid.', { useInnerText: true });
  await expect(page.locator('[data-editor=stale]')).toContainText('did not load');
  await expect(page.locator('[data-editor=graph] figure')).toBeHidden();
});

// Every story opens its own plan in the editor: the template comes from the URL, wins over a
// plan saved in this browser, is what Reset returns to, and simulates to the story's own end.
for (const [lang, story] of [['cs', 'simulace/predani-digitalniho-archivu/'], ['en', 'en/simulate/friend-confirmation/']]) {
  test(`a story opens its plan in the editor as a template (${lang})`, async ({ page }) => {
    await page.goto(`${BASE}${story}`);
    const scenario = (await page.locator('[data-scenario]').textContent()).trim();
    const outcome = await page.locator('[data-outcome]').getAttribute('data-outcome');
    const plan = JSON.parse(siteText(`sim/${scenario}.json`)).plan;
    await page.evaluate(([k, p]) => localStorage.setItem(k, JSON.stringify({ ...p, id: 'saved-elsewhere' })), [KEY, plan]);
    await page.locator('[data-open-editor]').click();
    await expect(page).toHaveURL(new RegExp(`\\?template=${scenario}#editor$`));
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await expect(page.locator('[data-editor=template] a')).toLinkTo(`${BASE}${story}`);
    await expect(page.locator('[data-editor=scenario]')).toHaveValue(scenario);
    expect(await page.evaluate(() => document.querySelector('#editor')._x_dataStack[0].plan.id)).toBe(plan.id);
    await page.locator('[data-editor=simulate]').click();
    await expect(page.locator('[data-editor=state]')).toHaveText(outcome);
    // Reset returns to the template, and the plan saved before is still there to load.
    const first = plan.nodes.find((n) => typeof n.spec.duration === 'string');
    await page.locator(`[data-field="${first.id}.duration"]`).fill('9d');
    await page.locator(`[data-field="${first.id}.duration"]`).press('Tab');
    await page.locator('[data-editor=reset]').click();
    await expect(page.locator(`[data-field="${first.id}.duration"]`)).toHaveValue(first.spec.duration);
    await page.locator('[data-editor=load]').click();
    expect(await page.evaluate(() => document.querySelector('#editor')._x_dataStack[0].plan.id)).toBe('saved-elsewhere');
    expect(page.consoleErrors).toEqual([]);
  });
}

test('an unknown template opens the reference plan', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/?template=no-such-scenario#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  await expect(page.locator('[data-editor=template]')).toBeHidden();
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('7d');
});

// M001 (I0011): a plan edited in the editor, re-signed, exported and imported again keeps its
// digest, and the browser and the CLI give the same trace for it: digest, state and intents.
// The CLI half runs where GF_CLI names the grand-finale binary (the Pages workflow sets it).
for (const lang of ['cs', 'en']) {
  test(`round trip: edit, sign, export, import, simulate, and the CLI agrees (${lang})`, async ({ page }, info) => {
    const story = lang === 'cs' ? 'simulace/predani-digitalniho-archivu/' : 'en/simulate/digital-archive-handover/';
    await page.goto(`${BASE}${story}`);
    await page.locator('[data-open-editor]').click();
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await page.locator('[data-field="window.duration"]').fill('8d');
    await page.locator('[data-field="window.duration"]').press('Tab');
    await expect(page.locator('[data-editor=auth]')).toContainText('invalid');
    // Not signed after the change: the words name no cause, and the reason stands below them.
    const changed = page.locator('[data-editor=changed]');
    const says = lang === 'cs' ? 'S tvým plánem dopadl běh jinak' : 'With your plan the run ended differently';
    await page.locator('[data-editor=simulate]').click();
    await expect(changed.locator('p')).toContainText(says);
    await expect(page.locator('[data-editor=reason]')).toContainText('unauthorized revision');
    const trace = page.locator('[data-editor=trace]');
    await trace.focus();
    await expect(trace).toBeFocused();

    await page.locator('[data-editor=sign]').click();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    const digest = await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).report.digest);
    expect(digest).toMatch(/^sha256:[0-9a-f]{64}$/);

    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('[data-editor=export]').click()]);
    const file = info.outputPath(download.suggestedFilename());
    await download.saveAs(file);
    expect(path.basename(file)).toBe('family-legacy.plan.json');
    await page.locator('[data-editor=reset]').click();
    await expect(page.locator('[data-field="window.duration"]')).toHaveValue('7d');
    await page.locator('[data-editor=import]').setInputFiles(file);
    await expect(page.locator('[data-field="window.duration"]')).toHaveValue('8d');
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    expect(await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).report.digest), 'reloads to the same digest').toBe(digest);

    await page.locator('[data-editor=simulate]').click();
    await expect(page.locator('[data-editor=digest]')).toHaveText(/^sha256:[0-9a-f]{64}$/);
    // The template's story ends in a release; with a longer window the friends' events of the
    // story fall outside it, and the editor says so instead of hiding it.
    await expect(page.locator('[data-editor=state]')).toHaveText('paused');
    await expect(changed.locator('p')).toContainText(says);
    await expect(changed.locator('ul')).toBeHidden();
    await changed.locator('summary').click();
    await expect(changed.locator('ul[lang=en]')).toBeVisible();
    await expect(changed).toContainText('effected');
    await expect(page.locator('[data-editor=changed]')).toContainText('event 3');
    await expect(page.locator('[data-editor=plan-digest]')).toHaveText(digest);
    const browser = await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).result.trace);
    const scenario = await page.locator('[data-editor=scenario]').inputValue();
    await expect(page.locator('[data-editor=cli]')).toHaveText(`grand-finale simulate fixtures/scenarios/${scenario}.scenario.json --plan family-legacy.plan.json --json`);
    if (process.env.GF_CLI) {
      // The scenario was written for the template; the edited plan may not meet its expectation,
      // which the CLI reports with exit 1 and the same JSON.
      const run = spawnSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${scenario}.scenario.json`), '--plan', file, '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 });
      expect([0, 1]).toContain(run.status);
      const out = JSON.parse(run.stdout);
      expect(out.failures.length > 0, 'the exit code says whether the expectation held').toBe(run.status === 1);
      expect(out.unmaterialized).toEqual(await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).result.unmaterialized));
      expect(out.trace.trace_digest, 'the CLI replays the exported plan to the same trace').toBe(browser.trace_digest);
      expect(out.trace.status).toEqual(browser.status);
      expect(out.trace.intents).toEqual(browser.intents);
    }
  });
}

// The editor's graph: the engine's projection of the plan being edited, with its tree of parts, and
// a way from a drawn step to its field and back.
test('the graph follows the plan, leads to a field and keeps the last readable version', async ({ page }) => {
  await openEditor(page);
  const figure = page.locator('[data-editor=graph] figure');
  await figure.scrollIntoViewIfNeeded();
  await expect(figure).toHaveAttribute('data-dir', /RIGHT|DOWN/);
  const editor = page.locator('[data-editor=graph]');
  const text = editor.locator('[data-parts-live]');
  await expect(text).toContainText('7 days to answer');

  // From the tree to the drawing and on to the field, and the field's step marked in the drawing.
  await choosePart(editor, /7 days to answer/);
  await expect(figure.locator('[data-graph-inspector]')).toContainText('7 days to answer');
  await figure.locator('[data-graph-edit]').click();
  await expect(page.locator('[data-field="window.duration"]')).toBeFocused();
  const now = () => figure.evaluate((f) => f.querySelector('[x-ref=canvas]').__gf.cy.nodes('.now').map((n) => n.id()));
  await expect.poll(now).toEqual(['window']);

  // A simulation moves the drawing to where the cycle ended, which ends the reader's choice.
  await page.locator('[data-editor=simulate]').click();
  await expect(figure).toHaveAttribute('data-traced', /\d+/);
  await expect(figure.locator('[data-graph-inspector]')).toBeHidden();

  // An edit redraws the step, its text and the open inspector, and drops the older path.
  await choosePart(editor, /7 days to answer/);
  await page.locator('[data-field="window.duration"]').fill('9d');
  await page.locator('[data-field="window.duration"]').press('Enter');
  await expect(text).toContainText('9 days to answer');
  await expect(figure.locator('[data-graph-inspector]')).toContainText('9 days to answer');
  await expect(figure).not.toHaveAttribute('data-traced', /.*/);

  // A value of the wrong type, typed by the reader: the engine cannot read the plan, so the
  // finding names the field just edited, the drawing stays and the page says so.
  const threshold = page.locator('[data-field="quorum.threshold"]');
  await threshold.fill('1.5');
  await expect(figure.locator('[data-graph-inspector]'), 'the reader went to another step').toBeHidden();
  await threshold.press('Tab');
  await expect(page.locator('[data-issue=schema]')).toContainText('How many friends must confirm they could not reach you');
  await expect(page.locator('[data-editor=stale]')).toContainText('The engine cannot read the plan');
  await expect(threshold).toHaveAttribute('aria-invalid', 'true');
  const why = await threshold.getAttribute('aria-describedby');
  await expect(page.locator(`#${why}`)).toContainText('A value has a type the plan does not allow.');
  await expect(page.locator('[data-editor=sign]')).toBeDisabled();
  await expect(text).toContainText('9 days to answer');
  await page.locator('[data-field="release.hold"]').fill('2d');
  await page.locator('[data-field="release.hold"]').press('Tab');
  await expect(threshold, 'the cause stays the first edit').toHaveAttribute('aria-invalid', 'true');
  await page.locator('[data-editor=reset]').click();
  await expect(page.locator('[data-editor=stale]')).toBeHidden();
  await expect(text).toContainText('7 days to answer');

  // A finding about the whole plan names no field, so it offers no jump.
  await page.evaluate(() => {
    const d = window.Alpine.$data(document.getElementById('editor'));
    d.plan.revision = 0;
    return d.check();
  });
  await expect(page.locator('[data-issue=bad_revision]')).toBeVisible();
  await expect(page.locator('[data-issue=bad_revision] [data-issue-go]')).toBeHidden();
  expect(page.consoleErrors).toEqual([]);
});

const canvas = (page, f) => page.locator('[data-editor=graph] figure').evaluate((fig, src) => new Function('cy', `return ${src}`)(fig.querySelector('[x-ref=canvas]').__gf.cy), f);
async function put(page, field, value) {
  await page.locator(`[data-field="${field}"]`).fill(value);
  await page.locator(`[data-field="${field}"]`).press('Tab');
}
async function openGraph(page) {
  await openEditor(page);
  const figure = page.locator('[data-editor=graph] figure');
  await figure.scrollIntoViewIfNeeded();
  await expect(figure).toHaveAttribute('data-dir', /RIGHT|DOWN/);
  return figure;
}

// Removing or renaming a branch route leaves a connection without its outcome: the drawing follows
// all the same, and the finding names the step and the outcome.
test('a route taken away or added is drawn and explained', async ({ page }) => {
  const figure = await openGraph(page);
  const wired = () => canvas(page, "cy.edges().map((e) => e.id()).filter((id) => id.startsWith('policy:')).sort().join()");
  const all = await wired();
  expect(all).toContain('policy:review');
  await put(page, 'policy.routes', 'escalate, recheck');
  await expect.poll(wired).not.toContain('policy:review');
  const issue = page.locator('[data-issue=bad_outcome]');
  await expect(issue).toContainText('A rule decides (policy)');
  await expect(issue).toContainText('“review”');
  await expect(figure.locator('[data-graph-behind]')).toBeHidden();
  await expect(page.locator('[data-editor=simulate]')).toBeDisabled();

  await put(page, 'policy.routes', 'escalate, recheck, review, extra');
  const open = page.locator('[data-issue=unhandled_outcome]');
  await expect(open).toContainText('Nothing follows the outcome “extra”.');
  await open.locator('[data-issue-go]').click();
  await expect(page.locator('[data-field="policy.on:extra"]'), 'the closed section opens').toBeFocused();
  await expect(page.locator('[data-field="policy.on:extra"]')).toHaveAttribute('aria-invalid', 'true');
  await expect.poll(() => canvas(page, "cy.$id('port:policy>extra').hasClass('open')")).toBe(true);

  await put(page, 'policy.routes', 'escalate, recheck, review');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect.poll(wired).toBe(all);
  expect(page.consoleErrors).toEqual([]);
});

test('a drawing that fails says it is behind and recovers', async ({ page }) => {
  const figure = await openGraph(page);
  const behind = figure.locator('[data-graph-behind]');
  await page.evaluate(() => {
    const g = structuredClone(JSON.parse(JSON.stringify(document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.graph)));
    delete g.nodes[0].kind_name;
    window.dispatchEvent(new CustomEvent('gf:graph', { detail: g }));
  });
  await expect(behind).toContainText('could not be drawn');
  expect(Number(await canvas(page, 'cy.nodes().length')), 'the previous drawing stays').toBeGreaterThan(5);
  await put(page, 'window.duration', '8d');
  await expect(behind).toBeHidden();
  await expect.poll(() => canvas(page, "cy.$id('window').data('sub')")).toBe('8 days to answer');
});

test('a first drawing that fails is repaired by the next edit', async ({ page }) => {
  let release;
  const held = new Promise((r) => { release = r; });
  await page.route('**/gen/graph/*.json', async (r) => { await held; await r.fallback(); });
  await openEditor(page);
  const figure = page.locator('[data-editor=graph] figure');
  await figure.scrollIntoViewIfNeeded();
  await page.evaluate(() => {
    const d = window.Alpine.$data(document.querySelector('[data-editor=graph] figure'));
    const g = JSON.parse(JSON.stringify(d.graph));
    delete g.nodes[0].kind_name;
    window.dispatchEvent(new CustomEvent('gf:graph', { detail: g }));
  });
  release();
  await expect(figure.locator('[data-graph-error]')).toBeVisible();
  await put(page, 'window.duration', '8d');
  await expect(figure.locator('[data-graph-error]')).toBeHidden();
  await expect(figure.locator('[data-graph-full]')).toBeVisible();
  await expect.poll(() => canvas(page, "cy.$id('window').data('sub')")).toBe('8 days to answer');
});

test('full screen gives way to the field being edited', async ({ page }) => {
  const figure = await openGraph(page);
  await figure.locator('[data-graph-full]').click();
  await expect(figure).toHaveClass(/fixed!/);
  await page.evaluate(() => document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.pick('release', true));
  await figure.locator('[data-graph-edit]').click();
  await expect(figure).not.toHaveClass(/fixed!/);
  await expect(page.locator('[data-field="release.hold"]')).toBeFocused();
});

// A result never stands beside a plan, a signature or a scenario it was not computed from.
test('a result goes when the scenario or the plan changes, and a warning is not an error', async ({ page }) => {
  const figure = await openGraph(page);
  const result = page.locator('[data-editor=result]');
  await page.locator('[data-editor=save]').click();
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=verdict]')).not.toBeEmpty();
  // The last step is in view, and the drawing still reaches the canvas's lower edge.
  const below = () => canvas(page, '(() => { const b = cy.elements().renderedBoundingBox(); const n = cy.nodes(".now").renderedBoundingBox(); return n.y1 >= 0 && n.y2 <= cy.height() && b.y2 >= cy.height() - 24; })()');
  await expect.poll(below).toBe(true);
  await expect(figure).toHaveAttribute('data-traced', /\d+/);
  const other = await page.locator('[data-editor=scenario] option').last().getAttribute('value');
  await page.locator('[data-editor=scenario]').selectOption(other);
  await expect(result).toBeHidden();
  await expect(figure).not.toHaveAttribute('data-traced', /.*/);
  expect(await canvas(page, "cy.elements('.on, .dim').length")).toBe(0);

  // An unsigned revision is valid and says what that means; it runs to a pause with no step.
  await page.locator('[data-field="confirmed.result"]').selectOption('missed');
  await expect(page.locator('[data-editor=status]')).toContainText('The plan is valid');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect(page.locator('[data-editor=warnings] [data-issue=unauthorized]')).toContainText('Without a signature it only pauses.');
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=state]')).toHaveText('paused');
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  await expect(result).toBeHidden();
  await expect(page.locator('[data-editor=warnings]')).toBeHidden();

  await page.locator('[data-editor=simulate]').click();
  await expect(result).toBeVisible();
  await page.locator('[data-editor=load]').click();
  await expect(page.locator('[data-field="confirmed.result"]')).toHaveValue('confirmed');
  await expect(result).toBeHidden();
  expect(page.consoleErrors).toEqual([]);
});

test('an import the engine cannot read leaves the plan in place', async ({ page }) => {
  await openEditor(page);
  await page.locator('[data-editor=import]').setInputFiles({ name: 'p.json', mimeType: 'application/json', buffer: Buffer.from('{"nodes": 1}') });
  await expect(page.locator('[data-editor=status]')).toContainText('The file is valid JSON, but not a plan');
  await expect(page.locator('[data-field="window.duration"]')).toHaveValue('7d');
});

test('without its words the editor still checks the plan', async ({ page }) => {
  await page.route('**/gen/words.*.json', (r) => r.fulfill({ status: 404, body: '' }));
  await openEditor(page);
  await expect(page.locator('[data-editor=status]')).toContainText('The plan is valid');
  await expect(page.locator('[data-editor=stale]')).toContainText('did not load');
  await put(page, 'window.duration', 'P8D');
  await expect(page.locator('[data-issue=bad_span]')).toContainText("'P8D' is not a span");
});

// The plan's own wiring: the reader leads an outcome elsewhere, the validator judges the result
// where it goes wrong, and undoing returns the very revision that was changed.
test('connections change, a bypassed safeguard is refused, and undo brings the signed plan back', async ({ page }) => {
  await openGraph(page);
  const digest = () => page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).report.digest);
  const signed = await digest();
  const undo = page.locator('[data-editor=undo]');
  const redo = page.locator('[data-editor=redo]');
  await expect(undo).toBeDisabled();
  await expect(redo).toBeDisabled();

  // Silence straight to the effect: refused at the effect, and nothing can be run.
  await page.locator('[data-wires=window] summary').click();
  const elapsed = page.locator('[data-field="window.on:elapsed"]');
  const before = await elapsed.inputValue();
  await elapsed.selectOption('release');
  const unsafe = page.locator('[data-issue=unsafe_path]');
  await expect(unsafe).toContainText('A pre-approved effect (release)');
  await expect(unsafe.locator('[data-issue-go]')).toContainText('Go to the step');
  await unsafe.locator('[data-issue-go]').click();
  await expect(page.locator('[data-field="release.hold"]')).toBeFocused();
  await expect(page.locator('[data-editor=simulate]')).toBeDisabled();
  await expect.poll(() => canvas(page, "cy.$id('window:elapsed').data('target')")).toBe('release');

  await undo.click();
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect(elapsed).toHaveValue(before);
  await expect(page.locator('[data-editor=auth]'), 'the same revision, still signed').toHaveText('valid');
  expect(await digest()).toBe(signed);
  await redo.click();
  await expect(elapsed).toHaveValue('release');
  await undo.click();
  await expect(redo).toBeEnabled();

  // An outcome that leads nowhere stops the plan; `unknown` alone falls back to a safe pause.
  await elapsed.selectOption('');
  await expect(page.locator('[data-issue=unhandled_outcome]')).toContainText('Time ran out with no confirmation on verified channels');
  await expect(redo, 'a new change ends the old future').toBeDisabled();
  await elapsed.selectOption(before);
  const unknown = page.locator('[data-field="window.on:unknown"]');
  await unknown.selectOption('');
  await expect(unknown.locator('option').first()).toHaveText('nowhere, the plan pauses safely');
  await expect(page.locator('[data-editor=status]')).toContainText('The plan is valid');

  // A route taken away leaves its connection, which can now be removed.
  await page.locator('[data-editor=reset]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  await put(page, 'policy.routes', 'escalate, recheck');
  await page.locator('[data-issue=bad_outcome] [data-issue-go]').click();
  const gone = page.locator('[data-field="policy.on:review"]');
  await expect(gone).toBeFocused();
  await expect(gone.locator('option').first()).toHaveText('remove the connection');
  await gone.selectOption('');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect(gone).toHaveCount(0);

  // The edited wiring survives signing, a save and a reload, and runs.
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  const rewired = await digest();
  expect(rewired).not.toBe(signed);
  await page.locator('[data-editor=save]').click();
  await page.reload();
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  expect(await digest()).toBe(rewired);
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=verdict]')).not.toBeEmpty();
  expect(page.consoleErrors).toEqual([]);
});

// A step added is a copy that nothing leads to until the reader connects it; a step removed takes
// its connections along, and the validator says which safeguard the plan has lost.
test('steps are added and removed, the validator judges each and undo brings the signed plan back', async ({ page }) => {
  await openGraph(page);
  const data = (f) => page.evaluate((src) => new Function('d', `return ${src}`)(window.Alpine.$data(document.getElementById('editor'))), f);
  const box = (id) => page.locator(`[data-node-fields="${id}"]`);
  const signed = await data('d.report.digest');
  const status = page.locator('[data-editor=status]');
  const undo = page.locator('[data-editor=undo]');
  await expect(box('schedule').locator('[data-step-remove], [data-step-copy]'), 'a plan has one schedule').toHaveCount(0);

  // A copy keeps the settings and what follows, and says that nothing leads to it.
  await box('window').locator('[data-step-copy]').click();
  await expect(page.locator('[data-field="window-2.duration"]')).toBeFocused();
  await expect(page.locator('[data-field="window-2.duration"]')).toHaveValue(await page.locator('[data-field="window.duration"]').inputValue());
  expect(await data("d.plan.edges.filter((e) => e.from === 'window-2').map((e) => `${e.on}>${e.to}`)"))
    .toEqual(await data("d.plan.edges.filter((e) => e.from === 'window').map((e) => `${e.on}>${e.to}`)"));
  const loose = page.locator('[data-issue=unreachable]');
  await expect(loose).toContainText('Time to reply (window-2): No route leads to this step.');
  await expect(page.locator('[data-editor=warnings]').locator(loose), 'a warning: the rest of the plan still runs').toHaveCount(1);
  await expect(status).toContainText('The plan is valid');
  await expect.poll(() => canvas(page, "cy.$id('window-2').length")).toBe(1);

  // A second copy has a name of its own; taking it away leaves the first.
  await box('window-2').locator('[data-step-copy]').click();
  await expect(box('window-3')).toHaveCount(1);
  await box('window-3').locator('[data-step-remove]').click();
  await expect(box('window-3')).toHaveCount(0);
  await expect(undo).toBeFocused();

  // Connected, it belongs to the plan: the check-in request now leads to it and the old one goes.
  await page.locator('[data-wires=challenge] summary').click();
  await page.locator('[data-field="challenge.on:issued"]').selectOption('window-2');
  await expect(loose).toContainText('Time to reply (window): No route leads to this step.');
  await box('window').getByRole('button', { name: 'Remove step: window' }).click();
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect(loose).toHaveCount(0);
  await expect(status).toContainText('The plan is valid');
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=state]')).toHaveText(/\w+/);
  expect(await data("d.result.trace.cycles[0].path.some((s) => s.node === 'window-2')"), 'the run goes through the new step').toBe(true);

  // Without the friends' agreement the plan is refused and cannot run.
  await box('quorum').locator('[data-step-remove]').click();
  expect(await data("d.plan.edges.some((e) => e.from === 'quorum' || e.to === 'quorum')")).toBe(false);
  await expect(page.locator('[data-editor=issues]')).toBeVisible();
  await expect(page.locator('[data-editor=simulate]')).toBeDisabled();
  await expect.poll(() => canvas(page, "cy.$id('quorum').length")).toBe(0);

  // Every change comes back one by one, down to the revision that was signed first.
  while (await undo.isEnabled()) await undo.click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  expect(await data('d.report.digest')).toBe(signed);
  expect(page.consoleErrors).toEqual([]);
});

// What the validator finds is marked in the drawing where it is, and said in the inspector and in
// the text version; when it is repaired, the marks go.
test('findings are marked in the drawing at the step, the outcome and the connection', async ({ page }) => {
  await openGraph(page);
  const marked = (kind) => canvas(page, `cy.elements('.${kind}').map((x) => x.data('edge') || x.id()).sort()`);
  const figure = page.locator('[data-editor=graph] figure');
  const said = page.locator('[data-editor=graph] [data-parts-live] [data-found]');
  expect(await marked('bad')).toEqual([]);
  expect(await marked('warn')).toEqual([]);

  // Silence straight to the effect is refused at the effect and at the connection that did it.
  await page.locator('[data-wires=window] summary').click();
  const elapsed = page.locator('[data-field="window.on:elapsed"]');
  const before = await elapsed.inputValue();
  await elapsed.selectOption('release');
  await expect.poll(() => marked('bad')).toEqual(['release', 'window', 'window:elapsed', 'window:elapsed']);
  // The mark is a shape too, not only a colour: a double border on a step, a diamond at an outcome.
  expect(await canvas(page, "cy.$id('release').style('border-style')")).toBe('double');
  expect(await canvas(page, "cy.nodes('.port.bad').map((n) => n.style('shape'))")).toEqual(['diamond']);
  // A marked connection ends in a diamond, any other in an arrow.
  const heads = (of) => canvas(page, `[...new Set(cy.edges('${of}').map((x) => x.style('target-arrow-shape')))]`);
  expect(await heads('.bad')).toEqual(['diamond']);
  expect(await heads('[!none]').then((all) => all.sort())).toEqual(['diamond', 'triangle']);
  await expect(said.filter({ hasText: 'Fix: A route to the effect skips one of the safeguards' })).toHaveCount(1);
  await choosePart(page.locator('[data-editor=graph]'), /^A pre-approved effect/);
  await expect(figure.locator('[data-graph-inspector] [data-found=bad]')).toContainText('A route to the effect skips one of the safeguards');

  // An outcome that leads nowhere is marked at its port, a leftover connection on its line.
  await elapsed.selectOption('');
  await expect.poll(() => marked('bad')).toEqual(['window', 'window:elapsed']);
  await expect(said.filter({ hasText: /Fix: .*(leads nowhere|no route|no connection|outcome)/i })).not.toHaveCount(0);
  await elapsed.selectOption(before);
  await expect.poll(() => marked('bad')).toEqual([]);
  await expect(said).toHaveCount(0);

  // A warning has a mark of its own; a plan the engine cannot read is marked in the last drawing.
  await page.locator('[data-node-fields=window] [data-step-copy]').click();
  await expect.poll(() => marked('warn')).toEqual(['window-2']);
  await expect(said.filter({ hasText: /^Note: \S+ .+/ })).toHaveCount(1);
  await put(page, 'quorum.threshold', '1.5');
  await expect.poll(() => marked('bad')).toEqual(['quorum']);
  await page.locator('[data-editor=reset]').click();
  await expect.poll(() => marked('bad')).toEqual([]);
  await expect.poll(() => marked('warn')).toEqual([]);
  expect(page.consoleErrors).toEqual([]);
});

// What an independent review of adding and removing steps found (2026-12-18): a double click took
// two steps, a step that others name could not be replaced, and a plan that could never hand
// anything over had no word about it.
test('a step that others rely on can be replaced, and one click takes one step', async ({ page }) => {
  await openGraph(page);
  const steps = page.locator('[data-node-fields]');
  const undo = page.locator('[data-editor=undo]');
  const redo = page.locator('[data-editor=redo]');
  const count = await steps.count();
  await page.locator('[data-node-fields=release] [data-step-remove]').dblclick();
  await expect(page.locator('[data-node-fields=release]')).toHaveCount(0);
  await expect(steps).toHaveCount(count - 1);
  await expect(undo).toBeFocused();
  await undo.click();
  await expect(steps).toHaveCount(count);
  await expect(undo).toBeDisabled();
  await expect(redo, 'the focus is not lost with the last change').toBeFocused();

  // The friends are asked by a copy; the quorum still counts the first request.
  await page.locator('[data-node-fields=friends] [data-step-copy]').click();
  await page.locator('[data-wires=policy] summary').click();
  await page.locator('[data-field="policy.on:escalate"]').selectOption('friends-2');
  const skipped = page.locator('[data-editor=warnings] [data-issue=reference_not_passed]');
  await expect(skipped).toContainText('without passing the step “friends”');
  const counts = page.locator('[data-field="quorum.attestation"]');
  await skipped.locator('[data-issue-go]').click();
  await expect(counts).toBeFocused();

  // The first request goes: the quorum says what is missing and takes the other one.
  await page.locator('[data-node-fields=friends] [data-step-remove]').click();
  await expect(page.locator('[data-issue=missing_reference]')).toContainText('the step “friends”, which the plan does not have');
  await expect(counts).toHaveAttribute('aria-invalid', 'true');
  await expect(counts.locator('option:checked')).toHaveText('friends: no longer in the plan');
  await counts.selectOption('friends-2');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  await expect(skipped).toHaveCount(0);
  await expect(counts.locator('option')).toHaveCount(1);
  expect(page.consoleErrors).toEqual([]);
});

test('a step and its copy are told apart in the drawing', async ({ page }) => {
  await openGraph(page);
  await page.locator('[data-node-fields=window] [data-step-copy]').click();
  await expect.poll(() => canvas(page, "cy.nodes('.kind-window').map((n) => n.data('sub')).sort()"))
    .toEqual(['7 days to answer (window)', '7 days to answer (window-2)']);
  await page.locator('[data-node-fields="window-2"] [data-step-remove]').click();
  await expect.poll(() => canvas(page, "cy.nodes('.kind-window').map((n) => n.data('sub'))")).toEqual(['7 days to answer']);
});

/** The drawing stands still: a new size is laid out in a worker, and its answer moves every step. */
async function atRest(page) {
  await page.locator('[data-editor=graph] [x-ref=canvas]').evaluate(async (el) => {
    const frames = () => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(done)); });
    let seen;
    do {
      await frames();
      await el.__gf.draw();
      seen = el.__gf.seq;
      await frames();
    } while (el.__gf.seq !== seen);
  });
}

/** Where a step or an outcome's port is on the screen. */
async function spot(page, id) {
  const at = await canvas(page, `cy.$id(${JSON.stringify(id)}).renderedPosition()`);
  const box = await page.locator('[data-editor=graph] [x-ref=canvas]').boundingBox();
  return { x: box.x + at.x, y: box.y + at.y };
}

// I0071: a connection is drawn in the graph, and one that skips a safeguard is refused there.
test('a connection is drawn with the mouse, and one that skips a safeguard is refused where it is drawn', async ({ page }) => {
  const figure = await openGraph(page);
  const auth = page.locator('[data-editor=auth]');
  const undo = page.locator('[data-editor=undo]');
  const line = figure.locator('[data-graph-line]');
  const prompt = figure.locator('[data-graph-unwire]');
  const elapsed = page.locator('[data-field="window.on:elapsed"]');
  const marked = () => canvas(page, "cy.elements('.bad').map((x) => x.data('edge') || x.id()).sort()");
  await expect(auth).toHaveText('valid');
  await expect.poll(() => canvas(page, "cy.nodes('.port').length")).toBeGreaterThan(5);
  // The whole drawing is in view, so every step can be reached.
  await figure.locator('[data-graph-full]').click();
  await expect(figure).toHaveClass(/fixed!/);
  await expect.poll(() => canvas(page, 'cy.height()')).toBeGreaterThan(500);

  await atRest(page);

  // Moving the drawing changes nothing that was signed.
  const pan = await canvas(page, 'cy.pan()');
  const blank = await page.locator('[data-editor=graph] [x-ref=canvas]').boundingBox();
  await page.mouse.move(blank.x + 5, blank.y + 5);
  await page.mouse.down();
  await page.mouse.move(blank.x + 25, blank.y + 15, { steps: 4 });
  await page.mouse.up();
  expect(await canvas(page, 'cy.pan()')).not.toEqual(pan);
  await expect(undo).toBeDisabled();
  await figure.locator('[data-graph-fit]').click();

  // From the port to the effect: the line follows, the step lights up, steps it may not lead to dim.
  const from = await spot(page, 'port:window>elapsed');
  const to = await spot(page, 'release');
  const still = await canvas(page, 'cy.pan()');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await expect(line).toBeVisible();
  expect(await canvas(page, "cy.nodes('.aim').map((n) => n.id())")).toEqual(['release']);
  expect(await canvas(page, "cy.nodes('.far').map((n) => n.id()).sort()")).toEqual(['schedule', 'window']);
  expect(await canvas(page, 'cy.pan()'), 'the drawing stays while a line is drawn').toEqual(still);
  await page.mouse.up();
  await expect(line).toBeHidden();
  await expect.poll(marked).toEqual(['release', 'window', 'window:elapsed', 'window:elapsed']);
  await expect(figure.locator('[data-graph-inspector] [data-found=bad]')).toContainText('This connection cannot be used. A route to the effect skips one of the safeguards');
  await page.keyboard.press('Escape');
  await expect(figure).not.toHaveClass(/fixed!/);
  await expect(elapsed).toHaveValue('release');
  await expect(auth).toContainText('invalid');
  await undo.click();
  await expect(auth).toHaveText('valid');
  await expect.poll(marked).toEqual([]);

  // A release beside every step ends the line; so does Escape, without leaving full screen.
  await figure.locator('[data-graph-full]').click();
  // The step chosen before is still explained below the drawing, which keeps the larger part.
  await expect(figure.locator('[data-graph-inspector]')).toBeVisible();
  await expect.poll(() => canvas(page, 'cy.height()')).toBeGreaterThan(300);
  expect(await figure.locator('[data-graph-inspector]').evaluate((el) => el.offsetHeight / window.innerHeight)).toBeLessThanOrEqual(0.36);
  await atRest(page);
  const again = await spot(page, 'port:window>elapsed');
  await page.mouse.move(again.x, again.y);
  await page.mouse.down();
  await page.mouse.move(blank.x + 5, again.y + 60, { steps: 3 });
  await page.mouse.up();
  await expect(prompt).toHaveCount(0);
  expect(await canvas(page, "cy.nodes('.far').length")).toBe(0);
  await page.mouse.move(again.x, again.y);
  await page.mouse.down();
  await page.mouse.up();
  await expect(prompt, 'a click on the port leaves the choice to the next click').toBeVisible();
  await page.keyboard.press('Escape');
  await expect(prompt).toHaveCount(0);
  await expect(figure).toHaveClass(/fixed!/);
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-editor=redo]')).toBeEnabled();
  expect(page.consoleErrors).toEqual([]);
});

test('a connection is made without drawing, and one that changes nothing keeps the signature', async ({ page }) => {
  const figure = await openGraph(page);
  const auth = page.locator('[data-editor=auth]');
  const prompt = figure.locator('[data-graph-wiring]');
  // The steps are chosen in the tree of parts beside the drawing, without touching the drawing.
  const choose = (name) => choosePart(page.locator('[data-editor=graph]'), name);
  await choose(/^Friends are asked/);
  const start = figure.locator('[data-graph-wire=collected]');
  await start.click();
  await expect(prompt).toContainText('collected: choose the step it leads to');
  await expect(figure.locator('[data-graph-unwire]')).toBeFocused();
  // A step it may not lead to is no choice, and a new width keeps what may be chosen.
  await choose(/^The schedule/);
  await expect(prompt).toContainText('collected');
  await page.setViewportSize({ width: 700, height: 900 });
  await expect(figure).toHaveAttribute('data-dir', 'DOWN');
  await expect.poll(() => canvas(page, "cy.nodes('.far').map((n) => n.id()).sort()")).toEqual(['friends', 'schedule']);
  await figure.locator('[data-graph-unwire]').click();
  await expect(prompt).toBeEmpty();
  await expect(figure.locator('[x-ref=canvas]')).toBeFocused();

  // Where it already leads: the plan and its signature stay.
  await start.click();
  await choose(/^Friends agree/);
  await expect(prompt).toBeEmpty();
  await expect(auth).toHaveText('valid');
  await expect(page.locator('[data-editor=undo]')).toBeDisabled();

  // A click on a card in the drawing chooses it as well.
  await start.click();
  await page.evaluate(() => { document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.cy.$id('release').emit('tap'); });
  await expect(page.locator('[data-field="friends.on:collected"]')).toHaveValue('release');
  await expect(auth).toContainText('invalid');
  expect(page.consoleErrors).toEqual([]);
});

test('a step chosen before the way out appears is connected without an error', async ({ page }) => {
  const figure = await openGraph(page);
  await choosePart(page.locator('[data-editor=graph]'), /^Friends are asked/);
  await figure.locator('[data-graph-wire=collected]').evaluate((ask) => {
    ask.click();
    document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.cy.$id('release').emit('tap');
  });
  await expect(page.locator('[data-field="friends.on:collected"]')).toHaveValue('release');
  await expect(figure.locator('[data-graph-wiring]')).toBeEmpty();
  expect(page.consoleErrors).toEqual([]);
});

test('on a phone a connection is asked for in a readable box and nothing reaches past the screen', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const figure = await openGraph(page);
  await expect(page.locator('[data-editor=scenario] option')).not.toHaveCount(0);
  const past = () => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(await past(), 'the scenarios are loaded, whose long names set the width of their list').toBe(0);
  await choosePart(page.locator('[data-editor=graph]'), /^Time to reply/);
  const start = figure.locator('[data-graph-wire=elapsed]');
  const code = await start.locator('code').evaluate((c) => c.getClientRects().length && c.offsetHeight / parseFloat(getComputedStyle(c).lineHeight));
  expect(code, 'the code stays on one line').toBeLessThan(1.5);
  await start.click();
  const box = figure.locator('[data-graph-wiring]');
  const said = box.locator('p');
  await expect(said).toContainText('choose the step it leads to');
  expect((await said.boundingBox()).width).toBeGreaterThan((await box.boundingBox()).width * 0.85);
  expect(await past()).toBe(0);
  expect(page.consoleErrors).toEqual([]);
});

// What is wrong must be readable where it is said: every word and link of the findings reaches
// 4.5:1 on its coloured box, in both themes.
for (const theme of ['light', 'dark']) {
  test(`the findings are readable on their background (${theme})`, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem('color-theme', t), theme);
    await openGraph(page);
    await expect(page.locator('html')).toHaveClass(theme === 'dark' ? /dark/ : /^((?!dark).)*$/);
    await page.locator('[data-node-fields=window] [data-step-copy]').click();
    await page.locator('[data-node-fields=quorum] [data-step-remove]').click();
    for (const found of ['issues', 'warnings']) {
      const box = page.locator(`[data-editor=${found}]`);
      await expect(box.locator('[data-issue-go]').first()).toBeVisible();
      const weak = await box.evaluate((el) => {
        const cx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
        const light = (colour) => {
          cx.clearRect(0, 0, 1, 1);
          cx.fillStyle = colour;
          cx.fillRect(0, 0, 1, 1);
          const [r, g, b] = [...cx.getImageData(0, 0, 1, 1).data].map((v) => v / 255)
            .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const back = light(getComputedStyle(el).backgroundColor);
        return [...el.querySelectorAll('h3, p, span, button, code')].filter((x) => x.offsetParent).map((x) => {
          const front = light(getComputedStyle(x).color);
          return [x.textContent.trim().slice(0, 40), (Math.max(front, back) + 0.05) / (Math.min(front, back) + 0.05)];
        }).filter(([, ratio]) => ratio < 4.5);
      });
      expect(weak, found).toEqual([]);
    }
  });
}

test('the keys of the drawing choose no step while a connection is being drawn', async ({ page }) => {
  await openGraph(page);
  const drawing = page.locator('[data-editor=graph] [data-graph-canvas]');
  await drawing.focus();
  await page.keyboard.press('n');
  const before = await drawing.evaluate((el) => el.__gf.selected.id);
  await drawing.evaluate((el) => el.__gf.wire(el.__gf.selected.id, el.__gf.selected.outcomes[0], true));
  await drawing.focus();
  await page.keyboard.press('n');
  expect(await drawing.evaluate((el) => [el.__gf.selected.id, !!el.__gf.wiring]), 'the choice waits').toEqual([before, true]);
  await drawing.evaluate((el) => el.__gf.unwire());
  await drawing.focus();
  await page.keyboard.press('n');
  expect(await drawing.evaluate((el) => el.__gf.selected.id)).not.toBe(before);
});

// An imported plan may be broken in ways the editor itself never makes; the keys still work.
test('the keys walk a plan with two steps of one name, and do nothing in a plan without steps', async ({ page }) => {
  await openGraph(page);
  const drawing = page.locator('[data-editor=graph] [data-graph-canvas]');
  const broken = async (change) => {
    const plan = JSON.parse(fs.readFileSync(new URL('../../fixtures/plans/journalist.plan.json', import.meta.url), 'utf8'));
    change(plan);
    await page.locator('[data-editor=import]').setInputFiles({ name: 'p.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(plan)) });
    await expect.poll(() => drawing.evaluate((el) => el.__gf.graph.nodes.map((n) => n.id).join())).toBe(plan.nodes.map((n) => n.id).join());
    const names = [...new Set(plan.nodes.map((n) => n.id))];
    // The projection comes a moment before its drawing; the keys are tried on the new one.
    await expect.poll(() => drawing.evaluate((el) => el.__gf.cy.nodes('.node').length)).toBe(names.length);
    await drawing.evaluate((el) => el.__gf.select(null, false));
    await drawing.focus();
    return names;
  };
  const ids = await broken((p) => { p.nodes[2].id = p.nodes[1].id; });
  const walked = [];
  for (let i = 0; i < ids.length; i++) {
    await page.keyboard.press('n');
    walked.push(await drawing.evaluate((el) => el.__gf.selected.id));
  }
  expect(walked, 'every name once').toEqual(ids);
  await broken((p) => { p.nodes = []; });
  for (const key of ['n', 'p', 'Enter']) await page.keyboard.press(key);
  expect(await drawing.evaluate((el) => el.__gf.selected)).toBeNull();
  expect(page.consoleErrors).toEqual([]);
});
