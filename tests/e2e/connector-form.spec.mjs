// The configuration form of the connectors (I0507): one component for every built connector, made
// from the settings in its folder and judged by the engine in the browser. Which connectors have a
// form, what they ask for and what each refusal says is read from the same folders, never typed.
import { readdirSync, readFileSync, existsSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, expect, ROOT, serveBuild, siteText, test } from './fixtures.mjs';

const DIR = path.join(ROOT, 'modules/connectors');
const toml = (...p) => parse(readFileSync(path.join(DIR, ...p), 'utf8'));
const ALL = readdirSync(DIR).filter((d) => existsSync(path.join(DIR, d, 'module.toml')));
const BUILT = ALL.filter((id) => existsSync(path.join(DIR, id, 'config.toml')));
const SHARED = toml('shared', 'config.toml');
const UI = parse(readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8')).ui;
const PLANS = JSON.parse(siteText('gen/form/plans.json'));
const HOST_ACCEPTS = new Map(JSON.parse(siteText('data/connectors.json')).connectors.map((c) => [c.id, c.contract?.host_accepts]));

/** A connector's settings, the shared ones filled in. */
function settings(id) {
  const c = toml(id, 'config.toml');
  const own = Object.entries(c.setting || {});
  return [...own, ...(c.uses || []).map((n) => [n, { ...SHARED.setting[n], required: !(c.optional || []).includes(n) }])];
}
const SECTION = { detection: ['konektory/detekce', 'en/connectors/detection'], release: ['konektory/predani', 'en/connectors/release'] };
function url(id, lang) {
  const m = toml(id, 'module.toml');
  return `${SECTION[m.family][lang === 'cs' ? 0 : 1]}/${lang === 'cs' ? m.slug_cs : m.slug_en}/`;
}
const form = (page) => page.locator('[data-connector-form]');
const verdict = (page) => page.locator('[data-form-verdict]');
const state = (page, s) => expect(verdict(page)).toHaveAttribute('data-state', s);
const field = (page, name) => page.locator(`[data-form-field="${name}"]`);
const open = async (page, id, lang = 'cs') => {
  await page.goto(BASE + url(id, lang));
  await form(page).scrollIntoViewIfNeeded();
  await expect(page.locator('#cf-plan option').first()).toBeAttached();
};
const byKind = (kind) => BUILT.find((id) => settings(id).some(([, s]) => s.kind === kind));
const family = (f) => (id) => toml(id, 'module.toml').family === f;

for (const id of BUILT) {
  test(`${id}: every setting is asked for, and the example fill passes the engine`, async ({ page }) => {
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await open(page, id);
    for (const [name, s] of settings(id)) {
      await expect(field(page, name)).toContainText(s.cs.label);
      await expect(field(page, name)).toContainText(s.cs.help);
    }
    await state(page, 'waiting');
    await page.locator('[data-form-fill]').click();
    await state(page, 'ok');
    // One a host refuses to run is never said to be accepted by a host.
    await expect(verdict(page)).toContainText(HOST_ACCEPTS.get(id) ? UI.cs.cform_ok : UI.cs.cform_ok_simulator);
    const binding = JSON.parse(await page.locator('[data-form-result]').innerText());
    expect(binding.connector).toBe(id);
    for (const [name, s] of settings(id)) {
      if (s.kind === 'secret') expect(binding.settings[name]).toMatch(/^secret:/);
      if (s.required) expect(binding.settings[name], name).toBeTruthy();
    }
    for (const at of Object.values(binding.recipients)) expect(at).toMatch(/^secret:/);
    expect(errors).toEqual([]);
  });
}

// Read from the built pages: sixty pages in two languages are too many for one page to visit.
test('only a built connector has a form', () => {
  for (const id of ALL) for (const lang of ['cs', 'en']) {
    expect(siteText(`${url(id, lang)}index.html`).includes('data-connector-form='), `${id} ${lang}`).toBe(BUILT.includes(id));
  }
});

test('without JavaScript the settings, the rules and the tested examples are readable', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  await serveBuild(context);
  const page = await context.newPage();
  const id = byKind('secret');
  await page.goto(BASE + url(id, 'en'));
  await page.locator('[data-form-rules] summary').click();
  await expect(page.locator('[data-form-rules]')).toContainText('fn check(c)');
  await expect(page.locator('[data-form-case]')).toHaveCount(toml(id, 'config.toml').case.length);
  await expect(page.locator('[data-form-noscript]')).toHaveText(UI.en.cform_noscript);
  await context.close();
});

