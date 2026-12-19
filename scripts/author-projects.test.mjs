// scripts/author-projects.mjs (I0472): only projects leave the CV, and a project text that names
// the CV's person is refused. Synthetic CVs only; the real one is read by hand, never here.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { FILE, SOURCES, document, forbidden, projects } from './author-projects.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const project = (url, name, description) => ({ name, url, description, keywords: ['Rust'] });
const cv = (lang, list, name = 'Jana Example') => ({
  basics: { name, email: 'jana@example.org', phone: '+000' },
  work: [{ name: 'Example Ltd' }],
  projects: list,
  meta: { lastModified: '2026-12-01T00:00:00Z' },
  lang,
});
const pair = (en, cs = en.map((p) => ({ ...p, name: `${p.name} cs`, description: `${p.description} cs` }))) => ({ en: cv('en', en), cs: cv('cs', cs) });
const one = [project('https://example.org/a/', 'Alpha', 'A tool that measures things.')];

test('only the projects leave the CV, in both languages', () => {
  const doc = JSON.parse(document(pair(one)));
  assert.equal(doc.schema, 'grand-finale.author-projects/v1');
  assert.deepEqual(doc.sources, SOURCES);
  assert.equal(doc.modified, '2026-12-01T00:00:00Z');
  assert.deepEqual(doc.projects, [{ url: 'https://example.org/a/', keywords: ['Rust'],
    en: { name: 'Alpha', description: 'A tool that measures things.' },
    cs: { name: 'Alpha cs', description: 'A tool that measures things. cs' } }]);
  const text = JSON.stringify(doc);
  for (const kept of ['Jana', 'Example Ltd', 'jana@example.org', '+000']) assert.ok(!text.includes(kept), kept);
});

test('a project text that names the CV person is refused, without the name', () => {
  const named = [project('https://example.org/a/', 'Alpha', 'Jana wrote it.')];
  assert.throws(() => projects(pair(named)), (e) => /names the CV's person/.test(e.message) && !e.message.includes('Jana'));
  assert.deepEqual(forbidden({ basics: { name: 'Jo Ann Example' } }), ['Ann', 'Example']);
  assert.deepEqual(forbidden({}), []);
});

test('a CV without projects, two lists that differ and a broken entry are refused', () => {
  assert.throws(() => projects(pair([])), /lists no project/);
  assert.throws(() => projects({ en: cv('en', one), cs: cv('cs', [project('https://example.org/b/', 'B', 'b')]) }), /different projects/);
  assert.throws(() => projects(pair([project('https://example.org/a/', 'Alpha', '')])), /lacks its description/);
  assert.throws(() => projects(pair([project('http://example.org/a/', 'Alpha', 'plain')])), /not an https address/);
  assert.equal(JSON.parse(document({ en: { projects: one }, cs: { projects: one } })).modified, null);
  assert.deepEqual(projects({ en: { projects: [{ ...one[0], keywords: undefined }] }, cs: { projects: one } })[0].keywords, []);
});

test('the published snapshot keeps its own rules', () => {
  const doc = JSON.parse(fs.readFileSync(path.join(ROOT, FILE), 'utf8'));
  projects({ en: { projects: doc.projects.map((p) => ({ url: p.url, keywords: p.keywords, ...p.en })) },
    cs: { projects: doc.projects.map((p) => ({ url: p.url, ...p.cs })) } });
  assert.ok(doc.projects.length > 1);
  assert.ok(!/@|linkedin|\+\d{3}/i.test(JSON.stringify(doc)), 'no contact in the snapshot');
  const said = execFileSync(process.execPath, [path.join(ROOT, 'scripts/author-projects.mjs'), '--offline'], { encoding: 'utf8' });
  assert.match(said, new RegExp(`${doc.projects.length} project\\(s\\), as of ${doc.modified}`));
});
