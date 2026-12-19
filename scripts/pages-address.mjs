// The site's one address (I0473). registry/site.toml declares where the site is served; the build,
// the end-to-end run and the production check all read it from here. GitHub Pages holds its own
// copy (the repository's custom domain), so the pages workflow passes that one in and this refuses a
// build when the two name another host or path. Without it, a domain set or cleared in the
// settings would build every canonical, sitemap and card address for a host the site no longer
// answers on, and a Pages address without HTTPS would build its assets as http:// under an
// https:// page.
//
//   node scripts/pages-address.mjs                 prints base_url=<declared address>
//   node scripts/pages-address.mjs --pages <url>   the same, after comparing it with Pages
//   node scripts/pages-address.mjs --former        asks each former address (registry/site.toml
//                                                  `former`) and refuses one that does not send
//                                                  a reader to the same page here
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** An address with one closing slash. */
export const slashed = (url) => `${url.replace(/\/+$/, '')}/`;

/** What is wrong with the declared address, alone and against site-kit.json and Pages. */
export function problems(declared, kit, pages) {
  const out = [];
  let own;
  try {
    own = new URL(declared);
  } catch {
    return [`registry/site.toml: base_url '${declared}' is not an address`];
  }
  if (own.protocol !== 'https:') out.push(`registry/site.toml: base_url '${declared}' is not https`);
  if (slashed(kit.site ?? '') !== slashed(declared)) {
    out.push(`site/site-kit.json: site '${kit.site}' is not the declared '${slashed(declared)}'`);
  }
  if (!String(kit.llms?.intro ?? '').includes(slashed(declared))) {
    out.push('site/site-kit.json: llms.intro does not link the declared address');
  }
  if (pages !== undefined) {
    let theirs;
    try {
      theirs = new URL(pages);
    } catch {
      return [...out, `GitHub Pages: '${pages}' is not an address`];
    }
    // The scheme may differ: Pages names http:// until it holds a certificate for the domain.
    if (theirs.host !== own.host || slashed(theirs.pathname) !== slashed(own.pathname)) {
      out.push(`GitHub Pages serves '${pages}', the repository declares '${declared}'`);
    }
  }
  return out;
}

/** The declared address, the former ones and the site-kit config, read from `root`. */
export function read(root) {
  const site = parse(fs.readFileSync(path.join(root, 'registry/site.toml'), 'utf8'));
  const kit = JSON.parse(fs.readFileSync(path.join(root, 'site/site-kit.json'), 'utf8'));
  return { declared: slashed(site.base_url), former: (site.former ?? []).map(slashed), kit };
}

/** The pages asked at each former address: both home pages and a deep page, so an old link to
 *  any page lands on the same path here. */
export const PROBES = ['', 'en/', 'pravidla/aktivita-neni-potvrzeni/'];

/** Whether `location`, the answer of `old + probe`, leads to the same page at `declared`. The
 *  scheme may be http:// while Pages holds no certificate for the domain. */
export function leadsHere(location, declared, probe) {
  const want = new URL(probe, declared);
  let got;
  try {
    got = new URL(location);
  } catch {
    return false;
  }
  return got.host === want.host && got.pathname === want.pathname;
}

/** Asks each former address, through `fetchFn`, without following the redirect. */
export async function former(declared, olds, fetchFn = fetch) {
  const out = [];
  for (const old of olds) {
    for (const probe of PROBES) {
      const res = await fetchFn(old + probe, { redirect: 'manual' });
      const location = res.headers.get('location') ?? '';
      const moved = res.status >= 300 && res.status < 400;
      if (!moved || !leadsHere(location, declared, probe)) {
        out.push(`${old}${probe} answers ${res.status} '${location}', not a redirect to ${declared}${probe}`);
      }
    }
  }
  return out;
}

/** The command line: the lines to print and the exit code. */
export async function main(argv, root = ROOT, fetchFn = fetch) {
  const at = argv.indexOf('--pages');
  const pages = at >= 0 ? argv[at + 1] ?? '' : undefined;
  const { declared, former: olds, kit } = read(root);
  const found = problems(declared, kit, pages);
  if (!found.length && argv.includes('--former')) found.push(...(await former(declared, olds, fetchFn)));
  if (found.length) return { lines: found.map((p) => `pages-address: ${p}`), code: 1 };
  return { lines: [`base_url=${declared}`], code: 0 };
}

/* The run as a command; main() above carries everything it decides and is tested in-process. */
/* node:coverage disable */
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { lines, code } = await main(process.argv.slice(2));
  (code ? console.error : console.log)(lines.join('\n'));
  process.exit(code);
}
/* node:coverage enable */
