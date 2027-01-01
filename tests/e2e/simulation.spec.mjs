// The browser runs the same engine as the command line: every simulation page replays its
// fixture through the WASM build and must reach the trace digest the native engine computed when
// the site was built, and (with GF_CLI naming the grand-finale binary) the one the CLI computes
// now. The step lives in the URL, moves with the controls and survives the language switch.
import { execFileSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, simulationUrls, siteText, test } from './fixtures.mjs';

const simPages = simulationUrls();
/** The trace digest the command line computes now. */
const cliDigest = (id) => JSON.parse(execFileSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${id}.scenario.json`), '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 })).trace.trace_digest;

test('every use case has a simulation page in both languages', () => {
  const cs = simPages.filter((u) => !u.includes('/en/'));
  expect(cs.length).toBeGreaterThan(5);
  expect(simPages.length).toBe(cs.length * 2);
});

for (const url of simPages) {
  test(`WASM replay matches the native digest: ${url.slice(BASE.length)}`, async ({ page }) => {
    await page.goto(url);
    const expected = (await page.locator('[data-expected-digest]').textContent()).trim();
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    expect(await page.evaluate(() => document.body.dataset.simDigest)).toBe(expected);
    const scenario = await page.locator('[data-scenario]').textContent();
    const fixture = JSON.parse(siteText(`sim/${scenario}.json`));
    expect(fixture.expect.trace_digest).toBe(expected);
    if (process.env.GF_CLI) expect(cliDigest(scenario)).toBe(expected);
    expect(page.consoleErrors).toEqual([]);
  });
}

// Not every scenario has a page of its own (I0072): the browser's engine replays them all, and what
// the pages say about each step is held against the trace it has just computed.
const SCENARIOS = readdirSync(path.join(ROOT, 'fixtures/scenarios')).filter((f) => f.endsWith('.scenario.json')).map((f) => f.replace('.scenario.json', ''));

test('every scenario ends in the browser as on the command line, and no refused word counts', async ({ page }) => {
  // One engine run and, with GF_CLI, one native run per scenario: the bound grows with the folder.
  test.setTimeout(10_000 + 1_000 * SCENARIOS.length);
  await page.goto(`${BASE}en/how-it-works/`);
  const fixtures = SCENARIOS.map((id) => [id, JSON.parse(siteText(`sim/${id}.json`))]);
  const traces = await page.evaluate(async (all) => {
    const call = await window.gfEngine();
    return all.map(([, { plan, scenario }]) => call({ op: 'simulate', plan, scenario }).trace);
  }, fixtures);
  const ended = (cycle, outcome) => cycle.path.some((s) => s.outcome === outcome);
  const met = { refused: 0, unknown: 0, released: 0 };
  fixtures.forEach(([id, { expect: native }], i) => {
    const t = traces[i];
    expect(t.trace_digest, id).toBe(native.trace_digest);
    if (process.env.GF_CLI) expect(cliDigest(id), id).toBe(native.trace_digest);
    const entries = (kind) => t.events.filter((e) => e.kind === kind && e.evidence != null).map((e) => e.evidence);
    const refused = entries('rejected');
    met.refused += refused.length;
    expect(entries('accepted').filter((seq) => refused.includes(seq)), `${id}: an entry both refused and accepted`).toEqual([]);
    for (const cycle of t.cycles) {
      const released = t.intents.filter((x) => x.kind === 'simulated_release' && x.cycle === cycle.cycle).length;
      met.released += released;
      if (!ended(cycle, 'unknown')) continue;
      met.unknown += 1;
      expect(released, `${id}: cycle ${cycle.cycle} is unknown and releases nothing`).toBe(0);
    }
    for (const lang of ['cs', 'en']) {
      const { steps } = JSON.parse(siteText(`gen/cases/${id}.${lang}.json`));
      const labels = (kind) => new Set(steps.filter((s) => s.kind === kind).map((s) => s.kind_label));
      const said = steps.filter((s) => s.kind === 'rejected');
      expect(said.map((s) => s.engine_rule), `${id} (${lang}) tells every refusal`).toEqual(t.events.filter((e) => e.kind === 'rejected').map((e) => e.rule));
      for (const s of said) {
        expect(labels('accepted').has(s.kind_label), `${id} (${lang}) step ${s.n}`).toBe(false);
        expect(s.gate, `${id} (${lang}) step ${s.n}`).not.toBe('released');
      }
    }
  });
  // The scenarios hold each of the three, so none of the loops above passes by being empty.
  for (const [what, n] of Object.entries(met)) expect(n, what).toBeGreaterThan(0);
  expect(page.consoleErrors).toEqual([]);
});

test('the step follows the URL, the controls and the language switch', async ({ page }) => {
  await page.goto(`${BASE}simulace/potvrzeni-pritelem/?step=3#s3`);
  await expect(page.locator('#s3')).toHaveClass(/ring/);
  await page.getByRole('button', { name: /Další krok/ }).click();
  await expect(page).toHaveURL(/\?step=4#s4$/);
  await expect(page.locator('#s4')).toHaveClass(/ring/);
  await page.getByRole('button', { name: /Předchozí krok/ }).click();
  await expect(page).toHaveURL(/\?step=3#s3$/);
  await page.locator('nav [data-lang-switch]').first().click();
  await expect(page).toHaveURL(`${BASE}en/simulate/friend-confirmation/?step=3#s3`);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.locator('#s3')).toHaveClass(/ring/);
  await page.goto(`${BASE}en/simulate/friend-confirmation/#s2`);
  await expect(page.locator('#s2')).toHaveClass(/ring/);
  // A step past the end opens the start (tests/e2e/nav.spec.mjs); the last step ends the story.
  const total = await page.locator('li[id^=s]').count();
  await page.goto(`${BASE}en/simulate/friend-confirmation/?step=${total}`);
  await expect(page.locator(`#s${total}`)).toHaveClass(/ring/);
  await expect(page.getByRole('button', { name: /Next step/ })).toBeDisabled();
  await expect(page.locator(`#s${total}`)).toHaveClass(/ring/);
});

