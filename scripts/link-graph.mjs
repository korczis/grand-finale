#!/usr/bin/env node
// The link-graph gate of the built site (rule project.pages-are-linked-both-ways): every page the
// sitemap lists is reached from at least `min_in` other pages and leads to at least `min_out`
// pages, counting only links inside <main> (never the navigation, sidebar or footer, which link
// everything and so prove nothing). The floors and the exceptions live in one policy file; an
// exception carries its reason, and an exception that now passes fails the gate, so the list
// only shrinks. A page without <main> is refused by name, never read as a page with no links.
//
//   node scripts/link-graph.mjs <public dir> --site <base url> --policy <json> [--report <json>]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export function mainOf(html) {
  const m = html.match(/<main[\s>][\s\S]*?<\/main>/i);
  return m ? m[0] : '';
}

export function linksOf(html, pageUrl, site) {
  const out = new Set();
  for (const m of mainOf(html).matchAll(/<a\s[^>]*href\s*=\s*"([^"]*)"/gi)) {
    let u;
    try {
      u = new URL(m[1].replaceAll('&amp;', '&'), pageUrl);
    } catch {
      continue;
    }
    u.hash = '';
    u.search = '';
    const s = u.href;
    if (s.startsWith(site) && s !== pageUrl) out.add(s);
  }
  return out;
}

export function graph(pages, site) {
  const urls = new Set(pages.keys());
  const outs = new Map();
  const ins = new Map([...urls].map((u) => [u, new Set()]));
  for (const [u, html] of pages) {
    const ls = [...linksOf(html, u, site)].filter((l) => urls.has(l));
    outs.set(u, new Set(ls));
    for (const l of ls) ins.get(l).add(u);
  }
  return { outs, ins };
}

export function judge(pages, site, policy) {
  const { outs, ins } = graph(pages, site);
  const exempt = policy.exempt || {};
  const failures = [];
  const rows = [];
  for (const u of pages.keys()) {
    const key = u.slice(site.length - 1);
    const nIn = ins.get(u).size;
    const nOut = outs.get(u).size;
    if (!mainOf(pages.get(u))) {
      rows.push({ page: key, in: nIn, out: nOut, ok: false });
      failures.push(`${key}: no <main>, so its links cannot be counted`);
      continue;
    }
    const short = [];
    if (nIn < policy.min_in) short.push(`${nIn} inbound < ${policy.min_in}`);
    if (nOut < policy.min_out) short.push(`${nOut} outbound < ${policy.min_out}`);
    rows.push({ page: key, in: nIn, out: nOut, ok: short.length === 0 });
    if (short.length && !exempt[key]) failures.push(`${key}: ${short.join(', ')}`);
    if (!short.length && exempt[key]) failures.push(`${key}: passes now, remove its exception`);
  }
  for (const key of Object.keys(exempt)) {
    if (!pages.has(site.slice(0, -1) + key)) failures.push(`${key}: exception for a page the sitemap does not list`);
    if (!String(exempt[key] || '').trim()) failures.push(`${key}: exception without a reason`);
  }
  return { failures, rows };
}

export function readSite(dir, site) {
  const sitemap = fs.readFileSync(path.join(dir, 'sitemap.xml'), 'utf8');
  const pages = new Map();
  for (const [, loc] of sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)) {
    if (!loc.startsWith(site)) continue;
    const f = path.join(dir, loc.slice(site.length), 'index.html');
    if (fs.existsSync(f)) pages.set(loc, fs.readFileSync(f, 'utf8'));
  }
  return pages;
}

function cli(argv) {
  const opt = (n) => {
    const i = argv.indexOf(n);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  const dir = argv[0];
  const site = (opt('--site') || '').replace(/\/?$/, '/');
  const policy = JSON.parse(fs.readFileSync(opt('--policy'), 'utf8'));
  const pages = readSite(dir, site);
  if (!pages.size) {
    console.error(`link-graph: no page of ${site} found in ${dir}/sitemap.xml`);
    return 2;
  }
  const { failures, rows } = judge(pages, site, policy);
  if (opt('--report')) fs.writeFileSync(opt('--report'), `${JSON.stringify(rows, null, 2)}\n`);
  const ok = rows.filter((r) => r.ok).length;
  console.log(`link-graph: ${ok}/${rows.length} pages meet ${policy.min_in} in / ${policy.min_out} out; ${Object.keys(policy.exempt || {}).length} exception(s)`);
  for (const f of failures) console.error(`  ${f}`);
  return failures.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = cli(process.argv.slice(2)); // exit() would cut a long report short
