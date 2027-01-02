// llms-full.txt (scripts/llms-full.mjs, issue I0021): what a page's text becomes, what is left out and
// what is refused.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { FILE, blocks, full, page } from './llms-full.mjs';

const SCRIPT = fileURLToPath(new URL('./llms-full.mjs', import.meta.url));
const SITE = 'https://example.test/app/';
const LONG = 'A paragraph long enough to be recognised when a second page of the same language says it again, word for word.';
const html = (main, { lang = 'en', description = 'What the page is about.' } = {}) =>
  `<!doctype html><html lang="${lang}"><head><meta name="description" content="${description}"></head><body><nav>Menu</nav><main id="main">${main}</main></body></html>`;
const texts = (main) => blocks(html(main)).map((b) => b.text);

test('headings keep their level, a part that opens is the lowest, and an item knows its list', () => {
  assert.deepEqual(blocks(html('<h1>Title</h1><p>One &amp; two</p><h3>Deep</h3><ul><li>a<ol><li>b</li></ol></li></ul><details><summary>More</summary>text</details>')), [
    { level: 1, item: 0, text: 'Title' }, { level: 0, item: 0, text: 'One & two' }, { level: 3, item: 0, text: 'Deep' },
    { level: 0, item: 1, text: 'a' }, { level: 0, item: 2, text: 'b' }, { level: 6, item: 0, text: 'More' }, { level: 0, item: 0, text: 'text' },
  ]);
});

test('navigation, controls, decorations, scripts and what appears later are left out; a view behind a tab stays', () => {
  assert.deepEqual(texts(`<nav>Links</nav><button>Play</button><form><label>Search</label></form><script>let a = '<p>no</p>';</script><!-- <p>no</p> -->
    <p><span aria-hidden="true">1</span>Kept</p><p x-cloak x-show="failed">Failed</p><p hidden>Hidden</p><div data-part-view="tree" data-twin x-cloak>a to b</div><div data-part-view="table" x-cloak><button data-locate>Part</button></div>
    <section x-cloak data-view="legal"><p>Legal view</p></section><p>→</p>`), ['Kept', 'Part', 'Legal view']);
});

test('neighbouring links and marks do not run together, and punctuation stays with its word', () => {
  assert.deepEqual(texts('<p><a href="/a">First</a><a href="/b">Second</a></p><p>Walk<span>simulated</span>, see <a href="/c">this</a>.<br>Next</p>'),
    ['First Second', 'Walk simulated, see this. Next']);
  assert.deepEqual(texts('<table><tr><th>Step</th><th>Kind</th></tr><tr><td>One</td><td>window</td></tr></table>'), ['Step | Kind', 'One | window']);
});

test('a page is its title, address, description and text; a heading with nothing under it goes', () => {
  const given = new Set();
  assert.equal(page({ url: `${SITE}a/`, html: html('<h1>Title</h1><p>What the page is about.</p><h2>Empty</h2><h2>Full</h2><ul><li>a</li><li>b</li></ul><h3>Last</h3>') }, given),
    `## Title\n\n${SITE}a/\n\n> What the page is about.\n\n### Full\n\n- a\n- b\n`);
});

test('a long text and a long list are given once per language, a short text on every page', () => {
  const list = `<ul><li>${'first item of a list '.repeat(3)}</li><li>${'second item of it '.repeat(3)}</li></ul>`;
  const one = html(`<h1>One</h1><p>${LONG}</p><p>Proposed</p>${list}`);
  const two = html(`<h1>Two</h1><p>${LONG}</p><p>Proposed</p>${list}`);
  const out = full([{ url: `${SITE}1/`, lang: 'en', html: one }, { url: `${SITE}2/`, lang: 'en', html: two }, { url: `${SITE}cs/`, lang: 'cs', html: one }], { name: 'App', description: 'An app.' });
  assert.equal(out.split(LONG).length - 1, 2);
  assert.equal(out.split('second item of it').length - 1, 6);
  assert.equal(out.split('Proposed').length - 1, 3);
  assert.deepEqual(out.match(/^# .*$/gm), ['# App: the text of every page', '# English', '# Čeština']);
  assert.match(out, /Made from the 3 pages/);
});

test('a page without a title or without a text is refused by its address', () => {
  assert.throws(() => page({ url: `${SITE}x/`, html: html('<p>text</p>') }, new Set()), /\/x\/: the page has no title/);
  assert.throws(() => page({ url: `${SITE}x/`, html: html('<h1>Title</h1>') }, new Set()), /\/x\/: the page has no text/);
  assert.match(page({ url: `${SITE}x/`, html: '<main><h1>Title</h1><p>text</p></main>' }, new Set()), /^## Title\n\n\S+\n\ntext\n$/);
});

test('the command writes the file from the sitemap, and says how it is used', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'llms-full-'));
  t.after(() => fs.rmSync(dir, { recursive: true }));
  fs.mkdirSync(path.join(dir, 'a'));
  fs.writeFileSync(path.join(dir, 'index.html'), html('<h1>Home</h1><p>Hello</p>'));
  fs.writeFileSync(path.join(dir, 'a/index.html'), html('<h1>Page A</h1><p>Text A</p>'));
  fs.writeFileSync(path.join(dir, 'sitemap.xml'), `<urlset><url><loc>${SITE}</loc></url><url><loc>${SITE}a/</loc></url></urlset>`);
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });
  const made = run(dir, '--site', SITE);
  assert.equal(made.status, 0, made.stderr);
  assert.match(made.stdout, /2 pages/);
  assert.match(fs.readFileSync(path.join(dir, FILE), 'utf8'), /## Home[\s\S]*## Page A\n\nhttps:\/\/example\.test\/app\/a\//);
  assert.equal(run(dir).status, 2);
});
