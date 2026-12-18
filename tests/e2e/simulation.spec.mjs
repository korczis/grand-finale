// The browser runs the same engine as the command line: every simulation page replays its
// fixture through the WASM build and must reach the trace digest the native engine computed when
// the site was built, and (with GF_CLI naming the grand-finale binary) the one the CLI computes
// now. The step lives in the URL, moves with the controls and survives the language switch.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { BASE, ROOT, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const simPages = sitemapUrls().filter((u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u));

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
    if (process.env.GF_CLI) {
      const out = JSON.parse(execFileSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${scenario}.scenario.json`), '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 }));
      expect(out.trace.trace_digest).toBe(expected);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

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
  expect(await link.getAttribute('href')).toBe(`${BASE}simulace/potvrzeni-pritelem/?step=5#s5`);
  await page.goto(`${BASE}en/simulate/friend-confirmation/`);
  await page.evaluate(() => window.addEventListener('click', (e) => e.preventDefault()));
  await page.locator('nav [data-lang-switch]').first().click();
  expect(await page.locator('nav [data-lang-switch]').first().getAttribute('href')).toBe(`${BASE}simulace/potvrzeni-pritelem/`);
});