for (const lang of ['cs', 'en']) {
  test(`what is missing or wrong is said beside its field (${lang})`, async ({ page }) => {
    const id = BUILT.filter(family('release')).find((x) => settings(x).some(([, s]) => s.kind === 'secret' && s.required) && !['blog-post'].includes(x));
    const [name, s] = settings(id).find(([, x]) => x.kind === 'secret' && x.required);
    await open(page, id, lang);
    const input = page.locator(`#cf-${name}`);
    await input.fill('a');
    await expect(verdict(page)).not.toHaveAttribute('data-state', 'waiting');
    await input.fill('');
    await expect(field(page, name).locator('[data-form-problem]')).toHaveText(UI[lang].cproblem_required);
    await expect(input).toHaveAttribute('aria-invalid', 'true');
    await input.fill('není to jméno');
    await expect(field(page, name).locator('[data-form-problem]')).toHaveText(UI[lang].cproblem_secret_ref);
    await expect(verdict(page)).toContainText(`${s[lang].label}: ${UI[lang].cproblem_secret_ref}`);
    await page.locator('[data-form-fill]').click();
    await state(page, 'ok');
    await page.locator('[data-form-clear]').click();
    await state(page, 'waiting');
    await expect(input).toHaveValue('');
  });
}

test('a connector\'s own rule refuses in the browser, in its own words', async ({ page }) => {
  const id = BUILT.find((x) => settings(x).some(([n]) => n === 'prefix'));
  await open(page, id);
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
  await page.locator('#cf-prefix').fill('x'.repeat(150));
  await expect(field(page, 'prefix').locator('[data-form-problem]')).toHaveText(SHARED.refusal.prefix_long.cs);
  await expect(page.locator('[data-form-result]')).toBeHidden();
});

test('an ownership goes to one successor, and only for a resource a plan can name', async ({ page }) => {
  await open(page, 'repository-succession', 'en');
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
  const who = field(page, 'recipients');
  await expect(who.locator('input[type=checkbox]:checked')).toHaveCount(1);
  await who.locator('input[type=checkbox]').nth(1).check();
  await who.locator('input[type=text]').nth(1).fill('second-successor');
  await expect(who.locator(':scope > [data-form-problem]')).toHaveText(SHARED.refusal.one_successor.en);
  await who.locator('input[type=checkbox]').nth(1).uncheck();
  await state(page, 'ok');
  await page.locator('#cf-resource').fill('My repository');
  await expect(field(page, 'resource').locator('[data-form-problem]')).toHaveText(SHARED.refusal.resource_name.en);
});

test('people chosen for a message each need the name of their address', async ({ page }) => {
  await open(page, 'email-message');
  const who = field(page, 'recipients');
  await who.locator('input[type=checkbox]').first().check();
  await expect(who.locator('[data-form-problem]').first()).toHaveText(UI.cs.cproblem_secret_ref);
  await who.locator('input[type=text]').first().fill('editor-mail');
  await expect(who.locator('[data-form-problem]').first()).toBeHidden();
  await who.locator('input[type=checkbox]').first().uncheck();
  await expect(who.locator(':scope > [data-form-problem]')).toHaveText(UI.cs.cproblem_recipients_missing);
});

