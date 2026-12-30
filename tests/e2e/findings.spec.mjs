// A finding in the editor says where it is, what follows from it and how to repair it (I0211).
// Each case breaks the plan the way a reader can, reads the three parts, then does what the repair
// says and expects the finding to go.
import { BASE, expect, siteText, test } from './fixtures.mjs';

const words = (lang) => JSON.parse(siteText(`gen/words.${lang}.json`));
/** The editor has checked its plan in its own words: the check mark a reader sees. The page holds
 * the mark, hidden, from the start, and toContainText reads hidden text too (I0498). */
const checked = (page) => expect(page.locator('[data-editor=status]').getByText('✓')).toBeVisible();
async function open(page, lang = 'en') {
  await page.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await checked(page);
}
async function put(page, field, value) {
  await page.locator(`[data-field="${field}"]`).fill(value);
  await page.locator(`[data-field="${field}"]`).press('Tab');
}
/** The place, the consequence and the repair one finding shows. */
async function parts(page, code) {
  const li = page.locator(`[data-issue=${code}]`).first();
  await expect(li).toBeVisible();
  return { where: await li.locator('p').first().innerText(), harm: await li.locator('[data-issue-harm]').innerText(), fix: await li.locator('[data-issue-repair]').innerText() };
}

test('a mistake in a field says its place, its consequence and its repair, and the repair clears it', async ({ page }) => {
  await open(page);
  const w = words('en');
  // An error with no consequence of its own says what every error means.
  await put(page, 'window.duration', 'P8D');
  let p = await parts(page, 'bad_span');
  expect(p.where).toContain('(window)');
  expect(p.where).toContain('“P8D” is not a time.');
  expect(p.harm).toContain(w.harm_error);
  expect(p.fix).toContain('7d, 12h or 1d12h');
  await put(page, 'window.duration', '7d');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();

  // The consequence of its own, and the allowed range inside the repair.
  await put(page, 'quorum.threshold', '9');
  p = await parts(page, 'bad_threshold');
  expect(p.harm).toContain('A number nobody can reach always stops the plan.');
  const [, low, high] = /within (\d+)–(\d+)/.exec(p.fix);
  await put(page, 'quorum.threshold', high);
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
  expect(Number(low)).toBeGreaterThan(0);

  // A safeguard bypassed by a connection.
  await page.locator('[data-wires=window] summary').click();
  await page.locator('[data-field="window.on:elapsed"]').selectOption('release');
  p = await parts(page, 'unsafe_path');
  expect(p.harm).toContain('without verified silence');
  expect(p.fix).toContain('From an uncertain outcome lead only to a pause.');
  expect(page.consoleErrors).toEqual([]);
});

test('a warning says what happens although the plan still runs', async ({ page }) => {
  await open(page, 'cs');
  await put(page, 'window.duration', '8d');
  const p = await parts(page, 'unauthorized');
  expect(p.where).toContain('Tato verze plánu není platně podepsaná.');
  expect(p.harm).toContain('Co z toho plyne: Bez podpisu se jen pozastaví.');
  expect(p.fix).toContain('Jak to opravit: Podepiš plán znovu');
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=warnings]')).toBeHidden();
});

test('every finding has a repair and every one shows a consequence, with no gap in a sentence', async ({ page }) => {
  for (const lang of ['cs', 'en']) {
    const w = words(lang);
    const codes = Object.keys(w).filter((k) => k.startsWith('issue_')).map((k) => k.slice(6));
    expect(codes.length).toBeGreaterThan(55);
    expect(codes.filter((c) => !w[`fix_${c}`]), lang).toEqual([]);
    await open(page, lang);
    const told = await page.evaluate((all) => {
      const d = window.Alpine.$data(document.getElementById('editor'));
      return all.map((code) => d.explain({ code, path: 'nodes.window', message: "'x' is not in 1..=3" }, true));
    }, codes);
    for (const t of told) for (const part of ['text', 'harm', 'fix']) {
      expect(t[part], `${lang} ${t.code} ${part}`).toMatch(/\S.*[.?!]$/);
      expect(t[part], `${lang} ${t.code} ${part}`).not.toMatch(/[{}]|undefined/);
    }
  }
});

