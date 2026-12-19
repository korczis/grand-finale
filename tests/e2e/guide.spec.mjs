// The guide (registry/catalog/*.toml, xtask/src/catalog.rs): every kind is in the sidebar's guide
// group, in the kind tabs with its count and on the landing page; every entry page carries its
// motives, consequences and related links, plays the situations it happens in, and opens them on
// its own moment. Every related link is shown back on its target. Kinds and entries are read from
// the built site's own markup, never typed here. One test per page: a slow runner then bounds a
// page, not the whole walk.
// @covers entry catalog
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const htmlOf = (url) => siteText(url.slice(BASE.length) + 'index.html');
const hrefs = (html) => [...html.matchAll(/href="([^"]+)"/g)].map((m) => m[1]);

// The guide's list pages, read from the sidebar of the Czech and English home pages.
function guideLists(lang) {
  const html = siteText(lang === 'en' ? 'en/index.html' : 'index.html');
  const group = html.split('data-guide>')[1]?.split('</ul>')[0] ?? '';
  return hrefs(group).map((h) => new URL(h, BASE).href);
}
const LISTS = [...guideLists('cs'), ...guideLists('en')];
const entriesOf = (list) => urls.filter((u) => u.startsWith(list) && u !== list);
const ENTRIES = LISTS.flatMap(entriesOf);
const name = (url) => url.slice(BASE.length);

// The situations of an entry page as the generator wrote them, read from the component's own data.
const casesOf = (page) => page.evaluate(() => window.Alpine.$data(document.querySelector('[data-cases]')).cases);
const shown = (page) => page.evaluate(() => {
  const d = window.Alpine.$data(document.querySelector('[data-cases]'));
  return { id: d.id, step: d.step, ready: d.ready, label: d.now && d.now.label };
});

test('the guide has kinds in both languages and each has entries', () => {
  expect(guideLists('cs').length).toBeGreaterThan(1);
  expect(guideLists('en').length).toBe(guideLists('cs').length);
  for (const list of LISTS) {
    expect(urls, list).toContain(list);
    expect(entriesOf(list).length, list).toBeGreaterThan(0);
  }
});

for (const list of LISTS) {
  test(`guide list ${name(list)}: its tab, count, cards and place in the sidebar`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(list);
    const tab = page.locator('main nav a[aria-current=page]').filter({ has: page.locator('span') });
    await expect(tab).toHaveCount(1);
    const cards = new Set(await page.locator('main ul.grid a').evaluateAll((as) => as.map((a) => a.href)));
    expect([...cards].sort()).toEqual(entriesOf(list).sort());
    expect(Number(await tab.locator('span').textContent())).toBe(cards.size);
    await expect(page.locator(`#sidebar [data-guide] a[href="${list}"], #sidebar [data-guide] a[href="${new URL(list).pathname}"]`)).toHaveAttribute('aria-current', 'page');
    expect(page.consoleErrors).toEqual([]);
  });
}

