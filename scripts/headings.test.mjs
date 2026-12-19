// node --test scripts/headings.test.mjs: the heading gate on a small planted site, each defect alone.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { headingsOf, judge } from './headings.mjs';

const SITE = 'https://example.org/gf/';
const GATE = fileURLToPath(new URL('./headings.mjs', import.meta.url));
const page = (title, main, lang = 'en') => `<html lang="${lang}"><body><h2>Outside</h2><main id="main"><h1>${title}</h1>${main}</main></body></html>`;
const site = (main, more = {}) => new Map(Object.entries({
  [`${SITE}a/`]: page('Page A', main),
  [`${SITE}rules/`]: page('Rules &amp; limits', '<h2 id="first"><a href="#first">First</a></h2>'),
  ...more,
}));
const failures = (main, more, opt) => judge(site(main, more), SITE, opt).failures;

test('a heading that leads to a page, to itself or stands in a linked card passes', () => {
  assert.deepEqual(failures([
    '<h2 id="own"><a href="#own">Told here only</a></h2>',
    '<h2><a href="/gf/rules/"><svg><title>i</title></svg> Rules &amp; limits</a></h2>',
    '<h3><a\n href="/gf/rules/#first">First rule</a></h3>',
    '<a class="card" href="/gf/rules/"><h3>A card</h3></a>',
    '<h3><a href="https://other.example/">Elsewhere</a></h3>',
    '<h3><a href="?view=a#own">A view</a></h3>',
    '<template><h3 x-text="name"></h3></template>',
  ].join('')), []);
});

test('each defect is refused by page, heading and reason', () => {
  for (const [html, reason] of [
    ['<h2 id="x">Plain</h2>', '/a/: "Plain" (#x) is no link'],
    ['<h2><a name="x">Named only</a></h2>', '/a/: "Named only" is no link'],
    ['<a href="/gf/rules/">Before</a><h3>After a link</h3>', '/a/: "After a link" is no link'],
    ['<h2><a href="/gf/rules/">Rules</a> (15)</h2>', '/a/: "Rules (15)" holds more than its link'],
    ['<h2><a href="/gf/gone/">Gone</a></h2>', '/a/: "Gone" leads to /gf/gone/, which does not exist'],
    ['<h2><a href="#nowhere">Lost</a></h2>', `/a/: "Lost" leads to #nowhere, which is not on ${SITE}a/`],
    ['<h2 id="r"><a href="#r">rules &amp; LIMITS</a></h2>', `/a/: "rules & LIMITS" (#r) leads to its own page, and ${SITE}rules/ carries its name`],
  ]) assert.deepEqual(failures(html, {}, { exists: () => false }), [reason]);
});

test('a page of the other language does not claim the name', () => {
  const more = { [`${SITE}cs/`]: page('Told twice', '', 'cs') };
  assert.deepEqual(failures('<h2 id="t"><a href="#t">Told twice</a></h2>', more), []);
});

test('an entity and an unknown one are read as they are', () => {
  assert.equal(headingsOf(page('T', '<h2>a&nbsp;&lt;b&gt; &unknown;</h2>'))[0].text, 'a <b> &unknown;');
});

test('the command reads the sitemap, and refuses a bad build and an empty one', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'headings-'));
  const run = (from) => spawnSync(process.execPath, [GATE, dir, '--site', from], { encoding: 'utf8' });
  const write = (html) => fs.writeFileSync(path.join(dir, 'a', 'index.html'), page('Page A', html));
  try {
    fs.mkdirSync(path.join(dir, 'a'));
    fs.writeFileSync(path.join(dir, 'data.json'), '{}');
    fs.writeFileSync(path.join(dir, 'sitemap.xml'), `<loc>${SITE}a/</loc>`);
    write('<h2><a href="/gf/data.json">Data</a></h2>');
    const good = run('https://example.org/gf');
    assert.equal(good.status, 0, good.stderr);
    assert.match(good.stdout, /^headings: 1 on 1 pages, 0 /);
    write('<h2>Plain</h2>');
    const bad = run(SITE);
    assert.equal(bad.status, 1);
    assert.match(bad.stderr, /"Plain" is no link/);
    assert.equal(run('https://nobody.example/').status, 2);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
