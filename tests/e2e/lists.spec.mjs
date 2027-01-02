// The one list of the site (rule project.lists-are-one-component, gfList in js/gf-views.js,
// gf/parts/collection.html). The owner on 2026-12-19: "proc je kurva vsechno tak roztahany ... jaktoze
// to neni pres template, pres component, dense, interactive, connected, derived, infered, generic,
// data driven". Every page that holds a list, found in the build rather than typed here, is dense at
// 1280 px and never scrolls sideways at 390 px; one page of each kind then proves that the cards follow
// the one table of the same items: its search, its filters, its sort, the views and the address.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

// Every page with a list, as its address below BASE: read from the build, or from production.
const PAGES = sitemapUrls().map((u) => u.slice(BASE.length)).filter((rel) => siteText(`${rel}index.html`).includes(' data-list="')).sort();

// How dense a list is at 1280×800: the least number of cards on the first screen of the list, and
// the most a card may measure. Measured on production at 974ff4f6: a card of konektory/predani/ was
// 241 px with three to a row, a card of pro-koho/ 645 px. A dense card stands four to a row and
// about as tall, so the same screen holds a third more, and its description is there in full, never
// cut. A card of a person (its item has a picture) also names the person and "this is you if", three
// to a row, and a rule's card holds the button of its details. The fonts of the CI host are wider
// than a Mac's, so the tallest card is a line or two taller there (322 and 343 px).
const DENSE = { width: 1280, height: 800, cards: 6, card: 340, person: 360 };

const cards = (page) => page.locator('[data-list-view="cards"] [data-list-item]');
const rows = (page) => page.locator('[data-list] [data-table-row]');
const left = (all) => all.evaluateAll((els) => els.filter((e) => !e.hidden).length);
const query = (page) => new URL(page.url()).searchParams;
/** The addresses of the cards, or of the rows, in the order a reader sees them. */
const seen = (all) => all.evaluateAll((els) => els.filter((e) => !e.hidden)
  .sort((a, b) => (Number(a.style.order) || 0) - (Number(b.style.order) || 0)).map((e) => e.querySelector('a').href));

test('the lists are found in the build', () => {
  expect(PAGES.length, 'pages with a list').toBeGreaterThanOrEqual(20);
  for (const lang of ['', 'en/']) expect(PAGES.some((p) => (lang ? p.startsWith(lang) : !p.startsWith('en/'))), lang || 'cs').toBe(true);
});

