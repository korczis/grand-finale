// Connectors tried for real (I0512, ADR 0027). The test is the reader's application: it takes the
// message the page hands over and brings an answer back. Which connectors have a trial is read from
// the built pages, what a page says from registry/site.toml, and the verdict from the engine.
import { readdirSync, readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, expect, ROOT, siteText, test } from './fixtures.mjs';

const UI = parse(readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8')).ui;
const DIR = path.join(ROOT, 'modules/connectors');
const SECTION = { detection: ['konektory/detekce', 'en/connectors/detection'], release: ['konektory/predani', 'en/connectors/release'] };
const BUILT = readdirSync(DIR, { withFileTypes: true }).filter((d) => d.isDirectory() && d.name !== 'shared').map((d) => {
  const m = parse(readFileSync(path.join(DIR, d.name, 'module.toml'), 'utf8'));
  return { id: d.name, cs: `${SECTION[m.family][0]}/${m.slug_cs}/`, en: `${SECTION[m.family][1]}/${m.slug_en}/` };
}).map((c) => ({ ...c, html: siteText(`${c.cs}index.html`) })).filter((c) => c.html.includes('data-connector-form'));
const TRIED = BUILT.filter((c) => c.html.includes('data-connector-trial='));
const UNTRIED = BUILT.filter((c) => c.html.includes('data-connector-untried'));
const FILES = TRIED.filter((c) => c.html.includes('data-trial-digest'));
const SIGNED = TRIED.filter((c) => !c.html.includes('data-trial-message'));
const NOTICES = TRIED.filter((c) => c.cs.startsWith(SECTION.release[0]) && !FILES.includes(c));
const BY_MESSAGE = TRIED.filter((c) => !SIGNED.includes(c) && !NOTICES.includes(c) && !FILES.includes(c));
const ATTESTS = ['trusted-friend-attestation', 'emergency-contact', 'independent-witness'];
/** The application each connector's message goes to; one without is handed to the share sheet. */
const OPENS = { 'email-check-in': 'mailto:', 'sms-check-in': 'sms:', 'telegram-bot': 'tg:', 'email-message': 'mailto:', 'sms-retrieval-notice': 'sms:' };
const EMAIL = TRIED.find((c) => c.id === 'email-check-in');
const SHARED = BY_MESSAGE.find((c) => !OPENS[c.id]);
const verdict = (page) => page.locator('[data-trial-verdict]');

/** The page with applications that keep what they are given; `share` is what the sheet answers. */
async function open(page, url, share = 'ok') {
  await page.addInitScript((answer) => {
    window.__sent = [];
    document.addEventListener('click', (e) => {
      const a = e.target.closest('[data-trial-link]');
      if (a) { e.preventDefault(); window.__sent.push(a.href); }
    }, true);
    navigator.share = async ({ text }) => {
      if (answer !== 'ok') throw new DOMException('no', answer);
      window.__sent.push(text);
    };
  }, share);
  await page.goto(BASE + url);
}
/** One action, and the message that left the page. */
async function start(page) {
  const before = await page.evaluate(() => window.__sent.length);
  await page.locator('[data-trial-start]').click();
  await expect.poll(() => page.evaluate(() => window.__sent.length)).toBe(before + 1);
  const sent = await page.evaluate(() => window.__sent.at(-1));
  const link = /^[a-z]+:/.test(sent) ? new URL(sent.replace('sms:?&', 'sms:?')) : null;
  const body = link ? link.searchParams.get('body') || link.searchParams.get('text') : sent;
  return { sent, subject: link?.searchParams.get('subject'), body, code: body.match(/\b[0-9a-f]{10}\b/)?.[0] };
}
async function answer(page, text, outcome) {
  await page.locator('#trial-answer').fill(text);
  await page.locator('[data-trial-judge]').click();
  await expect(verdict(page)).toHaveAttribute('data-outcome', outcome);
}

test('every built connector is tried for real, or says why it cannot be', () => {
  expect(BUILT.length).toBeGreaterThan(0);
  for (const c of BUILT) expect(TRIED.includes(c), c.id).not.toBe(UNTRIED.includes(c));
});

// One page a test: all of them in one do not fit its time limit on a slow machine.
for (const c of UNTRIED) for (const lang of ['cs', 'en']) {
  test(`${c.id} ${lang}: the page says why it cannot be tried`, async ({ page }) => {
    const own = parse(readFileSync(path.join(DIR, c.id, 'module.toml'), 'utf8'));
    await page.goto(BASE + c[lang]);
    const why = page.locator('[data-connector-untried]');
    await expect(why).toContainText(UI[lang].ctrial_untried_title);
    await expect(why).toContainText(own[lang].untried);
  });
}

for (const c of FILES) for (const lang of ['cs', 'en']) for (const width of [390, 1280]) {
  test(`${c.id} ${lang} ${width}: the file the connector would publish is saved, and one changed character is found`, async ({ page }) => {
    const ui = UI[lang];
    const reason = page.locator('[data-trial-reason]');
    await page.setViewportSize({ width, height: 844 });
    const asked = [];
    page.on('request', (r) => asked.push(r.url() + (r.postData() || '')));
    await page.goto(BASE + c[lang]);
    const make = async () => {
      const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('[data-trial-start]').click()]);
      return { name: saved.suggestedFilename(), bytes: readFileSync(await saved.path()) };
    };
    const bring = async (bytes, outcome) => {
      await page.locator('#trial-file').setInputFiles({ name: 'back', mimeType: 'text/plain', buffer: bytes });
      await expect(verdict(page)).toHaveAttribute('data-outcome', outcome);
    };
    const first = await make();
    expect(first.name).toMatch(new RegExp(`^${c.id}\\.(html|json|txt)$`));
    await expect(page.locator('[data-trial-digest]')).toHaveText(createHash('sha256').update(first.bytes).digest('hex'));
    await expect(page.locator('[data-trial-message]')).toContainText('plan trial-');

    await bring(first.bytes, 'confirmed');
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_file_whole);
    await expect(reason).toHaveText(ui.ctrial_rule_file_whole);
    await expect(page.locator('[data-trial-skipped]')).toContainText(ui.ctrial_skip_file_published);
    const changed = Buffer.from(first.bytes);
    changed[changed.length - 1] ^= 1;
    await bring(changed, 'refused');
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_file_changed);
    await expect(reason).toHaveText(ui.ctrial_rule_file_changed);
    await expect(page.locator('[data-connector-trial]')).not.toContainText('missing ui.');
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

    // another trial makes another file; closing the picker without a choice changes nothing
    const second = await make();
    await bring(first.bytes, 'refused');
    await page.locator('#trial-file').dispatchEvent('change');
    await bring(second.bytes, 'confirmed');
    const id = second.bytes.toString().match(/trial-[0-9a-f]{32}/)[0];
    const kept = await page.evaluate(() => location.href + JSON.stringify({ ...localStorage, ...sessionStorage }));
    expect(kept + asked.join(' ')).not.toContain(id);
  });
}

