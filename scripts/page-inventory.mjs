#!/usr/bin/env node
// The page inventory of the built site: one record per entity, measured from the pages as built and
// from the front matter `cargo xtask gen` derives, never typed. A record holds the entity's addresses
// in both languages, its source and template, its audiences and typed relations, the visuals and
// interactive components inside <main>, its SEO facts, the browser specs that name its section, and
// its findings. Links are counted by link-graph.mjs, the one link counter.
//
// Findings (what a machine can judge; whether a text is true or worth reading is a reviewer's):
//   broken          a link, fragment, typed relation or social card that leads nowhere
//   missing         no counterpart in the other language, no single H1, title, description,
//                   canonical, hreflang or JSON-LD; an entity page with no visual and no component
//   misleading      a status in the record that the page does not show
//   inconsistent    Czech and English differ in visuals, components or relations, the Czech page shows
//                   a text left in English (the engine's raw trace in the engineers' disclosure and
//                   plan configuration are code, not text), or a visual is named the same in both
//   disconnected    under the link floor of site/link-graph.json, or unreachable from the home page
//   inaccessible    a picture outside aria-hidden whose alt is absent
//   redundant       a title or description another page of the language has too, or a visual that
//                   other entities of the family show as theirs (one plan graph is not the same
//                   visual when each page selects its own node or plays its own trace on it)
//   non-interactive an engine trace in the record, and no component on the page that plays it
//   untested        a component on the page, and no browser spec that names its section or, in a
//                   comment "@covers <kind> ...", the kind of page it walks from the sitemap
// A page with none is `sufficient`. A journey is walked for every audience in both languages: home,
// the audience, its use case, a rule it rests on, the simulation step where that rule decided, the
// simulation, the editor. Exit 1 when a page is broken or unreachable or a journey stops; the rest
// is reported.
//
//   node scripts/page-inventory.mjs <public dir> --site <base url> [--bar <file>] [--json <file>] [--md <file>]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { graph, linksOf, mainOf, readSite } from './link-graph.mjs';

// A test gives a tree of its own.
const ROOT = process.env.GF_ROOT || path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const LANGS = ['cs', 'en'];
export const PRIORITY = {
  broken: 1, misleading: 1, inconsistent: 2, missing: 2, disconnected: 2, inaccessible: 2,
  untested: 3, 'non-interactive': 3, redundant: 4,
};
export const REPAIR = {
  broken: 'Repair the target in the registry record that names it.',
  misleading: 'Show the status badge of the record on the page.',
  inconsistent: 'Give both languages the same content in the registry; translate the text at its source.',
  missing: 'Add what is missing to the registry record, or derive a visual from the data it holds.',
  disconnected: 'Relate the entity to others in the registry, so its page is linked both ways.',
  inaccessible: 'Write the alt text, or hide a decorative picture from assistive technology.',
  untested: 'Add a browser spec that drives the component on this page.',
  'non-interactive': 'Mount the simulation player on the trace the record already holds.',
  redundant: 'Give the page its own title, description or visual.',
};
// Record fields that are data for machines, never a text a reader sees.
const MACHINE = new Set(['id', 'path', 'url', 'kind', 'lang', 'alt_lang', 'image', 'og_image', 'graph', 'data', 'plan',
  'plan_digest', 'scenario', 'timeline', 'engine_rule', 'engine_rules', 'at', 'now', 'status', 'node', 'node_kind', 'sim_path', 'config']);