const LANES = 6;
for (let lane = 0; lane < LANES; lane += 1) {
  test(`every list is dense, holds each item in both views and fits a phone (${lane + 1} of ${LANES})`, async ({ page }) => {
    test.setTimeout(300000);
    const wrong = [];
    for (const rel of PAGES.filter((_, i) => i % LANES === lane)) {
      await page.setViewportSize({ width: DENSE.width, height: DENSE.height });
      expect((await page.goto(BASE + rel)).status()).toBe(200);
      const list = page.locator('[data-list]').first();
      await expect(list.locator('[data-look="cards"]')).toBeVisible();
      const say = (what) => wrong.push(`/${rel}: ${what}`);
      const total = await cards(page).count();
      if (String(await seen(cards(page))) !== String(await seen(rows(page)))) say('the cards and the rows lead to other pages');
      // The first screen of the cards holds as many as it can (a group begins a row of its own, so a
      // small one leaves it short), and none is taller than the bound.
      await page.locator('[data-list-view="cards"]').evaluate((el) => scrollTo({ top: el.getBoundingClientRect().top + scrollY, behavior: 'instant' }));
      const m = await cards(page).evaluateAll((all) => {
        const at = all.map((e) => e.getBoundingClientRect());
        return { whole: at.filter((r) => r.height > 0 && r.top > -1 && r.bottom <= innerHeight).length, tallest: Math.max(...at.map((r) => r.height)), grouped: Boolean(document.querySelector('[data-list-group]')), people: Boolean(all[0].querySelector('img, [data-box-detail]')) };
      });
      if (!m.grouped && m.whole < Math.min(DENSE.cards, total)) say(`${m.whole} cards on the first screen`);
      if (m.tallest > (m.people ? DENSE.person : DENSE.card)) say(`a card of ${Math.round(m.tallest)} px`);
      // A filter shows the whole of its choice, beside its arrow.
      const cut = await list.locator('[data-table-tools] select').evaluateAll((all) => all.filter((e) => e.checkVisibility()).filter((e) => {
        const css = getComputedStyle(e);
        const pen = document.createElement('canvas').getContext('2d');
        pen.font = css.font;
        return pen.measureText(e.selectedOptions[0].text).width > e.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight) + 1;
      }).map((e) => e.id));
      for (const id of cut) say(`#${id} cuts its choice`);
      await page.setViewportSize({ width: 390, height: 844 });
      const wide = await page.evaluate(() => document.documentElement.scrollWidth);
      if (wide > 390) say(`${wide} px wide at 390 px`);
    }
    expect(wrong).toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}

/** Each group's heading in sight: its title, the number it says and the cards shown under it. */
const groups = (page) => page.locator('[data-list-view="cards"]').evaluate((ul) => {
  const all = [];
  for (const li of ul.children) {
    if (li.hasAttribute('data-list-group')) all.push({ title: li.querySelector('a').textContent, says: li.querySelector('[data-group-count]').textContent, holds: 0, hidden: li.hidden });
    else if (!li.hidden) all.at(-1).holds += 1;
  }
  return all.filter((g) => !g.hidden).map(({ title, says, holds }) => [title, Number(says), holds]);
});

// One list of each kind in each language: flat (simulace), grouped (funkce).
for (const [lang, flat, grouped] of [['cs', 'simulace/', 'funkce/'], ['en', 'en/simulate/', 'en/features/']]) {
  test(`the cards show what the ${lang} table finds, and the address keeps the words`, async ({ page }) => {
    await page.goto(BASE + grouped);
    const heads = page.locator('[data-list-group]');
    const total = await cards(page).count();
    const q = page.locator('#list-q');
    const whole = await groups(page);
    const wrong = async () => (await groups(page)).filter(([, says, holds]) => says !== holds);
    expect(await wrong()).toEqual([]);
    // A word of the first card's title, without its accents, still finds it.
    const word = (await rows(page).first().locator('th').innerText()).split(/\s+/).find((w) => w.length > 4)
      .normalize('NFD').replace(/\p{M}/gu, '').toUpperCase();
    await q.fill(word);
    await expect.poll(() => left(cards(page))).toBeLessThan(total);
    expect(await seen(cards(page))).toEqual(await seen(rows(page)));
    await expect(page.locator('#list-table [data-table-count] b').first()).toHaveText(String(await left(cards(page))));
    // A heading says how many of its cards are left, here fewer than it had.
    expect(await wrong()).toEqual([]);
    const had = Object.fromEntries(whole);
    expect((await groups(page)).some(([title, says]) => says < had[title])).toBe(true);
    // A group with no card left loses its heading, the others keep theirs.
    const held = await page.locator('[data-list-view="cards"]').evaluate((ul) => {
      const all = [];
      for (const li of ul.children) {
        if (li.hasAttribute('data-list-group')) all.push([!li.hidden, false]);
        else if (!li.hidden) all.at(-1)[1] = true;
      }
      return all;
    });
    expect(held.length).toBe(await heads.count());
    for (const [head, card] of held) expect(head).toBe(card);
    expect(query(page).get('list-q')).toBe(word);
    await page.reload();
    await expect(q).toHaveValue(word);
    await expect.poll(() => left(cards(page))).toBeLessThan(total);
    await q.fill('zzzz nic takoveho');
    await expect(page.locator('#list-table [data-table-none]')).toBeVisible();
    expect(await left(cards(page))).toBe(0);
    await page.locator('#list-table [data-table-clear]').click();
    await expect.poll(() => left(cards(page))).toBe(total);
    expect(await groups(page)).toEqual(whole);
    expect(query(page).has('list-q')).toBe(false);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a ${lang} list is filtered and sorted in both views alike`, async ({ page }) => {
    await page.goto(BASE + grouped);
    const heads = page.locator('[data-list-group]');
    expect(await heads.count(), 'a grouped list').toBeGreaterThanOrEqual(2);
    const given = await seen(cards(page));
    const sort = page.locator('#list-sort');
    await sort.selectOption('name');
    await expect(heads.first(), 'sorted by name the groups give way').toBeHidden();
    const sorted = await seen(cards(page));
    expect(sorted).not.toEqual(given);
    expect(sorted).toEqual(await seen(rows(page)));
    expect(query(page).get('list-sort')).toBe('name');
    await sort.selectOption('');
    await expect(heads.first()).toBeVisible();
    expect(await seen(cards(page))).toEqual(given);
    expect(query(page).has('list-sort')).toBe(false);
    const group = page.locator('#list-f-group');
    await group.selectOption({ index: 1 });
    await expect.poll(() => heads.evaluateAll((all) => all.filter((h) => !h.hidden).length)).toBe(1);
    for (const [, says, holds] of await groups(page)) expect(says).toBe(holds);
    expect(await seen(cards(page))).toEqual(await seen(rows(page)));
    // Sorted in the table by a head, downwards: the cards follow, and so they do from the address.
    await page.locator('[data-look="table"]').click();
    await expect(sort).toBeHidden();
    await page.locator('#list-table [data-sort-by="name"]').click();
    await page.locator('#list-table [data-sort-by="name"]').click();
    expect(query(page).get('list-sort')).toBe('-name');
    await page.locator('[data-look="cards"]').click();
    const down = await seen(cards(page));
    expect(down).toEqual(await seen(rows(page)));
    await page.reload();
    await expect.poll(() => seen(cards(page))).toEqual(down);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a ${lang} list shows a table, by click, by key and from the address`, async ({ page }) => {
    await page.goto(BASE + flat);
    const tab = (v) => page.locator(`[data-list] [data-look="${v}"]`);
    const table = page.locator('[data-list-view="table"]');
    await expect(table).toBeHidden();
    await tab('table').click();
    await expect(table).toBeVisible();
    await expect(page.locator('[data-list-view="cards"]')).toBeHidden();
    expect(query(page).get('list-view')).toBe('table');
    await expect(tab('table')).toHaveAttribute('aria-selected', 'true');
    await page.reload();
    await expect(table).toBeVisible();
    // Back returns to the cards; the arrows, Home and End move between the views.
    await page.goBack();
    await expect(page.locator('[data-list-view="cards"]')).toBeVisible();
    await tab('cards').focus();
    for (const [key, view] of [['ArrowRight', 'table'], ['Home', 'cards'], ['ArrowLeft', 'table'], ['End', 'table'], ['x', 'table']]) {
      await page.keyboard.press(key);
      await expect(tab(view), key).toBeFocused();
      await expect(page.locator(`[data-list-view="${view}"]`), key).toBeVisible();
    }
    // A view the list does not offer leaves the address, and the rest of it stays.
    await page.goto(`${BASE}${flat}?list-view=nope&keep=1`);
    await expect(page.locator('[data-list-view="cards"]')).toBeVisible();
    await expect.poll(() => new URL(page.url()).search).toBe('?keep=1');
    // On a phone the switch is a select.
    await page.setViewportSize({ width: 390, height: 844 });
    await page.locator('#list-view-select').selectOption('table');
    await expect(table).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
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
    await expect(page.locator('[data-table-tools]:has([data-look])'), rel).toBeHidden();
  }
  await context.close();
});
