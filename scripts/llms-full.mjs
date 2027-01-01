#!/usr/bin/env node
// llms-full.txt: the text of every page of the built site in one Markdown file (issue I0021). It is
// made from the pages themselves after each build and never committed, so it cannot say anything else
// than they do. The pages are the sitemap's, in its order, one part per language.
//
// What a reader of the file cannot use is left out: navigation, buttons, forms, and what a script
// shows later. A paragraph or a list that an earlier page of the same language has already given is not
// given again; a short text (a status, a number, a label) always stays, because it says something about
// its own page. The build refuses a page without a text.
//
//   node scripts/llms-full.mjs <public dir> --site <base url>
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { mainOf } from './link-graph.mjs';
import { decode, flat, headOf, metaOf, metas } from './vendor/site-kit/core.mjs';

export const FILE = 'llms-full.txt';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
const INLINE = new Set(['a', 'abbr', 'b', 'bdi', 'cite', 'code', 'data', 'del', 'em', 'i', 'ins', 'kbd', 'mark', 'q', 's', 'samp', 'small', 'span', 'strong', 'sub', 'sup', 'time', 'u', 'var', 'wbr']);
const SILENT = new Set(['button', 'dialog', 'form', 'nav', 'output', 'select', 'svg', 'textarea']);
const TAG = /<!--[\s\S]*?-->|<(script|style|template)\b[\s\S]*?<\/\1>|<\/([a-z][\w-]*)\s*>|<([a-z][\w-]*)((?:\s+[^\s=>"']+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>"']+))?)*)\s*\/?>|[^<]+/gi;
// A paragraph or a list this long can be left out when an earlier page has given it.
const REPEATED = 80;

/** A decoration, a second telling of what the page says elsewhere (the tree and the table of a drawing, the table of a list), or a text shown only after a script asks for it; a view of the page behind its tab is
 * the page's own. */
const unsaid = (attrs) => /\s(?:aria-hidden="true"|data-twin(?=[\s=]|$))/.test(attrs)
  || (/\s(?:hidden|x-cloak)(?=[\s=]|$)/.test(attrs) && !/\sdata-(?:part-)?view=/.test(attrs));

/** The texts of `<main>` in order: `{ level, item, text }`: the level of a heading (the name of a part
 * that opens is the lowest), and the number of the list a text stands in. */
export function blocks(html) {
  const out = [];
  const open = [];
  let text = '';
  let lists = 0;
  let after = '';
  const flush = () => {
    const said = flat(decode(text)).replace(/ (?=[.,;:!?)])/g, '');
    text = '';
    if (!/[\p{L}\p{N}]/u.test(said)) return;
    const heading = open.findLast((e) => /^(?:h[1-6]|summary)$/.test(e.tag));
    const level = heading ? Number(heading.tag[1]) || 6 : 0;
    out.push({ level, item: open.some((e) => e.tag === 'li') ? open.findLast((e) => e.list)?.list ?? 0 : 0, text: said });
  };
  for (const [all, , close, tag, attrs] of mainOf(html).matchAll(TAG)) {
    const name = (close ?? tag)?.toLowerCase();
    if (!name) {
      if (!all.startsWith('<') && !open.some((e) => e.silent)) text += all;
      after = '';
      continue;
    }
    // Two links or marks side by side have a gap on the page and none in the markup.
    if (name === 'span' || (name === 'a' && tag && after === 'a')) text += ' ';
    after = close ? name : '';
    if (name === 'td' || name === 'th') text += close ? ' | ' : '';
    else if (name === 'br') text += ' ';
    else if (!INLINE.has(name)) flush();
    if (close) {
      const i = open.findLastIndex((e) => e.tag === name);
      if (i >= 0) open.length = i;
    } else if (!VOID.has(name)) open.push({ tag: name, list: /^[ou]l$/.test(name) ? (lists += 1) : 0, silent: (SILENT.has(name) && !/\sdata-locate/.test(attrs)) || unsaid(attrs) });
  }
  flush();
  return out.map((b) => ({ ...b, text: b.text.replace(/(?:\s*\|)+$/, '') }));
}

/** One page as Markdown under a second-level heading; `given` remembers the long texts so far. */
export function page({ url, html }, given) {
  const said = blocks(html);
  const title = said.find((b) => b.level === 1)?.text;
  const description = metaOf(metas(headOf(html).head), 'description')[0]?.content;
  const lists = Map.groupBy(said.filter((b) => b.item && !b.level), (b) => b.item);
  const heard = new Map([...lists].map(([n, items]) => [n, items.map((b) => b.text).join('\n')]));
  const known = new Set([...heard].filter(([, text]) => text.length >= REPEATED && given.has(text)).map(([n]) => n));
  const kept = said.filter((b) => {
    if (b.level === 1 || (!b.level && b.text === flat(description))) return false;
    if (b.level) return true;
    if (known.has(b.item) || (b.text.length >= REPEATED && given.has(b.text))) return false;
    given.add(b.text);
    if (b.item) given.add(heard.get(b.item));
    return true;
  });
  // A heading stays only with something under it.
  const under = kept.filter((b, i) => {
    const next = kept.slice(i + 1).find((n) => !n.level || n.level <= b.level);
    return !b.level || (next && !next.level);
  });
  if (!title || !said.some((b) => !b.level)) throw new Error(`${url}: the page has no ${title ? 'text' : 'title'}`);
  const lines = [`## ${title}`, '', url, '', ...(description ? [`> ${flat(description)}`, ''] : [])];
  under.forEach((b, i) => {
    const line = b.level ? `${'#'.repeat(Math.min(b.level + 1, 6))} ${b.text}` : b.item ? `- ${b.text}` : b.text;
    lines.push(line);
    if (!(b.item && !b.level && under[i + 1]?.item && !under[i + 1].level)) lines.push('');
  });
  return lines.join('\n');
}

/** The whole file. `pages` are `{ url, lang, html }`; each language is named in its own words. */
export function full(pages, { name, description }) {
  const out = [`# ${name}: the text of every page`, '', `> ${description}`, '',
    `Made from the ${pages.length} pages of the site at its build. A paragraph that stands on more pages of one language is given once, at the first of them.`, ''];
  for (const lang of new Set(pages.map((p) => p.lang))) {
    const given = new Set();
    const own = new Intl.DisplayNames([lang], { type: 'language' }).of(lang);
    out.push(`# ${own[0].toLocaleUpperCase(lang)}${own.slice(1)}`, '', ...pages.filter((p) => p.lang === lang).map((p) => page(p, given)));
  }
  return `${out.join('\n').replace(/\n{3,}/g, '\n\n').trimEnd()}\n`;
}

/** The pages of a built site, in the order of its sitemap. */
export function read(dir, site) {
  const urls = [...fs.readFileSync(path.join(dir, 'sitemap.xml'), 'utf8').matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => decode(m[1]));
  return urls.map((url) => {
    const html = fs.readFileSync(path.join(dir, decodeURIComponent(url.slice(site.length)), 'index.html'), 'utf8');
    return { url, lang: html.match(/<html\b[^>]*\blang="([^"]+)"/i)[1], html };
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [dir, flag, site] = process.argv.slice(2);
  if (!dir || flag !== '--site' || !site) {
    console.error('usage: node scripts/llms-full.mjs <public dir> --site <base url>');
    process.exit(2);
  }
  const pages = read(dir, site);
  const text = full(pages, JSON.parse(fs.readFileSync(path.join(ROOT, 'site/site-kit.json'), 'utf8')));
  fs.writeFileSync(path.join(dir, FILE), text);
  console.log(`llms-full: ${pages.length} pages, ${Math.round(Buffer.byteLength(text) / 1024)} KiB`);
}