for (const [lang, place, harm, fix] of [
  ['cs', 'muj-plan.json, řádek 2: Soubor není platný JSON.', 'zůstává beze změny', 'soubor oprav a načti ho'],
  ['en', 'muj-plan.json, line 2: The file is not valid JSON.', 'stays there unchanged', 'repair the file and import it'],
]) {
  test(`a file the engine cannot read says its place, its consequence and its repair (${lang})`, async ({ page }) => {
    await open(page, lang);
    const input = page.locator('[data-editor=import]');
    const choose = (text) => input.setInputFiles({ name: 'muj-plan.json', mimeType: 'application/json', buffer: Buffer.from(text) });
    const box = page.locator('[data-editor=unread]');
    const before = await page.locator('#editor').evaluate((el) => JSON.stringify(window.Alpine.$data(el).plan));
    await expect(box).toBeHidden();
    await choose('{\n "nodes": oops }');
    let p = await parts(page, 'malformed_json');
    expect(p.where).toBe(place);
    expect(p.harm).toContain(harm);
    expect(p.fix).toContain(fix);
    await expect(box.locator('[data-issue-engine]')).toContainText('line 2');
    await expect(page.locator('[data-editor=status]')).toContainText('muj-plan.json');

    // JSON that is not a plan has no line, and the engine's own message says what it met: a value
    // of another kind, a field that is missing, or one the plan does not know.
    const changed = (change) => { const plan = JSON.parse(before); change(plan, plan.nodes.find((n) => n.id === 'window')); return JSON.stringify(plan); };
    const at = JSON.parse(before).nodes.findIndex((n) => n.id === 'window');
    const step = `, nodes[${at}] – ${words(lang).nodename_window}`;
    for (const [file, met, part] of [
      ['{"nodes": 1}', 'expected a sequence', ', nodes'],
      ['{}', 'missing field', ''],
      [changed((plan) => { plan.surprise = 1; }), 'surprise', ''],
      [changed((plan) => { plan.channels = 1; }), 'expected a sequence', ', channels'],
      [changed((plan) => { plan.channels[0].surprise = 1; }), 'surprise', ', channels[0]'],
      [changed((plan, n) => { n.spec.duration = 7; }), 'integer `7`', `${step} (window)`],
      [changed((plan, n) => { delete n.id; }), 'missing field `id`', step],
      [changed((plan) => { plan.nodes[at] = null; }), 'null', `, nodes[${at}]`],
    ]) {
      await choose(file);
      await expect(box.locator('[data-issue-engine] code')).toContainText(met);
      p = await parts(page, 'schema');
      expect(p.where).toBe(`muj-plan.json${part}: ${words(lang).issue_schema_file}`);
      expect(p.fix).toContain(fix);
      await expect(box.locator('li')).toHaveCount(1);
    }

    // A file over the engine's limit has a repair of its own.
    await choose(JSON.stringify({ text: 'x'.repeat(262144) }));
    p = await parts(page, 'too_large');
    expect(p.where).toContain(words(lang).issue_too_large);
    expect(p.fix).toContain(words(lang).fix_too_large);

    // The plan stayed, and the same file, repaired, can be chosen again.
    expect(await page.locator('#editor').evaluate((el) => JSON.stringify(window.Alpine.$data(el).plan))).toBe(before);
    expect(await input.evaluate((el) => el.value)).toBe('');
    await choose(before);
    await expect(box).toBeHidden();
    await checked(page);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a file the browser cannot read says so, and the plan in the editor stays', async ({ page }) => {
  await open(page);
  const plan = () => page.locator('#editor').evaluate((el) => JSON.stringify(window.Alpine.$data(el).plan));
  const before = await plan();
  // The file was moved or locked after it had been chosen.
  await page.evaluate(() => { Blob.prototype.text = () => Promise.reject(new Error('The file could not be read.')); });
  await page.locator('[data-editor=import]').setInputFiles({ name: 'p.json', mimeType: 'application/json', buffer: Buffer.from('{}') });
  await expect(page.locator('[data-editor=status]')).toContainText('The file could not be read.');
  await expect(page.locator('[data-editor=unread]')).toBeHidden();
  expect(await plan()).toBe(before);
});

test('an imported plan with a mistake shows the same three parts as an edited field', async ({ page }) => {
  await open(page);
  const plan = await page.locator('#editor').evaluate((el) => JSON.parse(JSON.stringify(window.Alpine.$data(el).plan)));
  plan.nodes.find((n) => n.id === 'window').spec.duration = 'P8D';
  await page.locator('[data-editor=import]').setInputFiles({ name: 'p.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(plan)) });
  const p = await parts(page, 'bad_span');
  expect(p.where).toContain('(window)');
  expect(p.harm).toContain(words('en').harm_error);
  expect(p.fix).toContain('7d, 12h or 1d12h');
  await expect(page.locator('[data-editor=unread]')).toBeHidden();
  await put(page, 'window.duration', '7d');
  await expect(page.locator('[data-editor=issues]')).toBeHidden();
});

// From a slow network the editor's parts arrive late (I0498): its check mark waits for its words,
// and a file the reader chooses while the engine still loads is not cleared by the first checks.
/** Holds back what a glob names until the test lets it come: the reader acts while it is on its way. */
async function hold(page, glob) {
  let release;
  const released = new Promise((done) => { release = done; });
  await page.route(glob, async (route) => {
    await released;
    await route.fallback();
  });
  return release;
}

test('the check mark comes with the editor\'s own words, however late they arrive', async ({ page }) => {
  const release = await hold(page, '**/gen/words.en.json');
  const asked = page.waitForRequest('**/gen/words.en.json');
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=save]')).toBeVisible();
  await asked;
  await expect(page.locator('[data-editor=status]').getByText('✓')).toBeHidden();
  release();
  await checked(page);
  const t = await page.evaluate(() => window.Alpine.$data(document.getElementById('editor'))
    .explain({ code: 'bad_algorithm', path: 'nodes.window', message: "'x' is not in 1..=3" }, true));
  expect(t.text).toBe(words('en').issue_bad_algorithm);
  expect(t.fix).toBe(words('en').fix_bad_algorithm);
});

test('a file chosen while the editor still loads its engine keeps what is said about it', async ({ page }) => {
  const release = await hold(page, '**/gf_wasm.wasm');
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  // The first plan is in the editor, so the reader can choose a file; nothing is checked yet.
  await expect(page.locator('[data-editor=save]')).toBeVisible();
  const first = await page.locator('#editor').evaluate((el) => JSON.stringify(window.Alpine.$data(el).plan));
  expect(await page.locator('#editor').evaluate((el) => window.Alpine.$data(el).report)).toBeNull();
  await page.locator('[data-editor=import]').setInputFiles({ name: 'muj-plan.json', mimeType: 'application/json', buffer: Buffer.from('{\n "nodes": oops }') });
  release();
  // The checks of the editor's first plan are over, and everything it loads has come.
  await page.locator('#editor').evaluate((el) => window.Alpine.$data(el).loaded);
  await page.waitForLoadState('networkidle');
  await expect(page.locator('[data-issue=malformed_json]')).toBeVisible();
  await expect(page.locator('[data-editor=status]')).toContainText('muj-plan.json');
  expect(await page.locator('#editor').evaluate((el) => JSON.stringify(window.Alpine.$data(el).plan))).toBe(first);
  expect(page.consoleErrors).toEqual([]);
});

test('a Save pressed while the chosen file is still being read keeps that file\'s plan', async ({ page }) => {
  const release = await hold(page, '**/gf_wasm.wasm');
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=save]')).toBeVisible();
  const kept = () => page.evaluate(() => JSON.parse(localStorage.getItem('grand-finale.editor.plan/v1') ?? 'null')?.id ?? null);
  const plan = await page.locator('#editor').evaluate((el) => JSON.parse(JSON.stringify(window.Alpine.$data(el).plan)));
  plan.id = 'chosen-by-the-reader';
  await page.locator('[data-editor=import]').setInputFiles({ name: 'mine.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(plan)) });
  await page.locator('[data-editor=save]').click();
  expect(await kept(), 'nothing is saved before the file is read').toBeNull();
  release();
  await expect.poll(kept).toBe('chosen-by-the-reader');
  expect(page.consoleErrors).toEqual([]);
});

test('a Save pressed while a file is read that is then refused saves nothing', async ({ page }) => {
  const release = await hold(page, '**/gf_wasm.wasm');
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=save]')).toBeVisible();
  await page.locator('[data-editor=import]').setInputFiles({ name: 'mine.json', mimeType: 'application/json', buffer: Buffer.from('{\n "nodes": oops }') });
  await page.locator('[data-editor=save]').click();
  release();
  await expect(page.locator('[data-issue=malformed_json]')).toBeVisible();
  const kept = () => page.evaluate(() => localStorage.getItem('grand-finale.editor.plan/v1'));
  expect(await kept()).toBeNull();
  // The refusal is over: the next Save is the reader's word about the plan in the editor.
  await page.locator('[data-editor=save]').click();
  await expect.poll(kept).not.toBeNull();
  expect(page.consoleErrors).toEqual([]);
});

/** The editor with its first plan checked, each chosen file's text held back until `give(name)`. */
async function readingByHand(page) {
  await page.addInitScript(() => {
    window.gfRead = { asked: [], give: {} };
    const text = File.prototype.text;
    File.prototype.text = function read() {
      window.gfRead.asked.push(this.name);
      return new Promise((done) => { window.gfRead.give[this.name] = done; }).then(() => text.call(this));
    };
  });
  await open(page);
  const editor = page.locator('#editor');
  const plan = await editor.evaluate((el) => JSON.parse(JSON.stringify(window.Alpine.$data(el).plan)));
  return {
    choose: (name, text = JSON.stringify({ ...plan, id: name })) => page.locator('[data-editor=import]').setInputFiles({ name, mimeType: 'application/json', buffer: Buffer.from(text) }),
    asked: () => page.evaluate(() => window.gfRead.asked),
    give: (name) => page.evaluate((n) => window.gfRead.give[n](), name),
    shown: () => editor.evaluate((el) => window.Alpine.$data(el).plan.id),
    saved: () => page.evaluate(() => JSON.parse(localStorage.getItem('grand-finale.editor.plan/v1') ?? 'null')?.id ?? null),
    save: () => page.locator('[data-editor=save]').click(),
    idle: () => expect.poll(() => editor.evaluate((el) => window.Alpine.$data(el).importing)).toBeNull(),
  };
}

for (const [name, text, kept] of [
  ['the second file\'s plan', undefined, 'second'],
  ['nothing when the second file is refused', '{\n "nodes": oops }', null],
]) {
  test(`two files chosen one after the other are read in that order, and Save keeps ${name}`, async ({ page }) => {
    const e = await readingByHand(page);
    await e.choose('first');
    await expect.poll(e.asked).toEqual(['first']);
    await e.choose('second', text);
    // The second file waits: nobody asks for it before the first has been taken and checked.
    await page.waitForTimeout(200);
    expect(await e.asked()).toEqual(['first']);
    await e.give('first');
    await expect.poll(e.asked).toEqual(['first', 'second']);
    expect(await e.shown()).toBe('first');
    await e.save();
    expect(await e.saved(), 'nothing is saved while the second file is read').toBeNull();
    await e.give('second');
    await e.idle();
    await expect.poll(e.saved).toBe(kept);
    expect(await e.shown()).toBe(kept ?? 'first');
    expect(page.consoleErrors).toEqual([]);
  });
}

test('while a chosen file is still checked, each Save keeps the plan the editor shows', async ({ page }) => {
  const e = await readingByHand(page);
  await e.choose('chosen');
  await expect.poll(e.asked).toEqual(['chosen']);
  // The check after the import is held, as on a network that still brings its words.
  await page.locator('#editor').evaluate((el) => {
    const data = window.Alpine.$data(el);
    const check = data.check;
    data.check = () => new Promise((done) => { window.gfChecked = () => { data.check = check; done(); }; });
  });
  await e.give('chosen');
  await expect.poll(e.shown).toBe('chosen');
  await e.save();
  await expect.poll(e.saved).toBe('chosen');
  // An undo after that Save leaves it alone; a change before the next Save is in it.
  const put = (id) => page.locator('#editor').evaluate((el, to) => { window.Alpine.$data(el).plan.id = to; }, id);
  await put('changed-back');
  expect(await e.saved()).toBe('chosen');
  await put('edited');
  await e.save();
  await expect.poll(e.saved).toBe('edited');
  await page.evaluate(() => window.gfChecked());
  expect(await e.saved()).toBe('edited');
});
