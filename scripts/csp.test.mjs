// Every page carries its own Content-Security-Policy (I0495): the policy derived from a page's
// inline scripts, written before its first script, and each refusal of scripts/csp.mjs --check.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { apply, DIRECTIVES, hash, inlineScripts, main, pages, policyFor, problem, run } from './csp.mjs';

const PAGE = [
  '<!doctype html><html><head><meta charset="utf-8"><title>t</title>',
  '<script type="application/ld+json">{"@type":"WebSite"}</script>',
  '<script>document.documentElement.dataset.theme = "dark";</script>',
  '</head><body><script defer src="/js/site.js"></script>',
  '<script type="module">import("/js/a.js");</script>',
  '<script type="text/template"><b>x</b></script></body></html>',
].join('');

const sha = (s) => `'sha256-${crypto.createHash('sha256').update(s).digest('base64')}'`;

test('only the inline scripts a browser runs are hashed', () => {
  assert.deepEqual(inlineScripts(PAGE), ['document.documentElement.dataset.theme = "dark";', 'import("/js/a.js");']);
  assert.equal(hash('x'), sha('x'));
  assert.deepEqual(inlineScripts('<script type=MODULE>a()</script><script type=\'text/javascript\'>b()</script>'), ['a()', 'b()']);
});

test('the policy allows only the site and the page\'s own scripts', () => {
  const policy = policyFor(PAGE);
  const own = [sha('document.documentElement.dataset.theme = "dark";'), sha('import("/js/a.js");')].sort();
  assert.equal(policy.split('; ')[1], `script-src 'self' 'unsafe-eval' 'wasm-unsafe-eval' ${own.join(' ')}`);
  assert.equal(policy.split('; ').length, DIRECTIVES.length);
  assert.ok(!/https?:|\*/.test(policy), 'no other origin is named');
  assert.equal(policyFor('<html><head></head></html>').split('; ')[1], "script-src 'self' 'unsafe-eval' 'wasm-unsafe-eval'");
  // the same script twice is one hash
  assert.equal(policyFor('<script>a()</script><script>a()</script>').split(' ').filter((w) => w.startsWith("'sha256-")).length, 1);
});

test('the policy goes after <meta charset>, before every script, and replaces an earlier one', () => {
  const out = apply(PAGE);
  assert.ok(out.startsWith('<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy"'));
  assert.equal(problem(out), null);
  assert.equal(apply(out), out, 'idempotent');
  const noCharset = apply('<html><head lang="cs"><script>x()</script></head></html>');
  assert.match(noCharset, /^<html><head lang="cs"><meta http-equiv="Content-Security-Policy"[^>]*><script>/);
  assert.equal(apply('<html><body>no head</body></html>'), null);
  assert.equal(apply('<html><script>x()</script><head><meta charset="utf-8"></head></html>'), null);
});

test('--check refuses a missing, late or stale policy', () => {
  assert.equal(problem(PAGE), 'no Content-Security-Policy');
  const good = apply(PAGE);
  const stale = good.replace('dataset.theme = "dark"', 'dataset.theme = "light"');
  assert.match(problem(stale), /does not match/);
  const late = `<script>x()</script>${good}`;
  assert.match(problem(late), /before the Content-Security-Policy/);
});

test('a built tree is written, then checked; a page without a head is refused', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-csp-'));
  try {
    fs.mkdirSync(path.join(dir, 'en'));
    fs.writeFileSync(path.join(dir, 'index.html'), PAGE);
    fs.writeFileSync(path.join(dir, 'en', 'index.html'), PAGE);
    fs.writeFileSync(path.join(dir, 'build.json'), '{}');
    assert.deepEqual(pages(dir), ['en/index.html', 'index.html']);
    const logs = [];
    const errs = [];
    assert.equal(main([dir, '--check'], (m) => logs.push(m), (m) => errs.push(m)), 1);
    assert.equal(errs.length, 2);
    assert.equal(main([dir], (m) => logs.push(m), (m) => errs.push(m)), 0);
    assert.equal(main([dir, '--check'], (m) => logs.push(m), (m) => errs.push(m)), 0);
    assert.match(logs.at(-1), /^csp: 2 page\(s\) checked, 0 failure\(s\)$/);
    fs.writeFileSync(path.join(dir, 'bare.html'), '<p>fragment</p>');
    assert.deepEqual(run(dir).failures, ['bare.html: no <head> before its first script to hold the Content-Security-Policy']);
    assert.equal(main([], () => {}, (m) => errs.push(m)), 2);
    assert.equal(main([path.join(dir, 'missing')], () => {}, () => {}), 2);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
