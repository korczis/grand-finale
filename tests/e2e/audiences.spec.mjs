// The bar every "who it is for" page meets (rule project.audience-pages-meet-the-bar), walked over
// every audience page the sitemap lists, in both languages: the story's parts, a way into the
// simulation, similar situations, rules and features, the person's own limit at the top of "what
// it does not do", and every link inside the page leading to a page that exists. The hub links
// every audience, opens with its intro and the simulation notice above the fold, and labels each
// card with persona, name and "this is you if". Nothing here is typed per page.
// The long text of each page is tested by articles.spec.mjs.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, sitemapUrls, test } from './fixtures.mjs';

const registry = fs.readFileSync(path.join(ROOT, 'registry/audiences.toml'), 'utf8');
const words = fs.readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8');
const value = (text, key) => text.match(new RegExp(`^${key} = "?(.*?)"?$`, 'm'))?.[1];
const told = registry.split('\n[[audience]]\n').slice(1).map((b) => ({
  id: value(b, 'id'), motif: value(b, 'motif'), atRisk: value(b, 'at_risk') === 'true',
  urls: { cs: `${BASE}pro-koho/${value(b, 'slug_cs')}/`, en: `${BASE}en/for/${value(b, 'slug_en')}/` },
}));

const urls = sitemapUrls();
const listed = new Set(urls);
const isAudience = (u) => /\/(pro-koho|en\/for)\/[^/]+\/$/.test(u.slice(BASE.length - 1));
const audiences = urls.filter(isAudience);
const isSimulation = (u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u.slice(BASE.length - 1));
/** The page a link opens: its address without the query (a template, a step) and the fragment. */
const bare = (href) => href.split(/[?#]/)[0];

test('both languages list the same number of audience pages', () => {
  const cs = audiences.filter((u) => !u.startsWith(`${BASE}en/`));
  const en = audiences.filter((u) => u.startsWith(`${BASE}en/`));
  expect(cs.length).toBeGreaterThan(3);
  expect(en.length).toBe(cs.length);
});

for (const url of audiences) {
  test(`audience ${url.slice(BASE.length)} meets the bar`, async ({ page }) => {
    await page.goto(url);
    await expect(page.locator('h1')).toHaveCount(1);
    for (const id of ['helps', 'story', 'decision', 'cons']) {
      await expect(page.locator(`#${id}`), `${url} #${id}`).toHaveCount(1);
    }
    await expect(page.locator('[data-consequence]')).toHaveCount(3);
    expect((await page.locator('#story').locator('..').innerText()).split(/\s+/).length).toBeGreaterThan(40);

    const cta = await page.locator('header a.bg-brand').first().getAttribute('href');
    expect(isSimulation(cta), `${url} CTA ${cta}`).toBe(true);
    expect(listed.has(cta), `${url} CTA ${cta}`).toBe(true);

    const similar = await page.locator('#related-audiences + ul a').evaluateAll((as) => as.map((a) => a.href));
    expect(similar.length, `${url} similar situations`).toBeGreaterThan(0);
    for (const s of similar) expect(isAudience(s) && listed.has(s) && s !== url, `${url} -> ${s}`).toBe(true);
    for (const reason of await page.locator('#related-audiences + ul a span:nth-child(2)').allInnerTexts()) {
      expect(reason, `${url} similar situation without its reason`).toMatch(/^(Sdílí|Shares): \S/);
    }
    expect(await page.locator('#rules + ul a').count(), `${url} rules`).toBeGreaterThan(1);
    expect(await page.locator('#features + ul a').count(), `${url} features`).toBeGreaterThan(0);
    const limits = page.locator('[data-limit]');
    expect(await limits.count(), `${url} limits`).toBeGreaterThan(0);
    const derived = await limits.locator('dd').allInnerTexts();
    for (const text of derived) expect(text.trim().length, url).toBeGreaterThan(20);
    // The person's own limit opens the same section, once, and repeats none of the derived ones.
    const own = page.locator('#not-yet + [data-own-limit]');
    await expect(own, `${url} own limit`).toHaveCount(1);
    await expect(page.locator('[data-own-limit]')).toHaveCount(1);
    const ownText = (await own.innerText()).trim();
    expect(ownText.split(/\s+/).length, `${url} own limit`).toBeGreaterThanOrEqual(8);
    for (const text of derived) expect(ownText.includes(text.trim()), `${url} own limit repeats "${text}"`).toBe(false);

    const internal = await page.locator('main a[href]').evaluateAll((as, base) =>
      as.map((a) => a.href).filter((h) => h.startsWith(base)), BASE);
    for (const h of internal) expect(listed.has(bare(h)), `${url} links to ${h}`).toBe(true);

    const twin = await page.locator('link[rel=alternate][hreflang]:not([hreflang="x-default"])')
      .evaluateAll((ls, u) => ls.map((l) => l.href).filter((h) => h !== u), url);
    expect(twin.some((h) => audiences.includes(h)), `${url} twin`).toBe(true);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the hub links every audience page of its language', async ({ page }) => {
  for (const hub of [`${BASE}pro-koho/`, `${BASE}en/for/`]) {
    await page.goto(hub);
    const hrefs = new Set(await page.locator('main a[href]').evaluateAll((as) => as.map((a) => a.href)));
    const mine = audiences.filter((u) => u.startsWith(`${BASE}en/`) === hub.startsWith(`${BASE}en/`));
    for (const u of mine) expect(hrefs.has(u), `${hub} -> ${u}`).toBe(true);
  }
});

test('the hub introduces itself, says it is a simulation above the fold, and labels every card', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const [hub, youIf] of [[`${BASE}pro-koho/`, /^Tohle jsi ty, pokud \S/], [`${BASE}en/for/`, /^This is you if \S/]]) {
    await page.goto(hub);
    const notice = page.locator('header [data-sim-notice]');
    await expect(notice).toBeVisible();
    const box = await notice.boundingBox();
    expect(box.y + box.height, `${hub} notice above the fold`).toBeLessThanOrEqual(844);
    const intro = await page.locator('header [data-intro]').innerText();
    expect(intro.split(/\s+/).length, `${hub} intro`).toBeGreaterThan(30);
    const mine = audiences.filter((u) => u.startsWith(`${BASE}en/`) === hub.startsWith(`${BASE}en/`));
    const cards = await page.locator('main li > a').evaluateAll((as) => as.map((a) => ({
      href: a.href,
      label: a.querySelector('[data-persona-label]')?.innerText.trim() ?? '',
      youIf: a.querySelector('[data-you-if]')?.innerText.trim() ?? '',
    })));
    for (const u of mine) {
      const card = cards.find((c) => c.href === u);
      expect(card, `${hub} card for ${u}`).toBeTruthy();
      // "<persona> · <name> · <made-up character>"
      expect(card.label, `${hub} -> ${u}`).toMatch(/^[^·]+ · [^·]+ · [^·]+$/);
      expect(card.youIf, `${hub} -> ${u}`).toMatch(youIf);
    }
    expect(await page.locator('[data-you-if]').count()).toBe(mine.length);
  }
});

test('an audience page reads on a phone without sideways scrolling', async ({ page }) => {
  test.slow(); // walks a whole section of the site
  await page.setViewportSize({ width: 390, height: 844 });
  for (const url of audiences) {
    await page.goto(url);
    const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(over, url).toBeLessThanOrEqual(0);
  }
});

// People still drawn, not photographed (I0201). The generator draws the motif's person when there
// is no photograph. The list only shrinks: one who has a photograph must leave it.
const DRAWN = new Set(['away-for-a-while']);

test('every audience of the registry has its photograph, its own picture and its warning', async ({ page }) => {
  test.slow(); // walks a whole section of the site
  expect(told.flatMap((a) => Object.values(a.urls)).sort()).toEqual([...audiences].sort());
  const pictures = new Set();
  for (const a of told) {
    for (const [lang, url] of Object.entries(a.urls)) {
      await page.goto(url);
      const photo = page.locator('header img').first();
      const file = `img/persona-${a.id}.webp`;
      expect(fs.existsSync(path.join(ROOT, 'site/static', file)), `${file} is there`).toBe(!DRAWN.has(a.id));
      const src = DRAWN.has(a.id) ? `gen/persona-${a.motif}.svg` : file;
      await expect(photo, url).toHaveAttribute('src', `${BASE}${src}`);
      // It loaded, and at least at the size the page reserves for it.
      await expect.poll(() => photo.evaluate((i) => i.naturalWidth >= Number(i.getAttribute('width'))), url).toBe(true);
      // The picture of the deciding moment says in words what it shows, in the page's language.
      const picture = page.locator(`main img[src$="gen/audience-${a.motif}.svg"]`).first();
      await expect(picture, url).toHaveAttribute('alt', value(words, `${lang}\\.alt_${a.motif}`));
      await expect(page.locator('[data-at-risk]'), url).toHaveCount(a.atRisk ? 1 : 0);
    }
    pictures.add(a.motif);
  }
  expect(pictures.size).toBe(told.length);
});
