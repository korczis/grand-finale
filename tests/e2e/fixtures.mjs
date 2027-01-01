// Shared fixtures: the site's base URL, the interception that serves the build under it,
// per-test V8 coverage of the site's scripts (collected across navigations, written for the
// coverage gate in coverage.mjs), and the address a link leads to as a reader's browser resolves
// it (toLinkTo, linkTo, resolveHref), since every link of the build is relative to its page.
import { test as base, expect as baseExpect, selectors } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const PUBLIC = path.join(ROOT, 'site/public');
export const LIVE = process.env.GF_LIVE === '1';
export const BASE = (process.env.GF_BASE || 'https://ifever.dev/').replace(/\/?$/, '/');
export const COVERAGE_DIR = path.join(ROOT, 'test-results/coverage');

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.webp': 'image/webp', '.xml': 'application/xml',
  '.txt': 'text/plain; charset=utf-8', '.wasm': 'application/wasm', '.woff2': 'font/woff2', '.ico': 'image/x-icon',
};

// The file under site/public that answers a URL below BASE, as GitHub Pages resolves it.
export function fileFor(url) {
  const rel = decodeURIComponent(new URL(url).pathname).slice(new URL(BASE).pathname.length);
  let f = path.join(PUBLIC, rel);
  if (!f.startsWith(PUBLIC)) return null;
  if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, 'index.html');
  return fs.existsSync(f) ? f : null;
}

