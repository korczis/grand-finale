// The site's one address (I0473): each refusal of scripts/pages-address.mjs on a fixture, and the
// repository's own address accepted against the Pages address GitHub names for it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { problems, main, read, slashed, former, leadsHere, PROBES } from './pages-address.mjs';

const ADDR = 'https://example.test/';
const KIT = { site: ADDR, llms: { intro: `All of it: [llms-full.txt](${ADDR}llms-full.txt)` } };

/** A fetch answer with `status` and, when given, a Location header. */
const answer = (status, location) => ({ status, headers: new Headers(location ? { location } : {}) });

test('a former address must send each probe to the same page here', async () => {
  assert.deepEqual(PROBES, ['', 'en/', 'pravidla/aktivita-neni-potvrzeni/']);
  assert.ok(leadsHere('http://example.test/en/', ADDR, 'en/'));
  assert.ok(!leadsHere('https://example.test/', ADDR, 'en/'));
  assert.ok(!leadsHere('https://other.test/en/', ADDR, 'en/'));
  assert.ok(!leadsHere('not a url', ADDR, ''));
  assert.deepEqual(await former(ADDR, []), []);
  const moved = await former(ADDR, ['https://old.test/'], async (u) => answer(301, u.replace('old', 'example')));
  assert.deepEqual(moved, []);
  const wrong = await former(ADDR, ['https://old.test/'], async () => answer(302, 'https://other.test/'));
  assert.equal(wrong.length, 3);
  const server = await former(ADDR, ['https://old.test/'], async () => answer(500));
  assert.match(server[0], /answers 500/);
});

test('an address keeps one closing slash', () => {
  assert.equal(slashed('https://example.test'), ADDR);
  assert.equal(slashed('https://example.test//'), ADDR);
});

test('a consistent address passes, with or without the Pages address', () => {
  assert.deepEqual(problems(ADDR, KIT), []);
  assert.deepEqual(problems(ADDR, KIT, 'https://example.test'), []);
  // Pages names http:// until its certificate exists; the host and path decide.
  assert.deepEqual(problems(ADDR, KIT, 'http://example.test/'), []);
});

test('each disagreement is refused by name', () => {
  assert.deepEqual(problems('not an address', KIT), [
    "registry/site.toml: base_url 'not an address' is not an address",
  ]);
  assert.match(problems('http://example.test/', { ...KIT, site: 'http://example.test/', llms: { intro: 'http://example.test/' } })[0], /is not https/);
  assert.match(problems(ADDR, { ...KIT, site: 'https://other.test/' })[0], /site-kit.json: site/);
  assert.match(problems(ADDR, { site: ADDR })[0], /llms.intro/);
  assert.equal(problems(ADDR, {}).length, 2);
  assert.match(problems(ADDR, KIT, 'https://other.test/')[0], /GitHub Pages serves/);
  assert.match(problems(ADDR, KIT, 'https://example.test/sub/')[0], /GitHub Pages serves/);
  assert.match(problems(ADDR, KIT, '')[0], /is not an address/);
});

test('the command prints the declared address, or the refusals and exit 1', async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-address-'));
  fs.mkdirSync(path.join(root, 'registry'));
  fs.mkdirSync(path.join(root, 'site'));
  fs.writeFileSync(path.join(root, 'registry/site.toml'), 'base_url = "https://example.test"\n');
  fs.writeFileSync(path.join(root, 'site/site-kit.json'), JSON.stringify(KIT));
  assert.deepEqual(await main([], root), { lines: [`base_url=${ADDR}`], code: 0 });
  assert.deepEqual((await main(['--pages', 'http://example.test/'], root)).code, 0);
  const refused = await main(['--pages', 'https://korczis.github.io/grand-finale/'], root);
  assert.equal(refused.code, 1);
  assert.match(refused.lines[0], /^pages-address: GitHub Pages serves/);
  assert.equal((await main(['--pages'], root)).code, 1);
  fs.writeFileSync(path.join(root, 'registry/site.toml'), 'base_url = "https://example.test"\nformer = ["https://old.test/site"]\n');
  const asked = [];
  const ok = await main(['--former'], root, async (url) => { asked.push(url); return answer(301, url.replace('https://old.test/site/', 'http://example.test/')); });
  assert.deepEqual(ok, { lines: [`base_url=${ADDR}`], code: 0 });
  assert.deepEqual(asked, PROBES.map((p) => `https://old.test/site/${p}`));
  const stale = await main(['--former'], root, async () => answer(200));
  assert.equal(stale.code, 1);
  assert.match(stale.lines[0], /answers 200 '', not a redirect/);
});

test('this repository declares one https address, the one site-kit.json carries', async () => {
  const { declared, kit } = read(path.resolve(import.meta.dirname, '..'));
  assert.deepEqual(problems(declared, kit), []);
  assert.equal((await main([])).code, 0);
  const { former: olds } = read(path.resolve(import.meta.dirname, '..'));
  assert.ok(olds.length > 0 && olds.every((o) => o !== declared));
});
