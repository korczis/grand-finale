// The site's tags (registry/topics.toml, xtask/src/topics.rs): every page names its topics and
// leads to them, each topic lists exactly the pages that name it and plays the moments its rules
// decided, and its search narrows the list. Topics and pages are read from the built site.
// @covers topic rule feature
import { BASE, expect, hrefsIn, resolveHref, siteText, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const HUBS = [`${BASE}temata/`, `${BASE}en/topics/`];
const TOPICS = HUBS.flatMap((hub) => urls.filter((u) => u.startsWith(hub) && u !== hub));
const RULES = urls.filter((u) => /^(pravidla|funkce|en\/rules|en\/features)\/[^/]+\/$/.test(u.slice(BASE.length)));
const name = (url) => url.slice(BASE.length);
const htmlOf = (url) => siteText(`${name(url)}index.html`);
const tagsOf = (html, url) => hrefsIn(html.split('data-tags>')[1]?.split('</nav>')[0] ?? '', url);
const player = (page) => page.evaluate(() => {
  const d = window.Alpine.$data(document.querySelector('[data-cases]'));
  return { id: d.id, step: d.step, ready: d.ready };
});

test('every page names its topics, and a topic lists exactly the pages that name it', () => {
  const on = new Map(TOPICS.map((t) => [t, []]));
  for (const url of urls.filter((u) => !HUBS.includes(u) && !TOPICS.includes(u))) {
    const html = htmlOf(url);
    const tags = tagsOf(html, url);
    expect(tags.length, url).toBeGreaterThan(0);
    expect(tags.length, url).toBeLessThanOrEqual(4);
    for (const t of tags) {
      expect(on.has(t), `${url} -> ${t}`).toBe(true);
      on.get(t).push(url);
    }
    // The home pages are a website, every other page an article with its topics in the preview.
    const said = html.match(/<meta property="article:tag"/g) ?? [];
    expect(said.length, url).toBe([BASE, `${BASE}en/`].includes(url) ? 0 : tags.length);
  }
  for (const [topic, pages] of on) {
    // The cards of the one list (gf/parts/collection.html); the table repeats them.
    const listed = [...htmlOf(topic).matchAll(/<li class="flex" data-list-item[^>]*>\s*<a href="([^"]+)"/g)].map((m) => resolveHref(m[1], topic));
    expect(listed.sort(), topic).toEqual(pages.sort());
  }
});

for (const hub of HUBS) {
  test(`the hub ${name(hub)} leads to every topic of its language`, async ({ page }) => {
    await page.goto(hub);
    const cards = await page.locator('main ul.grid a').evaluateAll((as) => as.map((a) => a.href));
    expect(cards.sort()).toEqual(TOPICS.filter((t) => t.startsWith(hub)).sort());
    expect(page.consoleErrors).toEqual([]);
  });
}

for (const topic of TOPICS) {
  test(`topic ${name(topic)} plays its moment and its search narrows the pages`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(topic);
    const moment = page.locator('[data-moment-of]').last();
    await expect.poll(async () => (await player(page)).ready).toBe(true);
    await moment.click();
    const step = Number(await moment.getAttribute('data-moment-of'));
    await expect.poll(async () => (await player(page)).step).toBe(step);
    await expect(moment).toHaveAttribute('aria-current', 'step');

    const items = page.locator('[data-list-view="cards"] [data-list-item]');
    const all = await items.count();
    const shown = page.locator('#pages-table [data-table-count] b').first();
    await expect(shown).toHaveText(String(all));
    // A page is found by its own title, typed without accents and in capitals.
    const title = (await page.locator('[data-list-view="table"] tbody tr').last().locator('th').textContent()).trim();
    await page.locator('#pages-q').fill(title.normalize('NFD').replace(/\p{M}/gu, '').toUpperCase());
    await expect(items.last()).toBeVisible();
    await expect.poll(async () => Number(await shown.textContent())).toBe(await items.filter({ visible: true }).count());
    await page.locator('#pages-q').fill('qqqq');
    await expect(page.locator('#pages-table [data-table-none]')).toBeVisible();
    await expect(page.locator('[data-list-group]').filter({ visible: true })).toHaveCount(0);
    await page.locator('#pages-q').fill('');
    await expect(shown).toHaveText(String(all));
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    expect(page.consoleErrors).toEqual([]);
  });
}

for (const rule of RULES) {
  test(`${name(rule)} shows where it decides`, async ({ page }) => {
    await page.goto(rule);
    const moments = page.locator('[data-moment-of]');
    if (await moments.count()) {
      await expect.poll(async () => (await player(page)).ready).toBe(true);
      await expect.poll(async () => (await player(page)).step).toBe(Number(await moments.first().getAttribute('data-moment-of')));
    } else {
      // A rule no run ever needs shows the plan it guards.
      await expect(page.locator('main figure[data-graph]')).toBeVisible();
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test.describe('without a script', () => {
  test.use({ javaScriptEnabled: false });
  test('every page of a topic is listed and the search is not offered', async ({ page }) => {
    await page.goto(TOPICS[0]);
    await expect(page.locator('[data-list-view="cards"] [data-list-item]').last()).toBeVisible();
    await expect(page.locator('#pages-q')).toBeHidden();
  });
});
