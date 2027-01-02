// The one table (rule project.tables-are-one-component; parts/table.html, js/gf-table.js): every
// grid of facts is a real table whose HTML carries every fact, and with a script it searches,
// filters and sorts in place, keeps that in the address under its own id, fits a phone and is
// worked by the keyboard. Rows and words are read from the built page, never listed here.
import { BASE, expect, sitemapUrls, siteText, test } from './fixtures.mjs';

const MATRIX = [['cs', 'funkce/'], ['en', 'en/features/']];
const HOW = 'jak-to-funguje/';
const table = (page, id) => page.locator(`[data-table="${id}"]`);
const shown = (page, id) => table(page, id).locator('tbody tr:not([hidden])');
const column = (page, id, key) => shown(page, id).evaluateAll((rows, k) => {
  const i = [...rows[0].closest('table').querySelectorAll('thead th')].findIndex((th) => th.dataset.col === k);
  return rows.map((r) => r.cells[i].dataset.sort);
}, key);
const query = (page) => new URL(page.url()).searchParams;

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  for (const [lang, url] of MATRIX) {
    test(`the matrix is a real table that carries every fact (${lang})`, async ({ page }) => {
      await page.goto(BASE + url);
      const t = table(page, 'presence').locator('table');
      await expect(t.locator('caption')).not.toBeEmpty();
      const heads = t.locator('thead th[scope=col]');
      const columns = await heads.count();
      expect(columns, 'a feature, its surfaces and its status').toBeGreaterThan(3);
      const rows = t.locator('tbody tr');
      expect(await rows.count()).toBeGreaterThan(1);
      for (const row of await rows.all()) {
        await expect(row.locator('th[scope=row] a')).toLinkTo(new RegExp(`^${BASE}`));
        await expect(row.locator('td')).toHaveCount(columns - 1);
        for (const n of await row.locator('[data-surface]').all()) await expect(n.locator('a')).toHaveText(/^\d+$/);
      }
      // A sortable column says it is not sorted yet; one whose values all agree offers nothing.
      await expect(t.locator('thead th[aria-sort=none]').first()).toBeVisible();
      for (const th of await heads.all()) {
        expect(await th.getAttribute('aria-sort') === null, await th.textContent()).toBe(await th.locator('button').count() === 0);
      }
      // The search and the filters need the script: without it they are not offered.
      await expect(table(page, 'presence').locator('[data-table-tools]')).toBeHidden();
    });
  }
});

for (const [lang, url] of MATRIX) {
  test(`the search finds a row by any of its words, with or without accents (${lang})`, async ({ page }) => {
    await page.goto(BASE + url);
    const all = await shown(page, 'presence').count();
    const title = (await shown(page, 'presence').nth(2).locator('th').innerText()).trim();
    const word = title.split(/\s+/).sort((a, b) => b.length - a.length)[0];
    const search = page.locator('#presence-q');
    await search.fill(word.normalize('NFD').replace(/\p{M}/gu, '').toUpperCase());
    await expect(shown(page, 'presence').filter({ hasText: title })).toHaveCount(1);
    const found = await shown(page, 'presence').count();
    expect(found).toBeLessThan(all);
    await expect(table(page, 'presence').locator('[data-table-count] b').first()).toHaveText(String(found));
    expect(query(page).get('presence-q')).toBeTruthy();
    await search.fill('zzzz-nothing-has-this');
    await expect(shown(page, 'presence')).toHaveCount(0);
    await expect(table(page, 'presence').locator('[data-table-none]')).toBeVisible();
    await table(page, 'presence').locator('[data-table-clear]').click();
    await expect(shown(page, 'presence')).toHaveCount(all);
    await expect(search).toBeFocused();
    await expect(search).toHaveValue('');
    expect(query(page).has('presence-q')).toBe(false);
    await expect(table(page, 'presence').locator('[data-table-clear]')).toBeHidden();
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a column header sorts up, then down, and says so in aria-sort and the address', async ({ page }) => {
  await page.goto(`${BASE}en/features/`);
  const head = table(page, 'presence').locator('th[data-col=moments]');
  const numbers = async () => (await column(page, 'presence', 'moments')).map(Number);
  const original = await numbers();
  await head.locator('button').click();
  await expect(head).toHaveAttribute('aria-sort', 'ascending');
  expect(await numbers()).toEqual([...original].sort((a, b) => a - b));
  expect(query(page).get('presence-sort')).toBe('moments');
  await head.locator('button').click();
  await expect(head).toHaveAttribute('aria-sort', 'descending');
  expect(await numbers()).toEqual([...original].sort((a, b) => b - a));
  expect(query(page).get('presence-sort')).toBe('-moments');
  await expect(table(page, 'presence').locator('th[data-col=rules]')).toHaveAttribute('aria-sort', 'none');
  // Text sorts by the page's language: the names in alphabetical order.
  await table(page, 'presence').locator('th[data-col=feature] button').click();
  const names = await column(page, 'presence', 'feature');
  expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, 'en', { numeric: true })));
  expect(page.consoleErrors).toEqual([]);
});

