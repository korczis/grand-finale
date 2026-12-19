// node --test scripts/calm-copy.test.mjs: the calm-copy gate on small planted pages, each defect alone.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { judge, listed, picturesOf } from './calm-copy.mjs';

const SITE = 'https://example.org/gf/';
const GATE = fileURLToPath(new URL('./calm-copy.mjs', import.meta.url));
const POLICY = JSON.parse(fs.readFileSync(new URL('../site/calm-copy.json', import.meta.url), 'utf8'));
const policy = (more = {}) => ({ ...POLICY, exempt: {}, ...more });
const page = (main, { lang = 'en' } = {}) =>
  `<html lang="${lang}"><body><h1>The dead outside</h1><main id="main">${main}</main></body></html>`;
const failures = (html, more) => judge(new Map([[`${SITE}a/`, html]]), SITE, policy(more));
const EASY = '<p>The plan asks you once a week. You say that you are well.</p>';

test('a calm page passes, and a death word outside h1 and h2 has its place', () => {
  assert.deepEqual(failures(page('<h1>Your plan</h1><h2>Who <em>helps</em></h2><h3>After a death</h3><p>When somebody has died, the notary decides.</p>')), []);
  assert.deepEqual(failures(page('<h1>Ondra je jen pohřešovaný</h1><h2>Nesmrtelný omyl</h2>', { lang: 'cs' })), []);
});

test('a death word in an h1 or an h2 is refused with its page, heading and word', () => {
  assert.deepEqual(failures(page('<h1>After a <b>Death</b> &amp; before</h1>')), ['/a/: h1 "After a Death & before" says "death"']);
  assert.deepEqual(failures(page('<h2 id="x">Co po smrti</h2>', { lang: 'cs' })), ['/a/: h2 "Co po smrti" says "smrti"']);
});

test('a funeral motif is refused in the text, the title and the file name of a picture', () => {
  for (const [html, says] of [
    ['<img src="/i/a.webp" alt="A candle by the window">', '/a/: the picture "A candle by the window a" shows "candle"'],
    ['<img src="/i/white-wreath.webp" alt="">', '/a/: the picture "white-wreath" shows "wreath"'],
    ['<svg role="img" aria-label="Two skulls"><path/></svg>', '/a/: the picture "Two skulls" shows "skulls"'],
    ['<img x-show="step > 4" src="/i/a.webp" alt="A coffin">', '/a/: the picture "A coffin a" shows "coffin"'],
    ['<svg><title>A tombstone</title><path/></svg>', '/a/: the picture "A tombstone" shows "tombstone"'],
  ]) assert.deepEqual(failures(page(html)), [says]);
  assert.deepEqual(picturesOf('<img src="/i/tea.webp" alt="A mug of tea"><svg><path/></svg>'), ['A mug of tea tea']);
  assert.deepEqual(failures(page('<img src="/i/a.webp" alt="Tři podpisy jsou odmítnuté křížkem">', { lang: 'cs' })), []);
});

test('a listed word is whole unless it ends in a star', () => {
  assert.equal(listed('She died.', ['die', 'died']), 'died');
  assert.equal(listed('A diet', ['die']), undefined);
  assert.equal(listed('Úmrtní list', ['úmrt*']), 'úmrtní');
});

test('an exception covers its own check, and fails once nothing needs it', () => {
  const says = page('<h1>A death record</h1><img src="/i/a.webp" alt="A grave">');
  assert.deepEqual(failures(says, { exempt: { '/a/': { words: 'a name', motifs: 'a place' } } }), []);
  assert.deepEqual(failures(says, { exempt: { '/a/': { words: 'a name' } } }), ['/a/: the picture "A grave a" shows "grave"']);
  assert.deepEqual(failures(page(EASY), { exempt: { '/a/': { words: 'a name' } } }), ['/a/: its exception for words is needed by nothing']);
});

test('a language without a list is refused, not passed', () => {
  assert.deepEqual(failures(page(EASY, { lang: 'de' })), ['/a/: its language "de" has no word list']);
});

test('the command judges a built site and says so in its exit code', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'calm-copy-'));
  try {
    const write = (name, text) => { fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true }); fs.writeFileSync(path.join(dir, name), text); };
    const run = (...args) => spawnSync(process.execPath, [GATE, ...args], { encoding: 'utf8' });
    const all = [dir, '--site', SITE, '--policy', path.join(dir, 'policy.json')];
    write('policy.json', JSON.stringify(policy()));
    write('sitemap.xml', '<urlset></urlset>');
    assert.equal(run(...all).status, 2);
    write('sitemap.xml', `<urlset><url><loc>${SITE}a/</loc></url></urlset>`);
    write('a/index.html', page(EASY));
    const good = run(...all);
    assert.equal(good.status, 0, good.stderr);
    assert.equal(good.stdout, 'calm-copy: 1 pages, 0 refused\n');
    write('a/index.html', page('<h1>A funeral</h1>'));
    const bad = run(...all);
    assert.equal(bad.status, 1);
    assert.equal(bad.stderr, 'calm-copy: /a/: h1 "A funeral" says "funeral"\n');
    assert.equal(run(dir).status, 2);
  } finally { fs.rmSync(dir, { recursive: true }); }
});
