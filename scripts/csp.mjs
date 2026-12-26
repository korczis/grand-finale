// Every page carries its own Content-Security-Policy (I0495). The site promises that nothing a
// reader does leaves the browser, and the pages keep that promise themselves: a proxy in front of
// the host can still add a script to the HTML it passes on. On 2026-12-19 Cloudflare added its Web
// Analytics beacon to ifever.dev, and the production check saw requests to
// static.cloudflareinsights.com. GitHub Pages sets no response header for us, so the policy is a
// <meta http-equiv> placed before the first script of each page. It allows scripts only from the
// site itself and the page's own inline scripts, each by the sha256 of its exact text (derived here
// from the built page, never typed). Alpine's standard build evaluates its expressions
// ('unsafe-eval') and the engine is WebAssembly ('wasm-unsafe-eval'). Neither lets a script or a
// request reach another origin.
//
//   node scripts/csp.mjs <dir>            writes the policy into every .html under <dir>
//   node scripts/csp.mjs <dir> --check    writes nothing, refuses a page whose policy is missing,
//                                         or whose hashes no longer match its inline scripts
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** The directives every page shares; script-src gains the page's own hashes. */
export const DIRECTIVES = [
  ["default-src", "'self'"],
  ["script-src", "'self' 'unsafe-eval' 'wasm-unsafe-eval'"],
  ["style-src", "'self' 'unsafe-inline'"],
  ["img-src", "'self' data: blob:"],
  ["font-src", "'self' data:"],
  ["connect-src", "'self'"],
  ["worker-src", "'self' blob:"],
  ["object-src", "'none'"],
  ["base-uri", "'self'"],
  ["form-action", "'self'"],
];

const SCRIPT = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
const META = /<meta http-equiv="Content-Security-Policy" content="[^"]*">/i;
// The types a browser runs; any other type (application/ld+json, a template) is data.
const RUN = new Set(['', 'text/javascript', 'application/javascript', 'module']);

/** The type a script tag declares, lower case, or '' when it declares none. */
function typeOf(attrs) {
  const m = /\btype\s*=\s*["']?([^"'\s>]+)/i.exec(attrs);
  return m ? m[1].toLowerCase() : '';
}

/** The text of every inline script the browser would run, in page order. */
export function inlineScripts(html) {
  const out = [];
  for (const [, attrs, body] of html.replace(META, '').matchAll(SCRIPT)) {
    if (/\bsrc\s*=/i.test(attrs) || !RUN.has(typeOf(attrs))) continue;
    out.push(body);
  }
  return out;
}

/** The CSP source of a script's exact text. */
export const hash = (text) => `'sha256-${crypto.createHash('sha256').update(text, 'utf8').digest('base64')}'`;

/** The policy for a page: the shared directives with the page's own script hashes. */
export function policyFor(html) {
  const hashes = [...new Set(inlineScripts(html).map(hash))].sort();
  return DIRECTIVES.map(([k, v]) => (k === 'script-src' && hashes.length ? `${k} ${v} ${hashes.join(' ')}` : `${k} ${v}`)).join('; ');
}

const tag = (policy) => `<meta http-equiv="Content-Security-Policy" content="${policy}">`;

/** The page with its policy, replacing an earlier one; null when the page has no <head>. */
export function apply(html) {
  const policy = policyFor(html);
  const bare = html.replace(META, '');
  // after <meta charset>, which must stay in the first bytes, else straight after <head>
  const anchor = /<meta charset=[^>]*>/i.exec(bare) ?? /<head\b[^>]*>/i.exec(bare);
  if (!anchor) return null;
  const at = anchor.index + anchor[0].length;
  if (/<script\b/i.test(bare.slice(0, at))) return null;
  return `${bare.slice(0, at)}${tag(policy)}${bare.slice(at)}`;
}

/** What is wrong with a built page's policy: absent, after a script, or stale. */
export function problem(html) {
  const m = META.exec(html);
  if (!m) return 'no Content-Security-Policy';
  if (/<script\b/i.test(html.slice(0, m.index))) return 'a script runs before the Content-Security-Policy';
  if (m[0] !== tag(policyFor(html))) return 'the Content-Security-Policy does not match the page\'s inline scripts';
  return null;
}

/** Every .html file under `dir`, relative to it. */
export function pages(dir) {
  return fs.readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((d) => d.isFile() && d.name.endsWith('.html'))
    .map((d) => path.relative(dir, path.join(d.parentPath, d.name)))
    .sort();
}

/** Write (or with check, judge) every page under `dir`; the failures, one line each. */
export function run(dir, { check = false } = {}) {
  const failures = [];
  for (const rel of pages(dir)) {
    const file = path.join(dir, rel);
    const html = fs.readFileSync(file, 'utf8');
    if (check) {
      const why = problem(html);
      if (why) failures.push(`${rel}: ${why}`);
      continue;
    }
    const next = apply(html);
    if (next === null) failures.push(`${rel}: no <head> before its first script to hold the Content-Security-Policy`);
    else if (next !== html) fs.writeFileSync(file, next);
  }
  return { pages: pages(dir).length, failures };
}

/** The command line: exit 0 when every page holds its policy, 1 otherwise, 2 on a usage error. */
export function main(argv, log = console.log, err = console.error) {
  const dir = argv.find((a) => !a.startsWith('--'));
  if (!dir || !fs.existsSync(dir)) {
    err('usage: node scripts/csp.mjs <dir> [--check]');
    return 2;
  }
  const check = argv.includes('--check');
  const { pages: n, failures } = run(dir, { check });
  for (const f of failures) err(`csp: ${f}`);
  log(`csp: ${n} page(s) ${check ? 'checked' : 'written'}, ${failures.length} failure(s)`);
  return failures.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2)); // exit() would cut a long report short
