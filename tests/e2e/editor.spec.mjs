// The plan editor: load the reference plan, save, reload, edit (the signature goes stale),
// re-sign with the public test key, simulate, export and import; bad input is reported.
import fs from 'node:fs';
import { BASE, expect, test } from './fixtures.mjs';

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

test('the engine failing is reported in the editor', async ({ page, context }) => {
  await context.route('**/wasm/gf_wasm.wasm', (r) => r.fulfill({ status: 500, body: '' }));
  await page.goto(`${BASE}en/simulate/#editor`);
  await page.locator('#editor').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-editor=status]')).toContainText('HTTP 500');
});

// Every story opens its own plan in the editor: the template comes from the URL, wins over a
// plan saved in this browser, is what Reset returns to, and simulates to the story's own end.
for (const [lang, story] of [['cs', 'simulace/predani-digitalniho-archivu/'], ['en', 'en/simulate/friend-confirmation/']]) {
  test(`a story opens its plan in the editor as a template (${lang})`, async ({ page }) => {
    await page.goto(`${BASE}${story}`);
    const scenario = (await page.locator('[data-scenario]').textContent()).trim();
    const outcome = await page.locator('[data-outcome]').getAttribute('data-outcome');
    const plan = JSON.parse(await (await page.request.get(`${BASE}sim/${scenario}.json`)).text()).plan;
    await page.evaluate(([k, p]) => localStorage.setItem(k, JSON.stringify({ ...p, id: 'saved-elsewhere' })), [KEY, plan]);
    await page.locator('[data-open-editor]').click();
    await expect(page).toHaveURL(new RegExp(`\\?template=${scenario}#editor$`));
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await expect(page.locator('[data-editor=template] a')).toHaveAttribute('href', `${BASE}${story}`);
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
