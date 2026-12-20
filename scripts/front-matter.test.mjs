// The front-matter gate refuses each kind of bad page on its own fixture and passes a sound pair.
//   node --test scripts/front-matter.test.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { check, frontMatter, main, pages, staged } from './front-matter.mjs';

const DESC = 'A description long enough to say something about the page it belongs to.';

function page(lang, p, alt, over = {}) {
  const x = {
    kind: 'page', lang, alt_lang: lang === 'cs' ? 'en' : 'cs', path: p, alt,
    title_tag: `Title ${p || 'home'} · GF`, crumbs: [{ label: 'Home', path: '' }],
    og_image: `social/${lang}/page-${(p || 'home').replace(/\W/g, '')}.png`,
    og_alt: `The card of ${p || 'home'} in ${lang}`, tags: [{ id: 'topic', title: 'Topic', path: 'topics/topic/' }], readers: ['everyone'], view: 'reference', ...over.extra,
  };
  const top = { title: `Title ${p}`, description: `${DESC} ${lang} ${p}`, template: 'page.html', ...over.top };
  // A table is written inline (the masthead), anything else as JSON, which TOML reads the same.
  const toml = (v) => (v && typeof v === 'object' && !Array.isArray(v)
    ? `{ ${Object.entries(v).map(([k, w]) => `${k} = ${toml(w)}`).join(', ')} }`
    : JSON.stringify(v));
  const lines = Object.entries(top).filter(([, v]) => v !== undefined).map(([k, v]) => `${k} = ${toml(v)}`);
  lines.push('[extra]');
  for (const [k, v] of Object.entries(x)) {
    if (v === undefined) continue;
    if (k === 'tags') v.forEach((t) => lines.push('[[extra.tags]]', ...Object.entries(t).map(([n, s]) => `${n} = ${toml(s)}`)));
    if (k === 'crumbs') v.forEach((c) => lines.push(`[[extra.crumbs]]`, `label = ${toml(c.label)}`, `path = ${toml(c.path)}`));
  }
  const scalar = Object.entries(x).filter(([k, v]) => !['crumbs', 'tags'].includes(k) && v !== undefined).map(([k, v]) => `${k} = ${toml(v)}`);
  const head = lines.slice(0, lines.indexOf('[extra]') + 1);
  return `+++\n${[...head, ...scalar, ...lines.slice(lines.indexOf('[extra]') + 1)].join('\n')}\n+++\n\nBody.\n`;
}

// Every folder this file makes lives in one, removed when the tests end.
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-fm-test-'));
test.after(() => fs.rmSync(TMP, { recursive: true, force: true }));

// Runs `fn` with the temp folder pointed at a fresh one inside TMP, so whatever a failing test
// leaves behind goes with TMP, and returns that folder for the test to look into.
function inTemp(fn) {
  const temp = fs.mkdtempSync(path.join(TMP, 'tmpdir-'));
  const was = process.env.TMPDIR;
  process.env.TMPDIR = temp;
  try {
    assert.equal(os.tmpdir(), temp);
    fn(temp);
  } finally {
    if (was === undefined) delete process.env.TMPDIR;
    else process.env.TMPDIR = was;
  }
  return temp;
}

function tree(files) {
  const dir = fs.mkdtempSync(path.join(TMP, 'tree-'));
  for (const [f, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true });
    fs.writeFileSync(path.join(dir, f), text);
  }
  return dir;
}

const SOUND = { '_index.md': page('cs', '', 'en/'), 'en/_index.md': page('en', 'en/', '') };
// A sound masthead, as the Masthead trait writes it (xtask/src/masthead.rs).
const HEAD = { src: 'img/a.webp', width: 768, height: 480, focus: 'center', first: true };

test('a sound pair of pages passes', () => {
  const { files, findings } = check(tree(SOUND));
  assert.equal(files, 2);
  assert.deepEqual(findings, []);
});

test('a simulation with its masthead passes', () => {
  const sim = page('cs', 'b/', 'en/b/', { extra: { kind: 'simulation', masthead: { ...HEAD, dark: 'gen/a-dark.svg', src: 'gen/a.svg', focus: 'right', first: false } } });
  assert.deepEqual(check(tree({ ...SOUND, 'b.md': sim, 'en/b.md': page('en', 'en/b/', 'b/') })).findings, []);
});

