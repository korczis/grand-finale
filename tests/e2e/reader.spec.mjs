// What every reader gets: a phone (390 px: no sideways scroll, 16 px text, 44 px targets, a
// collapsed menu), a keyboard (skip link, simulation controls), no JavaScript (the static
// timeline and every fact), and the screenshots the report carries.
import { BASE, expect, test } from './fixtures.mjs';

const PAGES = ['', 'en/', 'pro-koho/novinari/', 'en/use-cases/friend-confirmation/', 'pravidla/vedome-potvrzeni/',
  'en/simulate/digital-archive-handover/', 'en/features/', 'otazky/', 'en/architecture/plan-model/', 'en/docs/'];

test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  for (const p of PAGES) {
    test(`phone ${p || '/'}`, async ({ page }) => {
      expect((await page.goto(BASE + p)).status()).toBe(200);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      expect(await page.evaluate(() => parseFloat(getComputedStyle(document.body).fontSize))).toBeGreaterThanOrEqual(16);
      await expect(page.locator('[data-collapse-toggle=navbar-main]')).toBeVisible();
      const small = await page.evaluate(() => [...document.querySelectorAll('nav[aria-label=Main] a, nav[aria-label=Main] button')]
        .filter((e) => e.offsetParent !== null)
        .map((e) => [e.textContent.trim() || e.getAttribute('aria-label'), e.getBoundingClientRect()])
        .filter(([, r]) => r.height < 44 || r.width < 44).map(([t]) => t));
      expect(small).toEqual([]);
    });
  }
  test('phone menu opens and leads on', async ({ page }) => {
    await page.goto(`${BASE}en/`);
    await page.locator('[data-collapse-toggle=navbar-main]').click();
    await page.locator('#navbar-main a', { hasText: 'Rules' }).click();
    await expect(page).toHaveURL(`${BASE}en/rules/`);
  });
});

test('keyboard: skip link first, simulation steps by Enter', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  await page.keyboard.press('Tab');
  await expect(page.locator(':focus')).toHaveText('Skip to content');
  await page.keyboard.press('Enter');
  await expect(page.locator('#main')).toBeFocused();
  await page.getByRole('button', { name: 'Next step' }).focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/step=2#s2$/);
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the static timeline carries every step', async ({ page }) => {
    await page.goto(`${BASE}simulace/predani-digitalniho-archivu/`);
    const steps = page.locator('li[id^=s]');
    expect(await steps.count()).toBeGreaterThan(5);
    await expect(steps.last()).toBeVisible();
    await expect(page.locator('#result [data-expected-digest]')).toContainText('sha256:');
    // The story and its simulation name the same recipient, in plain words.
    await expect(page.locator('#result [data-received]')).toContainText('bratr');
    await expect(page.locator('[data-follow]')).toBeVisible();
    await page.goto(BASE);
    await expect(page.locator('h1')).toHaveText('Když se neozveš, co se má stát?');
    await page.goto(`${BASE}en/`);
    await expect(page.locator('h1')).toHaveText('If you stop checking in, what should happen?');
  });
});

for (const [name, size] of [['phone', { width: 390, height: 844 }], ['desktop', { width: 1440, height: 900 }]]) {
  test(`screenshots ${name}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    for (const p of ['', 'en/', 'pro-koho/novinari/', 'en/use-cases/friend-confirmation/', 'pravidla/vedome-potvrzeni/', 'en/simulate/digital-archive-handover/?step=6']) {
      expect((await page.goto(BASE + p)).status()).toBe(200);
      await page.screenshot({ path: info.outputPath(`${name}-${p.replace(/[^a-z0-9]+/gi, '-') || 'home'}.png`), fullPage: false });
    }
  });
}

for (const [home, word, label] of [['', 'přítel', 'Hledat'], ['en/', 'quorum', 'Search']]) {
  test(`search finds pages in its own language: ${home || 'cs'}`, async ({ page }) => {
    await page.goto(BASE + home);
    await page.getByRole('button', { name: label, exact: true }).click();
    await page.locator('#site-search').fill(word);
    const hit = page.locator('[role=dialog] ul a').first();
    await expect(hit).toBeVisible();
    const href = await hit.getAttribute('href');
    expect(href.startsWith(`${BASE}en/`)).toBe(home === 'en/');
  });
}

test('how it works names each step in plain words; node ids wait behind the engineers door', async ({ page }) => {
  for (const [url, first] of [['jak-to-funguje/', 'Plán kontrol'], ['en/how-it-works/', 'The schedule']]) {
    await page.goto(`${BASE}${url}`);
    const steps = page.locator('[data-steps] > li');
    await expect(steps).toHaveCount(9);
    await expect(steps.first()).toContainText(first);
    await expect(steps.locator('code, .font-mono')).toHaveCount(0);
    const door = page.locator('#kinds ~ details[data-engineers], section[aria-labelledby=kinds] details[data-engineers]').first();
    await expect(door.locator('th[scope=row]').first()).toBeHidden();
    await door.locator('summary').click();
    await expect(door.locator('th[scope=row]').first()).toHaveText('schedule');
  }
  expect(page.consoleErrors).toEqual([]);
});

test('an audience at risk is told plainly that this release protects no one yet', async ({ page }) => {
  await page.goto(`${BASE}pro-koho/novinari/`);
  await expect(page.locator('[data-at-risk]')).toHaveCount(0);
  for (const url of ['en/for/whistleblowers/', 'en/for/conflict-zones/']) {
    const r = await page.goto(`${BASE}${url}`);
    expect(r.status()).toBe(200);
    await expect(page.locator('[data-at-risk]')).toContainText('protects no one yet');
  }
  await expect(page.locator('#story ~ p').first()).toContainText('Amira');
});
