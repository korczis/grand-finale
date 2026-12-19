// Shared fixtures: the site's base URL, the interception that serves the build under it, and
// per-test V8 coverage of the site's scripts (collected across navigations, written for the
// coverage gate in coverage.mjs).
import { test as base, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const PUBLIC = path.join(ROOT, 'site/public');
export const LIVE = process.env.GF_LIVE === '1';
export const BASE = (process.env.GF_BASE || 'https://ifever.dev/').replace(/\/?$/, '/');
export const COVERAGE_DIR = path.join(ROOT, 'test-results/coverage');

// The owner keeps Cloudflare Web Analytics on for ifever.dev (answer of 2026-12-19, I0495): for a
// visitor outside the EU, Cloudflare adds its beacon script to every page, and the beacon reports
// each page load to the site's own /cdn-cgi/rum. On production these are the only requests a page
// may make beyond the site's files; a local build has no Cloudflare, so there none is allowed.
// Returns 'script' or 'report' for one of them, otherwise null.
export function hostAnalytics(method, url, origin, { live = LIVE } = {}) {
  if (!live) return null;
  const u = new URL(url);
  const beacon = u.origin === 'https://static.cloudflareinsights.com' && /^\/beacon\.min\.js(\/[\w.-]+)?$/.test(u.pathname);
  if (method === 'GET' && beacon) return 'script';
  if (method === 'POST' && u.origin === origin && u.pathname === '/cdn-cgi/rum') return 'report';
  return null;
}

// The analytics reports that carry anything the reader made (a digest, a key), as it is or as a URL
// encodes it. A report may carry none (I0495).
export function reportsNaming(reports, made) {
  const marks = made.filter(Boolean).flatMap((v) => [v, encodeURIComponent(v)]);
  return reports.filter((body) => marks.some((m) => body.includes(m)));
}

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.xml': 'application/xml',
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

export const test = base.extend({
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
export { expect };

/** The pages that replay one scenario: everything below the simulations except the run with the
 * reader's own keys (own-keys.spec.mjs), which has no recorded digest to replay. */
export function simulationUrls() {
  return sitemapUrls().filter((u) => /\/(simulace|en\/simulate)\/[^/]+\/$/.test(u) && !/\/(vlastni-klice|own-keys)\/$/.test(u));
}
