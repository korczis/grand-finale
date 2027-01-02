// The release journeys of the connector atlas, clicked from the home page as a reader would:
// (2) home → release connectors → password handover → its security, recipient model and story →
// the simulation; (3) home → journalists → encrypted evidence transfer → what must hold first
// (detection) → the use case → the release rule → the exact workflow step.
import { BASE, expect, linkTo, test } from './fixtures.mjs';

test('journey 2: home → release → password handover → security → recipients → story → simulation', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.locator('[data-home-family="release"]').click();
  await expect(page).toHaveURL(`${BASE}en/connectors/release/`);
  await page.locator('[data-connector="credential-handover"] a').first().click();
  await expect(page.locator('h1')).toHaveText('Handing over a password to someone you trust');
  // Security: the threats a password handover must withstand.
  await expect(page.locator('#threats')).toBeVisible();
  await expect(page.locator('#threats + *')).not.toBeEmpty();
  // The recipient model: what is delivered and who can see it.
  await expect(page.locator('#payload + ul li').first()).toBeVisible();
  await expect(page.locator('main')).toContainText('recipients only');
  // The story, then the simulation it leads to.
  await expect(page.locator('#story')).toBeVisible();
  await page.locator('[data-demo]').click();
  await expect(page).toHaveURL(/\/en\/simulate\/[^/]+\/\?step=\d+#s\d+$/);
  await page.locator('[data-run]').click();
  await expect(page.locator('[data-match=true]')).toBeVisible();
  expect(page.consoleErrors).toEqual([]);
});

test('journey 3: home → journalists → evidence transfer → detection → release rule → workflow step', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.locator(`main a >> ${linkTo(`${BASE}en/for/journalists/`)}`).first().click();
  await expect(page).toHaveURL(`${BASE}en/for/journalists/`);
  await page.locator(`#connectors-release ~ * a >> ${linkTo('/encrypted-archive/', '$=')}`).first().click();
  await expect(page).toHaveURL(/\/en\/connectors\/release\/encrypted-archive\/$/);
  // Detection policy: what must hold before this release may run.
  const first = page.locator('#other-family ~ ul a').first();
  await expect(first).toLinkTo(/\/en\/connectors\/detection\//);
  await first.click();
  await expect(page).toHaveURL(/\/en\/connectors\/detection\/[^/]+\/$/);
  await page.goBack();
  // Release policy: the use case names the rules that gate the release.
  await page.locator(`#use-cases + ul a >> ${linkTo(`${BASE}en/use-cases/confidential-bundle-release/`)}`).click();
  await page.locator(`#rules ~ * a >> ${linkTo(`${BASE}en/rules/hold-and-stand-down/`)}`).first().click();
  await expect(page).toHaveURL(`${BASE}en/rules/hold-and-stand-down/`);
  // The workflow: the rule leads to the exact step where it decides.
  await page.locator(`#applied a >> ${linkTo('/en/simulate/confidential-bundle-release/?step=', '*=')}`).first().click();
  await expect(page).toHaveURL(/confidential-bundle-release\/\?step=\d+#s\d+$/);
  // Read in the page: page.url() may still name the page before, until Playwright hears of the move.
  // Waited for: site.js takes the step off the address until the page has loaded, then puts it back.
  const step = await (await page.waitForFunction(() => location.hash)).jsonValue();
  await expect(page.locator(step)).toHaveClass(/ring/);
  expect(page.consoleErrors).toEqual([]);
});
