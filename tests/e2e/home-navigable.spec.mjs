// Every heading and card on the home page leads to its page (I0189). A reader who wonders what
// a heading, a step or a promise means can follow it to the page that explains it, and a crawler
// reaches every section from the landing. The one exception is a section that is itself an index
// of links (`data-link-index`): its heading titles the list, and every card in it must be a link.
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { BASE, LIVE, ROOT, expect, fileFor, hostAnswer, openPatiently, readAhead, siteText, sitemapUrls, test } from './fixtures.mjs';

// The promises of the registry, counted rather than typed.
const PROMISES = fs.readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8').match(/^\[\[promise\]\]$/gm).length;

// A host that answers with each status in turn and stays at the last one.
const host = (...statuses) => {
  const asked = [];
  return {
    asked,
    get: async (url) => { asked.push(url); const s = statuses[Math.min(asked.length, statuses.length) - 1]; return { status: () => s }; },
  };
};

test('the live check asks again after a 5xx, and refuses one that stays and any 404', async () => {
  const url = `${BASE}en/`;
  for (const [statuses, status, times] of [
    [[200], 200, 1], [[503, 200], 200, 2], [[503, 502, 500, 200], 200, 4],
    [[503], 503, 4], [[404, 200], 404, 1], [[503, 404, 200], 404, 2],
  ]) {
    const h = host(...statuses);
    expect((await hostAnswer(h, url, { wait: 0 })).status(), statuses.join()).toBe(status);
    expect(h.asked, statuses.join()).toEqual(Array(times).fill(url));
  }
});

test('a page the host refuses once is opened again, and one it keeps refusing is not', async ({ page }) => {
  const url = `${BASE}en/`;
  let refused = 0;
  let left = 1;
  await page.route(url, (route) => {
    if (left <= 0) return route.fallback();
    left -= 1;
    refused += 1;
    return route.fulfill({ status: 503, body: '' });
  });
  openPatiently(page, page.consoleErrors, { wait: 0, counts: () => true });
  expect((await page.goto(url)).status()).toBe(200);
  await expect(page.locator('h1')).toHaveCount(1);
  expect(refused).toBe(1);
  expect(page.consoleErrors, 'the refused load leaves no error behind').toEqual([]);
  left = Infinity;
  expect((await page.goto(url)).status()).toBe(503);
  expect(page.consoleErrors.join(), 'the last refusal does').toContain('503');
});

// The rules bind the engine; who runs it is another matter, and the index says so (I0053).
for (const [rules, faq, never] of [['pravidla/', 'otazky/', /nikdo neobejde/i], ['en/rules/', 'en/faq/', /nobody can bypass|proven/i]]) {
  test(`the rules index at ${rules} claims the simulation and links its limit`, async ({ page }) => {
    await page.goto(BASE + rules);
    await expect(page.locator('main')).not.toContainText(never);
    const limit = page.locator('section[aria-labelledby="more"] li a');
    await expect(limit).toHaveCount(1);
    await limit.click();
    await expect(page).toHaveURL(new RegExp(`/${faq}#operator$`));
    await expect(page.locator('#operator')).toBeVisible();
    expect(page.consoleErrors).toEqual([]);
  });
}

// In parts, so that no one test reads the whole site within one limit; together they read every page.
const PARTS = 4;
for (const [lang, en] of [['cs', false], ['en', true]]) for (let part = 0; part < PARTS; part += 1) test(`no page says that nobody can get past the system: ${lang} ${part + 1} of ${PARTS}`, () => {
  const said = [];
  const pages = sitemapUrls().filter((url) => url.startsWith(`${BASE}en/`) === en).filter((_, i) => i % PARTS === part);
  expect(pages.length).toBeGreaterThan(0);
  for (const url of pages) {
    const words = siteText(`${url.slice(BASE.length)}index.html`).replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');
    const found = words.match(/.{0,60}(?:nikdo neobejde|žádné pravidlo neobejde|nelze prolomit|nobody can bypass|unbypassable|out of any rule.{1,5}s reach|unbreakable).{0,30}/i);
    if (found) said.push(`${url}: ${found[0]}`);
  }
  expect(said).toEqual([]);
});

