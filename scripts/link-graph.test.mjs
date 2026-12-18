// node --test scripts/link-graph.test.mjs: the link-graph gate on planted sites, each defect alone.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { judge, linksOf, mainOf, readSite } from './link-graph.mjs';

const SITE = 'https://x.test/s/';
const page = (links, nav = []) =>
  `<nav>${nav.map((l) => `<a href="${l}">n</a>`).join('')}</nav><main>${links
    .map((l) => `<a href="${l}">m</a>`)
    .join('')}</main><footer><a href="/s/z/">f</a></footer>`;
const ring = (n) => new Map(Array.from({ length: n }, (_, i) => [`${SITE}p${i}/`, page(
  [1, 2, 3].map((d) => `/s/p${(i + d) % n}/`))]));
const policy = { min_in: 2, min_out: 3, exempt: {} };

test('only <main> counts; fragments, queries, self and foreign hosts are dropped', () => {
  assert.equal(mainOf('<p>x</p>'), '');
  const html = page(['/s/a/#x', '/s/a/?q=1', 'b/', 'https://other.test/s/c/', '/s/me/', 'http://[bad'], ['/s/nav/']);
  assert.deepEqual([...linksOf(html, `${SITE}me/`, SITE)].sort(), [`${SITE}a/`, `${SITE}me/b/`]);
});

test('a ring where every page links three ahead passes', () => {
  assert.deepEqual(judge(ring(5), SITE, policy).failures, []);
});

test('a page nobody links and that links too little is refused', () => {
  const pages = ring(5);
  pages.set(`${SITE}lonely/`, page(['/s/p0/']));
  const { failures, rows } = judge(pages, SITE, policy);
  assert.deepEqual(failures, ['/lonely/: 0 inbound < 2, 1 outbound < 3']);
  assert.equal(rows.find((r) => r.page === '/lonely/').ok, false);
});

test('a page without <main> is refused by name, exempt or not', () => {
  const pages = ring(5);
  pages.set(`${SITE}bare/`, '<p><a href="/s/p0/">x</a></p>');
  const { failures } = judge(pages, SITE, { ...policy, exempt: { '/bare/': 'no' } });
  assert.deepEqual(failures, ['/bare/: no <main>, so its links cannot be counted']);
});

test('an exception needs a reason, a listed page, and must still be needed', () => {
  const pages = ring(5);
  pages.set(`${SITE}lonely/`, page(['/s/p0/']));
  const exempt = { '/lonely/': 'waits for X', '/p0/': 'stale', '/gone/': 'x', '/p1/': ' ' };
  const { failures } = judge(pages, SITE, { ...policy, exempt });
  assert.deepEqual(failures.sort(), [
    '/gone/: exception for a page the sitemap does not list',
    '/p0/: passes now, remove its exception',
    '/p1/: exception without a reason',
    '/p1/: passes now, remove its exception',
  ]);
});

test('the command reads the sitemap, writes the report and exits by the verdict', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'link-graph-'));
  const pages = ring(4);
  pages.set(`${SITE}lonely/`, page([]));
  const locs = [...pages.keys(), `${SITE}missing/`, 'https://elsewhere.test/'];
  fs.writeFileSync(path.join(dir, 'sitemap.xml'), locs.map((l) => `<loc>${l}</loc>`).join(''));
  for (const [u, html] of pages) {
    fs.mkdirSync(path.join(dir, u.slice(SITE.length)), { recursive: true });
    fs.writeFileSync(path.join(dir, u.slice(SITE.length), 'index.html'), html);
  }
  assert.equal(readSite(dir, SITE).size, 5);
  const pol = path.join(dir, 'policy.json');
  const report = path.join(dir, 'report.json');
  const cli = path.join(path.dirname(fileURLToPath(import.meta.url)), 'link-graph.mjs');
  const run = (p) => spawnSync(process.execPath, [cli, dir, '--site', SITE.slice(0, -1), '--policy', pol, '--report', report], { encoding: 'utf8' });
  fs.writeFileSync(pol, JSON.stringify(policy));
  let r = run();
  assert.equal(r.status, 1);
  assert.match(r.stderr, /\/lonely\/: 0 inbound < 2, 0 outbound < 3/);
  assert.equal(JSON.parse(fs.readFileSync(report, 'utf8')).length, 5);
  fs.writeFileSync(pol, JSON.stringify({ ...policy, exempt: { '/lonely/': 'planted' } }));
  r = run();
  assert.equal(r.status, 0);
  assert.match(r.stdout, /4\/5 pages meet 2 in \/ 3 out; 1 exception/);
  r = spawnSync(process.execPath, [cli, dir, '--site', 'https://none.test', '--policy', pol], { encoding: 'utf8' });
  assert.equal(r.status, 2);
  fs.rmSync(dir, { recursive: true, force: true });
});
