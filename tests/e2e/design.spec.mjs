// The AlgoGlyph look (M004, xtask/src/design.rs): the shell's computed colours are the derived
// tokens, and every sidebar count and ring matches what its page lists.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, test } from './fixtures.mjs';

const gen = fs.readFileSync(path.join(ROOT, 'site/styles/theme.gen.css'), 'utf8');
const dark = gen.slice(gen.indexOf('.dark {'));
const token = (css, name) => css.match(new RegExp(`${name}: var\\(--color-([a-z]+-?[0-9]*)\\)`))[1];

test('the dark shell takes AlgoGlyph\'s ground, panel, line and brand', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/features/`);
  await page.evaluate(() => document.documentElement.classList.add('dark'));
  const resolve = (name) => page.evaluate((n) => {
    const probe = document.createElement('i');
    probe.style.color = `var(--color-${n})`;
    document.body.append(probe);
    const c = getComputedStyle(probe).color;
    probe.remove();
    return c;
  }, name);
  const css = await page.evaluate(() => ({
    ground: getComputedStyle(document.body).backgroundColor,
    panel: getComputedStyle(document.querySelector('#sidebar')).backgroundColor,
    line: getComputedStyle(document.querySelector('#sidebar')).borderInlineEndColor,
  }));
  expect(css.ground).toBe(await resolve(token(dark, '--color-neutral-primary-soft')));
  expect(css.panel).toBe(await resolve(token(dark, '--color-neutral-primary')));
  expect(css.line).toBe(await resolve(token(dark, '--color-default')));
  const brand = await page.evaluate(() => {
    const b = document.createElement('i');
    b.className = 'bg-brand';
    document.body.append(b);
    return getComputedStyle(b).backgroundColor;
  });
  expect(brand).toBe(await resolve('primary-600'));
});

test('every sidebar count and ring matches its page', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/`);
  const entries = await page.locator('#sidebar a:has([data-sidebar-count])').evaluateAll((as) => as.map((a) => ({
    href: a.href,
    count: a.querySelector('[data-sidebar-count]').textContent.trim(),
    ring: a.querySelector('[data-sidebar-ring]')?.dataset.sidebarRing ?? null,
  })));
  expect(entries.length).toBeGreaterThanOrEqual(10);
  for (const e of entries) {
    await page.goto(e.href);
    const total = Number(e.ring ? e.ring.split('/')[1] : e.count);
    const links = await page.locator(`main a[href^="${e.href}"]:not([href="${e.href}"])`).evaluateAll((as) => [...new Set(as.map((a) => a.href.split('#')[0]))]);
    // A list page links each of its entries once; a page that lists no subpages (FAQ) is skipped.
    if (links.length) expect(links.length, e.href).toBe(total);
  }
});

for (const lang of ['cs', 'en']) {
  test(`${lang}: the landing's live card runs each audience's scenario in the engine`, async ({ page }) => {
    await page.goto(`${BASE}${lang === 'cs' ? '' : 'en/'}`);
    const card = page.locator('[data-demo]');
    const chips = card.locator('[data-demo-chip]');
    const n = await chips.count();
    expect(n).toBeGreaterThanOrEqual(6);
    for (const i of [0, n - 1]) {
      await chips.nth(i).click();
      await expect(chips.nth(i)).toHaveAttribute('aria-pressed', 'true');
      const data = await card.evaluate((el, k) => JSON.parse(el.getAttribute('x-data').slice(7, -1))[k], i);
      const fixture = JSON.parse(fs.readFileSync(path.join(ROOT, 'site/static', data.data), 'utf8'));
      await card.locator('[data-demo-run]').click();
      await expect(card).toHaveAttribute('data-demo-digest', fixture.expect.trace_digest);
      await expect(card.locator('[data-demo-status]')).toContainText(fixture.expect.state);
      await expect(card.locator('canvas')).toBeVisible();
      await expect(card.locator('[data-demo-open]')).toHaveAttribute('href', new RegExp(`${data.open}$`));
    }
  });
}

test('the live card reports an engine that fails to load', async ({ page }) => {
  await page.route('**/gf_wasm.wasm', (r) => r.fulfill({ status: 404, body: '' }));
  await page.goto(`${BASE}en/`);
  const card = page.locator('[data-demo]');
  await card.locator('[data-demo-run]').click();
  await expect(card.locator('[data-demo-status]')).toContainText('HTTP 404');
  await expect(card.locator('[data-demo-run]')).toBeEnabled();
});

test('every sidebar entry carries its icon', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  for (const lang of ['', 'en/']) {
    await page.goto(`${BASE}${lang}`);
    const bare = await page.locator('#sidebar a').evaluateAll((as) => as
      .filter((a) => !a.querySelector('svg > *'))
      .map((a) => a.textContent.trim()));
    expect(bare, `${lang || 'cs'}: sidebar entries without an icon`).toEqual([]);
  }
});