const ENTITIES = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#39;': "'", '&#x27;': "'", '&#x2F;': '/', '&nbsp;': ' ' };
export const decode = (s) => s.replace(/&(?:amp|lt|gt|quot|nbsp|#39|#x27|#x2F);/g, (m) => ENTITIES[m]);
export const textOf = (html) => decode(html.replace(/<(script|style|template)\b[\s\S]*?<\/\1>/gi, ' ').replace(/<[^>]+>/g, ' ')).replace(/\s+/g, ' ').trim();
const attr = (tag, name) => {
  const m = tag.match(new RegExp(`\\s${name}\\s*=\\s*"([^"]*)"`, 'i'));
  return m ? decode(m[1]) : null;
};
const tags = (html, name) => [...html.matchAll(new RegExp(`<${name}\\b[^>]*>`, 'gi'))].map((m) => m[0]);
const meta = (html, key) => attr(tags(html, 'meta').find((t) => attr(t, 'name') === key || attr(t, 'property') === key) ?? '', 'content');
const count = (list) => list.reduce((o, x) => ({ ...o, [x]: (o[x] ?? 0) + 1 }), {});

// What a page shows, read from its HTML.
export function measure(html) {
  const main = mainOf(html);
  const links = tags(html, 'link');
  return {
    title: textOf(html.match(/<title>([\s\S]*?)<\/title>/i)?.[1] ?? ''),
    description: meta(html, 'description'),
    canonical: attr(links.find((t) => attr(t, 'rel') === 'canonical') ?? '', 'href'),
    hreflang: Object.fromEntries(links.filter((t) => attr(t, 'hreflang')).map((t) => [attr(t, 'hreflang'), attr(t, 'href')])),
    og_image: meta(html, 'og:image'),
    json_ld: (html.match(/<script[^>]*application\/ld\+json/gi) ?? []).length,
    h1: tags(html, 'h1').length,
    words: textOf(main).split(' ').filter(Boolean).length,
    visuals: [
      ...tags(main, 'img').map((t) => ({ type: 'img', source: attr(t, 'src'), alt: attr(t, 'alt') })),
      ...tags(main, 'svg').filter((t) => attr(t, 'role') === 'img').map((t) => ({ type: 'svg', source: 'inline', alt: attr(t, 'aria-label') ?? '(labelled inside)' })),
      ...tags(main, 'figure').filter((t) => attr(t, 'data-graph')).map((t) => ({ type: 'graph', source: `${attr(t, 'data-graph')}${(attr(t, 'x-data') ?? '').match(/^gfGraph\('[^']*',\s*'([^']+)'/)?.[1].replace(/^/, '#') ?? ''}`, alt: attr(t, 'aria-label') ?? '(text version)' })),
    ],
    components: [...main.matchAll(/\sx-data="\s*([A-Za-z_]\w*)/g)].map((m) => m[1]),
    disclosures: tags(main, 'details').length,
    text: textOf(main),
    // Code, a document in a form's field and what the page itself marks as English (an engine
    // record, a cited work) is no text left untranslated.
    prose: textOf(main.replace(/<details\b[^>]*data-engineers[\s\S]*?<\/details>/gi, ' ')
      .replace(/<(code|textarea)\b[^>]*>[^<]*<\/\1>/gi, ' ').replace(/<(\w+)\b[^>]*\slang="en"[^>]*>[^<]*<\/\1>/gi, ' ')),
  };
}

// The pages the generator wrote: front matter by address (the path under the base URL).
export function readRecords(dir) {
  const out = new Map();
  for (const entry of fs.readdirSync(dir, { recursive: true }).map(String).filter((f) => f.endsWith('.md') && path.basename(f) !== 'README.md').sort()) {
    const m = fs.readFileSync(path.join(dir, entry), 'utf8').match(/^\+\+\+\n([\s\S]*?)\n\+\+\+/);
    const front = m && parse(m[1]);
    if (typeof front?.extra?.path === 'string') out.set(front.extra.path, { file: entry.split(path.sep).join('/'), front });
  }
  return out;
}

// A list names itself by its guide kind or connector facet, an entity by its id.
const keyOf = (x) => [x.kind, x.id ?? x.catalog_key ?? [x.family, x.facet, x.value].filter(Boolean).join('/')].filter(Boolean).join(':');

// What a page shows as its own: a graph it plays its own run on is its own, and a drawn person is
// the person's on every page that tells their story.
const sharable = (extra, v) => v.source === 'inline' || (v.type === 'graph' && Boolean(extra.sim || extra.cases)) || /\/gen\/audience-[^/]*$/.test(v.source);

// The page a relation's path opens: it may name a moment on that page (?step=4#s4).
const pageOf = (p) => p.split(/[?#]/)[0];

// Every typed relation of a record: an object with a `path` to a page, or a `*_path` field. The
// breadcrumb trail is navigation, and an object with a `url` points out of the site.
export function relations(extra) {
  const out = [];
  const walk = (value, type) => {
    if (Array.isArray(value)) value.forEach((v) => walk(v, type));
    else if (value && typeof value === 'object') {
      if (typeof value.path === 'string' && !value.url) out.push({ type, path: value.path });
      for (const [k, v] of Object.entries(value)) if (v && typeof v === 'object') walk(v, type);
    }
  };
  for (const [k, v] of Object.entries(extra)) {
    if (k === 'crumbs') continue;
    if (/_path$/.test(k) && typeof v === 'string') out.push({ type: k.replace(/_path$/, ''), path: v });
    else walk(v, k);
  }
  const seen = new Set();
  return out.filter((r) => !seen.has(`${r.type} ${r.path}`) && seen.add(`${r.type} ${r.path}`));
}

// Texts the two languages share word for word, where the Czech page shows them: two words or more,
// at least one an English function or plan word, so a product name in both languages is no finding.
const ENGLISH = /\b(?:the|and|of|every|days?|after|until|with|for|to|not|is|are|check-in|challenge|window|review|policy|attestation|quorum|hold|complete|next|cycle|human|confirmed|missed)\b/i;
export function untranslated(cs, en, shown) {
  const out = new Set();
  const walk = (a, b, key) => {
    if (MACHINE.has(key)) return;
    if (typeof a === 'string') {
      if (a === b && a.trim().split(/\s+/).length >= 2 && ENGLISH.test(a) && shown.includes(a.replace(/\s+/g, ' ').trim())) out.add(a);
    } else if (a && b && typeof a === 'object' && typeof b === 'object') {
      for (const k of Object.keys(a)) walk(a[k], b[k], Array.isArray(a) ? key : k);
    }
  };
  walk(cs, en, '');
  return [...out];
}

// How many clicks from the home page (either language's) a page is, over every link of every page.
export function depths(pages, site) {
  const whole = new Map([...pages].map(([u, html]) => [u, `<main>${html.replace(/<\/?main\b[^>]*>/gi, '')}</main>`]));
  const { outs } = graph(whole, site);
  const depth = new Map([[site, 0]]);
  for (const queue = [site]; queue.length;) {
    const u = queue.shift();
    for (const v of outs.get(u) ?? []) if (!depth.has(v)) { depth.set(v, depth.get(u) + 1); queue.push(v); }
  }
  return depth;
}

// Links inside <main> that stay on the site: the page or file they name and the fragment, checked.
function brokenLinks(html, url, site, pages, exists) {
  const out = new Set();
  for (const tag of tags(mainOf(html), 'a')) {
    const href = attr(tag, 'href');
    if (!href) continue;
    let u;
    try { u = new URL(href, url); } catch { out.add(`link ${href}`); continue; }
    if (!u.href.startsWith(site)) continue;
    const bare = u.origin + u.pathname;
    if (!pages.has(bare)) { if (!exists(decodeURIComponent(bare.slice(site.length)))) out.add(`link ${href}`); continue; }
    const id = decodeURIComponent(u.hash.slice(1));
    if (id && !pages.get(bare).includes(`id="${id}"`)) out.add(`fragment ${href}`);
  }
  return [...out];
}

// The reader's path of every audience, each step a link inside <main> of the page before it.
export function journeys({ records, pages, site }) {
  const links = new Map([...pages].map(([u, html]) => [u, linksOf(html, u, site)]));
  const goes = (from, to) => links.get(site + from)?.has(site + to) ?? false;
  const all = [...records.values()].map((r) => r.front.extra);
  const extraAt = (p) => records.get(p)?.front.extra ?? {};
  const pathOfKind = (kind, lang) => all.find((e) => e.kind === kind && e.lang === lang)?.path;
  // The steps of `sim` a page links to, where the simulation really has that step.
  // A link is read resolved against its page, as the build makes it relative (scripts/relativize.mjs).
  const stepsOn = (from, sim) => tags(mainOf(pages.get(site + from) ?? ''), 'a').map((t) => attr(t, 'href') ?? '')
    .map((h) => { try { return new URL(h, site + from).href; } catch { return ''; } })
    .filter((h) => h.startsWith(site + sim)).map((h) => h.match(/\?step=(\d+)#s\1$/)?.[1])
    .filter((n) => n && pages.get(site + sim)?.includes(`id="s${n}"`));
  return all.filter((e) => e.kind === 'audience').map((audience) => {
    const { lang } = audience;
    const home = pathOfKind('home', lang);
    const list = pathOfKind('list-audiences', lang);
    const story = audience.use_case?.path;
    const sim = extraAt(story).sim_path;
    const rules = (extraAt(story).rules ?? []).map((r) => r.path).filter((r) => goes(story, r));
    const steps = [
      ['home leads to the audience', goes(home, audience.path) || (goes(home, list) && goes(list, audience.path))],
      ['the audience leads to its use case', goes(audience.path, story)],
      ['the use case leads to a rule it rests on', rules.length > 0],
      ['a rule leads to the step where it decided', Boolean(sim) && rules.some((r) => stepsOn(r, sim).length > 0)],
      ['the use case leads to its simulation', goes(story, sim)],
      ['the simulation leads to the editor', goes(sim, pathOfKind('list-simulate', lang))],
    ].map(([step, ok]) => ({ step, ok }));
    return { audience: audience.id, lang, use_case: story ?? null, simulation: sim ?? null, steps, ok: steps.every((x) => x.ok) };
  });
}

// The kinds of page a browser spec says it walks: "// @covers entry catalog".
export const covered = (src) => [...src.matchAll(/^\/\/ @covers (.+)$/gm)].flatMap((m) => m[1].trim().split(/\s+/));

// records: address -> { file, front }; pages: URL -> html; specs: spec file -> source.
export function inventory({ records, pages, site, policy, specs, exists }) {
  const { ins, outs } = graph(pages, site);
  const depth = depths(pages, site);
  const seen = new Map([...pages].map(([u, html]) => [u, measure(html)]));
  const at = (p) => site + pageOf(p);
  const entities = new Map();
  for (const [p, r] of records) {
    const key = keyOf(r.front.extra);
    if (!entities.has(key)) entities.set(key, {});
    entities.get(key)[r.front.extra.lang] = { path: p, ...r };
  }
  const entityAt = new Map([...records].map(([p, r]) => [p, keyOf(r.front.extra)]));
  const uses = { title: {}, description: {} };
  const shows = new Map();
  for (const [p, r] of records) {
    const m = seen.get(at(p));
    for (const source of new Set((m?.visuals ?? []).filter((v) => !sharable(r.front.extra, v)).map((v) => v.source))) {
      const k = `${r.front.extra.kind} ${r.front.extra.lang} ${source}`;
      shows.set(k, [...(shows.get(k) ?? []), keyOf(r.front.extra)]);
    }
    for (const f of Object.keys(uses)) if (m?.[f]) (uses[f][`${r.front.extra.lang} ${m[f]}`] ??= []).push(p);
  }

  const rows = [...entities].map(([key, langs]) => {
    const findings = [];
    const add = (cls, lang, detail) => findings.push({ class: cls, lang, detail });
    const pagesOf = {};
    for (const lang of LANGS) {
      const r = langs[lang];
      if (!r) { add('missing', lang, 'no page in this language'); continue; }
      const { extra } = r.front;
      const url = at(r.path);
      const html = pages.get(url);
      if (!html) { add('broken', lang, `${r.file} is not in the built sitemap`); continue; }
      const m = seen.get(url);
      const rel = relations(extra).map((x) => ({ ...x, to: entityAt.get(pageOf(x.path)) ?? null }));
      for (const x of rel.filter((y) => !y.to)) add('broken', lang, `relation ${x.type} -> ${x.path}`);
      for (const b of brokenLinks(html, url, site, pages, exists)) add('broken', lang, b);
      if (m.og_image?.startsWith(site) && !exists(m.og_image.slice(site.length).split('?')[0])) add('broken', lang, `social card ${m.og_image}`);
      for (const f of ['title', 'description', 'canonical', 'og_image']) if (!m[f]) add('missing', lang, f);
      if (m.h1 !== 1) add('missing', lang, `one H1 (has ${m.h1})`);
      if (!m.json_ld) add('missing', lang, 'JSON-LD');
      for (const l of LANGS) if (langs[l] && m.hreflang[l] !== at(langs[l].path)) add('missing', lang, `hreflang ${l}`);
      for (const f of Object.keys(uses)) {
        const same = (uses[f][`${lang} ${m[f]}`] ?? []).filter((p) => p !== r.path);
        if (same.length) add('redundant', lang, `${f} shared with ${same.join(', ')}`);
      }
      if (extra.status_label && !m.text.includes(extra.status_label)) add('misleading', lang, `status "${extra.status_label}" is not on the page`);
      for (const v of m.visuals) if (v.alt === null) add('inaccessible', lang, `${v.type} ${v.source} has no alt`);
      const [nIn, nOut] = [ins.get(url).size, outs.get(url).size];
      if (nIn < policy.min_in || nOut < policy.min_out) add('disconnected', lang, `${nIn} in, ${nOut} out (floor ${policy.min_in}/${policy.min_out})`);
      if (!depth.has(url)) add('disconnected', lang, 'unreachable from the home page');
      const trace = [extra.steps, extra.timeline].find((s) => Array.isArray(s) && s.some((x) => x?.engine_rule));
      if (trace && !m.components.length) add('non-interactive', lang, `${trace.length} engine steps, no component plays them`);
      if (extra.id && !m.visuals.length && !m.components.length) add('missing', lang, 'a visual or a component');
      for (const v of new Set(m.visuals.filter((x) => !sharable(extra, x)).map((x) => x.source))) {
        const others = shows.get(`${extra.kind} ${lang} ${v}`).filter((k) => k !== key);
        if (extra.id && others.length) add('redundant', lang, `visual ${v.replace(/^.*?\/(?=gen\/|img\/)/, '')} also shown by ${others.join(', ')}`);
      }
      const section = r.path.split('/').slice(0, lang === 'en' ? 2 : 1).join('/');
      const tests = Object.entries(specs).filter(([, src]) => covered(src).includes(extra.kind) || (section && section !== 'en' ? src.includes(`${section}/`) : /goto\((?:BASE|home|`\$\{BASE\}(?:en\/)?`)/.test(src))).map(([f]) => f).sort();
      if (m.components.length && !tests.length) add('untested', lang, `${[...new Set(m.components)].join(', ')} runs in no spec of ${section}/`);
      pagesOf[lang] = {
        url, source: `site/content/${r.file}`, title: m.title, description: m.description, words: m.words,
        depth: depth.get(url) ?? null, in: nIn, out: nOut, visuals: m.visuals, components: count(m.components),
        disclosures: m.disclosures, relations: rel.map(({ type, to, path: p }) => ({ type, to, path: p })),
        one_way: [...new Set(rel.filter((x) => x.to && x.to !== key && pages.has(at(x.path)) && !ins.get(url).has(at(x.path))).map((x) => x.to))],
        og_image: m.og_image, tests,
      };
    }
    const [cs, en] = LANGS.map((l) => pagesOf[l]);
    if (cs && en) {
      const compare = {
        visuals: (p) => JSON.stringify(count(p.visuals.map((v) => v.type))),
        components: (p) => JSON.stringify(p.components),
        relations: (p) => JSON.stringify([...new Set(p.relations.map((r) => `${r.type} ${r.to}`))].sort()),
      };
      for (const [what, f] of Object.entries(compare)) if (f(cs) !== f(en)) add('inconsistent', 'cs+en', `${what} differ`);
      const left = untranslated(langs.cs.front, langs.en.front, seen.get(cs.url).prose);
      const named = cs.visuals.filter((v, i) => v.alt && !v.alt.startsWith('(') && /\s/.test(v.alt) && v.alt === en.visuals[i]?.alt);
      if (named.length) add('inconsistent', 'cs+en', `visual named the same in both languages: ${named.map((v) => `"${v.alt}"`).join(', ')}`);
      if (left.length) add('inconsistent', 'cs', `left in English: ${left.map((x) => `"${x}"`).join(', ')}`);
    }
    const any = (langs.en ?? langs.cs).front;
    const classes = [...new Set(findings.map((f) => f.class))].sort((a, b) => PRIORITY[a] - PRIORITY[b]);
    return {
      entity: key, kind: any.extra.kind, id: any.extra.id ?? null, template: any.template,
      generator: 'xtask/src/site.rs', status: any.extra.status ?? null,
      audiences: [...new Set(relations(any.extra).map((r) => entityAt.get(pageOf(r.path))).filter((k) => k?.startsWith('audience:')))],
      purpose: any.extra.question ?? any.description,
      simulation: any.extra.sim?.scenario ?? null,
      pages: pagesOf, findings,
      verdict: classes.length ? classes : ['sufficient'],
      priority: classes.length ? PRIORITY[classes[0]] : null,
      proposal: classes.map((c) => REPAIR[c]),
    };
  }).sort((a, b) => (a.priority ?? 9) - (b.priority ?? 9) || b.findings.length - a.findings.length || a.entity.localeCompare(b.entity));
  const unrecorded = [...pages.keys()].filter((u) => !records.has(u.slice(site.length))).map((u) => u.slice(site.length));
  const kinds = new Set(rows.map((r) => r.kind));
  const strangers = [...new Set(Object.values(specs).flatMap(covered))].filter((k) => !kinds.has(k));
  return { rows, unrecorded, strangers, journeys: journeys({ records, pages, site }) };
}

export function summary({ rows, unrecorded, journeys: walks }) {
  const classes = Object.keys(PRIORITY);
  const kinds = [...new Set(rows.map((r) => r.kind))].sort();
  const per = (list, c) => list.filter((r) => r.verdict.includes(c)).length;
  const nPages = rows.reduce((n, r) => n + Object.keys(r.pages).length, 0);
  const table = (head, body) => [`| ${head.join(' | ')} |`, `|${head.map(() => '---').join('|')}|`, ...body.map((b) => `| ${b.join(' | ')} |`)].join('\n');
  const found = rows.filter((r) => r.findings.length);
  return `# Page inventory

${rows.length} entities on ${nPages} pages; ${per(rows, 'sufficient')} sufficient, ${found.length} with a finding${unrecorded.length ? `; ${unrecorded.length} page(s) no record describes: ${unrecorded.join(', ')}` : ''}.
Derived by \`scripts/page-inventory.mjs\` from the built site. It judges structure, never whether a text is true or good.

## Coverage by page family

${table(['family', 'entities', 'with a visual', 'with a component', 'sufficient', ...classes], kinds.map((k) => {
    const list = rows.filter((r) => r.kind === k);
    const has = (f) => list.filter((r) => Object.values(r.pages).some(f)).length;
    return [k, list.length, has((p) => p.visuals.length), has((p) => Object.keys(p.components).length), per(list, 'sufficient'), ...classes.map((c) => per(list, c) || '')];
  }))}

## Journeys

${walks.filter((w) => w.ok).length} of ${walks.length} audience journeys lead from the home page to the editor.
${walks.filter((w) => !w.ok).map((w) => `- **${w.audience}** (${w.lang}) stops: ${w.steps.filter((x) => !x.ok).map((x) => x.step).join('; ')}`).join('\n')}

## Findings

${found.map((r) => `- **${r.entity}** (priority ${r.priority})\n${r.findings.map((f) => `  - ${f.class}, ${f.lang}: ${f.detail}`).join('\n')}`).join('\n') || 'None.'}
`;
}

// The bar (site/page-bar.json): the only findings a page may still have, by entity and class. A new
// finding is refused, and so is an allowance no page needs any more, so the list only gets shorter.
export function bar({ rows }, allowed) {
  const out = [];
  const found = new Map(rows.map((r) => [r.entity, new Set(r.findings.map((f) => f.class))]));
  for (const r of rows) {
    for (const f of r.findings.filter((x) => !(allowed[r.entity] ?? []).includes(x.class))) out.push(`${r.entity} (${f.lang}) ${f.class}: ${f.detail}`);
  }
  for (const [entity, classes] of Object.entries(allowed)) {
    for (const c of classes) if (!found.get(entity)?.has(c)) out.push(`site/page-bar.json still allows ${entity} ${c}, which is gone; remove it`);
  }
  return out;
}

// The findings that refuse a build.
export const refusals = ({ rows, journeys: walks, strangers = [] }) => [
  ...strangers.map((k) => `a browser spec says @covers ${k}, and no page is of that kind`),
  ...rows.flatMap((r) => r.findings
    .filter((f) => f.class === 'broken' || f.detail === 'unreachable from the home page')
    .map((f) => `${r.entity} (${f.lang}): ${f.detail}`)),
  ...walks.flatMap((w) => w.steps.filter((x) => !x.ok).map((x) => `journey ${w.audience} (${w.lang}) stops: ${x.step}`)),
];

function cli(argv) {
  const opt = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const dir = argv[0];
  if (!dir || dir.startsWith('--') || !opt('--site')) {
    console.error('usage: node scripts/page-inventory.mjs <public dir> --site <base url> [--bar <file>] [--json <file>] [--md <file>]');
    return 2;
  }
  const site = opt('--site').replace(/\/?$/, '/');
  const pages = readSite(dir, site);
  if (!pages.size) { console.error(`page-inventory: no page of ${site} in ${dir}/sitemap.xml`); return 2; }
  const specDir = path.join(ROOT, 'tests/e2e');
  const specs = Object.fromEntries(fs.readdirSync(specDir).filter((f) => f.endsWith('.spec.mjs')).map((f) => [f, fs.readFileSync(path.join(specDir, f), 'utf8')]));
  const result = inventory({
    records: readRecords(path.join(ROOT, 'site/content')), pages, site, specs,
    policy: JSON.parse(fs.readFileSync(path.join(ROOT, 'site/link-graph.json'), 'utf8')),
    exists: (rel) => { const f = path.join(dir, rel); return fs.existsSync(f) && (fs.statSync(f).isFile() || fs.existsSync(path.join(f, 'index.html'))); },
  });
  if (opt('--json')) fs.writeFileSync(opt('--json'), `${JSON.stringify({ schema: 'grand-finale.page-inventory/v1', site, ...result }, null, 2)}\n`);
  if (opt('--md')) fs.writeFileSync(opt('--md'), summary(result));
  const refused = refusals(result);
  if (opt('--bar')) {
    const said = new Set(refused.map((f) => f.split(': ').at(-1)));
    refused.push(...bar(result, JSON.parse(fs.readFileSync(opt('--bar'), 'utf8')).allowed).filter((f) => !said.has(f.split(': ').at(-1))));
  }
  const ok = result.rows.filter((r) => !r.findings.length).length;
  console.log(`page-inventory: ${result.rows.length} entities, ${pages.size} pages, ${ok} sufficient, ${result.journeys.filter((w) => w.ok).length}/${result.journeys.length} journeys, ${refused.length} refusal(s)`);
  for (const f of refused) console.error(`  ${f}`);
  return refused.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = cli(process.argv.slice(2)); // exit() would cut a long report short