for (const c of BY_MESSAGE) for (const lang of ['cs', 'en']) for (const width of [390, 1280]) {
  test(`${c.id} ${lang} ${width}: a challenge leaves in the reader's application and its answer is read`, async ({ page }) => {
    const ui = UI[lang];
    await page.setViewportSize({ width, height: 844 });
    const asked = [];
    page.on('request', (r) => asked.push(r.url() + (r.postData() || '')));
    await open(page, c[lang]);
    const first = await start(page);
    if (OPENS[c.id]) expect(first.sent, 'the page names no recipient').toMatch(new RegExp(`^${OPENS[c.id]}(//msg_url)?\\?`));
    if (c.id === 'telegram-bot') expect(new URL(first.sent).searchParams.get('url')).toBe(page.url());
    if (c === EMAIL) expect(first.subject).toBe(ui.ctrial_subject);
    await expect(page.locator('[data-trial-message]')).toContainText(first.code);

    await answer(page, 'OK', 'refused');
    await expect(page.locator('[data-trial-reason]')).toHaveText(ui.ctrial_rule_no_code);
    await answer(page, 'ffffffffff', 'refused');
    await expect(page.locator('[data-trial-reason]')).toHaveText(ui.ctrial_rule_bad_code);
    await answer(page, `Ano.\n\n> ${first.body.replaceAll('\n', '\n> ')}`, 'confirmed');
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_confirmed);
    await expect(page.locator('[data-trial-reason]')).toHaveText(ui.ctrial_rule_confirmed);
    await expect(page.locator('[data-trial-skipped]')).toContainText(ui.ctrial_skip_account);
    await expect(page.locator('[data-connector-trial]')).not.toContainText('missing ui.');
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

    // a second trial has its own challenge, and the first one's answer is refused by it
    const second = await start(page);
    expect(second.code).not.toBe(first.code);
    await expect(page.locator('#trial-answer')).toHaveValue('');
    await answer(page, first.code, 'refused');

    // nothing of it is in the address, the storage or a request
    const kept = await page.evaluate(() => location.href + JSON.stringify({ ...localStorage, ...sessionStorage }));
    for (const { code } of [first, second]) expect(kept + asked.join(' ')).not.toContain(code);
  });
}