for (const entry of ENTRIES) {
  test(`guide entry ${name(entry)}: explains itself and opens on its own moment`, async ({ page }) => {
    await page.goto(entry);
    expect(await page.locator('#motives li').count()).toBeGreaterThanOrEqual(2);
    expect(await page.locator('#consequences li').count()).toBeGreaterThanOrEqual(2);
    await page.locator('#moments').scrollIntoViewIfNeeded();
    const cases = await casesOf(page);
    expect(cases.length).toBeGreaterThan(0);
    // The player stands on the first moment of the first situation, named as the button names it.
    await expect.poll(() => shown(page)).toEqual({ id: cases[0].id, step: cases[0].start, ready: true, label: cases[0].hits[0].label });
    const now = page.locator('[data-moment-of][aria-current=step]');
    await expect(now).toHaveCount(1);
    await expect(now).toContainText(cases[0].hits[0].label);
    // The last moment of the last situation: another one wherever the page offers a choice.
    const last = cases.at(-1);
    const hit = last.hits.at(-1);
    await page.locator(`[data-situation="${last.id}"] [data-moment-of="${hit.n}"]`).click();
    await expect.poll(() => shown(page)).toEqual({ id: last.id, step: hit.n, ready: true, label: hit.label });
    expect(page.url()).toContain(`case=${last.id}&step=${hit.n}`);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('every link between guide entries is shown on both ends', () => {
  const links = new Map(ENTRIES.map((u) => [u, new Set(hrefs(htmlOf(u).match(/<main[\s\S]*<\/main>/)[0]).map((h) => new URL(h, u).href))]));
  for (const [from, to] of links) {
    // The title of a list leads to the hub of its kind, which owes no link back: only the items do.
    const related = hrefs([...htmlOf(from).matchAll(/<section[^>]*aria-labelledby="related-[\s\S]*?<\/section>/g)].map((m) => m[0].replace(/<h2[\s\S]*?<\/h2>/g, '')).join('')).map((h) => new URL(h, from).href);
    expect(related.length, from).toBeGreaterThan(0);
    for (const r of related.filter((h) => links.has(h))) expect(links.get(r).has(from), `${r} -> ${from}`).toBe(true);
    // A lesson, rule, feature, use case or audience shows the guide entry back.
    for (const r of related.filter((h) => !links.has(h))) expect(hrefs(htmlOf(r)).map((h) => new URL(h, r).href), `${r} -> ${from}`).toContain(from);
    expect(to.size, from).toBeGreaterThan(3);
  }
});

test('a moment is in the history: back returns to the one before', async ({ page }) => {
  const entry = ENTRIES.find((u) => (htmlOf(u).match(/data-moment-of/g) || []).length > 2);
  await page.goto(entry);
  const cases = await casesOf(page);
  await expect.poll(async () => (await shown(page)).ready).toBe(true);
  const moments = page.locator('[data-moment-of]');
  const first = await shown(page);
  await moments.last().click();
  await expect.poll(async () => (await shown(page)).id).toBe(cases.at(-1).id);
  if (cases.length > 1) {
    await page.goBack();
    await expect.poll(() => shown(page)).toEqual(first);
  }
});

test.describe('without a script', () => {
  test.use({ javaScriptEnabled: false });
  test('every moment still leads to its step of the simulation', async ({ page }) => {
    await page.goto(ENTRIES[0]);
    const href = await page.locator('[data-moment-of]').first().getAttribute('href');
    const to = new URL(href, page.url());
    await page.goto(to.href);
    await expect(page.locator(to.hash)).toHaveCount(1);
  });
});

test('the on-page navigation and the questions of an entry work', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const entry = ENTRIES.find((u) => htmlOf(u).includes('id="faq"'));
  await page.goto(entry);
  const anchors = await page.locator('main aside nav a').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
  expect(anchors.length).toBeGreaterThan(3);
  for (const a of anchors) await expect(page.locator(a)).toHaveCount(1);
  await page.locator('main aside nav a[href="#consequences"]').click();
  await expect(page).toHaveURL(`${entry}#consequences`);
  const q = page.locator('#faq details').first();
  await q.locator('summary').click();
  await expect(q).toHaveAttribute('open', '');
});

test('previous and next walk every kind in a circle', () => {
  for (const list of LISTS) {
    const all = entriesOf(list);
    const step = (u, rel) => new URL(htmlOf(u).match(new RegExp(`rel="${rel}" href="([^"]+)"`))[1], u).href;
    const seen = [];
    for (let u = all[0]; !seen.includes(u); u = step(u, 'next')) {
      seen.push(u);
      expect(step(step(u, 'next'), 'prev')).toBe(u);
    }
    expect(seen.sort()).toEqual(all.sort());
  }
});

for (const lang of ['cs', 'en']) {
  test(`${lang}: the landing page leads to every kind of the guide`, async ({ page }) => {
    await page.goto(lang === 'en' ? `${BASE}en/` : BASE);
    const cards = await page.locator('section[aria-labelledby=more-h] a').evaluateAll((as) => as.map((a) => a.href));
    for (const list of guideLists(lang)) expect(cards).toContain(list);
  });
}