test('a column of a few repeated values filters the rows', async ({ page }) => {
  await page.goto(`${BASE}funkce/`);
  const facet = table(page, 'presence').locator('[data-table-facet=status]');
  const values = await facet.locator('option').evaluateAll((os) => os.map((o) => o.value).filter(Boolean));
  expect(values.length).toBeGreaterThan(1);
  await facet.selectOption(values[0]);
  const kept = await column(page, 'presence', 'status');
  expect(kept.length).toBeGreaterThan(0);
  expect(new Set(kept)).toEqual(new Set([values[0]]));
  expect(query(page).get('presence-status')).toBe(values[0]);
  await facet.selectOption('');
  expect(query(page).has('presence-status')).toBe(false);
});

test('the address brings the search, the sort and the filter back, and each table keeps its own', async ({ page }) => {
  await page.goto(`${BASE}funkce/`);
  const facet = table(page, 'presence').locator('[data-table-facet=status]');
  const value = await facet.locator('option').nth(1).getAttribute('value');
  await page.goto(`${BASE}funkce/?presence-sort=-tests&presence-status=${encodeURIComponent(value)}&presence-q=a`);
  await expect(page.locator('#presence-q')).toHaveValue('a');
  await expect(facet).toHaveValue(value);
  await expect(table(page, 'presence').locator('th[data-col=tests]')).toHaveAttribute('aria-sort', 'descending');
  const tests = (await column(page, 'presence', 'tests')).map(Number);
  expect(tests).toEqual([...tests].sort((a, b) => b - a));
  // A column the table has not, or a value its column does not hold, is no state at all.
  await page.goto(`${BASE}funkce/?presence-sort=nothing&presence-status=nothing`);
  await expect(table(page, 'presence').locator('th[aria-sort=ascending], th[aria-sort=descending]')).toHaveCount(0);
  await expect(facet).toHaveValue('');
  // Two tables on one page: each reads only its own words.
  await page.goto(`${BASE}${HOW}`);
  const cases = await shown(page, 'compare').count();
  const kinds = await table(page, 'kinds').locator('tbody tr').count();
  const word = (await shown(page, 'compare').first().locator('th').innerText()).trim();
  await page.goto(`${BASE}${HOW}?compare-q=${encodeURIComponent(word)}`);
  await expect(shown(page, 'compare').filter({ hasText: word }).first()).toBeVisible();
  expect(await shown(page, 'compare').count()).toBeLessThan(cases);
  await expect(shown(page, 'kinds')).toHaveCount(kinds);
  expect(page.consoleErrors).toEqual([]);
});

