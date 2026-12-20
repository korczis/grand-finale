import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { relativePath, relativize, relativizeTree } from './relativize.mjs';

const SCRIPT = fileURLToPath(new URL('./relativize.mjs', import.meta.url));
const SITE = 'https://korczis.github.io/grand-finale/';

test('a path is relative to the page, keeps its query and fragment, and is never empty', () => {
  assert.equal(relativePath('index.html', 'css/app.css?h=1'), 'css/app.css?h=1');
  assert.equal(relativePath('index.html', ''), './');
  assert.equal(relativePath('pravidla/index.html', ''), '../');
  assert.equal(relativePath('pravidla/index.html', 'pravidla/'), './');
  assert.equal(relativePath('pravidla/x/index.html', 'en/rules/#a'), '../../en/rules/#a');
  assert.equal(relativePath('a/index.html', 'a/b/'), 'b/');
  assert.equal(relativePath('a/index.html', 'a/?step=2#s2'), './?step=2#s2');
});

test('links, assets, srcset, data-base and inline references become relative', () => {
  const html = [
    `<body data-base="${SITE}">`,
    `<a class="x" href="${SITE}pravidla/#top">r</a>`,
    `<img src='${SITE}img/a.png' srcset="${SITE}img/a.png 1x, ${SITE}img/b.png 2x" alt="a > b">`,
    `<div x-data="g({src: '${SITE}gen/g.json'})" style="background:url(${SITE}img/c.png)"></div>`,
    '<a href="https://example.org/">out</a><br>',
  ].join('');
  assert.equal(relativize(html, 'en/x/index.html', SITE), [
    '<body data-base="../../">',
    '<a class="x" href="../../pravidla/#top">r</a>',
    "<img src='../../img/a.png' srcset=\"../../img/a.png 1x, ../../img/b.png 2x\" alt=\"a > b\">",
    `<div x-data="g({src: '../../gen/g.json'})" style="background:url(../../img/c.png)"></div>`,
    '<a href="https://example.org/">out</a><br>',
  ].join(''));
});

test('canonical, alternate, every meta and script bodies keep the absolute address', () => {
  const html = [
    `<link rel="canonical" href="${SITE}x/">`,
    `<link hreflang="en" rel='alternate' href="${SITE}en/x/">`,
    `<meta property="og:image" content="${SITE}social/x.png">`,
    `<script type="application/ld+json">{"url":"${SITE}x/"}</script>`,
    `<link rel="stylesheet" href="${SITE}css/app.css">`,
    `<link href="${SITE}favicon.svg">`,
  ].join('');
  const out = relativize(html, 'x/index.html', SITE);
  assert.ok(out.includes(`<link rel="canonical" href="${SITE}x/">`));
  assert.ok(out.includes(`href="${SITE}en/x/"`));
  assert.ok(out.includes(`content="${SITE}social/x.png"`));
  assert.ok(out.includes(`{"url":"${SITE}x/"}`));
  assert.ok(out.includes('<link rel="stylesheet" href="../css/app.css">'));
  assert.ok(out.includes('<link href="../favicon.svg">'));
});

test('a link the content wrote from the authored root becomes relative; others stay', () => {
  const html = '<a href="/grand-finale/slovnik/#plan">p</a><a href=\'/grand-finale/\'>h</a><a href="/other/">o</a><a href="//cdn.example/x">c</a>';
  assert.equal(
    relativize(html, 'pravidla/index.html', 'https://ifever.dev/', '/grand-finale/'),
    '<a href="../slovnik/#plan">p</a><a href=\'../\'>h</a><a href="/other/">o</a><a href="//cdn.example/x">c</a>',
  );
  // With no authored path given, the site's own path is the authored one.
  assert.equal(relativize('<a href="/grand-finale/x/">x</a>', 'index.html', SITE), '<a href="x/">x</a>');
});

test('404.html, served at any depth, names its files from the root', () => {
  const html = '<link rel="stylesheet" href="https://ifever.dev/css/app.css"><a href="/grand-finale/">home</a>';
  assert.equal(relativize(html, '404.html', 'https://ifever.dev/', '/grand-finale/'), '<link rel="stylesheet" href="/css/app.css"><a href="/">home</a>');
  const built = `<link rel="stylesheet" href="${SITE}css/app.css"><a href="/grand-finale/">home</a>`;
  assert.equal(relativize(built, '404.html', SITE), '<link rel="stylesheet" href="/grand-finale/css/app.css"><a href="/grand-finale/">home</a>');
});

test('a site that is not an absolute base, or an authored path that is not a root path, is refused', () => {
  assert.throws(() => relativize('', 'index.html', 'https://ifever.dev'), /--site must be/);
  assert.throws(() => relativize('', 'index.html', '/grand-finale/'), /--site must be/);
  assert.throws(() => relativize('', 'index.html', SITE, 'grand-finale/'), /--authored must be/);
});

test('the tree is rewritten in place, html only, and the command reports and refuses', () => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'relativize-'));
  fs.mkdirSync(path.join(out, 'a'));
  fs.writeFileSync(path.join(out, 'index.html'), `<a href="${SITE}a/">a</a>`);
  fs.writeFileSync(path.join(out, 'a/index.html'), '<p>nothing to do</p>');
  fs.writeFileSync(path.join(out, 'sitemap.xml'), `<loc>${SITE}a/</loc>`);
  assert.equal(relativizeTree(out, SITE), 1);
  assert.equal(fs.readFileSync(path.join(out, 'index.html'), 'utf8'), '<a href="a/">a</a>');
  assert.equal(fs.readFileSync(path.join(out, 'sitemap.xml'), 'utf8'), `<loc>${SITE}a/</loc>`);

  fs.writeFileSync(path.join(out, 'index.html'), '<a href="/grand-finale/a/">a</a>');
  const ok = spawnSync(process.execPath, [SCRIPT, out, '--site', 'https://ifever.dev/', '--authored', '/grand-finale/'], { encoding: 'utf8' });
  assert.equal(ok.status, 0);
  assert.match(ok.stdout, /relativize: 1 page\(s\) link relatively/);
  assert.equal(fs.readFileSync(path.join(out, 'index.html'), 'utf8'), '<a href="a/">a</a>');
  const plain = spawnSync(process.execPath, [SCRIPT, out, '--site', SITE], { encoding: 'utf8' });
  assert.equal(plain.status, 0);

  const usage = spawnSync(process.execPath, [SCRIPT, out], { encoding: 'utf8' });
  assert.equal(usage.status, 2);
  assert.match(usage.stderr, /usage:/);
  fs.rmSync(out, { recursive: true });
});
