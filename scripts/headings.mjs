#!/usr/bin/env node
// The heading gate of the built site (rule project.every-heading-and-card-leads-to-its-page): inside
// <main> every h2 and h3 of every page the sitemap lists is a link, or holds one as its only
// content. The link leads to a page and an anchor that exist. A heading links to its own page only
// when no other page of that language carries its name: a section that has a page leads there.
//
//   node scripts/headings.mjs <public dir> --site <base url>

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { mainOf, readSite } from './link-graph.mjs';

const ENTITY = { amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ', '#39': "'", '#x27': "'", '#x2F': '/' };
const plain = (html) => html
  .replace(/<svg[\s\S]*?<\/svg>/gi, '')
  .replace(/<[^>]*>/g, ' ')
  .replace(/&([a-z]+|#x?[0-9a-f]+);/gi, (all, name) => ENTITY[name] ?? all)
  .replace(/\s+/g, ' ')
  .trim();
const href = (attributes) => (/\shref\s*=\s*"([^"]*)"/i.exec(attributes) || [])[1];
const same = (text) => text.toLocaleLowerCase('cs');

// What a script fills in later stands in a <template>; the static page has no such heading.
export function headingsOf(html) {
  const main = mainOf(html).replace(/<template[\s>][\s\S]*?<\/template>/gi, '');
  const out = [];
  for (const m of main.matchAll(/<h([23])(\s[^>]*)?>([\s\S]*?)<\/h\1>/gi)) {
    const before = main.slice(0, m.index);
    const open = before.lastIndexOf('<a ');
    const around = open > before.lastIndexOf('</a>') ? href(/<a(\s[^>]*)>/i.exec(main.slice(open))[1]) : undefined;
    const links = [...m[3].matchAll(/<a(\s[^>]*)>([\s\S]*?)<\/a>/gi)];
    const text = plain(m[3]);
    out.push({
      text,
      id: (/\sid\s*=\s*"([^"]*)"/i.exec(m[2] || '') || [])[1] || '',
      href: around ?? (links.length ? href(links[0][1]) : undefined),
      whole: around !== undefined || (links.length === 1 && plain(links[0][2]) === text),
    });
  }
  return out;
}

const nameOf = (html) => plain((/<h1[\s>][\s\S]*?<\/h1>/i.exec(mainOf(html)) || [''])[0]);
const langOf = (html) => (/<html[^>]*\slang\s*=\s*"([^"]*)"/i.exec(html) || [])[1] || '';

export function judge(pages, site, { exists = () => true } = {}) {
  const failures = [];
  const named = new Map();
  for (const [url, html] of pages) {
    const key = `${langOf(html)} ${same(nameOf(html))}`;
    if (!named.has(key)) named.set(key, url);
  }
  let count = 0;
  for (const [url, html] of pages) {
    const page = url.slice(site.length - 1);
    for (const h of headingsOf(html)) {
      count += 1;
      const say = (what) => failures.push(`${page}: "${h.text}"${h.id ? ` (#${h.id})` : ''} ${what}`);
      if (h.href === undefined) { say('is no link'); continue; }
      if (!h.whole) { say('holds more than its link'); continue; }
      const target = new URL(h.href.replaceAll('&amp;', '&'), url);
      const anchor = decodeURIComponent(target.hash.slice(1));
      target.hash = '';
      target.search = '';
      if (!target.href.startsWith(site)) continue;
      const there = pages.get(target.href);
      if (there === undefined && !exists(target.href.slice(site.length))) { say(`leads to ${h.href}, which does not exist`); continue; }
      if (anchor && there !== undefined && !there.includes(`id="${anchor}"`)) { say(`leads to #${anchor}, which is not on ${target.href}`); continue; }
      const better = named.get(`${langOf(html)} ${same(h.text)}`);
      if (target.href === url && better && better !== url) say(`leads to its own page, and ${better} carries its name`);
    }
  }
  return { failures, count };
}

function cli(argv) {
  const dir = argv[0];
  const site = (argv[argv.indexOf('--site') + 1] || '').replace(/\/?$/, '/');
  const pages = readSite(dir, site);
  if (!pages.size) {
    console.error(`headings: no page of ${site} found in ${dir}/sitemap.xml`);
    return 2;
  }
  const file = (rel) => fs.existsSync(path.join(dir, decodeURIComponent(rel)));
  const { failures, count } = judge(pages, site, { exists: file });
  console.log(`headings: ${count} on ${pages.size} pages, ${failures.length} lead nowhere or to the wrong page`);
  for (const f of failures) console.error(`  ${f}`);
  return failures.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exit(cli(process.argv.slice(2)));
