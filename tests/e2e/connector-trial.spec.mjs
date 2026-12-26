// A connector tried for real (I0512, ADR 0027). The test is the reader's mail application: it takes
// the message the page hands over and brings an answer back. What the page says comes from
// registry/site.toml, and the verdict from the engine in the browser.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const UI = parse(readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8')).ui;
const PAGES = { cs: 'konektory/detekce/potvrzeni-e-mailem/', en: 'en/connectors/detection/email-check-in/' };
const verdict = (page) => page.locator('[data-trial-verdict]');

/** The page with a mail application that keeps what it is given. */
async function open(page, lang) {
  await page.addInitScript(() => {
    window.__mail = [];
    document.addEventListener('click', (e) => {
      const a = e.target.closest('a[href^="mailto:"]');
      if (a) { e.preventDefault(); window.__mail.push(a.href); }
    }, true);
  });
  await page.goto(BASE + PAGES[lang]);
}
/** One action, and the message that left the page. */
async function start(page) {
  const before = await page.evaluate(() => window.__mail.length);
  await page.locator('[data-trial-start]').click();
  await expect.poll(() => page.evaluate(() => window.__mail.length)).toBe(before + 1);
  const mail = new URL(await page.evaluate(() => window.__mail.at(-1)));
  expect(mail.pathname, 'the page names no recipient').toBe('');
  const [subject, body] = ['subject', 'body'].map((k) => mail.searchParams.get(k));
  return { subject, body, code: body.match(/\b[0-9a-f]{10}\b/)[0] };
}
async function answer(page, text, outcome) {
  await page.locator('#trial-answer').fill(text);
  await page.locator('[data-trial-judge]').click();
  await expect(verdict(page)).toHaveAttribute('data-outcome', outcome);
}

for (const [lang, ui] of Object.entries({ cs: UI.cs, en: UI.en })) for (const width of [390, 1280]) {
  test(`email ${lang} ${width}: a challenge leaves by mail and its answer is read`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    const asked = [];
    page.on('request', (r) => asked.push(r.url() + (r.postData() || '')));
    await open(page, lang);
    const first = await start(page);
    expect(first.subject).toBe(ui.ctrial_email_subject);
    await expect(page.locator('[data-trial-message]')).toContainText(first.code);

    await answer(page, 'OK', 'refused');
    await expect(page.locator('[data-trial-reason]')).toHaveText(ui.ctrial_rule_no_code);
    await answer(page, 'ffffffffff', 'refused');
    await expect(page.locator('[data-trial-reason]')).toHaveText(ui.ctrial_rule_bad_code);
    await answer(page, `Ano.\n\n> ${first.body.replaceAll('\n', '\n> ')}`, 'confirmed');
    await expect(verdict(page)).toContainText(ui.ctrial_outcome_confirmed);
    for (const s of ['provider_signature', 'sender_domain', 'account']) {
      await expect(page.locator('[data-trial-skipped]')).toContainText(ui[`ctrial_skip_${s}`]);
    }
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

test('an answer after the window is late, and says so', async ({ page }) => {
  await page.clock.install();
  await open(page, 'en');
  const { code } = await start(page);
  await page.clock.setSystemTime(Date.now() + 7 * 24 * 3600e3 + 60e3);
  await answer(page, code, 'late');
  await expect(page.locator('[data-trial-reason]')).toHaveText(UI.en.ctrial_rule_late);
  await page.clock.setSystemTime(Date.now() + 9 * 24 * 3600e3);
  await answer(page, code, 'late');
  await expect(page.locator('[data-trial-reason]')).toHaveText(UI.en.ctrial_rule_window_over);
});

test('a trial that cannot load says so and is tried again', async ({ page }) => {
  await open(page, 'cs');
  await page.route('**/gen/form/plans.json', (r) => r.fulfill({ status: 503, body: '' }));
  await page.locator('[data-trial-start]').click();
  await expect(page.locator('[data-trial-failed]')).toBeVisible();
  await page.unroute('**/gen/form/plans.json');
  await start(page);
  await expect(page.locator('[data-trial-failed]')).toBeHidden();
});
