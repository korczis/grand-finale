// The one list of the site (rule project.lists-are-one-component, js/gf-list.js,
// gf/parts/collection.html). The owner on 2026-12-19: "proc je kurva vsechno tak roztahany ... jaktoze
// to neni pres template, pres component, dense, interactive, connected, derived, infered, generic,
// data driven". Every page that holds a list, found in the build rather than typed here, is dense at
// 1280 px, never scrolls sideways at 390 px, and counts what it shows; one page of each kind then
// proves the finding, the sorting, the views and the address, in both languages.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, PUBLIC, expect, test } from './fixtures.mjs';

/** Every built page with a list, as its address below BASE. */
function listPages(dir = PUBLIC, rel = '') {
  const out = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const at = path.join(dir, e.name);
    if (e.isDirectory()) out.push(...listPages(at, `${rel}${e.name}/`));
    else if (e.name === 'index.html' && fs.readFileSync(at, 'utf8').includes(' data-list="')) out.push(rel);
  }
  return out;
}
const PAGES = listPages().sort();

// How dense a list is at 1280×800: the least number of cards on the first screen of the list, and
// the most a card may measure. Measured on production at 974ff4f6: a card of konektory/predani/ was
// 241 px with three to a row, a card of pro-koho/ 645 px. A dense card stands four to a row and
// is no taller than the old one, so the same screen holds a third more, and it says more. A card of
// a person (its item has a picture) also names the person and "this is you if", three to a row.
const DENSE = { width: 1280, height: 800, cards: 6, card: 240, person: 280 };

const cards = (page) => page.locator('[data-list-view="cards"] [data-list-item]');
const shownCards = (page) => cards(page).evaluateAll((all) => all.filter((e) => !e.hidden).length);

test('the lists are found in the build', () => {
  expect(PAGES.length, 'pages with a list').toBeGreaterThanOrEqual(20);
  for (const lang of ['', 'en/']) expect(PAGES.some((p) => (lang ? p.startsWith(lang) : !p.startsWith('en/'))), lang || 'cs').toBe(true);
});

for (const rel of PAGES) {
  test(`the list of /${rel} is dense, counted and fits a phone`, async ({ page }) => {
    await page.setViewportSize({ width: DENSE.width, height: DENSE.height });
    expect((await page.goto(BASE + rel)).status()).toBe(200);
    const list = page.locator('[data-list]').first();
    await expect(list.locator('[data-list-controls]')).toBeVisible();
    const total = await cards(page).count();
    await expect(list.locator('[data-list-shown]')).toHaveText(String(total));
    await expect(list.locator('[data-list-total]')).toHaveText(String(total));
    // Every item is in both views, once.
    await expect(page.locator('[data-list-view="table"] [data-list-item]')).toHaveCount(total);
    // The first screen of the list holds as many cards as it can, and none is taller than the bound.
    await list.evaluate((el) => window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY));
    const seen = await cards(page).evaluateAll((all) => all.filter((e) => {
      const r = e.getBoundingClientRect();
      return r.height > 0 && r.top >= 0 && r.bottom <= window.innerHeight;
    }).length);
    expect(seen, `cards on the first screen of /${rel}`).toBeGreaterThanOrEqual(Math.min(DENSE.cards, total));
    const tallest = await cards(page).evaluateAll((all) => Math.max(...all.map((e) => e.getBoundingClientRect().height)));
    const people = await cards(page).first().locator('img').count();
    expect(tallest, `the tallest card of /${rel}`).toBeLessThanOrEqual(people ? DENSE.person : DENSE.card);
    await page.setViewportSize({ width: 390, height: 844 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth), `/${rel} at 390 px`).toBeLessThanOrEqual(390);
    expect(page.consoleErrors).toEqual([]);
  });
}

