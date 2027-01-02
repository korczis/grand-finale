// The AlgoGlyph conformance step (I0485): its parsing, every verdict a row can carry, and the
// command line, on the built engine and tool registry. The oracles are small stand-ins written
// here, so each verdict is forced; with ALGOGLYPH_DIR set to a checkout at the pinned revision,
// the real oracles judge the real answers too, and refuse answers corrupted on purpose.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import {
  ADAPTERS, SCHEMA, algorithmNodes, allowed, capabilityOf, conformance, digraphOf, judged, main,
  pinnedRevision, refusals, routesOf, seconds, verdictOf,
} from './algoglyph-conformance.mjs';
import {
  DATES, DOUBTFUL, PLAN_PROBES, REPORTS, SESSION_PROBES, coveredTo, dated, frameAt, later, marginOf,
  shapeOf,
} from './algoglyph-probes.mjs';
import { engineFrom } from '../site/static/js/gf-wasm.js';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const WASM = process.env.GF_WASM ?? path.join(ROOT, 'site/static/wasm/gf_wasm.wasm');
const SITE = process.env.GF_SITE ?? path.join(ROOT, 'site/public');
const readJson = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const registry = readJson(path.join(SITE, 'api/v1/en/tools.json'));
const engine = await engineFrom(fs.readFileSync(WASM));
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'gf-conformance-'));
const git = (dir, ...args) => execFileSync('git', ['-C', dir, ...args], { encoding: 'utf8' })
  .trim();
const ARCHITECTURE = fs.readFileSync(path.join(ROOT, 'registry/architecture.toml'), 'utf8');
const journalist = readJson(path.join(ROOT, 'fixtures/plans/journalist.plan.json'));

/** An oracle whose one property answers `message` (null agrees); its precondition `refuses`. */
const oracle = (property, message = null, refuses = null) => `
export const VALIDATORS = { shape: { check: () => ${JSON.stringify(refuses)} } };
export const PROPERTIES = {
  ${JSON.stringify(property)}: { check: () => ${JSON.stringify(message)} },
};
`;
const dijkstra = (message, refuses) => oracle('certified-by-potentials', message, refuses);
const topological = (message) => `
export const PROPERTIES = {
  'forward-order-or-real-cycle': { check: () => ${JSON.stringify(message)} },
  'agrees-with-kahn': { check: () => null },
};`;
/** Stand-ins for the two oracles that answer a whole question rather than one property. */
const labels = (paths, refuses = null) => `
export const VALIDATORS = { shape: { check: () => ${JSON.stringify(refuses)} } };
export const exactPaths = (q) => (${paths})(q);`;
const dominators = (run, refuses = null) => `
export const VALIDATORS = { shape: { check: () => ${JSON.stringify(refuses)} } };
export const documentedRun = (q) => (${run})(q);`;
/** The journalist's plan with a second copy of `named`, so that a route goes around the first. */
function around(from, named) {
  const plan = structuredClone(journalist);
  const copy = `${named}-2`;
  plan.nodes.push({ ...plan.nodes.find((n) => n.id === named), id: copy });
  plan.edges.push(...plan.edges.filter((e) => e.from === named).map((e) => ({ ...e, from: copy })));
  plan.edges = plan.edges.map((e) => (e.from === from && e.to === named ? { ...e, to: copy } : e));
  return plan;
}
const DIJKSTRA_CAP = { id: 'algoglyph.graph.dijkstra', input_schema: { type: 'object' } };

/** An AlgoGlyph tree whose oracles answer as told: a git checkout with one commit. */
function algoglyphTree({ oracles = {}, capabilities = [] } = {}) {
  const dir = tmp();
  fs.mkdirSync(path.join(dir, 'src/contract'), { recursive: true });
  fs.mkdirSync(path.join(dir, 'public'));
  for (const [id, body] of Object.entries(oracles)) {
    fs.writeFileSync(path.join(dir, 'src/contract', `${id}.mjs`), body);
  }
  fs.writeFileSync(path.join(dir, 'public/capabilities.json'), JSON.stringify({ capabilities }));
  const who = ['-c', 'user.name=t', '-c', 'user.email=t@t'];
  git(dir, 'init', '-q');
  git(dir, ...who, 'add', '.');
  git(dir, ...who, 'commit', '-qm', 'tree');
  return dir;
}

/** A copy of this repository's inputs, its pin set to `revision`, with extra plans if given. */
function rootAt(revision, { architecture = ARCHITECTURE, plans = {} } = {}) {
  const dir = tmp();
  for (const d of ['fixtures/plans', 'fixtures/safety']) {
    fs.mkdirSync(path.join(dir, d), { recursive: true });
    for (const f of fs.readdirSync(path.join(ROOT, d)).filter((x) => x.endsWith('.json'))) {
      fs.copyFileSync(path.join(ROOT, d, f), path.join(dir, d, f));
    }
  }
  for (const [name, plan] of Object.entries(plans)) {
    fs.writeFileSync(path.join(dir, 'fixtures/plans', name), JSON.stringify(plan));
  }
  fs.mkdirSync(path.join(dir, 'registry'));
  fs.writeFileSync(path.join(dir, 'registry/architecture.toml'), architecture);
  fs.writeFileSync(path.join(dir, 'Cargo.toml'), 'algoglyph-kernels = { git = '
    + `"https://github.com/korczis/algoglyph", rev = "${revision}" }\n`);
  return dir;
}