for (const c of SIGNED) for (const lang of ['cs', 'en']) for (const width of [390, 1280]) {
  test(`${c.id} ${lang} ${width}: a key made in the browser signs the challenge, and one changed character is refused`, async ({ page }) => {
    const ui = UI[lang];
    const reason = page.locator('[data-trial-reason]');
    const field = page.locator('#trial-answer');
    await page.setViewportSize({ width, height: 844 });
    const asked = [];
    page.on('request', (r) => asked.push(r.url() + (r.postData() || '')));
    await open(page, c[lang]);
    await page.locator('[data-trial-start]').click();
    await expect(field).toHaveValue(/"signature":"[0-9a-f]{128}"/);
    const signed = await field.inputValue();
    await page.locator('[data-trial-judge]').click();
    await expect(verdict(page)).toHaveAttribute('data-outcome', 'confirmed');
    const attests = ATTESTS.includes(c.id);
    await expect(reason).toHaveText(attests ? ui.ctrial_rule_attested : ui.ctrial_rule_signed_confirmed);
    await expect(verdict(page)).toContainText(attests ? ui.ctrial_outcome_attested_confirmed : ui.ctrial_outcome_confirmed);
    await expect(page.locator('[data-trial-skipped]')).toContainText(attests ? ui.ctrial_skip_friend_key : ui.ctrial_skip_own_key);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

    await answer(page, signed.replace(/.(?="\}$)/, (d) => (d === '0' ? '1' : '0')), 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_bad_signature);
    await answer(page, signed.replace('"nonce"', '"once"'), 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_malformed);
    if (c.id === 'git-signed-commit') {
      await answer(page, signed.split('\n')[0], 'refused');
      await expect(reason).toHaveText(ui.ctrial_rule_no_answer);
    }
    // another trial has another key and another challenge
    await page.locator('[data-trial-start]').click();
    await expect(field).toHaveValue(/"signature"/);
    expect(await field.inputValue()).not.toBe(signed);
    await answer(page, signed, 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_other);
    await expect(page.locator('[data-connector-trial]')).not.toContainText('missing ui.');

    const signature = signed.match(/[0-9a-f]{128}/)[0];
    const kept = await page.evaluate(() => location.href + JSON.stringify({ ...localStorage, ...sessionStorage }));
    expect(kept + asked.join(' ')).not.toContain(signature);
  });
}

for (const c of NOTICES) for (const lang of ['cs', 'en']) for (const width of [390, 1280]) {
  test(`${c.id} ${lang} ${width}: the connector's own message leaves, and only the whole of it has arrived`, async ({ page }) => {
    const ui = UI[lang];
    const reason = page.locator('[data-trial-reason]');
    await page.setViewportSize({ width, height: 844 });
    const asked = [];
    page.on('request', (r) => asked.push(r.url() + (r.postData() || '')));
    await open(page, c[lang]);
    const first = await start(page);
    const id = (m) => m.body.match(/trial-([0-9a-f]{32})/)[1];
    if (OPENS[c.id]) expect(first.sent, 'the page names no recipient').toMatch(new RegExp(`^${OPENS[c.id]}\\?`));
    if (c.id === 'email-message') expect(first.subject).toMatch(/: notify$/);
    expect(first.body).toContain(ui.ctrial_notice_body);
    await expect(page.locator('[data-trial-message]')).toHaveText(first.body);

    await answer(page, first.body.slice(0, -12), 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_notice_changed);
    await answer(page, 'OK', 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_notice_other);
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_notice_refused);
    await answer(page, `> ${first.body.replace(' (', '\n> (')}`, 'confirmed');
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_notice_confirmed);
    await expect(reason).toHaveText(ui.ctrial_rule_notice_whole);
    await expect(page.locator('[data-trial-skipped]')).toContainText(ui.ctrial_skip_notice_conditions);
    await expect(page.locator('[data-trial-judge]')).toHaveText(ui.ctrial_notice_judge);
    await expect(page.locator('[data-connector-trial]')).not.toContainText('missing ui.');
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

    // another trial has a message of its own
    const second = await start(page);
    expect(id(second)).not.toBe(id(first));
    await answer(page, first.body, 'refused');
    await expect(reason).toHaveText(ui.ctrial_rule_notice_other);
    const kept = await page.evaluate(() => location.href + JSON.stringify({ ...localStorage, ...sessionStorage }));
    for (const m of [first, second]) expect(kept + asked.join(' ')).not.toContain(id(m));
  });
}

test('a browser without Ed25519 says so', async ({ page }) => {
  await open(page, SIGNED[0].cs);
  await page.evaluate(() => { crypto.subtle.generateKey = async () => { throw new DOMException('no', 'NotSupportedError'); }; });
  await page.locator('[data-trial-start]').click();
  await expect(page.locator('[data-trial-unsupported]')).toHaveText(UI.cs.ctrial_unsupported);
  await expect(page.locator('[data-trial-open]')).toBeHidden();
});

test('where the browser cannot share, the challenge is copied; a closed sheet copies nothing', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, SHARED.cs, 'NotAllowedError');
  await page.locator('[data-trial-start]').click();
  await expect(page.locator('[data-trial-copied]')).toHaveText(UI.cs.ctrial_copied);
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  await answer(page, copied, 'confirmed');
  await page.evaluate(() => { navigator.share = async () => { throw new DOMException('closed', 'AbortError'); }; });
  await page.locator('[data-trial-share]').click();
  await expect(page.locator('[data-trial-copied]')).toHaveText('');
});

test('an answer after the window is late, and says so', async ({ page }) => {
  await page.clock.install();
  await open(page, EMAIL.en);
  const { code } = await start(page);
  await page.clock.setSystemTime(Date.now() + 7 * 24 * 3600e3 + 60e3);
  await answer(page, code, 'late');
  await expect(page.locator('[data-trial-reason]')).toHaveText(UI.en.ctrial_rule_late);
  await page.clock.setSystemTime(Date.now() + 9 * 24 * 3600e3);
  await answer(page, code, 'late');
  await expect(page.locator('[data-trial-reason]')).toHaveText(UI.en.ctrial_rule_window_over);
});

test('a trial that cannot load says so and is tried again', async ({ page }) => {
  await open(page, EMAIL.cs);
  await page.route('**/gen/form/plans.json', (r) => r.fulfill({ status: 503, body: '' }));
  await page.locator('[data-trial-start]').click();
  await expect(page.locator('[data-trial-failed]')).toBeVisible();
  await page.unroute('**/gen/form/plans.json');
  await start(page);
  await expect(page.locator('[data-trial-failed]')).toBeHidden();
});