for (const width of [320, 390]) {
  test(`on a ${width} px phone the table scrolls in its own box and its first column stays`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(`${BASE}funkce/`);
    const box = table(page, 'presence').locator('[role=region]');
    const sideways = () => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(await sideways(), 'the page never scrolls sideways').toBe(0);
    expect(await box.evaluate((b) => b.scrollWidth > b.clientWidth), 'the table scrolls inside its box').toBe(true);
    const first = table(page, 'presence').locator('tbody th[scope=row]').first();
    const left = (await first.boundingBox()).x;
    await box.evaluate((b) => { b.scrollLeft = b.scrollWidth; });
    expect((await first.boundingBox()).x).toBeCloseTo(left, 0);
    for (const target of await table(page, 'presence').locator('a, button, input, select').all()) {
      if (!(await target.isVisible())) continue;
      expect((await target.boundingBox()).height, await target.evaluate((e) => e.outerHTML.slice(0, 80))).toBeGreaterThanOrEqual(44);
    }
    expect(await sideways()).toBe(0);
  });
}

test('the table follows the dark theme', async ({ page }) => {
  const look = async (scheme) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto(`${BASE}funkce/`);
    return table(page, 'presence').evaluate((t) => {
      const head = getComputedStyle(t.querySelector('thead'));
      const name = getComputedStyle(t.querySelector('tbody th'));
      return { dark: document.documentElement.classList.contains('dark'), head: head.backgroundColor, text: name.color, cell: name.backgroundColor };
    });
  };
  const light = await look('light');
  const dark = await look('dark');
  expect([light.dark, dark.dark]).toEqual([false, true]);
  expect(dark.head).not.toBe(light.head);
  expect(dark.text).not.toBe(light.text);
  expect(dark.cell, 'the column that stays has a ground of its own').not.toBe('rgba(0, 0, 0, 0)');
});

test('the keyboard searches, sorts and follows a link, and focus is always seen', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`${BASE}en/features/`);
  await page.locator('#presence-q').focus();
  await page.keyboard.type('zzzz');
  await expect(shown(page, 'presence')).toHaveCount(0);
  await page.keyboard.press('ControlOrMeta+A');
  await page.keyboard.press('Backspace');
  await expect(shown(page, 'presence')).not.toHaveCount(0);
  const sort = table(page, 'presence').locator('th[data-col=tests] button');
  await sort.focus();
  await page.keyboard.press('Enter');
  await expect(table(page, 'presence').locator('th[data-col=tests]')).toHaveAttribute('aria-sort', 'ascending');
  const ring = (el) => el.evaluate((e) => getComputedStyle(e).outlineStyle);
  expect(await ring(sort)).not.toBe('none');
  // Tab walks from the header into the rows, one link at a time, to the first count of the rules.
  let steps = 0;
  while (!(await page.evaluate(() => !!document.activeElement.closest('[data-surface=rules]'))) && steps < 40) {
    await page.keyboard.press('Tab');
    steps += 1;
  }
  const link = page.locator(':focus');
  await expect(link).toLinkTo(/#rules$/);
  expect(await ring(link)).not.toBe('none');
  // Nothing in the table moves by itself.
  expect(await table(page, 'presence').evaluate((t) => t.getAnimations({ subtree: true }).length)).toBe(0);
  const href = await link.evaluate((a) => a.href);
  await page.keepCoverage();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(href);
});

