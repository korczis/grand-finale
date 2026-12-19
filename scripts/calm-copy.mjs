#!/usr/bin/env node
// The calm-copy gate of the built site (rule project.presentation-doctrine, lines 9 and 10), over
// every page the sitemap lists and inside <main> only:
//
//   gf.death-words-placed          no h1 or h2 carries a listed death word;
//   gf.no-death-imagery            no picture's text or file name carries a listed funeral motif;
//   gf.reading-level-per-audience  a page whose declared view is in `plain_views` reads within
//                                  `max_lix` (LIX: words per sentence plus the share of words
//                                  longer than six letters).
//
// The lists and their exceptions are the policy file. An exception nothing needs any more fails,
// and so does a listed LIX the page no longer reaches, so the file only shrinks. A picture with
// neither text nor a telling file name cannot be judged here.
//
//   node scripts/calm-copy.mjs <public dir> --site <base url> --policy <json>

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { mainOf, readSite } from './link-graph.mjs';

const ENTITY = { amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ', '#39': "'", '#x27': "'", '#x2F': '/' };
// A tag ends at the first `>` outside its quotes: a script's attribute may say `step > 4`.
const ATTRS = '(?:[^<>"\']|"[^"]*"|\'[^\']*\')*';
const INLINE = new RegExp(`</?(?:a|abbr|b|cite|code|em|i|mark|q|small|strong|sub|sup)(?=[\\s>])${ATTRS}>`, 'gi');
const TAG = new RegExp(`</?[a-z]${ATTRS}>`, 'gi');
const plain = (html) => html
  .replace(INLINE, '')
  .replace(TAG, ' ')
  .replace(/&([a-z]+|#x?[0-9a-f]+);/gi, (all, name) => ENTITY[name] ?? all)
  .replace(/\s+/g, ' ')
  .trim();
const IMG = new RegExp(`<img(?=[\\s/>])${ATTRS}>`, 'gi');
const BLOCK = new RegExp(`<(p|li|dd|blockquote|figcaption)(?=[\\s>])${ATTRS}>([\\s\\S]*?)</\\1>`, 'gi');
const attribute = (tag, name) => plain((new RegExp(`\\s${name}\\s*=\\s*"([^"]*)"`, 'i').exec(tag) || [])[1] || '');
const langOf = (html) => attribute((/<html[^>]*>/i.exec(html) || [''])[0], 'lang');
const viewOf = (html) => attribute((/<main[^>]*>/i.exec(html) || [''])[0], 'data-page-view');

/** The first listed word in a text. A word ending in `*` stands for every word that begins so. */
export function listed(text, words) {
  const spoken = text.toLocaleLowerCase('cs').match(/[\p{L}\p{M}]+/gu) || [];
  return spoken.find((w) => words.some((x) => (x.endsWith('*') ? w.startsWith(x.slice(0, -1)) : w === x)));
}

/** Every picture's words: the text it is described by and the words of its file name. */
export function picturesOf(main) {
  const images = [...main.matchAll(IMG)].map(([tag]) => [
    attribute(tag, 'alt'), path.basename(attribute(tag, 'src')).replace(/\.[a-z0-9]+$/i, ''),
  ].filter(Boolean).join(' '));
  const drawings = [...main.matchAll(/<svg\b[^>]*>(?:\s*<title[^>]*>[\s\S]*?<\/title>)?(?:\s*<desc[^>]*>[\s\S]*?<\/desc>)?/gi)]
    .map(([head]) => `${attribute(head, 'aria-label')} ${plain(head)}`.trim());
  return [...images, ...drawings].filter(Boolean);
}

/** The LIX of a page's running text and how many words it is measured on. Running text is a block
 *  of six words or more that ends as a sentence: a label or a row of a timeline is neither. */
export function lix(main) {
  const prose = main.replace(/<(script|style|template|svg|pre)[\s>][\s\S]*?<\/\1>/gi, ' ');
  const blocks = [...prose.matchAll(BLOCK)]
    .map((m) => plain(m[2])).filter((t) => t.split(' ').length >= 6 && /[.!?:]["“”»)]*$/u.test(t));
  const words = blocks.join(' ').match(/\p{L}[\p{L}\p{M}'’-]*/gu) || [];
  if (!words.length) return { lix: 0, words: 0 };
  const sentences = blocks.reduce((n, t) => n + Math.max(1, (t.match(/[.!?:]+["“”»)]*(?=\s+\S|$)/gu) || [])
    .length - (t.match(/\d\.(?=\s+[\p{Ll}\d])/gu) || []).length), 0);
  const long = words.filter((w) => [...w].length > 6).length;
  return { lix: Math.round(words.length / sentences + (100 * long) / words.length), words: words.length };
}

export function judge(pages, site, policy) {
  const failures = [];
  const measured = [];
  const used = new Set();
  const excused = (page, check) => {
    if (!policy.exempt?.[page]?.[check]) return false;
    used.add(`${page} ${check}`);
    return true;
  };
  for (const [url, html] of pages) {
    const page = url.slice(site.length - 1);
    const lang = langOf(html);
    const main = mainOf(html);
    const words = policy.death_words[lang];
    const motifs = policy.motifs[lang];
    if (!words || !motifs) { failures.push(`${page}: its language "${lang}" has no word list`); continue; }
    for (const m of main.matchAll(/<h([12])(?:\s[^>]*)?>([\s\S]*?)<\/h\1>/gi)) {
      const word = listed(plain(m[2]), words);
      if (word && !excused(page, 'words')) failures.push(`${page}: h${m[1]} "${plain(m[2])}" says "${word}"`);
    }
    for (const picture of picturesOf(main)) {
      const motif = listed(picture, motifs);
      if (motif && !excused(page, 'motifs')) failures.push(`${page}: the picture "${picture}" shows "${motif}"`);
    }
    if (!policy.plain_views.includes(viewOf(html))) continue;
    const r = lix(main);
    if (r.words < policy.min_words) continue;
    measured.push([page, r.lix]);
    const allowed = policy.lix[page];
    if (allowed === undefined) {
      if (r.lix > policy.max_lix) failures.push(`${page}: LIX ${r.lix}, over ${policy.max_lix}: shorter sentences or shorter words`);
    } else {
      used.add(`${page} lix`);
      if (r.lix > allowed) failures.push(`${page}: LIX ${r.lix}, over its listed ${allowed}`);
      else if (r.lix <= policy.max_lix) failures.push(`${page}: LIX ${r.lix} is within ${policy.max_lix}, so it leaves the list`);
      else if (r.lix < allowed) failures.push(`${page}: LIX ${r.lix} is below its listed ${allowed}: list ${r.lix}`);
    }
  }
  for (const [page, checks] of Object.entries(policy.exempt ?? {})) {
    for (const check of Object.keys(checks)) {
      if (!used.has(`${page} ${check}`)) failures.push(`${page}: its exception for ${check} is needed by nothing`);
    }
  }
  for (const page of Object.keys(policy.lix)) {
    if (!used.has(`${page} lix`)) failures.push(`${page}: its listed LIX belongs to no page that is measured`);
  }
  return { failures, measured };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const opt = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const site = opt('--site');
  const file = opt('--policy');
  if (!args[0] || args[0].startsWith('--') || !site || !file) {
    console.error('usage: calm-copy.mjs <public dir> --site <base url> --policy <json>');
    process.exit(2);
  }
  const pages = readSite(args[0], site);
  if (!pages.size) {
    console.error(`calm-copy: no page of ${site} found in ${args[0]}/sitemap.xml`);
    process.exit(2);
  }
  const policy = JSON.parse(fs.readFileSync(file, 'utf8'));
  const { failures, measured } = judge(pages, site, policy);
  for (const f of failures) console.error(`calm-copy: ${f}`);
  console.log(`calm-copy: ${pages.size} pages; ${measured.length} read as a story, ${measured.filter(([, l]) => l <= policy.max_lix).length} within LIX ${policy.max_lix}; ${failures.length} refused`);
  process.exit(failures.length ? 1 : 0);
}