// One list of each kind: flat (simulace), grouped (funkce), numbered (akademie).
for (const [lang, flat, grouped] of [['cs', 'simulace/', 'funkce/'], ['en', 'en/simulate/', 'en/features/']]) {
  test(`a ${lang} list finds by words, keeps them in the address and says when nothing matches`, async ({ page }) => {
    await page.goto(BASE + flat);
    const total = await cards(page).count();
    const q = page.locator('[data-list-q]');
    // A word of the first card's title, without its accents, still finds it.
    const word = (await cards(page).first().getAttribute('data-title')).split(/\s+/).find((w) => w.length > 4)
      .normalize('NFD').replace(/\p{M}/gu, '').toUpperCase();
    await q.fill(word);
    await expect.poll(() => shownCards(page)).toBeGreaterThan(0);
    const found = await shownCards(page);
    expect(found).toBeLessThan(total);
    await expect(page.locator('[data-list-shown]')).toHaveText(String(found));
    await expect(page).toHaveURL(new RegExp(`list-q=${encodeURIComponent(word)}`));
    // Typing the same again changes nothing in the address.
    const before = page.url();
    await q.dispatchEvent('input');
    expect(page.url()).toBe(before);
    await page.reload();
    await expect(q).toHaveValue(word);
    await expect.poll(() => shownCards(page)).toBe(found);
    await q.fill('zzzz nic takoveho');
    await expect(page.locator('[data-list-none]')).toBeVisible();
    await expect(page.locator('[data-list-shown]')).toHaveText('0');
    await page.locator('[data-list-none] button').click();
    await expect.poll(() => shownCards(page)).toBe(total);
    await expect(page.locator('[data-list-none]')).toBeHidden();
    expect(new URL(page.url()).searchParams.has('list-q')).toBe(false);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a ${lang} list sorts its cards and its table, and the groups follow`, async ({ page }) => {
    await page.goto(BASE + grouped);
    const heads = page.locator('[data-list-view="cards"] [data-list-group]');
    expect(await heads.count(), 'a grouped list').toBeGreaterThanOrEqual(2);
    await expect(heads.first()).toBeVisible();
    const sort = page.locator('[data-list-sort]');
    await sort.selectOption('name');
    await expect(page).toHaveURL(/list-sort=name/);
    await expect(heads.first(), 'sorted by name the groups give way').toBeHidden();
    // The cards stand in the order of their names on the screen, and so do the table's rows.
    const order = (sel) => page.locator(sel).evaluateAll((all) => all.filter((e) => !e.hidden)
      .sort((a, b) => (Number(a.style.order) || 0) - (Number(b.style.order) || 0)).map((e) => e.dataset.title));
    const titles = await order('[data-list-view="cards"] [data-list-item]');
    expect(titles).toEqual([...titles].sort((a, b) => a.localeCompare(b)));
    const rows = await page.locator('[data-list-view="table"] tbody tr').evaluateAll((all) => all.map((e) => e.dataset.title));
    expect(rows).toEqual(titles);
    await sort.selectOption('group');
    await expect(heads.first()).toBeVisible();
    await sort.selectOption('given');
    await expect(heads.first()).toBeVisible();
    expect(new URL(page.url()).searchParams.has('list-sort')).toBe(false);
    // A sort the list does not offer leaves the address.
    await page.goto(`${BASE}${grouped}?list-sort=nope&list-view=nope&keep=1`);
    await expect(sort).toHaveValue('given');
    await expect.poll(() => new URL(page.url()).search).toBe('?keep=1');
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a ${lang} list shows a table, by click, by key and from the address`, async ({ page }) => {
    await page.goto(BASE + flat);
    const tabs = page.locator('[data-list-tab]');
    const table = page.locator('[data-list-view="table"]');
    await expect(table).toBeHidden();
    await page.locator('[data-list-tab="table"]').click();
    await expect(table).toBeVisible();
    await expect(page.locator('[data-list-view="cards"]')).toBeHidden();
    await expect(page).toHaveURL(/list-view=table/);
    await expect(page.locator('[data-list-tab="table"]')).toHaveAttribute('aria-selected', 'true');
    // Every row's name leads to the same page its card does.
    const fromCards = await page.locator('[data-list-view="cards"] [data-list-item] a').evaluateAll((all) => all.map((a) => a.href));
    const fromRows = await table.locator('tbody th a').evaluateAll((all) => all.map((a) => a.href));
    expect(fromRows).toEqual(fromCards);
    await page.reload();
    await expect(table).toBeVisible();
    // Back returns to the cards; the arrows and End move between the views; a letter does nothing.
    await page.goBack();
    await expect(page.locator('[data-list-view="cards"]')).toBeVisible();
    await page.locator('[data-list-tab="cards"]').focus();
    await page.keyboard.press('ArrowRight');
    await expect(table).toBeVisible();
    await expect(page.locator('[data-list-tab="table"]')).toBeFocused();
    await page.keyboard.press('Home');
    await expect(page.locator('[data-list-tab="cards"]')).toBeFocused();
    await page.keyboard.press('ArrowLeft');
    await expect(table).toBeVisible();
    await page.keyboard.press('End');
    await page.keyboard.press('Shift+ArrowLeft');
    await page.keyboard.press('x');
    await expect(table).toBeVisible();
    await expect(tabs).toHaveCount(2);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('without JavaScript every list shows its cards in their groups', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const { serveBuild } = await import('./fixtures.mjs');
  await serveBuild(context);
  const page = await context.newPage();
  for (const rel of ['funkce/', 'en/simulate/', 'akademie/']) {
    await page.goto(BASE + rel);
    const visible = await page.locator('[data-list-view="cards"] [data-list-item]').evaluateAll((all) => all.filter((e) => e.getClientRects().length).length);
    expect(visible, rel).toBe(await page.locator('[data-list-view="cards"] [data-list-item]').count());
    await expect(page.locator('[data-list-view="table"]'), rel).toBeHidden();
    await expect(page.locator('[data-list-controls]'), rel).toBeHidden();
  }
  await context.close();
});
