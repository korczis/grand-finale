// AlgoGlyph's server as the site ships it (I0501): built from the pinned sources, it gives the very
// answers AlgoGlyph's published server gave, agrees with the engine on every plan we ship, and the
// comparison names a difference. scripts/site-build.mjs runs this after the build.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { ROUTE_REFUSALS, compare, seconds, serverFrom } from '../site/static/js/gf-second-opinion.js';
import { sourceOf } from './algoglyph-lab.mjs';
import { open } from './mcp-server.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SITE = path.join(ROOT, 'site/public');
const read = (f) => JSON.parse(fs.readFileSync(path.join(ROOT, f), 'utf8'));
const ask = await serverFrom(fs.readFileSync(path.join(SITE, 'wasm/algoglyph_lab.wasm')));
const { registry, box } = open(SITE, 'en');
const plan = read('fixtures/plans/journalist.plan.json');
const recorded = read('fixtures/algoglyph/journalist.dag-path-labels.json');

test('it answers as the published server did', () => {
  const time = read('fixtures/algoglyph/journalist.dijkstra.json');
  for (const { asked, answered } of [recorded.safe, recorded.unsafe, time]) {
    assert.deepEqual(ask(asked.tool, asked.arguments), answered);
  }
});

test('it agrees with the engine on every plan, and on one made unsafe', async () => {
  assert.ok(registry.tools.some((t) => t.name === 'validate_plan'));
  const plans = fs.readdirSync(path.join(ROOT, 'fixtures/plans')).filter((f) => f.endsWith('.plan.json'));
  let rows = 0;
  for (const f of plans) {
    for (const r of compare(await box.call('validate_plan', { plan: read(`fixtures/plans/${f}`) }), ask)) {
      assert.ok(r.agrees, `${f}: ${JSON.stringify(r)}`);
      rows += 1;
    }
  }
  assert.ok(rows > plans.length, `${rows} rows of ${plans.length} plans`);
  const unsafe = await box.call('validate_plan', { plan: { ...plan, edges: [...plan.edges, recorded.shortcut] } });
  const [routes] = compare(unsafe, ask);
  assert.deepEqual([routes.claim, routes.ours, routes.theirs, routes.agrees], ['routes', false, false, true]);
  assert.deepEqual(compare(await box.call('validate_plan', { plan: { ...plan, edges: [] } }), ask).filter((r) => r.claim === 'soonest'), []);
});

test('a difference is named, on either claim', async () => {
  const report = await box.call('validate_plan', { plan });
  const hidden = await box.call('validate_plan', { plan: { ...plan, edges: [...plan.edges, recorded.shortcut] } });
  const [routes] = compare({ ...hidden, errors: [] }, ask);
  assert.deepEqual([routes.ours, routes.theirs, routes.agrees], [true, false, false]);
  const wrong = compare({ ...report, routes: null, soonest: report.soonest.map((s) => ({ ...s, at_least: '1h' })) }, ask);
  assert.deepEqual(wrong.map((r) => [r.claim, r.ours, r.agrees]), [['soonest', 3600, false]]);
});

test('a refusal of the server is an error with its reason', async () => {
  assert.throws(() => ask('algoglyph_nothing', {}), /algoglyph_nothing: /);
  assert.throws(() => ask('algoglyph_dag-path-labels', {}), /algoglyph_dag-path-labels: /);
  assert.throws(() => ask('algoglyph_dag-path-labels', { edges: 'x'.repeat(1 << 24) }), /at most \d+ are read/);
  await assert.rejects(serverFrom(fs.readFileSync(path.join(SITE, 'wasm/gf_wasm.wasm'))), /ag_lab_contract/);
  // The smallest module that speaks another contract: one function, `ag_lab_contract`, giving 2.
  const name = [...Buffer.from('ag_lab_contract')];
  const other = Uint8Array.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 1, 5, 1, 0x60, 0, 1, 0x7f, 3, 2, 1, 0,
    7, name.length + 4, 1, name.length, ...name, 0, 0, 10, 6, 1, 4, 0, 0x41, 2, 0x0b]);
  await assert.rejects(serverFrom(other), /speaks contract 2, not 1/);
  assert.throws(() => seconds('soon'), /"soon" is not a span/);
});

test('the reasons to refuse a route are the validator\'s own', () => {
  const rust = fs.readFileSync(path.join(ROOT, 'crates/gf-model/src/validate.rs'), 'utf8');
  const body = rust.split('pub fn path_refusal(')[1].split('\n}\n')[0];
  const codes = [...body.matchAll(/\(\s*"([a-z_]+)",/g)].map((m) => m[1]);
  assert.deepEqual([...new Set(codes)].sort(), [...ROUTE_REFUSALS].sort());
});

test('it is built only from the pinned repository', () => {
  const at = (source) => ({ packages: [{ name: 'algoglyph-kernels', source, manifest_path: '/c/crates/algoglyph-kernels/Cargo.toml' }] });
  assert.equal(sourceOf(at('git+https://github.com/korczis/algoglyph?rev=1#1')), '/c');
  assert.throws(() => sourceOf(at('registry+https://github.com/rust-lang/crates.io-index')), /pinned AlgoGlyph repository/);
  assert.throws(() => sourceOf({ packages: [] }), /pinned AlgoGlyph repository/);
});