/** A stand-in AlgoGlyph and a copy of this repository pinned to it, judged with `engine`. */
async function judge(trees, { plans, architecture, ask = engine } = {}) {
  const tree = algoglyphTree(trees);
  const root = rootAt(git(tree, 'rev-parse', 'HEAD'), { plans, architecture });
  return { ...(await conformance({ root, algoglyph: tree, engine: ask, registry })), root };
}

/** The engine with the validator's answer changed by `edit`, in the report itself and in the answer
 * of the tool `validate_plan`. */
const changed = (edit) => (request) => {
  const r = engine(request);
  if (request.op === 'validate' && r.ok) edit(r.inferred);
  if (request.op === 'tool_answer' && r.result?.ok) edit(r.result);
  return r;
};

const count = (rows, node, verdict) => rows
  .filter((r) => r.node === node && r.verdict === verdict).length;
const rowOf = (rows, node, file) => rows.find((r) => r.node === node && r.fixture.endsWith(file));

test('a span is read in seconds, and anything else is refused', () => {
  assert.deepEqual(['0m', '9d', '1h30m', '1d 2h', '45s'].map(seconds),
    [0, 777600, 5400, 93600, 45]);
  for (const bad of ['', '9', '9 d', '1h ', 'd1', '1w']) {
    assert.throws(() => seconds(bad), /is not a span/);
  }
});

