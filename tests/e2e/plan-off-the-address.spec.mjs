// A plan never enters the address (I0496). A plan may be private: the console of the API page and
// the editor keep it in the page and in this browser's storage, never in the URL, where it would
// reach the history, a shared link or a server log. A plan carrying a unique marker is checked in
// the console and imported into the editor, in both languages; every address the page writes
// (pushState, replaceState, navigation) is recorded, and none may carry the marker. The same check
// run on a console that keeps `plan` in its address must find it, or the check proves nothing.
// A plan written encoded (base64, compressed) would not show the marker, so no query value or hash
// of a recorded address may be longer than LONGEST either: a plan does not fit in it.
import fs from 'node:fs';
import { BASE, LIVE, expect, fileFor, test } from './fixtures.mjs';

const MARKER = 'private-marker-q7x3';
const LONGEST = 200;
const KEY = 'grand-finale.editor.plan/v1';
const PAGES = { cs: { api: 'api/', editor: 'simulace/#editor' }, en: { api: 'en/api/', editor: 'en/simulate/#editor' } };

/** Records every address the page writes, from its first script on. */
async function recordAddresses(page) {
  await page.addInitScript(() => {
    window.gfAddresses = [location.href];
    for (const name of ['pushState', 'replaceState']) {
      const original = history[name].bind(history);
      history[name] = (state, title, url) => {
        const r = original(state, title, url);
        window.gfAddresses.push(location.href);
        return r;
      };
    }
  });
  const seen = [];
  page.on('framenavigated', (f) => { if (f === page.mainFrame()) seen.push(f.url()); });
  return async () => [...seen, ...(await page.evaluate(() => window.gfAddresses)), page.url()];
}

/** Checks a plan with the marker in the console, then imports it into the editor. */
async function useThePlan(page, lang) {
  await page.goto(BASE + PAGES[lang].api);
  const box = page.locator('[data-tool="validate_plan"]');
  await box.locator('[data-sample]').click();
  const area = box.locator('textarea');
  await expect(area).toHaveValue(/"grand-finale\.plan\/v1"/);
  const plan = JSON.parse(await area.inputValue());
  plan.id = MARKER;
  await area.fill(JSON.stringify(plan, null, 2));
  await box.locator('[data-run]').click();
  await expect(box.locator('[data-result]')).toBeVisible();

  await page.goto(BASE + PAGES[lang].editor);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  // The editor has begun its first plan: only then can a reader see the button that chooses a file.
  await expect(page.locator('[data-editor=save]')).toBeVisible();
  await page.locator('[data-editor=import]').setInputFiles({ name: 'mine.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(plan)) });
  // Save waits for the file being read, so it is pressed at once, as a reader may.
  await page.locator('[data-editor=save]').click();
  // the editor really holds the plan: its saved copy carries the marker (a refused import would not)
  await expect.poll(() => page.evaluate((k) => localStorage.getItem(k) ?? '', KEY)).toContain(MARKER);
  return plan;
}

for (const lang of ['cs', 'en']) {
  test(`a plan checked in the console and kept in the editor never enters the address (${lang})`, async ({ page }) => {
    const addresses = await recordAddresses(page);
    await useThePlan(page, lang);
    const all = await addresses();
    expect(all.length).toBeGreaterThan(2);
    expect(all.some((u) => /[?&]tool=validate_plan/.test(u)), 'the console wrote its call into the address').toBe(true);
    expect(all.filter((u) => decodeURIComponent(u).includes(MARKER))).toEqual([]);
    const parts = (u) => { const url = new URL(u); return [...url.searchParams.values(), url.hash]; };
    expect(all.flatMap(parts).filter((v) => v.length > LONGEST), 'no address part long enough to hold a plan').toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the check finds a plan a console puts into the address', async ({ page }) => {
  let mutated = false;
  await page.route(/\/js\/gf-console\.js(\?.*)?$/, async (route) => {
    // the build's console (live: production's), served without the line that keeps the plan out
    const text = LIVE ? await (await route.fetch()).text() : fs.readFileSync(fileFor(route.request().url()), 'utf8');
    const body = text.replace('.filter(([k]) => !documents.includes(k))', '');
    mutated = body !== text;
    await route.fulfill({ status: 200, contentType: 'text/javascript', body });
  });
  const addresses = await recordAddresses(page);
  await useThePlan(page, 'en');
  expect(mutated, 'the console was served without its guard').toBe(true);
  expect((await addresses()).some((u) => decodeURIComponent(u).includes(MARKER))).toBe(true);
  page.consoleErrors.length = 0;
});