export async function serveBuild(context) {
  if (LIVE) return;
  await context.route(`${BASE}**`, (route) => {
    const f = fileFor(route.request().url());
    if (!f) {
      return route.fulfill({ status: 404, contentType: TYPES['.html'], body: fs.readFileSync(path.join(PUBLIC, '404.html')) });
    }
    return route.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
}

// Text of a site file: from the build, or from production in live mode. A CDN edge that answers
// 5xx or drops the connection right after a deploy is retried (3 times, 2 s apart, 30 s per try);
// a 404 still fails at once.
// A 429 may name a wait longer than a test lives: after a minute it fails with its own words.
// Over HTTP/2 curl ends a 503 as a broken transfer (exit 56) and does not ask again; over 1.1 it does.
const CURL = ['-fsSL', '--http1.1', '--retry', '3', '--retry-delay', '2', '--retry-connrefused', '--retry-max-time', '60', '--max-time', '30'];
// Node's own limit for a program's answer is 1 MiB, and the layout worker of the graphs is larger.
const curled = (rel) => execFileSync('curl', [...CURL, BASE + rel], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });

/** What this run has read of the live site, shared by all its workers; coverage-setup.mjs empties it
 * and reads every page once. Each test used to ask the host for the pages again, one by one. */
export const LIVE_DIR = path.join(ROOT, 'test-results/live');
function keep(dir, rel, text) {
  const f = path.join(dir, rel);
  fs.mkdirSync(path.dirname(f), { recursive: true });
  fs.writeFileSync(`${f}.${process.pid}`, text);
  fs.renameSync(`${f}.${process.pid}`, f);
  return text;
}
export function siteText(rel, { live = LIVE, ask = curled, dir = LIVE_DIR } = {}) {
  const f = path.join(live ? dir : PUBLIC, rel);
  return live && !fs.existsSync(f) ? keep(dir, rel, ask(rel)) : fs.readFileSync(f, 'utf8');
}

/** Reads many files of the live site at once. A file the host does not give is left for `siteText`
 * to ask for again and refuse. */
export async function readAhead(rels, { live = LIVE, get = fetch, dir = LIVE_DIR, lanes = 8 } = {}) {
  const left = live ? [...new Set(rels)].filter((rel) => !fs.existsSync(path.join(dir, rel))) : [];
  await Promise.all(Array.from({ length: lanes }, async () => {
    while (left.length) {
      const rel = left.pop();
      // A connection may drop before the answer or in the middle of it.
      const text = await get(BASE + rel, { signal: AbortSignal.timeout(30_000) }).then((res) => (res.ok ? res.text() : null)).catch(() => null);
      if (text !== null) keep(dir, rel, text);
    }
  }));
}

// What the host answers in the live check, asked again in siteText's way: a 5xx that passes is the
// host's moment, not a fault of the page (I0212). One that stays is returned, and so is a 404 at
// once, for the test to refuse.
async function untilAnswered(ask, { tries = 4, wait = 2000 } = {}) {
  let answer = await ask();
  for (let asked = 1; asked < tries && answer?.status() >= 500; asked += 1) {
    await new Promise((done) => { setTimeout(done, wait); });
    answer = await ask();
  }
  return answer;
}

export const hostAnswer = (request, url, patience) => untilAnswered(() => request.get(url), patience);

/** Whether the host gave this answer; one a test plants with `route.fulfill` has no server. */
const fromHost = async (response) => (await response.serverAddr()) !== null;

/** Makes `page.goto` load a page again while the host answers it, or a file it loads with it, with a
 * 5xx. What the refused load wrote to the console goes with it; every other error stays for the
 * test to see, and so does a 5xx the test planted itself. A reload, because opening the same address
 * with a `#` again loads nothing. */
export function openPatiently(page, errors, { counts = fromHost, ...patience } = {}) {
  const open = page.goto.bind(page);
  page.goto = async (...args) => {
    const before = errors.length;
    let refusals;
    const watch = (r) => { if (r.status() >= 500 && r.url().startsWith(BASE)) refusals.push(r); };
    let load = () => open(...args);
    let answer;
    page.on('response', watch);
    try {
      await untilAnswered(async () => {
        errors.length = before;
        refusals = [];
        answer = await load();
        load = () => page.reload(args[1]);
        for (const r of refusals) if (await counts(r)) return r;
        return null;
      }, patience);
    } finally { page.off('response', watch); }
    return answer;
  };
}

// Every page the sitemap lists.
export function sitemapUrls() {
  return [...siteText('sitemap.xml').matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
}

/** Whether the sitemap lists the page this address leads to: true of the build and of production,
 * which has no files to look into (`fileFor`). */
export const isPage = (url) => sitemapUrls().includes(url.replace(/[?#].*/, ''));

/** Every word of the page, those drawn on a canvas too, in a font as wide as a Linux reader's: the
 * site asks for Inter first, so Inter is made the wide font. Call it before the page is opened. */
export async function wideInter(page) {
  await page.addInitScript(() => {
    for (const [weight, cut] of [['100 500', ''], ['600 900', ' Bold']]) {
      const face = new FontFace('Inter', `local('Verdana${cut}'), local('DejaVu Sans${cut}')`, { weight });
      document.fonts.add(face);
      face.load();
    }
  });
}

/** Sets the page in a font as wide as the one a Linux reader gets: the site names its fonts and
 * ships none, so a layout that only fits a Mac's is broken for others. */
export async function widerFont(page) {
  const font = "Verdana, 'DejaVu Sans'";
  await page.addStyleTag({ content: `html, body { font-family: ${font}, sans-serif !important; }` });
  const wider = await page.evaluate((f) => {
    const c = document.createElement('canvas').getContext('2d');
    const width = (family) => { c.font = `20px ${family}`; return c.measureText('handover in plain words').width; };
    return width(f) / width("Arial, 'Liberation Sans'");
  }, font);
  expect(wider, 'this machine has no wide font to test with').toBeGreaterThan(1.1);
}

// Every link and asset of a built page is relative to the page (scripts/relativize.mjs, I0490), so
// a test asserts the address a reader's browser follows, resolved against the page, never the text
// of the attribute.

/** The address `href` leads to from the page at `pageUrl` (BASE + its path), as a browser resolves
 * it. For tests that read a page's HTML from the build rather than open it. */
export const resolveHref = (href, pageUrl) => new URL(href, pageUrl).href;

/** The page a built file is: `en/rules/index.html` is BASE + `en/rules/`. */
export const pageUrlOf = (rel) => BASE + rel.replace(/(^|\/)index\.html$/, '$1');

/** Every `href="..."` of an HTML text, resolved against the page at `pageUrl`. */
export const hrefsIn = (html, pageUrl) => [...html.matchAll(/href="([^"]*)"/g)].map((m) => resolveHref(m[1], pageUrl));

/** A selector for elements whose resolved address (href, else src) is `value`; with `op` '^=',
 * '$=' or '*=' it starts with, ends with or contains it, as CSS attribute operators do. The element
 * a chain stands on counts too: `main a >> ${linkTo(url)}` is a link of main to url. */
export const linkTo = (value, op = '') => `resolved=${op}${value}`;

// The engine behind linkTo, registered once per worker before any page opens.
const resolvedEngine = () => {
  const address = (el) => {
    const raw = el.getAttribute('href') ?? el.getAttribute('src');
    if (raw === null) return null;
    try { return new URL(raw, el.baseURI).href; } catch { return null; }
  };
  const queryAll = (root, selector) => {
    const [, op = '=', want] = /^(\^=|\$=|\*=)?([\s\S]*)$/.exec(selector);
    const ok = {
      '=': (v) => v === want, '^=': (v) => v.startsWith(want), '$=': (v) => v.endsWith(want), '*=': (v) => v.includes(want),
    }[op];
    const self = root.matches?.('[href],[src]') ? [root] : [];
    return [...self, ...root.querySelectorAll('[href],[src]')].filter((el) => {
      const v = address(el);
      return v !== null && ok(v);
    });
  };
  return { query: (root, selector) => queryAll(root, selector)[0] ?? null, queryAll };
};

/** The address an element leads to, read in the page: its href, else its src, resolved. */
const addressOf = (el) => {
  const raw = el.getAttribute('href') ?? el.getAttribute('src');
  return raw === null ? null : new URL(raw, el.baseURI).href;
};

export const expect = baseExpect.extend({
  /** `await expect(link).toLinkTo(url)`: the element's resolved href (else src) is `url`, or
   * matches it when it is a RegExp; retried like toHaveAttribute. */
  async toLinkTo(locator, expected, { timeout = this.timeout } = {}) {
    let actual;
    let failure;
    const read = async () => {
      try {
        actual = await locator.evaluate(addressOf, undefined, { timeout: Math.min(1000, timeout || 1000) });
        failure = undefined;
      } catch (e) {
        actual = undefined;
        failure = e.message.split('\n')[0];
      }
      return actual;
    };
    const poll = baseExpect.poll(read, { timeout });
    const check = this.isNot ? poll.not : poll;
    let held = true;
    try {
      await (expected instanceof RegExp ? check.toMatch(expected) : check.toBe(expected));
    } catch {
      held = false;
    }
    const pass = this.isNot ? !held : held;
    const message = () => [
      this.utils.matcherHint('toLinkTo', undefined, undefined, { isNot: this.isNot }),
      '',
      `Locator: ${locator}`,
      `Expected: ${this.isNot ? 'not ' : ''}${this.utils.printExpected(expected)}`,
      `Received: ${this.utils.printReceived(actual)}${failure ? ` (${failure})` : ''}`,
    ].join('\n');
    return { pass, message, name: 'toLinkTo', expected, actual };
  },
});

let engineRegistered = false;

export const test = base.extend({
  resolvedSelector: [async ({}, use) => { // eslint-disable-line no-empty-pattern
    if (!engineRegistered) {
      await selectors.register('resolved', resolvedEngine);
      engineRegistered = true;
    }
    await use();
  }, { scope: 'worker', auto: true }],
  context: async ({ context }, use) => {
    await serveBuild(context);
    await use(context);
  },
  page: async ({ page, browserName, javaScriptEnabled }, use, info) => {
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    const cover = browserName === 'chromium' && !LIVE && javaScriptEnabled !== false;
    // V8 keeps one document's counts: a navigation or reload drops them. So coverage is taken per
    // load: stopped and kept before every goto and reload, then restarted.
    const kept = [];
    // The site's own scripts.
    const mine = (e) => /\/js\/(gf-[a-z-]+|site)\.js/.test(e.url);
    const flush = async (restart) => {
      kept.push(...(await page.coverage.stopJSCoverage()).filter(mine));
      if (restart) await page.coverage.startJSCoverage({ resetOnNavigation: false });
    };
    if (cover) {
      await page.coverage.startJSCoverage({ resetOnNavigation: false });
      for (const name of ['goto', 'reload']) {
        const original = page[name].bind(page);
        page[name] = async (...args) => { await flush(true); return original(...args); };
      }
    }
    // A click or a key that navigates drops the counts too: a test keeps them before it.
    page.keepCoverage = () => (cover ? flush(true) : undefined);
    page.consoleErrors = errors;
    if (LIVE) openPatiently(page, errors);
    await use(page);
    if (cover) {
      await flush(false);
      fs.mkdirSync(COVERAGE_DIR, { recursive: true });
      const id = `${info.titlePath.join(' ').replace(/[^a-z0-9]+/gi, '-').slice(0, 120)}-${info.repeatEachIndex}-${process.pid}`;
      fs.writeFileSync(path.join(COVERAGE_DIR, `${id}.json`), JSON.stringify(kept));
    }
  },
});

/** The pages that replay one scenario: everything below the simulations except the run with the
 * reader's own keys (own-keys.spec.mjs), which has no recorded digest to replay. */
export function simulationUrls() {
  return sitemapUrls().filter((u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u) && !/\/(vlastni-klice|own-keys)\/$/.test(u));
}

/** Shows the tree of the first figure of parts (gf/parts/composition.html) inside `scope`, the way
 * a reader does: by its tab from md up, by its select on a phone. Returns that tree. */
export async function partsTree(scope) {
  const fig = scope.locator('[data-composition]').first();
  const select = fig.locator('[data-view-select]');
  if (await select.isVisible()) await select.selectOption('tree');
  else await fig.locator('[data-look="tree"]').click();
  const tree = fig.locator('[data-part-view="tree"]');
  await expect(tree).toBeVisible();
  return tree;
}

/** Chooses a part in that tree by the words on it: the figure shows the drawing with the part
 * chosen, and a simulation on the page moves to the part's step. */
export async function choosePart(scope, name) {
  const tree = await partsTree(scope);
  await tree.locator('[data-locate]:visible', { hasText: name }).first().click();
}
