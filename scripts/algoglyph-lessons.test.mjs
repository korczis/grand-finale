// The lessons of the algorithms in use (scripts/algoglyph-lessons.mjs), on packages written here and,
// when ALGOGLYPH_DIR names a checkout at the pin, on the real ones.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { example, FILE, lesson, lessons, main, SCHEMA, units, WIKI, wiki } from './algoglyph-lessons.mjs';

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-lessons-'));
after(() => fs.rmSync(tmp, { recursive: true, force: true }));
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ARCH = '[[page]]\nid = "p"\n[[page.node]]\nid = "a"\nalgorithm = "x"\nsource = "s"\n[[page.node]]\nid = "b"\nalgorithm = "x"\nsource = "t"\n[[page.node]]\nid = "c"\nsource = "u"\n';

const whole = () => ({
  'algorithms/x/README.md': '---\nid: x\ntitle: "The X"\n---\n',
  'algorithms/x/contract.json': JSON.stringify({ declarations: { contract: { properties: ['p'] }, pedagogy: { objectives: ['Look.'], exercises: [{ id: 'break-it', prompt: 'Break it.' }] } } }),
  'algorithms/x/cases.json': JSON.stringify({ cases: [{ id: 'first', input: { n: 1 }, expect: { y: 2, tolerance: 0.5 } }, {}], refused: [{}] }),
  'algorithms/x/i18n/cs.md': '---\nid: x\n---\n\n## title\n\nTo X\n\n## objective.look\n\nDívej se.\n\n## exercise.break-it\n\nRozbij to.\n',
});
const reader = (files) => (p) => files[p];

test('a text is read by its sections, without its front matter', () => {
  assert.deepEqual([...units('---\na: 1\n---\n\n## one\n\nA\n\nB\n\n## two\n\nC\n')], [['one', 'A\n\nB'], ['two', 'C']]);
});

test('an algorithm is told in both languages, with a link that opens each exercise', () => {
  const x = lesson('x', reader(whole()));
  assert.deepEqual(x, {
    id: 'x', url: 'https://korczis.github.io/algoglyph/#/p/x', editor: 'https://korczis.github.io/algoglyph/#/ide/x',
    tool: 'algoglyph_x', example: { id: 'first', input: { n: 1 }, expect: { y: 2 }, within: 0.5 },
    cases: 3, properties: 1, cs: { title: 'To X', goals: ['Dívej se.'] }, en: { title: 'The X', goals: ['Look.'] },
    exercises: [{ id: 'break-it', url: 'https://korczis.github.io/algoglyph/#/ide/x?ex=break-it', cs: 'Rozbij to.', en: 'Break it.' }],
  });
});

test('a case without a tolerance states its numbers exactly', () => {
  assert.deepEqual(example({ id: 'c', why: 'w', input: [], expect: { y: 1 } }), { id: 'c', input: [], expect: { y: 1 }, within: 0 });
});

test('a package that teaches or proves too little is refused by name, with every part it lacks', () => {
  const files = whole();
  files['algorithms/x/README.md'] = '';
  files['algorithms/x/i18n/cs.md'] = '';
  files['algorithms/x/cases.json'] = '{"cases":[]}';
  assert.throws(() => lesson('x', reader(files)), { message: 'x lacks an English title, a Czech title, every goal in Czech, the exercise break-it in Czech, a reference case' });
  files['algorithms/x/contract.json'] = '{"declarations":{"contract":{"properties":[]}}}';
  assert.throws(() => lessons({ architecture: ARCH, revision: 'r', read: reader(files) }), /not to be learned[^]*x lacks .*a goal, an exercise, a reference case, a judged property/);
});

test('an algorithm two parts use is listed once', () => {
  const all = JSON.parse(lessons({ architecture: ARCH, revision: 'r', read: reader(whole()) }));
  assert.equal(all.schema, SCHEMA);
  assert.deepEqual(all.algorithms.map((a) => a.id), ['x']);
});

const PAGE = '# Page\n\n<!-- algorithms:begin (scripts/algoglyph-lessons.mjs) -->\nold\n<!-- algorithms:end -->\n\nafter\n';

test('the wiki page lists what each algorithm does here, and keeps the rest of its text', () => {
  const nodes = ARCH.replace('source = "s"', 'source = "s"\nen = "One use"').replace('source = "t"', 'source = "t"\nen = "Another"');
  const text = wiki(PAGE, nodes, [lesson('x', reader(whole()))]);
  assert.match(text, /^# Page\n\n<!-- algorithms:begin[^]*\| \[The X\]\(https:[^)]*\) \| One use; Another \| \[exercises: 1\]\([^)]*\) \| 3 \| 1 \|\n<!-- algorithms:end -->\n\nafter\n$/);
  assert.equal(wiki(text, nodes, [lesson('x', reader(whole()))]), text);
  assert.throws(() => wiki('# Page\n', nodes, []), /has no place for the algorithms/);
});

test('the files are written once, checked, and refused when stale, incomplete or from another revision', () => {
  const home = path.join(tmp, 'algoglyph');
  const root = path.join(tmp, 'site');
  const put = (dir, files) => { for (const [p, text] of Object.entries(files)) { fs.mkdirSync(path.dirname(path.join(dir, p)), { recursive: true }); fs.writeFileSync(path.join(dir, p), text); } };
  put(home, whole());
  const git = (...a) => execFileSync('git', ['-C', home, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', '-c', 'core.hooksPath=/dev/null', ...a], { encoding: 'utf8' }).trim();
  git('init', '-q'); git('add', '.'); git('commit', '-qm', 'one');
  const pin = (rev) => `algoglyph-kernels = { git = "https://github.com/korczis/algoglyph", rev = "${rev}" }\n`;
  put(root, { 'Cargo.toml': pin(git('rev-parse', 'HEAD')), 'registry/architecture.toml': ARCH, 'site/static/.keep': '', [WIKI]: PAGE });
  const said = [];
  const run = (...a) => main(a, { root, log: (m) => said.push(m), warn: (m) => said.push(m) });
  assert.equal(run(), 1);
  assert.equal(run('--algoglyph', home, '--check'), 1);
  assert.match(said.at(-1), /not what the pinned AlgoGlyph says: .*algorithms\.json, .*Ecosystem-Dependencies\.md/);
  assert.equal(run('--algoglyph', home), 0);
  assert.equal(run('--algoglyph', home), 0);
  assert.equal(run('--algoglyph', home, '--check'), 0);
  put(root, { [FILE]: '{}' });
  assert.equal(run('--algoglyph', home, '--check'), 1);
  put(home, { 'algorithms/x/i18n/cs.md': '' });
  assert.equal(run('--algoglyph', home), 1);
  assert.match(said.at(-1), /x lacks a Czech title/);
  put(root, { 'Cargo.toml': pin('0'.repeat(40)) });
  assert.equal(run('--algoglyph', home), 1);
  assert.match(said.at(-1), /Cargo\.toml pins 0{40}/);
});

test('the command line ends with the exit code', () => {
  const r = spawnSync(process.execPath, [path.join(ROOT, 'scripts/algoglyph-lessons.mjs')], { encoding: 'utf8' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^usage:/);
});

test('the committed file is what the pinned AlgoGlyph says', { skip: !process.env.ALGOGLYPH_DIR && 'ALGOGLYPH_DIR names no checkout' }, () => {
  assert.equal(main(['--algoglyph', process.env.ALGOGLYPH_DIR, '--check'], { log() {} }), 0);
});
