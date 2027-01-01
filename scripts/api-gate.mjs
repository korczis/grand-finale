#!/usr/bin/env node
// The gate of the public API and the tools on the built site (rule project.public-data-has-an-api).
// It reads what a reader and a program get and refuses
//   missing   an entry (a page with an id, a glossary term, a scenario of fixtures/scenarios)
//             without its document, a document no list names, or a list entry without a document
//   different a document whose title, description or address is not the page's, or a page that
//             does not point to its document
//   link      an address of the site anywhere in the API that no file or anchor answers
//   schema    a document its published schema does not accept, or an OpenAPI path no file answers
//             (and a file no path describes)
//   tool      a tool without a schema that compiles, one that is not read-only, asks the engine for
//             an operation outside TOOL_OPERATIONS, or is named after an effect or a secret; a tool
//             or capability listed twice; a fact a tool and its capability both state that differs
//   shape     a list that is not one, named rather than stopping the gate
//   private   a local path, a machine name, an address of a network or a mail address
//
//   node scripts/api-gate.mjs <public dir> --site <base url> [--content <dir>] [--scenarios <dir>]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { parse } from 'smol-toml';
import { readRecords, textOf } from './page-inventory.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const LANGS = ['cs', 'en'];
// The engine operations a public tool may ask for. Pinned here on purpose, apart from the data this
// gate judges: the engine's table (crates/gf-wasm OPERATIONS, its `offer`) decides it, and a registry that
// offers tools any other operation is refused, so a widening is a change a reviewer sees in both
// places and in ADR 0025.
export const TOOL_OPERATIONS = ['plan_report', 'simulate', 'connectors', 'connector', 'binding_check',
  'safety_validate', 'safety_simulate', 'geo_evaluate', 'geo_to_geojson', 'geo_from_geojson',
  'statement', 'evaluate', 'project', 'describe', 'registry'];
// The surfaces that call a capability by its public name, so no alias may rename it there: the ones
// tools.json serves, whose schema admits no alias (xtask capabilities.rs `NAMED`, CAP018).
export const NAMED = ['console', 'webmcp', 'mcp'];
export const REFUSED = /^(?:release|execut|sign|send|deliver|notify|publish|export|upload|download|fetch|write|delete|key|secret|token|password|authoriz)/i;
export const PRIVATE = [
  ['a local path', /(?:\/Users\/|\/home\/|\/private\/|[A-Z]:\\\\Users)/],
  ['a machine name', /\b[a-z0-9-]+\.(?:local|lan|internal|ts\.net)\b/i],
  ['a network address', /\b(?:\d{1,3}\.){3}\d{1,3}\b/],
  ['a mail address', /\b[\w.+-]+@(?!example\.)[\w-]+\.[a-z]{2,}\b/i],
];

// A value with every object's keys in one order, so that two documents compare as data.
const sorted = (v) => (Array.isArray(v) ? v.map(sorted)
  : v && typeof v === 'object' ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])])) : v);

// A tool's input without its words. Each property's title and description differ by language, and
// the registry publishes the input without them (xtask api.rs, `registry`).
const wordless = (schema) => {
  if (!schema?.properties || typeof schema.properties !== 'object') return schema;
  const words = new Set(['title', 'description']);
  const properties = Object.fromEntries(Object.entries(schema.properties)
    .map(([name, p]) => [name, Object.fromEntries(Object.entries(p ?? {}).filter(([k]) => !words.has(k)))]));
  return { ...schema, properties };
};

const strings = function* strings(v) {
  if (typeof v === 'string') yield v;
  else if (v && typeof v === 'object') for (const x of Object.values(v)) yield* strings(x);
};

