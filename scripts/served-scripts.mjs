// What a reader's browser is really given (I0495): opens a few pages of the served site in
// Chromium and refuses any script that comes from another origin. A proxy in front of the host can
// add one to the HTML for some visitors only: from 2026-12-19 Cloudflare added its Web Analytics
// beacon on ifever.dev for the hosted runners and never for a reader in Czechia. The policy of each
// page blocks it, but every page then reports an error, so the whole suite fails one test at a
// time. This says the one cause in seconds, before the suite starts.
//
//   node scripts/served-scripts.mjs <base url>
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** The pages opened: both home pages and a deep one. */
export const PAGES = ['', 'en/', 'pravidla/aktivita-neni-potvrzeni/'];

/** The addresses among `srcs` that are not on the origin of `base`, each once, without a query. */
export function foreign(base, srcs) {
  const { origin } = new URL(base);
  return [...new Set(srcs.map((s) => new URL(s, base))
    .filter((u) => u.origin !== origin && /^https?:$/.test(u.protocol))
    .map((u) => u.origin + u.pathname))];
}

/** One line for each script another origin added to a page of `base`. */
export async function added(base, browser, pages = PAGES) {
  const out = [];
  for (const rel of pages) {
    const page = await browser.newPage();
    const url = new URL(rel, base).href;
    await page.goto(url, { waitUntil: 'load' });
    const srcs = await page.evaluate(() => [...document.querySelectorAll('script[src]')]
      .map((s) => s.src));
    if (!srcs.length) out.push(`${url} loads no script at all: this is not the page we ship`);
    out.push(...foreign(base, srcs).map((s) => `${url} was served with ${s}, which we do not ship`));
    await page.close();
  }
  return out;
}

/* The run as a command; added() above carries everything it decides and is tested in-process. */
/* node:coverage disable */
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { chromium } = await import('@playwright/test');
  const browser = await chromium.launch();
  const found = await added(process.argv[2], browser);
  await browser.close();
  for (const f of found) console.error(`::error::${f}`);
  if (found.some((f) => f.includes('cloudflareinsights'))) {
    console.error('::error::Cloudflare: Web Analytics, the site, Manage site, Disable. The choice '
      + '"excluding visitor data in the EU" still adds it for everyone else.');
  }
  if (!found.length) console.log(`served-scripts: ${PAGES.length} pages, no script from elsewhere`);
  process.exit(found.length ? 1 : 0);
}
/* node:coverage enable */
