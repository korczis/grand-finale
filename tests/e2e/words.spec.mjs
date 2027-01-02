// What a plan will do, in plain sentences (I0200): the editor's preview before the simulation. The
// engine writes every sentence from the typed plan, so each template's preview is compared with
// `grand-finale describe` on the very plan the editor holds, before and after an edit.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { BASE, expect, siteText, test } from './fixtures.mjs';

// Every template by the scenario its page opens the editor with.
const SCENARIOS = JSON.parse(siteText('sim/templates.json')).templates.map((t) => t.fixture.replace(/^sim\/|\.json$/g, ''));
const words = (lang) => JSON.parse(siteText(`gen/words.${lang}.json`));
const panel = (page) => page.locator('[data-editor=words]');
const lines = (page, section = '') => panel(page).locator(`${section && `[data-words=${section}] `}[data-words-text]`).allTextContents();
const plan = (page) => page.evaluate(() => JSON.stringify(window.Alpine.$data(document.getElementById('editor')).plan));

async function open(page, lang, scenario = '') {
  await page.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/${scenario && `?template=${scenario}`}#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(panel(page)).toBeVisible();
}
async function set(page, field, value) {
  await page.locator(`[data-field="${field}"]`).fill(value);
  await page.locator(`[data-field="${field}"]`).press('Tab');
}
/** The command line's headings and sentences for the plan the editor holds now. */
async function cli(page, lang, file) {
  fs.writeFileSync(file, await plan(page));
  const run = spawnSync(process.env.GF_CLI, ['describe', file, '--lang', lang], { encoding: 'utf8' });
  expect(run.stderr).toBe('');
  const out = run.stdout.split('\n').filter(Boolean);
  return { code: run.status, heads: out.filter((l) => !l.startsWith('  - ')), lines: out.filter((l) => l.startsWith('  - ')).map((l) => l.slice(4)) };
}

// In parts of a few templates each, so that one more template lengthens no single test.
const EACH = 8;
const PARTS = Array.from({ length: Math.ceil(SCENARIOS.length / EACH) }, (_, i) => SCENARIOS.slice(i * EACH, (i + 1) * EACH));
test('the parts hold every template once', () => {
  expect(SCENARIOS.length).toBeGreaterThan(2);
  expect(PARTS.flat()).toEqual(SCENARIOS);
});

for (const lang of ['cs', 'en']) for (const [n, part] of PARTS.entries()) {
  test(`every template says in plain sentences what its plan will do, as the command line does (${lang}, ${n + 1} of ${PARTS.length})`, async ({ page }, info) => {
    test.slow();
    for (const scenario of part) {
      await open(page, lang, scenario);
      await expect(page.locator('[data-editor=auth]'), scenario).toHaveText('valid');
      const heads = await panel(page).getByRole('heading', { level: 4 }).allTextContents();
      expect(heads, scenario).toEqual(['when', 'answer', 'people', 'outage', 'effect'].map((id) => words(lang)[`say_${id}_h`]));
      const said = await lines(page);
      for (const line of said) expect(line, scenario).not.toMatch(/[{}]|undefined|null/);
      await expect(panel(page).locator('[data-words-changed]:visible'), 'nothing has changed yet').toHaveCount(0);
      await expect(panel(page).locator('[data-words-note]')).toBeHidden();
      if (process.env.GF_CLI) expect(await cli(page, lang, info.outputPath('template.plan.json')), scenario).toEqual({ code: 0, heads, lines: said });
    }
  });
}

test('an edit changes the sentence it is about and marks it', async ({ page }, info) => {
  await open(page, 'cs');
  expect((await lines(page, 'answer')).join(' ')).toContain('Na odpověď máš 7 dní.');
  await set(page, 'window.duration', '10d');
  await expect(panel(page).locator('[data-words=answer]')).toContainText('Na odpověď máš 10 dní.');
  const marked = panel(page).locator('li:has([data-words-changed]:visible)');
  // The answer's own sentence, and the least time to the effect that it is a part of.
  await expect(marked).toHaveCount(2);
  await expect(marked.first()).toContainText('změněno: Na odpověď máš 10 dní.');
  await expect(marked.last()).toContainText('změněno: Dřív než 12 dní po odeslání výzvy k tomu nemůže dojít (10 dní na tvou odpověď,');
  await set(page, 'release.hold', '48h');
  await expect(marked, 'the mark belongs to the last edit').toHaveCount(2);
  await expect(marked.first()).toContainText('Ochranná lhůta pak trvá 2 dny.');
  await expect(marked.last()).toContainText('Dřív než 13 dní po odeslání výzvy');
  if (process.env.GF_CLI) {
    const out = await cli(page, 'cs', info.outputPath('edited.plan.json'));
    expect(out.lines).toEqual(await lines(page));
  }
  // The link leads to the step the sentence is about.
  await panel(page).locator('[data-words=answer] li', { hasText: '10 dní' }).locator('[data-words-step]').click();
  await expect(page.locator('[data-node-fields=window] :focus')).toHaveCount(1);
});

