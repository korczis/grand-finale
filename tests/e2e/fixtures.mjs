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
export const BASE = (process.env.GF_BASE || 'https://korczis.github.io/grand-finale/').replace(/\/?$/, '/');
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
const CURL = ['-fsSL', '--retry', '3', '--retry-delay', '2', '--retry-connrefused', '--max-time', '30'];
export function siteText(rel) {
  if (!LIVE) return fs.readFileSync(path.join(PUBLIC, rel), 'utf8');
  return execFileSync('curl', [...CURL, BASE + rel], { encoding: 'utf8' });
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

/** Makes `page.goto` open a page again while the host answers it with a 5xx. What the refused load
 * wrote to the console goes with it; every other error stays for the test to see. */
export function openPatiently(page, errors, patience) {
  const open = page.goto.bind(page);
  page.goto = (...args) => {
    const before = errors.length;
    return untilAnswered(() => { errors.length = before; return open(...args); }, patience);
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
