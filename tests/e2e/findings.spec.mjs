// A finding in the editor says where it is, what follows from it and how to repair it (I0211).
// Each case breaks the plan the way a reader can, reads the three parts, then does what the repair
// says and expects the finding to go.
import { BASE, expect, siteText, test } from './fixtures.mjs';

const words = (lang) => JSON.parse(siteText(`gen/words.${lang}.json`));
async function open(page, lang = 'en') {
  await page.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=status]')).toContainText('✓');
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