test('a failed engine load and a digest mismatch are shown, not hidden', async ({ page, context }) => {
  await context.route('**/wasm/gf_wasm.wasm', (r) => r.fulfill({ status: 503, body: '' }));
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  await page.locator('[data-run]').click();
  await expect(page.locator('[data-result] .text-fg-danger-strong').first()).toContainText('HTTP 503');
  page.consoleErrors.length = 0;
});

test('a tampered expectation reads as a mismatch', async ({ page, context }) => {
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  const scenario = await page.locator('[data-scenario]').textContent();
  const fixture = JSON.parse(siteText(`sim/${scenario}.json`));
  fixture.expect.trace_digest = 'sha256:0';
  await context.route(`**/sim/${scenario}.json`, (r) => r.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(fixture) }));
  await page.locator('[data-run]').click();
  await expect(page.locator('[data-match=false]')).toBeVisible();
});

test('the language switch carries the step (handler run without navigating)', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/friend-confirmation/?step=5#s5`);
  await page.evaluate(() => window.addEventListener('click', (e) => e.preventDefault()));
  const link = page.locator('nav [data-lang-switch]').first();
  await link.click();
  await expect(link).toLinkTo(`${BASE}simulace/potvrzeni-pritelem/?step=5#s5`);
  await page.goto(`${BASE}en/simulate/friend-confirmation/`);
  await page.evaluate(() => window.addEventListener('click', (e) => e.preventDefault()));
  await page.locator('nav [data-lang-switch]').first().click();
  await expect(page.locator('nav [data-lang-switch]').first()).toLinkTo(`${BASE}simulace/potvrzeni-pritelem/`);
});