// The production check of eb44d01a was red for one script the host refused once (I0212).
test('a page is loaded again when the host refuses a file of it, also at an address with a #', async ({ page }) => {
  let left = 1;
  let refused = 0;
  await page.route(/\.css(\?|$)/, (route) => {
    if (left <= 0) return route.fallback();
    left -= 1;
    refused += 1;
    return route.fulfill({ status: 503, body: '' });
  });
  openPatiently(page, page.consoleErrors, { tries: 3, wait: 0, counts: () => true });
  for (const url of [`${BASE}en/`, `${BASE}en/#main`]) {
    left = 1;
    refused = 0;
    expect((await page.goto(url)).status()).toBe(200);
    expect(refused, url).toBe(1);
    expect(page.consoleErrors, 'the refused file leaves no error behind').toEqual([]);
    await page.goto('about:blank');
  }
  left = Infinity;
  refused = 0;
  expect((await page.goto(`${BASE}en/#main`)).status()).toBe(200);
  expect(refused, 'asked as often as it may').toBeGreaterThanOrEqual(3);
  expect(page.consoleErrors.join(), 'a file the host keeps refusing is an error').toContain('503');
});

test('a refusal the test planted itself is not asked about again, one over the network is', async ({ page }) => {
  let planted = 0;
  await page.route(/\.css(\?|$)/, (route) => { planted += 1; return route.fulfill({ status: 503, body: '' }); });
  openPatiently(page, page.consoleErrors, { wait: 0 });
  await page.goto(`${BASE}en/`);
  expect(planted).toBe(1);
  expect(page.consoleErrors.join()).toContain('503');
  // A server of our own stands for the host: an answer over the network names where it came from.
  const server = http.createServer((req, res) => { res.statusCode = 503; res.end(); });
  await new Promise((up) => { server.listen(0, '127.0.0.1', up); });
  try {
    const res = await page.goto(`http://127.0.0.1:${server.address().port}/`);
    expect(res.status()).toBe(503);
    expect((await res.serverAddr()).ipAddress).toBe('127.0.0.1');
  } finally { server.close(); }
});

test('the live check reads a file once, and what it could not read ahead it asks for again', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-live-'));
  try {
    const got = [];
    const get = async (url) => {
      got.push(url.slice(BASE.length));
      if (url.endsWith('dropped')) throw new Error('dropped');
      if (url.endsWith('cut')) return { ok: true, text: async () => { throw new Error('cut'); } };
      return { ok: !url.endsWith('refused'), text: async () => `ahead ${url.slice(BASE.length)}` };
    };
    await readAhead(['a', 'a', 'en/b', 'refused', 'dropped', 'cut'], { live: true, get, dir, lanes: 2 });
    expect(got.sort()).toEqual(['a', 'cut', 'dropped', 'en/b', 'refused']);
    const asked = [];
    const ask = (rel) => { asked.push(rel); return `asked ${rel}`; };
    const text = (rel) => siteText(rel, { live: true, ask, dir });
    expect(['a', 'en/b', 'refused', 'dropped', 'refused', 'cut'].map(text)).toEqual(['ahead a', 'ahead en/b', 'asked refused', 'asked dropped', 'asked refused', 'asked cut']);
    expect(asked, 'each is asked for once').toEqual(['refused', 'dropped', 'cut']);
    expect(() => siteText('gone', { live: true, dir, ask: () => { throw new Error('404'); } })).toThrow('404');
    await readAhead(['c'], { live: false, get, dir });
    expect(fs.existsSync(path.join(dir, 'c')), 'the build on disk needs no copy').toBe(false);
  } finally { fs.rmSync(dir, { recursive: true }); }
});

/** Asks the live host for these addresses, a few side by side, and gives each answer in turn. */
async function answers(request, urls) {
  const all = [];
  for (let i = 0; i < urls.length; i += 6) all.push(...await Promise.all(urls.slice(i, i + 6).map((url) => hostAnswer(request, url))));
  return all;
}