// Every table of the site, at the width of a desktop (I0431). The pages come from the sitemap, and a
// page's own HTML is laid out without its scripts, so each view and each closed part can be opened.
// Tables with more columns than a desktop holds in every font: they say that they move (below).
const TOO_MANY = ['parts'];
// In parts: one walk took 72 s of its 90 on a slow hosted runner.
const LANES = 4;
test.describe('at 1280 px', () => {
  test.use({ javaScriptEnabled: false, viewport: { width: 1280, height: 900 } });
  for (let lane = 0; lane < LANES; lane += 1) {
    test(`no table hides a word: what does not fit wraps, and only too many columns scroll (${lane + 1} of ${LANES})`, async ({ page }) => {
      test.slow();
      await page.goto(BASE + MATRIX[0][1]);
      const all = sitemapUrls().map((u) => u.replace(BASE, '')).filter((u) => siteText(`${u}index.html`).includes('data-table="'));
      expect(all.length).toBeGreaterThan(100);
      const pages = all.filter((_, i) => i % LANES === lane);
      const wide = new Map();
      let tables = 0;
      for (const url of pages) {
        const found = await page.evaluate((html) => {
          document.querySelector('main').replaceWith(new DOMParser().parseFromString(html, 'text/html').querySelector('main'));
          for (const box of document.querySelectorAll('main [data-table]')) {
            for (let e = box.querySelector('table'); e.tagName !== 'MAIN'; e = e.parentElement) {
              e.classList.remove('hidden');
              for (const a of ['hidden', 'x-cloak']) e.removeAttribute(a);
              // Opened beside its neighbours: of parts with one name only one may be open.
              e.removeAttribute('name');
              if (e.tagName === 'DETAILS') e.open = true;
            }
          }
          return [...document.querySelectorAll('main [data-table]')].map((t) => {
            const box = t.querySelector('[role=region]');
            const line = (c) => [...c.querySelectorAll('*'), c].some((e) => e.checkVisibility() && getComputedStyle(e).whiteSpace.startsWith('nowrap')
              && !e.closest('.sr-only') && [...e.childNodes].some((n) => n.nodeType === 3 && /\S\s+\S/.test(n.data)));
            return { id: t.dataset.table, over: box.scrollWidth - box.clientWidth, width: box.clientWidth,
              stiff: [...t.querySelectorAll('th, td')].filter(line).map((c) => c.textContent.trim().slice(0, 40)) };
          });
        }, siteText(`${url}index.html`));
        for (const t of found) {
          tables += 1;
          expect(t.width, `${url} ${t.id} is laid out`).toBeGreaterThan(0);
          if (t.over > 0) wide.set(t.id, { url, ...t });
        }
      }
      expect(tables).toBeGreaterThan(pages.length);
      // A table may be wider than the page only when none of its words could wrap instead.
      expect([...wide.values()].filter((t) => t.stiff.length)).toEqual([]);
      expect([...wide.values()].filter((t) => !TOO_MANY.includes(t.id)), 'tables wider than their page').toEqual([]);
    });
  }
});

for (const [lang, url] of MATRIX) {
  test(`the status of every feature is read whole at 1280 px, and a phone says that the table moves (${lang})`, async ({ page }) => {
    const t = table(page, 'presence');
    const note = t.locator('[data-table-wide]');
    const cut = () => t.locator('[role=region]').evaluate((box) => {
      const edge = box.getBoundingClientRect().right;
      return [...box.querySelectorAll('tr > :last-child, tr > :last-child *')].filter((e) => e.getBoundingClientRect().right > edge + 1).length;
    });
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(BASE + url);
    expect(await cut()).toBe(0);
    await expect(note).toBeHidden();
    await page.setViewportSize({ width: 390, height: 844 });
    expect(await cut()).toBeGreaterThan(0);
    await expect(note).toBeVisible();
    // Moved to the side, the last column is whole.
    await t.locator('[role=region]').evaluate((box) => { box.scrollLeft = box.scrollWidth; });
    expect(await cut()).toBe(0);
    await page.setViewportSize({ width: 1280, height: 900 });
    await expect(note).toBeHidden();
  });
}

// The parts of every connector, in eleven columns: whether they fit depends on the reader's font.
for (const font of ['own', 'wide']) {
  test(`a table of too many columns says that it moves, and only then (${font} font)`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(`${BASE}konektory/`);
    if (font === 'wide') await page.evaluate(() => document.documentElement.style.setProperty('--font-sans', "Verdana, 'DejaVu Sans', sans-serif"));
    const t = table(page, 'parts');
    await t.scrollIntoViewIfNeeded();
    await expect(t).toBeVisible();
    const over = () => t.locator('[role=region]').evaluate((box) => box.scrollWidth > box.clientWidth);
    await expect.poll(async () => await over() === await t.locator('[data-table-wide]').isVisible()).toBe(true);
    if (font === 'wide') expect(await over(), 'the wide font makes it wider than the page').toBe(true);
  });
}
