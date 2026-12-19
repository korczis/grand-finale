#!/usr/bin/env node
// The author's other projects (I0472), taken from the author's own public CV data.
//
// korczis.github.io publishes a JSON Resume in English and in Czech. This script keeps only what the
// owner allowed on the author page (2026-12-19: the handle and public links): each project's name,
// address, keywords and description, in both languages, with where and when it was read. The CV's
// person, contact and work are never written. The person's name is read only to refuse any project
// text that carries it, and is not kept.
//
// node scripts/author-projects.mjs            fetch and write registry/author-projects.json
// node scripts/author-projects.mjs --offline  check the written file's shape and privacy only
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const FILE = 'registry/author-projects.json';
export const SOURCES = { en: 'https://korczis.github.io/resume.json', cs: 'https://korczis.github.io/cs/resume.json' };
const FIELDS = ['name', 'url', 'keywords', 'description'];

/** The words a project text may never carry: the parts of the CV person's name, longer than 2. */
export function forbidden(resume) {
  return String(resume?.basics?.name ?? '').normalize('NFC').split(/\s+/).filter((w) => w.length > 2);
}

/** The projects of both languages as one list, or the reason they cannot be published. */
export function projects(byLang) {
  const [en, cs] = [byLang.en.projects ?? [], byLang.cs.projects ?? []];
  if (!en.length) throw new Error('author-projects: the CV lists no project');
  if (en.map((p) => p.url).join('\n') !== cs.map((p) => p.url).join('\n')) {
    throw new Error('author-projects: the English and Czech CVs list different projects');
  }
  const words = [...forbidden(byLang.en), ...forbidden(byLang.cs)];
  return en.map((p, i) => {
    const out = { url: p.url, keywords: p.keywords ?? [], en: { name: p.name, description: p.description }, cs: { name: cs[i].name, description: cs[i].description } };
    const text = JSON.stringify(out).normalize('NFC');
    const hit = words.find((w) => text.includes(w));
    if (hit !== undefined) throw new Error(`author-projects: project ${p.url} names the CV's person`);
    for (const f of FIELDS) if (f !== 'keywords' && f !== 'url' && (!out.en[f] || !out.cs[f])) throw new Error(`author-projects: ${p.url} lacks its ${f}`);
    if (!/^https:\/\//.test(out.url)) throw new Error(`author-projects: ${p.url} is not an https address`);
    return out;
  });
}

/** The file's text: the projects, their sources and when the English CV last changed. */
export function document(byLang) {
  return `${JSON.stringify({
    schema: 'grand-finale.author-projects/v1',
    sources: SOURCES,
    modified: byLang.en.meta?.lastModified ?? null,
    projects: projects(byLang),
  }, null, 2)}\n`;
}

// The command line: a network read by hand, never by the build; its --offline check runs as a
// process in author-projects.test.mjs, which the coverage of this process cannot count.
/* node:coverage disable */
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const file = path.join(ROOT, FILE);
  if (process.argv.includes('--offline')) {
    const doc = JSON.parse(fs.readFileSync(file, 'utf8'));
    projects({ en: { projects: doc.projects.map((p) => ({ url: p.url, keywords: p.keywords, ...p.en })) },
      cs: { projects: doc.projects.map((p) => ({ url: p.url, ...p.cs })) } });
    console.log(`author-projects --offline: ${doc.projects.length} project(s), as of ${doc.modified}`);
  } else {
    const byLang = {};
    for (const [lang, url] of Object.entries(SOURCES)) {
      const r = await fetch(url);
      if (!r.ok) throw new Error(`author-projects: ${url} answered ${r.status}`);
      byLang[lang] = await r.json();
    }
    fs.writeFileSync(file, document(byLang));
    console.log(`author-projects: ${FILE} written`);
  }
}
/* node:coverage enable */