for (const [locale, home] of [['cs', ''], ['en', 'en/']]) {
  test(`every heading and card on the ${locale} home page leads to its page`, async ({ page }) => {
    expect((await page.goto(BASE + home)).status()).toBe(200);
    const unlinked = await page.evaluate(() => {
      const linked = (el) => !!(el.closest('a[href]') || el.querySelector('a[href]'));
      const main = document.querySelector('main');
      const out = [];
      for (const h of main.querySelectorAll('h2, h3')) {
        if (linked(h)) continue;
        const index = h.closest('[data-link-index]');
        const cards = index ? [...index.querySelectorAll('li, article')] : [];
        if (cards.length && cards.every(linked)) continue;
        out.push(`${h.tagName} ${h.textContent.trim()}`);
      }
      for (const card of main.querySelectorAll('li, article')) {
        if (!linked(card)) out.push(`card ${card.textContent.trim().replace(/\s+/g, ' ').slice(0, 60)}`);
      }
      return out;
    });
    expect(unlinked).toEqual([]);

    // Every link of the page leads somewhere real: a page of this build, or an https address.
    const hrefs = [...new Set(await page.locator('main a[href]').evaluateAll((as) => as.map((a) => a.href.split('#')[0])))];
    const ours = hrefs.filter((href) => href.startsWith(BASE));
    for (const href of hrefs.filter((h) => !ours.includes(h))) expect(href, href).toMatch(/^https:\/\//);
    if (!LIVE) for (const href of ours) expect(fileFor(href), href).not.toBeNull();
    else for (const [i, answer] of (await answers(page.request, ours)).entries()) expect(answer.status(), ours[i]).toBe(200);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`every promise on the ${locale} home page leads to what explains it`, async ({ page }) => {
    expect((await page.goto(BASE + home)).status()).toBe(200);
    // Each promise leads to the rule or feature that explains it, and says which.
    const promises = page.locator('[data-promise] a');
    await expect(promises).toHaveCount(PROMISES);
    for (const p of await promises.all()) {
      await expect(p).toLinkTo(new RegExp(`^${BASE}${home}(pravidla|funkce|rules|features)/[a-z0-9-]+/$`));
    }
    // One that rests on a feature says how far that feature is, as the feature's own page does (I0052).
    for (const p of await promises.filter({ has: page.locator('[data-promise-status]') }).all()) {
      const html = siteText(`${(await p.evaluate((a) => a.href)).slice(BASE.length)}index.html`);
      const status = await p.locator('[data-status]').getAttribute('data-status');
      expect(html.match(/data-status="([a-z-]+)"/)[1]).toBe(status);
    }
    await expect(page.locator('[data-promise="each-effect-has-its-rule"] [data-status="proposed"]')).toHaveCount(1);
    expect(page.consoleErrors).toEqual([]);

    // Following a promise opens its page, whose heading is the rule or feature the card named.
    const first = promises.first();
    const target = await first.evaluate((a) => a.href);
    const named = (await first.locator('[data-promise-page]').textContent()).replace('→', '').trim();
    await first.click();
    await expect(page).toHaveURL(target);
    await expect(page.locator('main h1')).toHaveText(named);
  });

  test(`every step of the timeline on the ${locale} home page leads to its reason`, async ({ page }) => {
    expect((await page.goto(BASE + home)).status()).toBe(200);
    // Each step of the timeline leads to the rule that decides it or, when no rule of the registry
    // decides it, to the same step of the simulation it is taken from.
    const read = new Map();
    const steps = await page.locator('[data-step]').all();
    expect(steps.length).toBeGreaterThan(0);
    for (const step of steps) {
      const engine = await step.getAttribute('data-step');
      // The row itself is that step of the simulation; its explanation links the reason.
      expect(new URL(await step.locator('a').first().evaluate((a) => a.href)).hash, engine).toBe(`#s${await step.getAttribute('data-step-n')}`);
      const href = await step.locator('[data-step-why] a').evaluate((a) => a.href);
      if (new RegExp(`^${BASE}${home}(pravidla|rules)/[a-z0-9-]+/$`).test(href)) continue;
      const [url, anchor] = href.split('#');
      expect(url, engine).toMatch(new RegExp(`^${BASE}${home}(simulace|simulate)/[a-z0-9-]+/$`));
      if (!read.has(url)) read.set(url, LIVE ? await (await hostAnswer(page.request, url)).text() : fs.readFileSync(fileFor(url), 'utf8'));
      const html = read.get(url);
      expect(html, `${engine} at #${anchor}`).toMatch(new RegExp(`id="${anchor}"[^>]*data-rule="${engine}"`));
    }
    expect(page.consoleErrors).toEqual([]);
  });
}