test('a plan with a mistake is described as it stands, an unreadable one not at all', async ({ page }, info) => {
  await open(page, 'en');
  const promise = words('en').say_unknown_stops;
  expect(await lines(page, 'outage')).toContain(promise);
  await set(page, 'window.duration', 'P8D');
  await expect(panel(page).locator('[data-words-note]')).toHaveText(words('en').say_invalid);
  await expect(panel(page).locator('[data-words=answer]')).toContainText('You have P8D to answer.');
  expect(await lines(page, 'outage'), 'an invalid plan promises nothing').not.toContain(promise);
  if (process.env.GF_CLI) {
    const out = await cli(page, 'en', info.outputPath('broken.plan.json'));
    expect(out.code).toBe(1);
    expect(out.heads[0]).toBe(words('en').say_invalid);
    expect(out.lines).toEqual(await lines(page));
  }
  // A number the contract cannot hold: the engine reads no plan, so there is nothing to say.
  await set(page, 'quorum.threshold', '-1');
  await expect(panel(page)).toBeHidden();
  await set(page, 'quorum.threshold', '2');
  await expect(panel(page)).toBeVisible();
});

test('the preview reads on a phone and gives the command for the same sentences', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, 'cs', 'maintainer-handover');
  await expect(panel(page).locator('[data-editor=words-cli]')).toHaveText('grand-finale describe maintainer-founder.plan.json --lang cs');
  expect(await page.evaluate(() => document.scrollingElement.scrollWidth)).toBeLessThanOrEqual(390);
  const step = await panel(page).locator('[data-words-step]').first().boundingBox();
  expect(step.height).toBeGreaterThanOrEqual(44);
});

if (process.env.GF_CLI) {
  test('the command line refuses what it cannot describe', () => {
    const run = (...a) => spawnSync(process.env.GF_CLI, ['describe', ...a], { encoding: 'utf8' });
    expect(run().stderr).toContain('describe needs a plan');
    expect(run('x.json', '--lang').stderr).toContain('--lang needs cs or en');
    expect(run('x.json', '--lang', 'de').stderr).toContain("not 'de'");
    const bad = test.info().outputPath('bad.json');
    fs.writeFileSync(bad, '{');
    expect(run(bad).status).toBe(1);
    expect(run(bad).stdout).toBe('');
  });
}

// The least time to an effect (I0225): AlgoGlyph's Dijkstra kernel finds it in the engine, the
// sentence names its parts and the graph shows the route it adds up.
for (const lang of ['cs', 'en']) {
  test(`the soonest effect is shown as a route in the plan and as one sum (${lang})`, async ({ page }) => {
    const outside = [];
    page.on('request', (r) => r.url().includes('/algoglyph/') && outside.push(r.url()));
    await open(page, lang);
    const graph = page.locator('[data-editor=graph] [data-graph]');
    await page.locator('[data-editor=graph]').scrollIntoViewIfNeeded();
    await expect(graph).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 30_000 });
    await expect(graph).not.toHaveAttribute('data-traced', /./);
    const button = panel(page).getByRole('button', { name: words(lang).say_show_path });
    await expect(button, 'one sentence of this plan speaks of a route').toHaveCount(1);
    await button.click();
    const { route, at_least: total } = await page.evaluate(() => window.Alpine.$data(document.getElementById('editor')).report.inferred.soonest[0]);
    await expect(graph).toHaveAttribute('data-traced', String(route.length));
    await expect(page.locator('[data-editor=graph]')).toBeInViewport();
    expect(route.map((l) => l.at_least).filter((t) => t !== '0m'), total).toEqual(['7d', '1d', '1d']);
    expect(total).toBe('9d');
    // An edit takes the marks back: they belonged to the plan before it.
    await set(page, 'window.duration', '8d');
    await expect(graph).not.toHaveAttribute('data-traced', /./);
    const kernel = panel(page).locator('[data-words-kernel]');
    await expect(kernel).toContainText(words(lang).say_kernel);
    await expect(kernel.getByRole('link')).toHaveAttribute('href', 'https://korczis.github.io/algoglyph/#/p/dijkstra');
    expect(outside, 'the page asks AlgoGlyph for nothing').toEqual([]);
  });
}

test('a plan with a mistake promises no least time', async ({ page }) => {
  await open(page, 'en');
  await expect(panel(page).locator('[data-words-path]:visible')).toHaveCount(1);
  await set(page, 'window.duration', 'P8D');
  await expect(panel(page).locator('[data-words-note]')).toBeVisible();
  await expect(panel(page).locator('[data-words-path]:visible')).toHaveCount(0);
  await expect(panel(page).locator('[data-words-kernel]')).toBeHidden();
});
