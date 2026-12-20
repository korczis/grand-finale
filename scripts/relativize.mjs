// Every link and asset of the built site is relative, so the same build works under any host and
// any path: korczis.github.io/grand-finale/, ifever.dev/, a local preview (I0490).
//
// Zola writes absolute URLs from base_url. On 2026-12-19 GitHub Pages moved the site to the
// custom domain ifever.dev and answered every https://korczis.github.io/grand-finale/... asset
// with a 301 to http://ifever.dev/...; the browser blocked each stylesheet and script as mixed
// content and the site showed unstyled. After this step a page names its own site only where an
// absolute address is the point: <link rel=canonical|alternate>, every <meta> (OpenGraph,
// Twitter), and the JSON-LD and other script bodies, which no tag rewrite touches. sitemap.xml,
// robots.txt and llms.txt stay absolute too.
//
// The generated content (site/content, from xtask) writes its links root-relative under the
// path of registry/site.toml's base_url (`](/grand-finale/slovnik/#plan)`), whatever host the
// build is for. --authored names that path, and such a reference is made relative as well.
//
// 404.html is served at any depth, so a page-relative path there would resolve against the
// missing address: it gets root-relative paths instead (still host-independent).
//
//   node scripts/relativize.mjs <out-dir> --site <absolute base ending in /> [--authored </path/>]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const TAG = /<([a-zA-Z][\w:-]*)((?:[^>"']|"[^"]*"|'[^']*')*)>/g;
const ATTR = /([^\s=/>]+)(\s*=\s*)("[^"]*"|'[^']*')/g;
const KEEP_REL = /(^|\s)(canonical|alternate)(\s|$)/i;

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** The path from the page `file` (site-relative, e.g. `pravidla/index.html`) to `target`
 * (site-relative, with its query and fragment), never empty. */
export function relativePath(file, target) {
  const cut = target.search(/[?#]/);
  const pathname = cut < 0 ? target : target.slice(0, cut);
  const rest = cut < 0 ? '' : target.slice(cut);
  const dir = path.posix.dirname(file);
  let rel = path.posix.relative(dir === '.' ? '' : dir, pathname);
  if ((pathname === '' || pathname.endsWith('/')) && rel !== '' && !rel.endsWith('/')) rel += '/';
  if (rel === '') rel = './';
  return rel + rest;
}

/** `html` of the page `file` with every attribute reference to `site` made relative, except
 * where an absolute address is required (canonical, alternate, meta). */
export function relativize(html, file, site, authored) {
  if (!/^https?:\/\/[^/]+\/(.*\/)?$/.test(site)) throw new Error(`relativize: --site must be an absolute base ending in /, not ${JSON.stringify(site)}`);
  authored ??= new URL(site).pathname;
  if (!/^\/(.*\/)?$/.test(authored)) throw new Error(`relativize: --authored must be a path from / ending in /, not ${JSON.stringify(authored)}`);
  const root = new URL(site).pathname;
  const notFound = file === '404.html';
  const ref = new RegExp(`${escape(site)}([^"'\\s)<>,]*)`, 'g');
  const own = new RegExp(`^(["'])${escape(authored)}(?!/)`);
  const to = (target) => (notFound ? root + target : relativePath(file, target));
  return html.replace(TAG, (tag, name, attrs) => {
    if (!attrs.includes(site) && !attrs.includes(`"${authored}`) && !attrs.includes(`'${authored}`)) return tag;
    const lower = name.toLowerCase();
    if (lower === 'meta') return tag;
    if (lower === 'link') {
      const rel = /\srel\s*=\s*("([^"]*)"|'([^']*)')/i.exec(attrs);
      if (rel && KEEP_REL.test(rel[2] ?? rel[3])) return tag;
    }
    const out = attrs.replace(ATTR, (all, key, eq, value) => {
      const quote = value[0];
      const inner = value.slice(1, -1);
      if (own.test(value)) return key + eq + quote + to(inner.slice(authored.length)) + quote;
      return value.includes(site) ? key + eq + value.replace(ref, (_, target) => to(target)) : all;
    });
    return `<${name}${out}>`;
  });
}

/** Rewrites every .html file under `out`; returns the files changed and references left. */
export function relativizeTree(out, site, authored) {
  let changed = 0;
  for (const entry of fs.readdirSync(out, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith('.html')) continue;
    const abs = path.join(entry.parentPath, entry.name);
    const file = path.relative(out, abs).split(path.sep).join('/');
    const html = fs.readFileSync(abs, 'utf8');
    const next = relativize(html, file, site, authored);
    if (next !== html) {
      fs.writeFileSync(abs, next);
      changed += 1;
    }
  }
  return changed;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [out] = process.argv.slice(2);
  const i = process.argv.indexOf('--site');
  try {
    if (!out || i < 0) throw new Error('usage: node scripts/relativize.mjs <out-dir> --site <base/>');
    const j = process.argv.indexOf('--authored');
    const n = relativizeTree(out, process.argv[i + 1], j < 0 ? undefined : process.argv[j + 1]);
    console.log(`relativize: ${n} page(s) link relatively`);
  } catch (e) {
    console.error(e.message);
    process.exitCode = 2;
  }
}
