// The container gate (rule project.one-container): the site passes, and each thing it must refuse
// is refused by name.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { check, limited, parts, TABLE, typed } from './containers.mjs';

const SCRIPT = fileURLToPath(new URL('./containers.mjs', import.meta.url));
const WHY = 'why = "A dialog over the page, in no column of it."';

// A site of one template and one stylesheet, with the listed exceptions.
function site(t, { html = '', css = '.gf-container { width: 78rem; }', list = '' }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'containers-'));
  t.after(() => fs.rmSync(root, { recursive: true }));
  for (const [f, text] of [['site/templates/a.html', html], ['site/styles/app.css', css], ['registry/containers.toml', list]]) {
    fs.mkdirSync(path.join(root, path.dirname(f)), { recursive: true });
    fs.writeFileSync(path.join(root, f), text);
  }
  return root;
}

test('the site has one container and no unnamed width', () => {
  assert.deepEqual(check(), []);
});

test('a width typed in a class is found, with its breakpoint; a column and max-w-full are none', () => {
  const widths = (html) => typed('a', html).map(([, what]) => what);
  assert.deepEqual(widths('<p class="mt-3 max-w-3xl lg:max-w-[40rem]"><div class="container mx-auto w-[30rem]">'), ['max-w-3xl', 'lg:max-w-[40rem]', 'container', 'mx-auto', 'w-[30rem]']);
  assert.deepEqual(widths('<p class="gf-container max-w-full w-full grid-cols-[1fr_18rem] @container-x">{# class="max-w-3xl" #}'), []);
});

test('a max-width in the stylesheet is found, also inside a media query; 100% and none limit nothing', () => {
  assert.deepEqual(limited('a', '@media (min-width: 1px) { .x { color: red; max-width:33rem; } } .y { max-width: 100%; } .z { max-width: none !important; } /* .w { max-width: 1rem; } */').map(([, s]) => s), ['.x']);
});

test('a box, a corner, a title and a distance put together by hand are found, the shared ones are not', () => {
  const found = (html) => parts('a', html).map(([, part]) => part);
  assert.deepEqual(found(`<div class="rounded-base border border-default bg-neutral-primary p-5"><img class="rounded-xl"><h2 id="x" class="text-xl font-bold">
    <section data-class="mt-10" class="mt-10"><h1>bare</h1><p id="t" class="scroll-mt-24"><p :class="gf-card late && 'mt-3'">`), ['box', 'corner', 'title', 'distance', 'title', 'offset', 'binding']);
  assert.deepEqual(found(`<section class="gf-panel gf-section"><h1 class="gf-title"><h2 class="gf-h2 mb-3"><h2 class="sr-only"><section class="mt-6"><div class="mt-8"><p :class="late && 'gf-card mt-3'">
    <a class="rounded-base border border-default bg-neutral-primary px-3">{# <h2 class="x"> #}`), []);
});

test('a table is written only by the one table; any other is found', () => {
  const found = (file) => parts(file, '<div><table class="w-full"><caption>x</caption></table></div>').map(([, part]) => part);
  assert.deepEqual(found('site/templates/gf/how.html'), ['table']);
  assert.deepEqual(found(TABLE), []);
  assert.deepEqual(found('site/templates/gf/other/parts/table.html'), ['table'], 'only the one path');
});

test('a part put together by hand is refused unless it is named', (t) => {
  const html = '<h2 class="text-xl">';
  assert.match(check(site(t, { html })).join(), /a\.html: a title put together by hand; use gf-title/);
  assert.deepEqual(check(site(t, { html, list: `[[exception]]\nfile = "site/templates/a.html"\nwhat = "title"\n${WHY}` })), []);
});

test('an unnamed width, a stale exception, one without a reason and a second container are refused', (t) => {
  assert.match(check(site(t, { html: '<p class="max-w-3xl">' })).join(), /a\.html max-w-3xl: a width typed on an element/);
  const list = (why) => `[[exception]]\nfile = "site/templates/a.html"\nwhat = "max-w-3xl"\n${why}`;
  assert.deepEqual(check(site(t, { html: '<p class="max-w-3xl">', list: list(WHY) })), []);
  assert.match(check(site(t, { list: list(WHY) })).join(), /nothing uses it/);
  assert.match(check(site(t, { html: '<p class="max-w-3xl">', list: list('') })).join(), /gives no reason/);
  assert.match(check(site(t, { css: '.gf-container { width: 1rem; } .gf-container { width: 2rem; }' })).join(), /defined 2 times/);
});

test('the command says what is wrong and exits 1, or exits 0', (t) => {
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });
  const bad = run(site(t, { html: '<p class="max-w-3xl">' }));
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /containers: site\/templates\/a\.html max-w-3xl/);
  const good = run();
  assert.equal(good.status, 0, good.stderr);
  assert.match(good.stdout, /one container/);
});