test('another plan offers its own channels and people, and a plan of the reader\'s own is judged here', async ({ page }) => {
  await open(page, 'signed-webhook');
  const boxes = field(page, 'channels').locator('input[type=checkbox]');
  const signed = (p) => p.channels.filter((c) => (c.proof || 'code') === 'signature').length;
  const other = PLANS.find((p) => signed(p) === 0);
  await expect(boxes).toHaveCount(signed(PLANS.find((p) => signed(p) > 0)));
  await page.locator('#cf-plan').selectOption(other.id);
  await expect(boxes).toHaveCount(0);
  await expect(field(page, 'channels')).toContainText(UI.cs.cform_channels_none);
  await state(page, 'bad');
  const file = page.locator('[data-form-plan-file]');
  const send = (name, text) => file.setInputFiles({ name, mimeType: 'application/json', buffer: Buffer.from(text) });
  await send('broken.json', '{');
  await expect(page.locator('[data-form-plan-bad]')).toBeVisible();
  await send('wrong.json', '{"id":"x"}');
  await expect(page.locator('[data-form-plan-bad]')).toBeVisible();
  await file.setInputFiles([]);
  const own = { ...PLANS.find((p) => signed(p) > 0), title: 'My own plan' };
  await send('own.json', JSON.stringify(own));
  await expect(page.locator('[data-form-plan-bad]')).toBeHidden();
  await expect(page.locator('#cf-plan')).toHaveValue(own.id);
  await expect(page.locator('#cf-plan option:checked')).toHaveText('My own plan');
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
});

for (const lang of ['cs', 'en']) {
  test(`the example plans are offered by their names in the reader's language (${lang})`, async ({ page }) => {
    await open(page, 'emergency-escalation', lang);
    const names = await page.locator('#cf-plan option').allTextContents();
    expect(names).toHaveLength(PLANS.length);
    expect(new Set(names).size).toBe(names.length);
    for (const p of PLANS) expect(names, p.id).not.toContain(p.title);
    expect(names).toContain(UI[lang].cform_plan_walk_home);
  });

  test(`emergency escalation never promises a message of the reader's own (${lang})`, async ({ page }) => {
    await page.goto(BASE + url('emergency-escalation', lang));
    const own = toml('emergency-escalation', 'module.toml')[lang];
    await expect(page.locator('main')).toContainText(own.who);
    // Its own words only: the cards of related connectors below speak of their own messages.
    expect(JSON.stringify(own)).not.toMatch(/napsal předem|předem napsan|you wrote for them|prewritten/i);
  });
}

test('the finished configuration is copied and downloaded, and nothing is sent', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const sent = [];
  await open(page, byKind('secret'));
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
  page.on('request', (r) => { if (!r.url().startsWith('blob:')) sent.push(r.url()); });
  const result = page.locator('[data-form-result]');
  // The frame every code box of the site has carries the copy button.
  await form(page).getByRole('button', { name: 'Kopírovat kód (json)' }).click();
  expect(JSON.parse(await page.evaluate(() => navigator.clipboard.readText()))).toEqual(JSON.parse(await result.innerText()));
  const [file] = await Promise.all([page.waitForEvent('download'), page.locator('[data-form-download]').click()]);
  expect(file.suggestedFilename()).toMatch(/\.binding\.json$/);
  expect(sent).toEqual([]);
});

test('plans or an engine that do not load are said, and the next try works', async ({ page }) => {
  const id = byKind('secret');
  let down = true;
  await page.route('**/gen/form/plans.json', (r) => (down ? r.fulfill({ status: 503 }) : r.fallback()));
  await page.goto(BASE + url(id, 'cs'));
  await form(page).scrollIntoViewIfNeeded();
  await state(page, 'failed');
  await page.locator('[data-form-fill]').click();
  await state(page, 'failed');
  down = false;
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
  await page.evaluate(() => { window.gfEngine = () => Promise.reject(new Error('gone')); });
  await page.locator('[data-form-clear]').click();
  await page.locator('#cf-plan').selectOption({ index: 1 });
  await state(page, 'failed');
});

test('on a phone the form fits and every control is big enough to touch', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, byKind('list') || BUILT[0]);
  await page.locator('[data-form-fill]').click();
  await state(page, 'ok');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  const small = await form(page).evaluate((f) => [...f.querySelectorAll('button, select, input[type=text], label:has(input[type=checkbox]), summary')]
    .filter((e) => e.offsetParent && e.getBoundingClientRect().height < 44).map((e) => e.outerHTML.slice(0, 120)));
  expect(small).toEqual([]);
});

test('the text of a select never runs under its arrow', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, BUILT[0]);
  const room = await page.locator('#cf-plan').evaluate((e) => parseFloat(getComputedStyle(e).paddingInlineEnd));
  expect(room).toBe(40);
});