// Every finding of a built site, as "file: what".
export function check({ dir, site, content, scenarios, pageKinds }) {
  const findings = [];
  const say = (file, what) => findings.push(`${file}: ${what}`);
  const api = path.join(dir, 'api/v1');
  const docs = new Map(fs.existsSync(api) ? fs.readdirSync(api, { recursive: true }).map(String).filter((f) => f.endsWith('.json')).sort()
    .map((f) => [f.split(path.sep).join('/'), JSON.parse(fs.readFileSync(path.join(api, f), 'utf8'))]) : []);
  if (!docs.has('index.json')) return ['api/v1/index.json: the site has no API (cargo xtask api writes it)'];

  const html = new Map();
  const page = (rel) => {
    if (!html.has(rel)) {
      const f = path.join(dir, rel, 'index.html');
      html.set(rel, fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : null);
    }
    return html.get(rel);
  };
  const answers = (url) => {
    const u = new URL(url);
    const rel = decodeURIComponent(u.href.split(/[?#]/)[0].slice(site.length));
    if (rel && !rel.endsWith('/')) return fs.existsSync(path.join(dir, rel));
    return page(rel) !== null && (!u.hash || page(rel).includes(`id="${u.hash.slice(1)}"`));
  };

  // What must have a document: read from the pages and the fixtures, never from the API.
  const expected = new Map();
  for (const [rel, { front }] of readRecords(content)) {
    const x = front.extra;
    if (x.kind === 'glossary') for (const t of x.groups.flatMap((g) => g.terms)) expected.set(`${x.lang}/terms/${t.id}.json`, { rel: `${rel}#${t.id}`, title: t.name, description: t.definition });
    if (x.id) {
      const kind = pageKinds[x.kind];
      if (kind) expected.set(`${x.lang}/${kind}/${x.id}.json`, { rel, title: front.title, description: front.description, own: true });
      else say(rel, `a page of kind ${x.kind} has an id and no kind of document`);
    }
  }
  for (const f of fs.readdirSync(scenarios).filter((n) => n.endsWith('.scenario.json'))) {
    for (const lang of LANGS) expected.set(`${lang}/scenarios/${f.replace('.scenario.json', '')}.json`, {});
  }

  const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false, allowUnionTypes: true, formats: { uri: (s) => URL.canParse(s) } });
  const compiled = new Map([...docs].filter(([f]) => f.startsWith('schemas/')).map(([f, s]) => [path.basename(f, '.json'), ajv.compile(s)]));
  const valid = (name, file, doc) => {
    const v = compiled.get(name);
    if (!v) say(file, `there is no schema ${name}`);
    else if (!v(doc)) say(file, `${v.errors[0].instancePath || '/'} ${v.errors[0].message}`);
  };

  for (const [file, want] of expected) {
    const doc = docs.get(file);
    if (!doc) { say(file, 'the entry has no document'); continue; }
    if (want.rel === undefined) continue;
    if (doc.url !== site + want.rel) say(file, `its address is ${doc.url}, the page's is ${site}${want.rel}`);
    for (const k of ['title', 'description']) if (doc[k] !== want[k]) say(file, `its ${k} is not the page's`);
    const shown = page(want.rel.split('#')[0]) ?? '';
    if (want.own && !shown.includes(`href="${doc.api}"`)) say(file, 'its page does not point to it');
    if (want.own && !textOf(shown.match(/<main[\s>][\s\S]*<\/main>/i)?.[0] ?? '').includes(doc.title.replace(/\s+/g, ' ').trim())) say(file, 'its page does not show its title');
  }

  // The compiled capability registry (ADR 0025): its schema, the operations it offers tools (no
  // more and no fewer than the pinned ones), the fingerprint every language's tools.json repeats,
  // and each capability's facts, compared one by one with its tool in every language.
  const registry = docs.get('capabilities.json');
  if (!registry) say('capabilities.json', 'the site publishes no capability registry');
  else valid('capabilities', 'capabilities.json', registry);
  const ENGINE = new Set(TOOL_OPERATIONS);
  // A list the gate reads that is not one is named, rather than stopping the gate.
  const list = (v, file, what) => {
    if (Array.isArray(v)) return v;
    if (v !== undefined) say(file, `${what} is not a list`);
    return [];
  };
  // A key two or more items share is named once, so that no item escapes behind the first.
  const twice = (items, key, file, what) => {
    const count = new Map();
    for (const i of items) count.set(i?.[key], (count.get(i?.[key]) ?? 0) + 1);
    for (const [k, n] of count) if (n > 1) say(file, `${what} ${k} is listed ${n} times`);
  };
  const capabilities = registry ? list(registry.capabilities, 'capabilities.json', "'capabilities'") : [];
  if (registry) {
    twice(capabilities, 'id', 'capabilities.json', 'the capability');
    // An alias renames a capability only on a surface that offers it and does not call it by name.
    for (const c of capabilities) {
      for (const surface of Object.keys(c.aliases ?? {})) {
        if (NAMED.includes(surface)) say('capabilities.json', `${c.id}: an alias on ${surface}, where its tool name is its name`);
        else if (!list(c.exposure, 'capabilities.json', `${c.id}: 'exposure'`).includes(surface)) {
          say('capabilities.json', `${c.id}: an alias on ${surface}, which does not offer it`);
        }
      }
    }
    const offered = list(registry.operations, 'capabilities.json', "'operations'").filter((o) => o.public).map((o) => o.op).sort();
    if (offered.join() !== [...TOOL_OPERATIONS].sort().join()) {
      say('capabilities.json', `it offers tools the operations ${offered.join(', ') || 'none'}, not ${TOOL_OPERATIONS.join(', ')}; widening them is a reviewed change of the engine's table, this gate, gf-tools.js and ADR 0025`);
    }
  }
  const same = (a, b) => JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));
  for (const lang of LANGS) {
    const file = `${lang}/tools.json`;
    const tools = docs.get(file);
    const listed = list(tools?.tools, file, "'tools'");
    twice(listed, 'name', file, 'tool');
    if (registry && tools && tools.fingerprint !== registry.fingerprint) say(file, "its fingerprint is not the registry's");
    // The codes a failed call ends with are the registry's, whatever words a language gives them.
    const codes = list(tools?.errors, file, "'errors'").map(({ id, exit }) => ({ id, exit }));
    if (registry && tools && !same(codes, list(registry.errors, 'capabilities.json', "'errors'"))) say(file, "its errors are not the registry's");
    for (const c of capabilities) {
      const t = listed.find((x) => x.name === c.name);
      if (!t || t.id !== c.id || t.version !== c.version) {
        say('capabilities.json', `${c.id} is no tool of ${file}`);
        continue;
      }
      // Every fact both state; the input is compared without its words, which differ by language.
      const facts = {
        module: [t.module, c.module], behavior: [t.behavior, c.behavior], exposure: [t.exposure, c.exposure],
        engine: [t.engine, list(c.engine, 'capabilities.json', `${c.id}: 'engine'`).map((e) => e?.op)],
        answer: [t.answer, c.answer],
        inputSchema: [wordless(t.inputSchema), c.input], outputSchema: [t.outputSchema, c.output],
        untrustedContentHint: [t.annotations?.untrustedContentHint, c.untrusted],
      };
      for (const [fact, [told, compiled]] of Object.entries(facts)) {
        if (!same(told, compiled)) say(file, `tool ${t.name}: its ${fact} is not the registry's`);
      }
    }
    for (const t of registry ? listed : []) {
      if (!capabilities.some((c) => c.id === t.id)) say(file, `tool ${t.name} is no capability of the registry`);
    }
  }

  for (const [file, doc] of docs) {
    if (file.startsWith('schemas/')) continue;
    const [lang, kind, name] = file.replace('.json', '').split('/');
    if (name && name !== 'index') {
      valid(kind, file, doc);
      if (!expected.has(file)) say(file, 'no page or fixture has this entry');
      for (const list of [`${lang}/${kind}/index.json`, `${lang}/index.json`]) {
        if (!docs.get(list)?.items?.some((i) => i.api === doc.api)) say(file, `${list} does not list it`);
      }
    } else if (LANGS.includes(lang)) {
      valid(kind === 'tools' ? 'tools' : 'index', file, doc);
      if (doc.items && doc.count !== doc.items.length) say(file, `it counts ${doc.count} and lists ${doc.items.length}`);
    }
    for (const s of strings(doc)) {
      const urls = s.startsWith(site) ? [s] : [...s.matchAll(/\]\(([^)]+)\)/g)].map((m) => m[1]).filter((u) => u.startsWith(site));
      for (const u of urls) if (!u.includes('{') && !answers(u) && u !== docs.get('openapi.json')?.servers?.[0].url) say(file, `nothing answers ${u}`);
    }
  }
  for (const [file, doc] of docs) for (const [what, pattern] of PRIVATE) {
    for (const s of strings(doc)) if (pattern.test(s)) say(file, `${what}: ${s.match(pattern)[0]}`);
  }

  const described = new Set();
  const spec = docs.get('openapi.json') ?? {};
  if (!/^3\.1\./.test(spec.openapi ?? '')) say('openapi.json', 'it is not OpenAPI 3.1');
  for (const [template, { get, parameters = [] }] of Object.entries(spec.paths ?? {})) {
    const ref = get.responses['200'].content['application/json'].schema.$ref;
    if (ref && !docs.has(ref.replace('./', ''))) say('openapi.json', `${template}: no schema ${ref}`);
    const files = parameters.reduce((all, p) => all.flatMap((t) => p.schema.enum.map((v) => t.replace(`{${p.name}}`, v))), [template]);
    for (const f of files.map((t) => t.slice(1))) {
      described.add(f);
      if (!docs.has(f)) say('openapi.json', `${template}: there is no ${f}`);
    }
  }
  for (const f of docs.keys()) if (!described.has(f)) say(f, 'openapi.json does not describe it');

  const names = LANGS.map((l) => list(docs.get(`${l}/tools.json`)?.tools, `${l}/tools.json`, "'tools'"));
  if (names[0].map((t) => t.name).join() !== names[1].map((t) => t.name).join()) say('tools.json', 'the languages have different tools');
  for (const t of names.flat()) {
    const file = `tool ${t.name}`;
    for (const side of ['inputSchema', 'outputSchema']) {
      try { ajv.compile(t[side] ?? null); } catch (e) { say(file, `${side}: ${e.message}`); }
    }
    for (const word of [t.name, ...Object.keys(t.inputSchema?.properties ?? {})].flatMap((n) => n.split(/[_.-]/))) {
      if (REFUSED.test(word)) say(file, `'${word}' names an effect or a secret`);
    }
    for (const op of list(t.engine, file, "'engine'")) if (!ENGINE.has(op)) say(file, `it asks the engine to ${op}`);
    if (t.annotations?.readOnlyHint !== true || t.annotations?.consequentialHint !== false) say(file, 'it is not declared read-only');
  }
  return [...new Set(findings)];
}

export function main(args, log = console.log, err = console.error) {
  const opt = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
  const [dir] = args;
  const site = opt('--site');
  if (!dir || dir.startsWith('--') || !site) {
    err('usage: node scripts/api-gate.mjs <public dir> --site <base url> [--content <dir>] [--scenarios <dir>]');
    return 2;
  }
  const pageKinds = parse(fs.readFileSync(path.join(ROOT, 'site/config.toml'), 'utf8')).extra.api;
  const findings = check({
    dir, site, pageKinds, content: opt('--content', path.join(ROOT, 'site/content')), scenarios: opt('--scenarios', path.join(ROOT, 'fixtures/scenarios')),
  });
  for (const f of findings.slice(0, 60)) err(`  ${f}`);
  if (findings.length) {
    err(`api-gate: ${findings.length} finding(s)`);
    return 1;
  }
  log('api-gate: every entry has its document, every document its schema, every tool only reads');
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