test('the pin is the 40-digit revision after the repository, and nothing else is one', () => {
  const pin = (rev) => `x = { git = "https://github.com/korczis/algoglyph", rev = "${rev}" }`;
  assert.equal(pinnedRevision(pin('a'.repeat(40))), 'a'.repeat(40));
  assert.throws(() => pinnedRevision(pin('abc')), /pins no 40-digit revision/);
  assert.equal(pinnedRevision(fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8')).length, 40);
});

test('the nodes judged are every architecture node that names an algorithm, on any page', () => {
  const nodes = algorithmNodes(ARCHITECTURE);
  assert.ok(nodes.length >= 1);
  assert.ok(nodes.every((n) => n.id && n.algorithm));
  assert.deepEqual(algorithmNodes('[[page]]\nid = "a"\n[[page.node]]\nid = "x"\n'), []);
  assert.deepEqual(algorithmNodes('title = "none"\n'), []);
  for (const id of Object.keys(ADAPTERS)) {
    assert.ok(nodes.some((n) => n.id === id), `no node ${id}`);
  }
});

test('a plan is a digraph of its steps by their place, and a tool name its capability', () => {
  const plan = { nodes: [{ id: 'a' }, { id: 'b' }], edges: [{ from: 'b', to: 'a' }] };
  assert.deepEqual(digraphOf(plan), { vertices: 2, edges: [[1, 0]] });
  assert.equal(capabilityOf('algoglyph_graph_dijkstra'), 'algoglyph.graph.dijkstra');
});

test('a property judges; a refused precondition is the question\'s; a missing one is said', () => {
  const o = (message, refuses) => ({
    VALIDATORS: { shape: { check: () => refuses } },
    PROPERTIES: { p: { check: () => message } },
  });
  assert.deepEqual(judged(o(null, null), 'p', {}, {}), []);
  assert.deepEqual(judged(o('wrong', null), 'p', {}, {}), ['p: wrong']);
  assert.deepEqual(judged(o(null, 'too big'), 'p', {}, {}),
    ['the question breaks the precondition shape: too big']);
  assert.deepEqual(judged({}, 'p', {}, {}), ['the oracle has no property p']);
  assert.deepEqual(judged({ PROPERTIES: { p: { check: () => null } } }, 'p', {}, {}), []);
});

test('a route is read in the flags of S1, and each effect allows its own', () => {
  const { labelled, flow } = routesOf(journalist);
  const flag = (from, on) => labelled.edges[journalist.edges
    .findIndex((e) => e.from === from && e.on === on)][2];
  assert.deepEqual([['window', 'elapsed'], ['quorum', 'met'], ['policy', 'unknown'],
    ['window', 'confirmed'], ['schedule', 'due']].map(([a, b]) => flag(a, b)), [1, 2, 4, 0, 0]);
  assert.equal(labelled.source, flow.root);
  assert.equal(journalist.nodes[flow.root].id, 'schedule');
  assert.deepEqual(flow.edges, labelled.edges.map(([a, b]) => [a, b]));
  const fits = (effect) => [...Array(64).keys()].filter((f) => allowed(effect, f));
  assert.deepEqual(fits({ type: 'simulated_release' }), [3, 35, 48, 49, 50, 51]);
  assert.deepEqual(fits({ type: 'simulated_notify' }), [3, 35, 48, 49, 50, 51]);
  assert.deepEqual(fits({ type: 'simulated_publish' }), [3, 35]);
  assert.deepEqual(fits({ type: 'safety_notice', reason: 'duress' }),
    [16, 17, 18, 19, 48, 49, 50, 51]);
  assert.deepEqual(fits({ type: 'safety_notice', reason: 'sos' }),
    [8, 9, 10, 11, 40, 41, 42, 43]);
  assert.deepEqual(fits({ type: 'safety_notice', reason: 'contact_lost' }), [1, 3, 33, 35]);
  const agreed = routesOf({
    nodes: [{ id: 's', spec: { type: 'schedule' } }, { id: 'w', spec: { type: 'window' } }],
    edges: [{ from: 'w', to: 's', on: 'duress' }, { from: 's', to: 'w', on: 'duress' }],
  });
  assert.deepEqual(agreed.labelled.edges, [[1, 0, 16], [0, 1, 0]]);
  // A quorum met before the reply is not the one after it, and one both ways lead to is neither.
  const met = (...edges) => routesOf({
    nodes: ['schedule', 'window', 'quorum', 'quorum'].map((type, i) => ({ id: `${i}`, spec: { type } })),
    edges: edges.map(([from, to, on]) => ({ from, to, on })),
  }).labelled.edges.filter(([, , f]) => f & 2).map(([, , f]) => f);
  assert.deepEqual(met(['0', '2', 'due'], ['2', '1', 'met'], ['1', '3', 'duress'], ['3', '4', 'met']),
    [2, 34]);
  assert.deepEqual(met(['0', '1', 'due'], ['1', '3', 'duress'], ['1', '3', 'elapsed'], ['3', '4', 'met']),
    [2]);
  assert.deepEqual(refusals({}, {}), []);
});

test('S1 is refused on a wrong count, a wrong cut and a route that may not end there', async () => {
  const none = '(q) => Array.from({ length: q.vertices }, () => [])';
  const every = '(q) => Array.from({ length: q.vertices }, () => [[4, 1n]])';
  const file = 'journalist.plan.json';
  const said = async (body, refuses) => rowOf((await judge({
    oracles: { 'dag-path-labels': labels(body, refuses) },
  })).rows, 'outcomes', file);
  const cut = await said(none);
  assert.deepEqual([cut.verdict, cut.checks], ['disagrees', 3]);
  assert.match(cut.failures[0], /^action_paths is 1, the oracle counts 0$/);
  assert.match(cut.failures[1], /^unreachable is \[\], the oracle finds \[.*schedule.*\]$/);
  const unsafe = await said(every);
  assert.deepEqual(unsafe.failures,
    ['release: a route with the flags 4 may not end in this effect']);
  assert.deepEqual((await said(none, 'too big')).failures,
    ['the question breaks the precondition shape: too big']);
});

test('a step a route goes around is judged both ways', async () => {
  const chain = '(q) => ({ idom: Array(q.vertices).fill(-1), depth: Array(q.vertices).fill(0) })';
  const file = 'journalist.plan.json';
  const said = async (refuses) => rowOf((await judge({
    oracles: { 'dominator-tree': dominators(chain, refuses) },
  })).rows, 'all-pass', file);
  const row = await said();
  assert.deepEqual([row.verdict, row.checks], ['disagrees', 2]);
  assert.match(row.failures[0], /is true for the oracle and false for the report$/);
  assert.deepEqual((await said('too big')).failures,
    ['the question breaks the precondition shape: too big']);
  assert.equal(ADAPTERS['all-pass'].asks({ nodes: [{ id: 's', spec: { type: 'schedule' } }] }),
    'no step of the plan names another it waits for');
});

test('the question about S1 is refused when it, its effects or its answer is wrong', async () => {
  const safe = '(q) => Array.from({ length: q.vertices }, () => [[3, 1n]])';
  const every = '(q) => Array.from({ length: q.vertices }, () => [[4, 1n]])';
  const cap = { id: 'algoglyph.dag-path-labels', input_schema: { type: 'object' } };
  const said = async ({ body = safe, refuses = null, capabilities = [cap], edit } = {}) => {
    const { rows } = await judge(
      { oracles: { 'dag-path-labels': labels(body, refuses) }, capabilities },
      { ask: edit ? changed(edit) : engine },
    );
    return rowOf(rows, 'routes-opinion', 'journalist.plan.json');
  };
  const good = await said();
  assert.deepEqual([good.verdict, good.checks, good.failures], ['agrees', 3, []]);
  assert.deepEqual((await said({ body: every })).failures,
    ['release: a route with the flags 4 may not end in this effect']);
  assert.deepEqual((await said({ capabilities: [] })).failures,
    ['AlgoGlyph serves no capability algoglyph.dag-path-labels']);
  assert.deepEqual((await said({ refuses: 'too big' })).failures,
    ['the question breaks the precondition shape: too big']);
  // The report keeps the routes at its top, the tool's answer inside the question it hands over.
  const bent = (x) => { (x.routes.edges ?? x.routes.second_opinion.arguments.edges)[0][2] = 8; };
  assert.deepEqual((await said({ edit: bent })).failures,
    ["the question is not the plan's routes"]);
  const loose = (x) => x.routes.effects.forEach((e) => { e.may_pass = [3, 4]; });
  assert.match((await said({ edit: loose })).failures[0],
    /^the effects are \[\d+ release: 3,4\], S1 says \[\d+ release: 3\]$/);
  const { rows } = await judge({
    oracles: { 'dag-path-labels': labels(safe) }, capabilities: [cap],
  });
  assert.equal(rowOf(rows, 'routes-opinion', 'away-for-a-while.plan.json').verdict,
    'not_applicable');
});

test('a verdict: agrees, disagrees, not run with no check, or not applicable', () => {
  assert.equal(verdictOf({ checks: 2, failures: [] }, null).verdict, 'agrees');
  assert.equal(verdictOf({ checks: 2, failures: ['x'] }, null).verdict, 'disagrees');
  assert.deepEqual(verdictOf({ checks: 0, failures: ['x'] }, null),
    { verdict: 'not_run', checks: 0, failures: ['x'] });
  assert.deepEqual(verdictOf({ checks: 0, failures: [] }, 'no effect'),
    { verdict: 'not_applicable', checks: 0, failures: ['no effect'] });
});

test('an adapter that judged nothing is never taken for a fixture that asks nothing', () => {
  assert.deepEqual(verdictOf({ checks: 0, failures: [] }, null), { verdict: 'not_run', checks: 0,
    failures: ['the adapter judged nothing although the fixture asks'] });
  assert.deepEqual(verdictOf({ checks: 2, failures: [] }, 'no effect'), { verdict: 'not_run',
    checks: 0, failures: ['no effect, yet the adapter judged 2 question(s)'] });
  assert.deepEqual(ADAPTERS.order.asks({ nodes: [] }), 'the plan has no step to order');
  const none = { nodes: [{ id: 's', spec: { type: 'schedule' } }], edges: [] };
  assert.match(ADAPTERS.soonest.asks(none), /^the plan has no effect/);
  assert.match(ADAPTERS['second-opinion'].asks(none), /^the plan has no effect/);
  assert.equal(ADAPTERS.soonest.asks(journalist), null);
});

test('agreeing oracles: every row expected is written, each node with its own reason', async () => {
  const { schema, algoglyph, rows, root } = await judge({
    oracles: { dijkstra: dijkstra(null), 'topological-sort': topological(null) },
    capabilities: [DIJKSTRA_CAP],
  });
  assert.equal(schema, SCHEMA);
  assert.equal(algoglyph.repository, 'korczis/algoglyph');
  assert.match(algoglyph.revision, /^[0-9a-f]{40}$/);
  const plans = fs.readdirSync(path.join(root, 'fixtures/plans'))
    .filter((f) => f.endsWith('.plan.json'));
  for (const id of ['order', 'soonest', 'second-opinion']) {
    assert.equal(rows.filter((r) => r.node === id).length, plans.length, id);
  }
  assert.equal(count(rows, 'order', 'agrees'), plans.length);
  for (const id of ['soonest', 'second-opinion']) {
    assert.equal(count(rows, id, 'agrees') + count(rows, id, 'not_applicable'), plans.length, id);
    assert.ok(count(rows, id, 'not_applicable') >= 1, `a plan with no effect asks ${id}`);
    assert.deepEqual(rowOf(rows, id, 'away-for-a-while.plan.json').failures[0],
      ADAPTERS[id].asks(readJson(path.join(root, 'fixtures/plans/away-for-a-while.plan.json'))));
  }
  for (const n of algorithmNodes(ARCHITECTURE)
    .filter((x) => !['dijkstra', 'topological-sort'].includes(x.algorithm))) {
    const mine = rows.filter((r) => r.node === n.id);
    assert.ok(mine.length > 0, n.id);
    assert.ok(mine.every((r) => r.verdict === 'not_run'
      && /has no oracle for/.test(r.failures[0])), n.id);
  }
  for (const r of rows) {
    assert.ok(!path.isAbsolute(r.fixture) && fs.existsSync(path.join(root, r.fixture)), r.fixture);
  }
  const keys = rows.map((r) => `${r.node}::${r.fixture}`);
  assert.equal(new Set(keys).size, keys.length, 'a (node, fixture) pair is written once');
});

test('refusing oracles disagree, and a node whose oracle is missing is not run', async () => {
  const { rows } = await judge({
    oracles: { dijkstra: dijkstra('cost is not the bound') }, capabilities: [DIJKSTRA_CAP],
  });
  assert.match(rowOf(rows, 'soonest', 'journalist.plan.json').failures[0],
    /^\S+: certified-by-potentials: cost is not the bound$/);
  assert.equal(rowOf(rows, 'second-opinion', 'journalist.plan.json').verdict, 'disagrees');
  assert.ok(rows.filter((r) => r.node === 'order').every((r) => r.verdict === 'not_run'
    && /has no oracle for topological-sort$/.test(r.failures[0])));
});

test('a question to no tool, outside its schema or the preconditions, disagrees', async () => {
  const strict = { id: DIJKSTRA_CAP.id, input_schema: { type: 'object', required: ['nothing'] } };
  for (const [capabilities, why] of [
    [[], /AlgoGlyph serves no capability algoglyph\.graph\.dijkstra$/],
    [[strict], /dijkstra refuses the arguments: \/ must have required property 'nothing'$/],
  ]) {
    const { rows } = await judge({ oracles: { dijkstra: dijkstra(null) }, capabilities });
    const row = rowOf(rows, 'second-opinion', 'journalist.plan.json');
    assert.equal(row.verdict, 'disagrees');
    assert.match(row.failures[0], why);
  }
  const { rows } = await judge({
    oracles: { dijkstra: dijkstra(null, 'start must be a name') }, capabilities: [DIJKSTRA_CAP],
  });
  assert.match(rowOf(rows, 'soonest', 'journalist.plan.json').failures[0],
    /the question breaks the precondition shape: start must be a name$/);
});

test('a fixture the validator refuses, and an answer no adapter reads, are not run', async () => {
  const edges = [...journalist.edges, { from: 'nowhere', to: 'schedule', on: 'due' }];
  const { rows } = await judge(
    { oracles: { dijkstra: dijkstra(null) }, capabilities: [DIJKSTRA_CAP] },
    {
      plans: { 'zz-broken.plan.json': { ...journalist, edges } },
      ask: changed((x) => { x.soonest = x.soonest.map((s) => ({ ...s, at_least: 'soon' })); }),
    },
  );
  const refused = rowOf(rows, 'soonest', 'zz-broken.plan.json');
  assert.equal(refused.verdict, 'not_run');
  assert.match(refused.failures[0], /^the validator refuses the fixture: /);
  const unread = rowOf(rows, 'soonest', 'journalist.plan.json');
  assert.deepEqual([unread.verdict, unread.failures],
    ['not_run', ['the adapter could not read the answer: "soon" is not a span']]);
});

test('an effect left out of the least times is judged unreachable', async () => {
  const { rows } = await judge(
    {
      oracles: { dijkstra: dijkstra('it is reachable') },
      capabilities: [DIJKSTRA_CAP],
    },
    { ask: changed((x) => { x.soonest = []; }) },
  );
  const row = rowOf(rows, 'soonest', 'journalist.plan.json');
  assert.deepEqual([row.verdict, row.checks], ['disagrees', 1]);
  assert.match(row.failures[0],
    /^\S+ is not in soonest: certified-by-potentials: it is reachable$/);
});

test('every use of an algorithm has an adapter, and one without is not run, never absent', async () => {
  assert.deepEqual(algorithmNodes(ARCHITECTURE).map((n) => n.id).filter((id) => !ADAPTERS[id]), []);
  const node = (id, source) => `[[page.node]]\nid = "${id}"\nalgorithm = "one-euro-filter"\n`
    + `source = "${source}"\n`;
  const { rows } = await judge({ oracles: { 'one-euro-filter': oracle('smooth') } }, {
    architecture: `[[page]]\n${node('new-walk', 'crates/gf-model/src/safety/new.rs')}`
      + node('new-plan', 'crates/gf-model/src/new.rs'),
  });
  for (const [id, dir] of [['new-walk', 'fixtures/safety/'], ['new-plan', 'fixtures/plans/']]) {
    const mine = rows.filter((r) => r.node === id);
    assert.ok(mine.length > 0 && mine.every((r) => r.fixture.startsWith(dir)
      && r.verdict === 'not_run' && /^no adapter reads node \S+'s answer yet/.test(r.failures[0])));
  }
});

test('a probe reads instants, gaps and places as they are written', () => {
  assert.deepEqual(dated('2028-02-29T01:02:03Z'),
    { date: { year: 2028, month: 2, day: 29 }, second: 3723 });
  assert.throws(() => dated('2028-02-29'), /is not an instant/);
  assert.equal(later('2027-12-31T23:59:00Z', 60), '2028-01-01T00:00:00Z');
  const said = '1/2; ch.a has no report from 2027-01-01T00:00:00Z on';
  assert.equal(coveredTo(said, 'ch.a', 'end'), '2027-01-01T00:00:00Z');
  assert.equal(coveredTo(said, 'ch.b', 'end'), 'end');
  const frame = frameAt([1_000_000, 1_000_000], 6371008.8);
  assert.deepEqual(frame.from(frame.to([1_002_000, 999_000])), [1_002_000, 999_000]);
  const at = (lat, lon) => ({ lat_e7: lat, lon_e7: lon });
  const ring = [at(0, 0), at(0, 9), at(9, 0)];
  assert.deepEqual(shapeOf({ kind: 'polygon', rings: [ring], hysteresis_m: 1 }, [2, 2], 5), {
    shape: 'polygon', geometry: [[[0, 0], [0, 9], [9, 0]]], size_m: 0, point: [2, 2],
    hysteresis_m: 1, accuracy_m: 5,
  });
});

test('a probe with nothing to ask says so, and one that cannot ask is not run', async () => {
  const bare = { nodes: [], edges: [] };
  for (const [id, why] of [['routes', /no quorum/], ['calendar', /no window/],
    ['coverage', /no window/]]) {
    assert.match(PLAN_PROBES[id].asks(bare), why);
    assert.deepEqual(PLAN_PROBES[id].judge({ plan: bare }), { checks: 0, failures: [] });
    assert.equal(PLAN_PROBES[id].asks(journalist), null);
  }
  for (const probe of Object.values(SESSION_PROBES)) assert.equal(probe.asks(), null);
  const session = readJson(path.join(ROOT, 'fixtures/safety/walk-home.session.json'));
  assert.deepEqual(SESSION_PROBES.smooth.judge({ session, oracles: new Map(), engine }),
    { checks: 0, failures: ['AlgoGlyph has no oracle for geofence-margin'] });
  const refusing = { VALIDATORS: { shape: { check: () => 'too odd' } }, R: 6371008.8 };
  const smooth = SESSION_PROBES.smooth.judge({
    session, oracle: refusing, oracles: new Map([['geofence-margin', refusing]]), engine,
  });
  assert.deepEqual(smooth.failures, ['the question breaks the precondition shape: too odd']);
  const side = SESSION_PROBES.side.judge({ session, oracle: refusing, engine });
  assert.equal(side.failures.length, side.checks);
  assert.match(side.failures[0], /^home at \S+: the question breaks the precondition shape/);
  assert.throws(() => PLAN_PROBES.routes.judge({ plan: journalist, oracle: refusing, engine }),
    /precondition shape: too odd/);
});

test('through the engine, both contradictions read not run, never not applicable', async () => {
  const trees = { oracles: { dijkstra: dijkstra(null) }, capabilities: [DIJKSTRA_CAP] };
  const silent = await judge(trees, { ask: changed((x) => { x.soonest = []; }) });
  const asked = rowOf(silent.rows, 'second-opinion', 'journalist.plan.json');
  assert.deepEqual([asked.verdict, asked.failures],
    ['not_run', ['the adapter judged nothing although the fixture asks']]);
  const effectless = readJson(path.join(ROOT, 'fixtures/plans/away-for-a-while.plan.json'));
  const borrowed = engine({ op: 'validate', plan: journalist }).inferred.soonest;
  const invented = await judge(trees, {
    ask: changed((x) => { if (!x.soonest.length) x.soonest = borrowed; }),
  });
  const row = rowOf(invented.rows, 'soonest', 'away-for-a-while.plan.json');
  assert.equal(row.verdict, 'not_run');
  assert.match(row.failures[0],
    /^the plan has no effect, so it has no least time, yet the adapter judged \d+ question/);
  assert.equal(effectless.nodes.some((n) => n.spec.type === 'action'), false);
});

test('an architecture that names no algorithm is refused, never judged as empty', async () => {
  await assert.rejects(judge({}, { architecture: 'title = "none"\n' }), /names no algorithm/);
});

test('the command line checks its inputs, writes the rows and counts them', async () => {
  const ag = algoglyphTree({ oracles: { dijkstra: dijkstra(null) }, capabilities: [DIJKSTRA_CAP] });
  const head = git(ag, 'rev-parse', 'HEAD');
  const root = rootAt(head);
  const said = [];
  const io = { root, log: (s) => said.push(s), warn: (s) => said.push(s) };
  const args = ({ wasm = WASM, site = SITE } = {}) => [
    '--algoglyph', ag, '--wasm', wasm, '--site', site,
  ];
  await assert.rejects(main([], io), /--algoglyph <checkout of korczis\/algoglyph> is required/u);
  await assert.rejects(main(args({ wasm: path.join(root, 'none.wasm') }), io),
    /no engine at .*none\.wasm/);
  await assert.rejects(main(args({ site: root }), io), /no tool registry at/);
  await assert.rejects(main(args(), { ...io, root: rootAt('b'.repeat(40)) }),
    new RegExp(`checkout is at ${head}, the pin is b{40}$`));
  const out = path.join(root, 'conformance.json');
  const result = await main([...args(), '--out', out], io);
  assert.deepEqual(readJson(out), result);
  assert.match(said.at(-1),
    /^algoglyph-conformance: \d+ rows, \d+ agree, 0 disagree, \d+ not run, \d+ not applicable$/);
  said.length = 0;
  await main(args(), io);
  assert.deepEqual(JSON.parse(said[0]).rows, result.rows);
});

// The real oracles of the pinned revision: Grand Finale's answers agree, and answers corrupted on
// purpose are refused, so an agreement means something.
const REAL = process.env.ALGOGLYPH_DIR;
test('the pinned AlgoGlyph agrees with Grand Finale, and refuses a corrupted answer',
  { skip: !REAL && 'ALGOGLYPH_DIR is not set' }, async () => {
    const real = (ask) => conformance({ algoglyph: REAL, engine: ask, registry });
    const { rows } = await real(engine);
    const disagree = rows.filter((r) => r.verdict === 'disagrees');
    assert.deepEqual(disagree, []);
    assert.ok(count(rows, 'soonest', 'agrees') >= 1);
    const late = (await real(changed((x) => {
      x.soonest = x.soonest.map((s) => ({ ...s, at_least: `${seconds(s.at_least) + 60}s` }));
      x.order = [...x.order].reverse();
    }))).rows;
    assert.equal(count(late, 'soonest', 'agrees'), 0);
    assert.ok(count(late, 'soonest', 'disagrees') >= 1);
    if (fs.existsSync(path.join(REAL, 'src/contract/topological-sort.mjs'))) {
      assert.equal(count(late, 'order', 'agrees'), 0);
    }
    // S1 and the steps no route goes around: all agree, a wrong count and a dropped warning do not.
    const plans = fs.readdirSync(path.join(ROOT, 'fixtures/plans'))
      .filter((f) => f.endsWith('.plan.json')).length;
    for (const id of ['outcomes', 'all-pass']) {
      assert.equal(count(rows, id, 'agrees') + count(rows, id, 'not_applicable'), plans, id);
      assert.ok(count(rows, id, 'agrees') >= 1, id);
    }
    const miscounted = (await real(changed((x) => { x.action_paths += 1; }))).rows;
    assert.equal(count(miscounted, 'outcomes', 'agrees'), 0);
    for (const [from, named, step] of [
      ['schedule', 'challenge', 'window'], ['policy', 'friends', 'quorum'],
    ]) {
      const plan = around(from, named);
      const report = engine({ op: 'validate', plan });
      assert.ok(report.ok, JSON.stringify(report.errors));
      const tree = await import(pathToFileURL(path.join(REAL, 'src/contract/dominator-tree.mjs')).href);
      const ask = (r) => ADAPTERS['all-pass'].judge({ plan, report: r, oracle: tree });
      assert.deepEqual(ask(report).failures, []);
      const silent = ask({ ...report, warnings: [] }).failures;
      assert.equal(silent.length, 1);
      assert.match(silent[0], new RegExp(`^${step}: a route goes around '${named}' is true`));
    }
    const left = (await real(changed((x) => { x.soonest = []; }))).rows
      .filter((r) => r.node === 'soonest' && r.checks > 0);
    assert.ok(left.length >= 1 && left.every((r) => r.verdict === 'disagrees'
      && /is not in soonest: certified-by-potentials: claimed no_path/.test(r.failures[0])));
  });

/** The real oracles by algorithm, and the engine with the answers of `op` changed by `edit`. */
const contract = async (id) => import(pathToFileURL(path.join(REAL, `src/contract/${id}.mjs`)).href);
const lying = (op, edit) => (request) => {
  const r = structuredClone(engine(request));
  if (request.op === op) edit(r, request);
  return r;
};

test('no use of an algorithm is left unjudged, and every probe refuses a wrong answer',
  { skip: !REAL && 'ALGOGLYPH_DIR is not set' }, async () => {
    const { rows } = await conformance({ algoglyph: REAL, engine, registry });
    assert.deepEqual(rows.filter((r) => !['agrees', 'not_applicable'].includes(r.verdict)), []);
    const oracles = new Map();
    for (const { algorithm } of algorithmNodes(ARCHITECTURE)) {
      oracles.set(algorithm, await contract(algorithm));
    }
    const session = readJson(path.join(ROOT, 'fixtures/safety/walk-home.session.json'));
    const ride = readJson(path.join(ROOT, 'fixtures/safety/motorcycle-ride.session.json'));
    const algorithm = Object.fromEntries(algorithmNodes(ARCHITECTURE)
      .map((n) => [n.id, n.algorithm]));
    const ask = (id, eng, about = {}) => ADAPTERS[id].judge({
      plan: journalist, session, engine: eng, seconds, oracles, oracle: oracles.get(algorithm[id]),
      ...about,
    });
    const refuses = (id, op, edit, why, about) => {
      const { failures } = ask(id, lying(op, edit), about);
      assert.ok(failures.length > 0, `${id} accepted a wrong answer to ${op}`);
      assert.match(failures.join('\n'), why, id);
    };
    const day = 86400;
    const outcome = (r) => r.events.filter((e) => e.kind === 'outcome');
    // Calendar: a day too late, a minute too late, a wrong opening, a missing date accepted.
    refuses('calendar', 'evaluate', (r) => {
      r.requests[0].expires_at = later(r.requests[0].expires_at, day);
    }, /days-by-year-counting/);
    refuses('calendar', 'evaluate', (r) => {
      r.requests[0].expires_at = later(r.requests[0].expires_at, 60);
    }, /plus \d+ s ends at/);
    refuses('calendar', 'evaluate', (r) => { r.requests[0].opened_at = 'never'; }, /opens at never/);
    refuses('calendar', 'validate', (r) => { r.errors = []; },
      /2100-02-29 is missing: true for the oracle, false/);
    // Coverage: a minute more than was reported, a gap taken for a cover, a cover for a gap.
    refuses('coverage', 'evaluate', (r) => outcome(r).forEach((e) => {
      e.detail = e.detail.replace(/from (\S+) on/g, (_, t) => `from ${later(t, 60)} on`);
    }), /a gap never filled, \S+: reach-by-sorted-sweep/);
    refuses('coverage', 'evaluate', (r) => outcome(r)
      .forEach((e) => { e.rule = 'window.elapsed_healthy'; }), /covered is false/);
    refuses('coverage', 'evaluate', (r) => outcome(r)
      .forEach((e) => { e.rule = 'window.unknown_observation'; }), /covered is true/);
    assert.equal(ask('coverage', engine).checks, (3 + 1) * Object.keys(REPORTS).length);
    assert.equal(ask('calendar', engine).checks, 1 + DATES.length + DOUBTFUL.length);
    // Routes: a warning dropped, and one that is always there.
    refuses('routes', 'validate', (r) => { r.warnings = []; }, /then the effect: true for the oracle/);
    refuses('routes', 'validate', (r) => { r.warnings.push({ code: 'weaker_quorum' }); },
      /then a pause: false for the oracle[^]*only after agreement: false for the oracle/);
    // Geometry: two metres off, the wrong side, a wrong distance or none, a limit not kept.
    for (const about of [{ session }, { session: ride }]) {
      refuses('side', 'geo_evaluate', (r) => r.fences.forEach((f) => { f.margin_m += 2; }),
        /the margin is/, about);
      refuses('side', 'geo_evaluate', (r) => r.fences.forEach((f) => { f.latest = 'inside'; }),
        /the side is inside/, about);
      refuses('smooth', 'geo_evaluate', (r) => r.fences.forEach((f) => { f.margin_m += 2; }),
        /the smoothed place has/, about);
    }
    refuses('distance', 'geo_evaluate', (r) => r.events
      .forEach((e) => { if (e.speed_mps) e.speed_mps *= 1.001; }), /on the sphere/);
    refuses('distance', 'geo_evaluate', (r) => { r.events = []; }, /is undefined m/);
    for (const code of ['fence_pole', 'fence_antimeridian', 'fence_path_degenerate',
      'fence_ring_degenerate']) {
      refuses('domain', 'safety_validate', (r) => {
        r.problems = r.problems.filter((p) => p.code !== code);
      }, /limit-\d+: the oracle says/);
    }
    refuses('domain', 'safety_validate', (r) => { r.problems.push({ code: 'fence_pole' }); },
      /the oracle says in domain/);
    // Outlines: a crossing let through, and a sound outline refused.
    refuses('outline', 'safety_validate', (r) => {
      r.problems = r.problems.filter((p) => p.code !== 'fence_ring_crosses');
    }, /a star in one stroke: the oracle finds edges \[\[0,2\][^]*the session accepts/);
    refuses('outline', 'safety_validate', (r) => {
      r.problems.push({ code: 'fence_ring_crosses' });
    }, /square: the oracle finds edges \[\] meeting, the session refuses/);
    // A filter that lets everything through, and a walk on which it would not matter.
    const raw = { ...oracles.get('one-euro-filter'), reference: (input, c) => input.channels[c]
      .map((y) => ({ y })) };
    const unfiltered = ask('smooth', engine, { oracle: raw }).failures;
    assert.ok(unfiltered.some((f) => /the smoothed place has/.test(f)));
    assert.match(unfiltered.at(-1), /the probe proves nothing$/);
    // On a long corridor the slack is rounding, not the hundreds of metres of the sphere.
    const earth = oracles.get('geofence-margin');
    const [route] = ride.geofences;
    const [, slack] = marginOf(earth, shapeOf(route, [1_000_000, 1_000_000]));
    assert.ok(slack < 0.51, `${slack}`);
  });
