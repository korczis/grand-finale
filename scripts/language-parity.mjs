#!/usr/bin/env node
// The language-parity gate of the built site (rule project.languages-say-the-same): the Czech and the
// English page of one entity are the same page in two languages. Every pair is found from the pages'
// own hreflang links, and both are read inside <main>, as a reader gets them. A pair must agree on
//   sections   the headings in order, by level and id
//   links      where each link leads, as the entity and the fragment, never as the address; a
//              heading whose id is the slug of its own text is named by its place on the page, and
//              a file named after the page's own language (plan.cs.json) is one file in two languages
//   controls   buttons, fields, disclosures and tabs, with their components and data attributes
//   statuses   every status badge, in order
//   notices    every role=note or role=alert block
// and neither page may show an interface word of the other language: a text, label, alt, title or
// placeholder that is the other language's entry in the site's translation table (site/config.toml)
// and no entry of its own. Code, the engineers' raw trace and text marked with another `lang` are
// data, not interface. Both descriptions and titles must exist and differ between the languages.
//
// The whole page is compared, so nothing here names a page, a section or a word. The policy file names
// the pages that links made from the words of a text lead to (`by_words`, the glossary: the two
// languages use a term in other sentences), the documents outside the site that have an address per
// language (`twins`: a Czech page links the Czech one) and the pairs that must differ (`exempt`), each
// with its reason. An entry that no longer applies fails the gate, so the file only shrinks.
//
//   node scripts/language-parity.mjs <public dir> --site <base url> --policy <json> [--json <file>]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { mainOf, readSite } from './link-graph.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
const SPOKEN = ['aria-label', 'alt', 'title', 'placeholder'];
const CONTROLS = new Set(['button', 'input', 'select', 'textarea', 'summary']);
const CONTROL_ROLES = new Set(['tab', 'slider', 'switch', 'checkbox', 'radio', 'menuitem']);
const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ', '#39': "'", '#x27': "'", '#x2F': '/' };
const decode = (s) => s.replace(/&(amp|lt|gt|quot|nbsp|#39|#x27|#x2F);/g, (_, e) => ENTITIES[e]);
const tidy = (s) => s.replace(/\s+/g, ' ').trim();

// <main> as a flat list: { tag, attrs, own, text, said, silent } in document order; `text` is the
// element's own and nested text, `silent` whether it stands in code, raw data or another language,
// and `said` the text without its silent parts.
export function elements(html, lang) {
  const out = [];
  const open = [];
  for (const m of mainOf(html).matchAll(/<!--[\s\S]*?-->|<(script|style|template)\b[\s\S]*?<\/\1>|<\/([a-z][\w-]*)\s*>|<([a-z][\w-]*)((?:\s+[^\s=>"']+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>"']+))?)*)\s*\/?>|[^<]+/gi)) {
    if (m[2]) {
      const i = open.findLastIndex((e) => e.tag === m[2].toLowerCase());
      if (i >= 0) open.length = i;
    } else if (m[3]) {
      const tag = m[3].toLowerCase();
      const attrs = Object.fromEntries([...m[4].matchAll(/([^\s=>"']+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>"']+)))?/g)].map((a) => [a[1], decode(a[2] ?? a[3] ?? a[4] ?? '')]));
      const silent = (open.at(-1)?.silent ?? false) || ['code', 'pre', 'kbd'].includes(tag)
        || 'data-engineers' in attrs || (attrs.lang && attrs.lang !== lang);
      const e = { tag, attrs, own: '', text: '', said: '', silent: Boolean(silent) };
      out.push(e);
      if (!VOID.has(tag)) open.push(e);
    } else if (!m[0].startsWith('<')) {
      const text = decode(m[0]);
      if (open.length) open.at(-1).own += ` ${text} `;
      const silent = open.at(-1)?.silent;
      for (const e of open) {
        e.text += text;
        if (!silent) e.said += text;
      }
    }
  }
  return out;
}

const hreflang = (html) => Object.fromEntries([...html.matchAll(/<link\b[^>]*\bhreflang="([^"]+)"[^>]*>/gi)].map((m) => [m[1], decode(m[0].match(/\bhref="([^"]*)"/i)?.[1] ?? '')]));
const head = (html, re) => tidy(decode(html.match(re)?.[1] ?? ''));

const slug = (s) => s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
const headings = (list) => list.filter((e) => /^h[1-6]$/.test(e.tag));
// The ids of a page that are the slugs of its own headings and that its other language lacks, by the
// heading's place among such headings; and the ids that name their pair themselves (`data-alt-id`),
// by the pair, when the other language names them back.
function places(html, lang, other) {
  const shared = new Set(headings(elements(other, lang)).map((e) => e.attrs.id));
  const own = headings(elements(html, lang)).filter((e) => e.attrs.id && e.attrs.id === slug(e.text) && !shared.has(e.attrs.id));
  const named = (list) => list.filter((e) => e.attrs.id && e.attrs['data-alt-id']);
  const back = new Map(named(elements(other, lang)).map((e) => [e.attrs.id, e.attrs['data-alt-id']]));
  const pairs = named(elements(html, lang)).filter((e) => back.get(e.attrs['data-alt-id']) === e.attrs.id);
  return new Map([
    ...own.map((e, i) => [e.attrs.id, `heading-${i + 1}`]),
    ...pairs.map((e) => [e.attrs.id, [e.attrs.id, e.attrs['data-alt-id']].sort().join('=')]),
  ]);
}

// What one page has, each facet a list of language-neutral names. `neutral` maps an address to its
// entity, `place` a page's id to its heading's place; a data attribute's value is compared only when
// it is a name, not a text or an address.
export function facets(html, url, lang, { neutral, place, byWords = () => false }) {
  const list = elements(html, lang);
  const to = (href) => {
    let u;
    try { u = new URL(href, url); } catch { return href; }
    const bare = u.origin + u.pathname;
    // A file of one language has it in its name (x.cs.svg) or in its folder (api/v1/cs/x.json).
    const file = neutral(bare).replace(new RegExp(`\\.${lang}(?=\\.[a-z0-9]+$)`), '.*').replace(new RegExp(`/${lang}/(?=.*\\.[a-z0-9]+$)`), '/*/');
    return `${file}${u.search}${u.hash && `#${place(bare, decodeURIComponent(u.hash.slice(1)))}`}`;
  };
  const marks = (a) => Object.entries(a).filter(([k]) => k.startsWith('data-')).map(([k, v]) => (v && !/\s/.test(v) && !/[/.]/.test(v) ? `${k}=${v}` : k)).sort().join(' ');
  return {
    sections: headings(list).map((e) => `${e.tag}${e.attrs.id ? `#${place(url, e.attrs.id)}` : ''}`),
    links: list.filter((e) => e.tag === 'a' && e.attrs.href).map((e) => to(e.attrs.href)).filter((x) => !byWords(x)).sort(),
    controls: list.filter((e) => CONTROLS.has(e.tag) || CONTROL_ROLES.has(e.attrs.role) || 'x-data' in e.attrs)
      .map((e) => tidy(`${e.tag}${e.attrs.type ? `[${e.attrs.type}]` : ''} ${(e.attrs['x-data'] ?? '').match(/^\s*([A-Za-z_]\w*)/)?.[1] ?? ''} ${marks(e.attrs)}`)),
    statuses: list.filter((e) => 'data-status' in e.attrs).map((e) => e.attrs['data-status']),
    notices: list.filter((e) => ['note', 'alert'].includes(e.attrs.role)).map((e) => tidy(`${e.attrs.role} ${marks(e.attrs)}`)),
  };
}

// The words of the interface that only the other language uses: a table entry of `other` whose text
// no entry of `lang` has. Proper names are the same in both tables and so never appear here.
export function foreign(tables, lang) {
  const other = lang === 'cs' ? 'en' : 'cs';
  const mine = new Set(Object.values(tables[lang]).map((s) => tidy(s).toLowerCase()));
  return new Map(Object.entries(tables[other]).filter(([, s]) => /\p{L}{2}/u.test(s)).map(([k, s]) => [tidy(s).toLowerCase(), k]).filter(([s]) => !mine.has(s)));
}

export function leaks(html, lang, words) {
  const out = new Set();
  const test = (s) => {
    const t = tidy(s);
    const key = words.get(t.toLowerCase()) ?? words.get(t.replace(/[:.…]+$/, '').toLowerCase());
    if (key) out.add(`"${t}" (${key})`);
  };
  for (const e of elements(html, lang)) {
    if (e.silent) continue;
    test(e.own);
    test(e.said);
    for (const a of SPOKEN) if (e.attrs[a]) test(e.attrs[a]);
  }
  return [...out];
}

// What `a` has and `b` lacks, counted, so a link that appears twice is not matched by one.
export function less(a, b) {
  const left = [...b];
  return a.filter((x) => { const i = left.indexOf(x); if (i >= 0) left.splice(i, 1); return i < 0; });
}

// pages: URL -> html; tables: { cs, en } of interface texts; policy: { exempt: { address: { facet: reason } }, twins: [{ cs, en, reason }] }.
export function judge(pages, tables, policy, site) {
  const failures = [];
  const pairs = new Map();
  const key = (u) => u.slice(site.length - 1);
  for (const [url, html] of pages) {
    const alt = hreflang(html);
    const lang = alt.cs === url ? 'cs' : alt.en === url ? 'en' : null;
    if (!lang) { failures.push({ page: key(url), facet: 'alternates', detail: 'no hreflang link names the page itself' }); continue; }
    const other = alt[lang === 'cs' ? 'en' : 'cs'];
    const back = pages.has(other) && hreflang(pages.get(other));
    if (!back) failures.push({ page: key(url), facet: 'alternates', detail: `its other language, ${other ?? 'none'}, is not a page of the site` });
    else if (back[lang] !== url) failures.push({ page: key(url), facet: 'alternates', detail: `${key(other)} does not name it back` });
    else if (lang === 'cs') pairs.set(url, other);
  }
  const csOf = new Map([...pairs].map(([cs, en]) => [en, cs]));
  const neutral = (u) => csOf.get(u) ?? u;
  const names = new Map([...pairs].flatMap(([cs, en]) => [[cs, places(pages.get(cs), 'cs', pages.get(en))], [en, places(pages.get(en), 'en', pages.get(cs))]]));
  const place = (u, id) => names.get(u)?.get(id) ?? id;
  const wordy = new Set();
  const byWords = (x) => {
    const hit = x.includes('#') && Object.keys(policy.by_words ?? {}).find((p) => x.startsWith(`${site.slice(0, -1)}${p}#`));
    if (hit) wordy.add(hit);
    return Boolean(hit);
  };
  const at = { neutral, place, byWords };
  const twins = new Map((policy.twins ?? []).map((t) => [t.en, t]));
  const met = new Set();
  const twin = (x) => {
    if (twins.has(x)) met.add(x);
    return twins.get(x)?.cs ?? x;
  };
  const words = { cs: foreign(tables, 'cs'), en: foreign(tables, 'en') };
  for (const [cs, en] of pairs) {
    const [a, b] = [pages.get(cs), pages.get(en)];
    const [fa, fb] = [facets(a, cs, 'cs', at), facets(b, en, 'en', at)];
    fb.links = fb.links.map(twin);
    for (const facet of Object.keys(fa)) {
      const [csOnly, enOnly] = [less(fa[facet], fb[facet]), less(fb[facet], fa[facet])];
      const show = (x) => [...new Set(x)].slice(0, 6).map((y) => y.replace(site, '/')).join(', ');
      if (csOnly.length) failures.push({ page: key(cs), facet, detail: `only in Czech: ${show(csOnly)}` });
      if (enOnly.length) failures.push({ page: key(cs), facet, detail: `only in English: ${show(enOnly)}` });
      const ordered = facet !== 'links' && !csOnly.length && !enOnly.length && fa[facet].join('\n') !== fb[facet].join('\n');
      if (ordered) failures.push({ page: key(cs), facet, detail: 'the same, in another order' });
    }
    for (const [what, re] of [['title', /<title>([\s\S]*?)<\/title>/i], ['description', /<meta\b[^>]*name="description"[^>]*content="([^"]*)"/i]]) {
      const [x, y] = [head(a, re), head(b, re)];
      if (!x || !y) failures.push({ page: key(x ? en : cs), facet: 'metadata', detail: `no ${what}` });
      else if (what === 'description' && x === y) failures.push({ page: key(cs), facet: 'metadata', detail: `the same ${what} in both languages` });
    }
    for (const [url, html, lang] of [[cs, a, 'cs'], [en, b, 'en']]) {
      const found = leaks(html, lang, words[lang]);
      if (found.length) failures.push({ page: key(url), facet: 'words', detail: `left in ${lang === 'cs' ? 'English' : 'Czech'}: ${found.join(', ')}` });
    }
  }
  const exempt = policy.exempt ?? {};
  const used = new Set();
  const refused = failures.filter((f) => {
    if (!exempt[f.page]?.[f.facet]) return true;
    used.add(`${f.page} ${f.facet}`);
    return false;
  });
  for (const [page, by] of Object.entries(exempt)) {
    for (const [facet, reason] of Object.entries(by)) {
      if (!used.has(`${page} ${facet}`)) refused.push({ page, facet, detail: 'passes now, remove its exception' });
      else if (!String(reason).trim()) refused.push({ page, facet, detail: 'its exception has no reason' });
    }
  }
  for (const [page, reason] of Object.entries(policy.by_words ?? {})) {
    if (!wordy.has(page)) refused.push({ page, facet: 'links', detail: 'no link made from words leads here, remove it from by_words' });
    else if (!String(reason).trim()) refused.push({ page, facet: 'links', detail: 'its by_words entry has no reason' });
  }
  for (const t of policy.twins ?? []) {
    if (!met.has(t.en)) refused.push({ page: t.en, facet: 'links', detail: 'no English page links it, remove it from twins' });
    else if (!String(t.reason ?? '').trim()) refused.push({ page: t.en, facet: 'links', detail: 'its twins entry has no reason' });
  }
  return { pairs: pairs.size, refused };
}

function cli(argv) {
  const opt = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  if (!argv[0] || argv[0].startsWith('--') || !opt('--site') || !opt('--policy')) {
    console.error('usage: node scripts/language-parity.mjs <public dir> --site <base url> --policy <json> [--json <file>]');
    return 2;
  }
  const site = opt('--site').replace(/\/?$/, '/');
  const pages = readSite(argv[0], site);
  const config = parse(fs.readFileSync(path.join(ROOT, 'site/config.toml'), 'utf8'));
  const { pairs, refused } = judge(pages, { cs: config.translations, en: config.languages.en.translations }, JSON.parse(fs.readFileSync(opt('--policy'), 'utf8')), site);
  if (opt('--json')) fs.writeFileSync(opt('--json'), `${JSON.stringify({ schema: 'grand-finale.language-parity/v1', site, pairs, refused }, null, 2)}\n`);
  if (!pairs) { console.error(`language-parity: no page of ${site} has its other language`); return 2; }
  console.log(`language-parity: ${pairs} page(s) compared in Czech and English, ${refused.length} difference(s)`);
  for (const f of refused) console.error(`  ${f.page} ${f.facet}: ${f.detail}`);
  return refused.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = cli(process.argv.slice(2)); // exit() would cut a long report short