test('each kind of bad page is refused with its reason', () => {
  const cases = [
    [{ 'a.md': 'no front matter' }, /no TOML front matter/],
    [{ 'a.md': '+++\ntitle = \n+++\n' }, /not TOML/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { top: { description: 'short' } }) }, /description must NOT have fewer than 50/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { top: { surprise: 1 } }) }, /must NOT have additional properties 'surprise'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { og_image: 'social/cs/X.png' } }) }, /og_image must match pattern/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { tags: undefined } }) }, /must have required property 'tags'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { readers: undefined } }) }, /must have required property 'readers'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { view: 'poster' } }) }, /view must be equal to one of the allowed values/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { tags: [{ id: 'x', title: 'Topic', path: 'Bad Path' }] } }) }, /tags\/0\/path must match pattern/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { kind: 'audience' } }) }, /must have required property 'article'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { kind: 'list-audiences' } }) }, /must have required property 'article'/],
    // The picture of a page's head (rule project.masthead-picture-fills-its-edge): required where a
    // page shows one, and only of the shape gf/parts/masthead.html draws.
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { kind: 'simulation' } }) }, /must have required property 'masthead'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { kind: 'entry', catalog_key: 'people' } }) }, /must have required property 'masthead'/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { masthead: { ...HEAD, src: 'img/a.gif' } } }) }, /masthead\/src must match pattern/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { masthead: { ...HEAD, focus: 'left' } } }) }, /masthead\/focus must be equal to one of the allowed values/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/b/', { extra: { masthead: { ...HEAD, dark: 'img/a.webp' } } }) }, /masthead\/dark must match pattern/],
    [{ '_index.md': page('cs', '', 'en/', { extra: { alt_lang: 'cs' } }), 'en/_index.md': page('en', 'en/', '') }, /alt_lang equals lang/],
    [{ '_index.md': page('cs', '', 'en/', { extra: { og_image: 'social/en/x.png' } }), 'en/_index.md': page('en', 'en/', '') }, /not in the page's language/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/', { top: { description: `${DESC} cs ` } }) }, /the same description as _index.md/],
    [{ '_index.md': page('cs', '', 'en/') }, /counterpart en\/ is no page/],
    [{ ...SOUND, 'b.md': page('cs', 'b/', 'en/') }, /points to \/, not back to b\//],
  ];
  for (const [files, want] of cases) {
    const { findings } = check(tree(files));
    assert.ok(findings.some((f) => want.test(f)), `${want}: ${findings.join(' | ')}`);
  }
  assert.match(check(tree({ 'x.txt': '' })).findings[0], /no pages/);
});

test('pages are listed sorted and front matter parses', () => {
  assert.deepEqual(pages(tree(SOUND)), ['_index.md', path.join('en', '_index.md')]);
  assert.equal(frontMatter(page('cs', '', 'en/')).data.extra.lang, 'cs');
});

test('the command line prints the verdict and returns its exit code', () => {
  const out = [];
  assert.equal(main([tree(SOUND)], (l) => out.push(l)), 0);
  assert.match(out[0], /2 page\(s\)/);
  const err = [];
  assert.equal(main([tree({ 'a.md': 'x' })], () => {}, (l) => err.push(l)), 1);
  assert.match(err.join('\n'), /1 finding\(s\)[\s\S]*no TOML front matter/);
});

test('--index judges the staged tree, not the working tree, and copies its pages alone', () => {
  const pages = Object.fromEntries(Object.entries(SOUND).map(([f, t]) => [`site/content/${f}`, t]));
  const repo = tree({ ...pages, 'README.md': 'not a page', 'site/templates/base.html': '<html>' });
  const git = (...a) => execGit(repo, a);
  git('init', '-q');
  git('add', '.');
  fs.writeFileSync(path.join(repo, 'site/content/_index.md'), 'unstaged garbage');
  inTemp(() => {
    const dir = staged(repo);
    assert.deepEqual(check(dir).findings, []);
    // Nothing of the index but the pages: a whole checkout per commit filled the disk once.
    const root = path.resolve(dir, '../..');
    assert.deepEqual(fs.readdirSync(root), ['site']);
    assert.deepEqual(fs.readdirSync(path.join(root, 'site')), ['content']);
  });
});

test('--index removes its copy with the verdict, whichever it is', () => {
  const temp = inTemp(() => {
    const code = main(['--index'], () => {}, () => {});
    assert.ok(code === 0 || code === 1, `exit ${code}`);
  });
  assert.deepEqual(fs.readdirSync(temp), []);
});

test('a copy that cannot be made is not left behind', () => {
  const nowhere = tree({ 'site/content/_index.md': 'not in any repository' });
  const temp = inTemp(() => assert.throws(() => staged(nowhere), /not a git repository/));
  assert.deepEqual(fs.readdirSync(temp), []);
});

import { execFileSync } from 'node:child_process';
function execGit(cwd, args) {
  return execFileSync('git', args, { cwd, stdio: 'pipe' });
}
