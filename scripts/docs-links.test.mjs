// The hand-written documentation links what exists (I0024): every decision under .ai/repo/adrs has its
// row in the ADR index, and every link to a file of this repository, relative or on GitHub's main,
// names a file that is there. A renamed rule or a forgotten decision is refused here.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MAIN = 'https://github.com/korczis/grand-finale/';

/** The links of `text` (a Markdown file at `file`) to this repository whose target `exists` denies. */
export const broken = (file, text, exists) => [...text.replace(/^(```|~~~)[\s\S]*?^\1/gm, '').matchAll(/\]\(<?([^)\s>]+)>?[^)]*\)/g)]
  .map((m) => m[1])
  .filter((link) => {
    const target = link.split(/[#?]/)[0];
    if (target.startsWith(MAIN)) {
      const [, rel] = /^(?:blob|tree)\/main\/(.*)$/.exec(target.slice(MAIN.length)) ?? [];
      return rel !== undefined && !exists(decodeURI(rel));
    }
    if (!target || /^([a-z][a-z+.-]*:|\/)/i.test(target)) return false;
    return !exists(path.posix.normalize(path.posix.join(path.posix.dirname(file), decodeURI(target))));
  });

const inRepo = (rel) => fs.existsSync(path.join(ROOT, rel));
const read = (rel) => fs.readFileSync(path.join(ROOT, rel), 'utf8');
// A wiki page links another by its name: a page of docs/wiki, or the page wiki-sync.sh makes of a
// folder's README (`crates/gf-cli` is the page `crates-gf-cli`, `.githooks` is `githooks`).
const tracked = execFileSync('git', ['ls-files', '*.md'], { cwd: ROOT, encoding: 'utf8' }).trim().split('\n');
const wikiPages = new Set(tracked.map((f) => (path.posix.basename(f) === 'README.md' ? path.posix.dirname(f).replace(/^\./, '').replaceAll('/', '-') : path.posix.dirname(f) === 'docs/wiki' && path.posix.basename(f, '.md'))));
const found = (file) => (rel) => inRepo(rel) || (file.startsWith('docs/wiki/') && wikiPages.has(path.posix.relative('docs/wiki', rel)));
const markdown = (dir) => fs.readdirSync(path.join(ROOT, dir), { recursive: true }).filter((f) => f.endsWith('.md')).map((f) => path.posix.join(dir, f));

test('a link to a file that is not there is found, whichever way it is written', () => {
  const there = (rel) => ['docs/a.md', 'docs', '.ai/rule.v2.md'].includes(rel);
  const text = [
    '[ok](a.md) [anchor](#x) [web](https://example.org/b.md) [mail](mailto:a@example.org)',
    `[ok](${MAIN}blob/main/.ai/rule.v2.md#part) [folder](${MAIN}tree/main/docs) [issues](${MAIN}issues)`,
    `[gone](b.md#x) [old](${MAIN}blob/main/.ai/rule.v1.md) [up](../c.md "title")`,
    '```', '[in code](nowhere.md)', '```',
  ].join('\n');
  assert.deepEqual(broken('docs/b-index.md', text, there), ['b.md#x', `${MAIN}blob/main/.ai/rule.v1.md`, '../c.md']);
});

test('every link of the documentation to a file of this repository finds it', () => {
  const files = [...fs.readdirSync(ROOT).filter((f) => f.endsWith('.md')), ...markdown('docs')];
  assert.ok(files.length > 20, `${files.length} files`);
  assert.deepEqual(files.flatMap((f) => broken(f, read(f), found(f)).map((link) => `${f}: ${link}`)), []);
});

test('the ADR index has a row for every decision', () => {
  const records = fs.readdirSync(path.join(ROOT, '.ai/repo/adrs')).filter((f) => /^\d{4}-.*\.md$/.test(f));
  assert.ok(records.length >= 17, `${records.length} records`);
  const index = read('docs/wiki/ADR-Index.md');
  assert.deepEqual(records.filter((f) => !index.includes(`| [${f.slice(0, 4)}](${MAIN}blob/main/.ai/repo/adrs/${f}) |`)), []);
});
