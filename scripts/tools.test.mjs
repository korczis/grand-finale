// The public tools over the built site (rule project.public-data-has-an-api): every tool does what
// its schemas say on every entry and every scenario, the command line gives the same digests, and
// no tool can reach further than its record. scripts/site-build.mjs runs this after the build.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { ContractError, DataError, TOOL_OPERATIONS, ToolError, codeOf, engineRequest, handlersOf, problems, toolbox } from '../site/static/js/gf-tools.js';
import { engineFrom } from '../site/static/js/gf-wasm.js';
import { open, session } from './mcp-server.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SITE = path.join(ROOT, 'site/public');
const ajv = new Ajv2020({ strict: true, strictRequired: false, allowUnionTypes: true });
const boxes = Object.fromEntries(['cs', 'en'].map((l) => [l, open(SITE, l)]));
const shape = (lang) => Object.fromEntries(boxes[lang].registry.tools.map((t) => [t.name, ajv.compile(t.outputSchema)]));
const shapes = { cs: shape('cs'), en: shape('en') };
// The engine as the tools get it, and one that answers everything but the check of the arguments
// with `answer`.
const engine = await engineFrom(fs.readFileSync(path.join(SITE, 'wasm/gf_wasm.wasm')));
const checking = (answer) => async () => (request) => (request.op === 'tool_input' ? engine(request) : answer(request));
// Calls a tool and holds its result to the schema it promises.
const call = async (name, args, lang = 'en') => {
  const out = await boxes[lang].box.call(name, args);
  assert.ok(shapes[lang][name](out), `${name}: ${JSON.stringify(shapes[lang][name].errors)}`);
  return out;
};
const refuses = (name, args, why) => assert.rejects(boxes.en.box.call(name, args), (e) => e instanceof ToolError && why.test(e.message));
const enumOf = (tool, param) => boxes.en.registry.tools.find((t) => t.name === tool).inputSchema.properties[param].enum;
const scenarios = enumOf('simulate_scenario', 'scenario');

// The command line, built once.
let built = null;
const commandLine = () => {
  if (process.env.GF_CLI) return process.env.GF_CLI;
  built ??= execFileSync('cargo', ['build', '--quiet', '--locked', '-p', 'gf-cli'], { cwd: ROOT, stdio: 'inherit' }) ?? true;
  return path.join(process.env.CARGO_TARGET_DIR || path.join(ROOT, 'target'), 'debug/grand-finale');
};

test('every example of every tool runs in both languages', async () => {
  for (const lang of ['cs', 'en']) for (const t of boxes[lang].registry.tools) await call(t.name, t.example, lang);
});

test('every entry is listed and read, in both languages', async () => {
  for (const lang of ['cs', 'en']) for (const kind of enumOf('list_entities', 'kind')) {
    const list = await call('list_entities', { kind }, lang);
    assert.ok(list.count > 0 && list.count === list.items.length, kind);
    for (const i of list.items) {
      const doc = await call('get_entity', { kind, id: i.id, lang });
      assert.deepEqual([doc.title, doc.url, doc.api, doc.lang], [i.title, i.url, i.api, lang]);
    }
  }
  await refuses('get_entity', { kind: 'rules', id: 'no-such-rule' }, /there is no 'no-such-rule' among rules/);
});

test('a search finds an entry by its own title, whatever the case and accents', async () => {
  const { items } = await call('list_entities', { kind: 'rules' }, 'cs');
  for (const i of items) {
    const found = await call('search_site', { query: i.title.normalize('NFD').replace(/\p{M}/gu, '').toUpperCase().slice(0, 120), limit: 50 }, 'cs');
    assert.ok(found.items.some((x) => x.api === i.api), i.title);
  }
  const all = await call('search_site', { query: 'plan' });
  assert.equal(all.items.length, Math.min(20, all.count));
  assert.ok(all.count > 20);
  const few = await call('search_site', { query: 'plan', kind: 'connectors', limit: 3 });
  assert.deepEqual([...new Set(few.items.map((i) => i.kind)), few.items.length], ['connectors', 3]);
  assert.equal((await call('search_site', { query: 'zzzz qqqq' })).count, 0);
});

test('the command line and the WASM engine give the same digest for every scenario', async () => {
  const cli = commandLine();
  assert.ok(scenarios.length > 0);
  assert.deepEqual([...scenarios], fs.readdirSync(path.join(ROOT, 'fixtures/scenarios')).filter((f) => f.endsWith('.scenario.json')).map((f) => f.replace('.scenario.json', '')).sort());
  for (const scenario of scenarios) {
    const said = JSON.parse(execFileSync(cli, ['simulate', `fixtures/scenarios/${scenario}.scenario.json`, '--json'], { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 26 }));
    const run = await call('simulate_scenario', { scenario });
    assert.equal(run.trace_digest, (said.trace ?? said).trace_digest, scenario);
    assert.equal(run.as_published, true);
    const told = await call('explain_run', { scenario });
    assert.equal(told.trace_digest, run.trace_digest);
    assert.ok(told.steps.some((s) => s.n === told.decided.n), scenario);
  }
  const cut = await call('simulate_scenario', { scenario: 'late-confirmation', until: '1d12h' });
  assert.equal(cut.as_published, null);
});

test('a plan is checked, signed, unsigned, broken or given as text, and never signed here', async () => {
  const plan = JSON.parse(fs.readFileSync(path.join(SITE, 'sim/plan.json'), 'utf8'));
  const good = await call('validate_plan', { plan });
  assert.deepEqual([good.ok, good.authorization, good.errors], [true, 'valid', []]);
  assert.deepEqual(await call('validate_plan', { plan: JSON.stringify(plan) }), good);
  const { authorization, ...bare } = plan;
  const unsigned = await call('validate_plan', { plan: bare });
  assert.deepEqual([unsigned.authorization, unsigned.digest], ['missing', good.digest]);
  assert.ok(authorization);
  assert.equal((await call('validate_plan', { plan: 'nonsense' })).ok, false);
});

// I0511: the connector contract, asked through a tool, is the command line's answer.
test('the connectors are listed, filtered and described as the command line does', async () => {
  const cli = commandLine();
  const said = (...args) => JSON.parse(execFileSync(cli, ['connectors', ...args], { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 26 }));
  const { count, ...all } = await call('list_connectors', {});
  // Each carries its page beside the contract's own words; the rest is the command line's answer.
  const bare = (list) => list.map(({ title, url, ...c }) => { assert.ok(title && url.startsWith('https://'), c.id); return c; });
  assert.deepEqual({ ...all, connectors: bare(all.connectors) }, said('list'));
  assert.equal(count, all.total);
  for (const state of ['built', 'pending', 'declined']) for (const direction of ['inbound', 'outbound']) {
    const some = await call('list_connectors', { state, direction });
    assert.deepEqual(some.connectors, all.connectors.filter((c) => c.state === state && c.direction === direction));
    assert.equal(some.count, some.connectors.length);
  }
  // Each one is described, a built one with an example its own check accepts.
  for (const c of all.connectors) {
    const { example, title, url, ...about } = await call('describe_connector', { connector: c.id });
    assert.deepEqual(about, said('describe', c.id), c.id);
    assert.deepEqual([title, url], [c.title, c.url]);
    assert.equal(example !== null, c.state === 'built', c.id);
    if (!example) continue;
    const plan = JSON.parse(fs.readFileSync(path.join(ROOT, example.plan), 'utf8'));
    assert.deepEqual(await call('check_connector_binding', { plan, binding: example.binding }), { ok: true, connector: c.id });
    for (const s of about.settings) if (s.secret && s.required) assert.match(example.binding.settings[s.name], /^secret:/, `${c.id} ${s.name}`);
  }
  assert.equal((await call('describe_connector', { connector: 'potvrzeni-e-mailem' })).id, 'email-check-in');
  await refuses('describe_connector', { connector: 'nothing' }, /there is no connector 'nothing'/);
  await refuses('describe_connector', { connector: 'A b' }, /connector must match/);
  await refuses('list_connectors', { state: 'live' }, /state must be one of/);
});

test('a binding is refused at the field that is wrong, and one that cannot be read is no failed call', async () => {
  const read = (f) => JSON.parse(fs.readFileSync(path.join(ROOT, f), 'utf8'));
  const plan = read('fixtures/plans/journalist.plan.json');
  const good = read('fixtures/bindings/journalist.email-check-in.binding.json');
  const verdict = (binding, p = plan) => call('check_connector_binding', { plan: p, binding });
  assert.equal((await verdict(JSON.stringify(good), JSON.stringify(plan))).ok, true);
  const at = async (binding, p) => (await verdict(binding, p)).problems.map((x) => [x.code, x.field]);
  assert.deepEqual(await at({ ...good, plan_digest: 'sha256:other' }), [['other_revision', 'plan_digest']]);
  assert.deepEqual(await at({ ...good, settings: { ...good.settings, account: 'jana@example.org' } }), [['secret_ref', 'account']]);
  assert.deepEqual(await at({ ...good, connector: 'nothing' }), [['no_connector', 'connector']]);
  assert.deepEqual(await at('nonsense'), [['schema', 'binding']]);
  assert.deepEqual(await at(good, 'nonsense'), [['plan_invalid', 'plan']]);
  assert.deepEqual(await at(good, { ...plan, title: '' }), [['plan_invalid', 'plan']]);
  await refuses('check_connector_binding', { plan }, /binding is required/);
});

// AlgoGlyph's MCP server answered this question once, and its answer is kept as it came. Our question
// must stay the one it answered, and our answer must be its answer.
test('the least time is the one another server found for the same question', async () => {
  const { asked, answered } = JSON.parse(fs.readFileSync(path.join(ROOT, 'fixtures/algoglyph/journalist.dijkstra.json'), 'utf8'));
  const plan = JSON.parse(fs.readFileSync(path.join(ROOT, 'fixtures/plans/journalist.plan.json'), 'utf8'));
  const { soonest } = await call('validate_plan', { plan });
  assert.equal(soonest.length, 1);
  const [{ at_least: time, route, second_opinion: question }] = soonest;
  assert.deepEqual(question, asked, 'the question changed: ask AlgoGlyph again and keep its answer');
  assert.deepEqual(route.map((s) => s.node), answered.path);
  const unit = { d: 86400, h: 3600, m: 60 };
  assert.equal([...time.matchAll(/(\d+)([dhm])/g)].reduce((sum, [, n, u]) => sum + n * unit[u], 0), answered.cost);
  const refused = await call('validate_plan', { plan: { ...plan, edges: [] } });
  assert.deepEqual([refused.ok, refused.soonest], [false, []], 'a refused plan promises nothing');
});

// The same for the routes (I0499): the server counted them once for a safe plan and once for one with
// a shortcut around the silence, and what it found allows an effect exactly when the validator does.
test('another server finds no route around silence and the friends, and finds the one made', async () => {
  const { shortcut, safe, unsafe } = JSON.parse(fs.readFileSync(path.join(ROOT, 'fixtures/algoglyph/journalist.dag-path-labels.json'), 'utf8'));
  const plan = JSON.parse(fs.readFileSync(path.join(ROOT, 'fixtures/plans/journalist.plan.json'), 'utf8'));
  for (const [p, { asked, answered }, ok] of [[plan, safe, true], [{ ...plan, edges: [...plan.edges, shortcut] }, unsafe, false]]) {
    const { errors, routes } = await call('validate_plan', { plan: p });
    assert.deepEqual(routes.second_opinion, asked, 'the question changed: ask AlgoGlyph again and keep its answer');
    assert.equal(routes.effects.length, 1);
    for (const { action, vertex, may_pass: may } of routes.effects) {
      const found = answered.paths[vertex].map(([flags]) => flags);
      assert.ok(found.length > 0, `${action} is reached`);
      assert.equal(found.every((flags) => may.includes(flags)), ok, action);
      assert.equal(errors.some((e) => e.code === 'unsafe_path' && e.path === `nodes.${action}`), !ok, action);
    }
  }
  const [{ from, to }] = plan.edges;
  assert.equal((await call('validate_plan', { plan: { ...plan, edges: [...plan.edges, { from: to, to: from, on: 'failed' }] } })).routes, null);
});

test('arguments outside the schema are refused with the reason', async () => {
  await refuses('nothing', {}, /there is no tool 'nothing'/);
  await refuses('list_entities', undefined, /kind is required/);
  await refuses('list_entities', [], /must be an object/);
  await refuses('list_entities', { kind: 'secrets' }, /kind must be one of/);
  await refuses('list_entities', { kind: 'rules', more: 1 }, /no parameter more/);
  await refuses('list_entities', { kind: 'rules', constructor: 1 }, /no parameter constructor/);
  await refuses('get_entity', { kind: 'rules', id: '../../sim/plan' }, /id must match/);
  await refuses('search_site', { query: 'a' }, /at least 2 characters/);
  await refuses('search_site', { query: 'a'.repeat(121) }, /at most 120 characters/);
  await refuses('search_site', { query: 'plan', limit: 0 }, /limit must be at least 1/);
  await refuses('search_site', { query: 'plan', limit: 51 }, /limit must be at most 50/);
  await refuses('search_site', { query: 'plan', limit: '3' }, /limit must be integer/);
  await refuses('validate_plan', { plan: 1 }, /plan must be object or string/);
  // A text cut inside a character is refused before the engine reads it, in a value or in a name.
  await refuses('search_site', { query: 'ab\ud800' }, /not whole Unicode characters/);
  await refuses('search_site', { query: 'plan', '\ud800': 1 }, /not whole Unicode characters/);
  await refuses('list_entities', null, /must be an object/);
  await refuses('list_entities', () => {}, /must be an object/);
  // A request nobody can read is the caller's; a schema nobody can judge is the registry's.
  let deep = {};
  for (let i = 0; i < 200; i++) deep = { a: deep };
  await refuses('validate_plan', { plan: deep }, /recursion limit/);
  const odd = { required: [], properties: { a: { format: 'uri' } } };
  assert.throws(() => problems(engine, odd, { a: 'x' }), (e) => e instanceof ContractError && /unknown schema keyword 'format'/.test(e.message));
  // An engine that stopped is no fault of the arguments.
  const stopped = () => { throw new WebAssembly.RuntimeError('unreachable'); };
  assert.throws(() => problems(stopped, odd, {}), WebAssembly.RuntimeError);
});

// The small validator must judge as a full one does.
test('the argument check agrees with a complete JSON Schema validator', () => {
  const values = [undefined, null, 0, 1, 50, 51, 1.5, '', 'a', 'ab', 'cs', 'rules', 'late-confirmation', '9d', '9 d', 'A', 'x'.repeat(130), {}, []];
  for (const t of boxes.en.registry.tools) {
    const full = ajv.compile(t.inputSchema);
    for (const name of [...Object.keys(t.inputSchema.properties), 'other']) for (const v of values) {
      const args = { ...t.example, [name]: v };
      if (v === undefined) delete args[name];
      assert.equal(problems(engine, t.inputSchema, args).length === 0, full(args), `${t.name} ${JSON.stringify(args)}`);
    }
  }
});

test('a tool reaches only what its record declares', async () => {
  const { registry } = boxes.en;
  const changed = (name, change) => ({ ...registry, tools: registry.tools.map((t) => (t.name === name ? { ...t, ...change } : t)) });
  const asked = [];
  const engine = checking((request) => { asked.push(request.op); return {}; });
  const read = async () => ({ items: [], plan: {}, scenario: {}, expect: {} });
  const mute = toolbox({ registry: changed('simulate_scenario', { engine: [] }), read, engine, surface: 'mcp' });
  await assert.rejects(mute.call('simulate_scenario', { scenario: 'late-confirmation' }), /may not ask the engine to simulate/);
  assert.deepEqual(asked, []);
  const loose = toolbox({ registry: changed('list_entities', { inputSchema: { required: [], properties: { kind: { type: 'string' } } } }), read, engine, surface: 'mcp' });
  for (const kind of ['../../../wasm', 'a/../../..', 'Key', 'https://example.org']) {
    await assert.rejects(loose.call('list_entities', { kind }), /may not read/, kind);
  }
  assert.throws(() => toolbox({ registry: { ...registry, tools: registry.tools.slice(1) }, read, engine, surface: 'mcp' }), /are not the written ones/);
  assert.throws(() => toolbox({ registry: { ...registry, tools: [...registry.tools, { name: 'release_now' }] }, read, engine, surface: 'mcp' }), /release_now/);
});

test('no tool asks the engine for anything but the pinned operations, and no code reaches out', async () => {
  // The engine's table (as the generator published it), the API gate and the executor offer tools
  // the same operations, and only these five (ADR 0025): a widening fails here until all agree.
  const { TOOL_OPERATIONS: gate } = await import('./api-gate.mjs');
  const { operations } = JSON.parse(fs.readFileSync(path.join(SITE, 'api/v1/capabilities.json'), 'utf8'));
  const offered = operations.filter((o) => o.public).map((o) => o.op).sort();
  assert.deepEqual(offered, ['binding_check', 'connector', 'connectors', 'plan_report', 'simulate']);
  assert.deepEqual([...gate].sort(), offered);
  assert.deepEqual([...TOOL_OPERATIONS].sort(), offered);
  for (const t of boxes.en.registry.tools) for (const op of t.engine) assert.ok(offered.includes(op), `${t.name} ${op}`);
  const handlers = fs.readdirSync(path.join(ROOT, 'site/static/js/capabilities'))
    .filter((f) => f.endsWith('.js')).map((f) => `capabilities/${f}`);
  assert.ok(handlers.includes('capabilities/catalog.js'), handlers.join());
  for (const file of ['gf-tools.js', ...handlers]) {
    const runtime = fs.readFileSync(path.join(ROOT, 'site/static/js', file), 'utf8');
    assert.doesNotMatch(runtime, /\b(?:fetch|XMLHttpRequest|WebSocket|localStorage|require)\b/, file);
    assert.doesNotMatch(runtime, /sign_test|test_public_key|safety_/, file);
    // A handler file imports nothing, in any form: the executor is its only door to the data and
    // the engine (the generator refuses the same lines, CAP022).
    if (file !== 'gf-tools.js') assert.doesNotMatch(runtime, /^\s*import\b|\bfrom\s*['"]|\bimport\s*\(|\brequire\s*\(/m, file);
  }
  const server = fs.readFileSync(path.join(ROOT, 'scripts/mcp-server.mjs'), 'utf8');
  const modules = [...server.matchAll(/from '([^']+)'/g)].map((m) => m[1]).sort();
  assert.deepEqual(modules, ['../site/static/js/gf-tools.js', '../site/static/js/gf-wasm.js', 'node:fs', 'node:path', 'node:readline', 'node:url']);
  assert.doesNotMatch(server, /\bfetch\s*\(|writeFile|appendFile|import\s*\(/);
});

test('a handler two modules export is refused, and a tool reaches no operation outside the pinned ones', async () => {
  assert.throws(() => handlersOf({ a: { x() {} }, b: { x() {} } }), /two modules export x \(the second is b\)/);
  assert.deepEqual(Object.keys(handlersOf({ a: { x() {} }, b: { y() {} } })), ['x', 'y']);
  // A served tools.json that binds an operation the engine does not offer tools is not believed:
  // the executor refuses the call before the engine is reached.
  const { registry } = boxes.en;
  let reached = false;
  const engine = checking(() => { reached = true; return {}; });
  const probe = {
    ...registry.tools.find((t) => t.name === 'list_entities'), name: 'probe', id: 'gf.extra.probe', module: 'extra',
    exposure: ['mcp'], engine: ['evaluate'], answer: null, inputSchema: { type: 'object', properties: {}, required: [] },
  };
  const { MODULES } = await import('../site/static/js/gen/capabilities.js');
  const extra = { probe: async (args, { ask }) => ask('evaluate', {}) };
  const box = toolbox({ registry: { ...registry, tools: [...registry.tools, probe] }, read: async () => ({}), engine, surface: 'mcp', modules: { ...MODULES, extra } });
  await assert.rejects(box.call('probe', {}), /probe may not ask the engine to evaluate/);
  // Nor as the answer itself, which no handler stands before.
  const answered = { ...probe, answer: 'evaluate' };
  const direct = toolbox({ registry: { ...registry, tools: [...registry.tools, answered] }, read: async () => ({}), engine, surface: 'mcp' });
  await assert.rejects(direct.call('probe', {}), /probe may not ask the engine to evaluate/);
  assert.equal(reached, false);
});

test('a run whose digest is not the published one is not explained', async () => {
  const { registry } = boxes.en;
  const read = (f) => {
    const doc = JSON.parse(fs.readFileSync(path.join(SITE, f), 'utf8'));
    return f.startsWith('sim/') ? { ...doc, expect: { trace_digest: 'sha256:other' } } : doc;
  };
  const box = toolbox({ registry, read, engine: () => engine, surface: 'mcp' });
  await assert.rejects(box.call('explain_run', { scenario: 'late-confirmation' }), /its explanation does not apply/);
  assert.equal((await box.call('simulate_scenario', { scenario: 'late-confirmation' })).as_published, false);
  await assert.rejects(box.call('simulate_scenario', { scenario: 'late-confirmation', until: '9999d9999d9999d9999d' }), Error);
});

test('each surface offers what the registry exposes on it, and a new capability needs no executor change', async () => {
  const { registry } = boxes.en;
  const read = async () => ({});
  const engine = checking(() => null);
  assert.throws(() => toolbox({ registry, read, engine, surface: 'radio' }), /no surface 'radio'/);
  assert.throws(() => toolbox({ registry, read, engine }), /no surface 'undefined'/);
  // A module the composition does not have, with one capability offered on the console only: its
  // declaration and its handler are all it takes, gf-tools.js stays as it is.
  const { MODULES } = await import('../site/static/js/gen/capabilities.js');
  let ran = false;
  const extra = { echo_words: async ({ words }) => { ran = true; return { words }; } };
  const echo = {
    ...registry.tools[0], name: 'echo_words', id: 'gf.extra.echo_words', version: 1, module: 'extra', exposure: ['console'], engine: [], answer: null,
    inputSchema: { type: 'object', properties: { words: { type: 'string' } }, required: ['words'], additionalProperties: false },
    outputSchema: { type: 'object', properties: { words: { type: 'string' } }, required: ['words'], additionalProperties: false },
  };
  const grown = { ...registry, tools: [...registry.tools, echo] };
  assert.throws(() => toolbox({ registry: grown, read, engine, surface: 'console' }), /are not the written ones/);
  const modules = { ...MODULES, extra };
  const console_ = toolbox({ registry: grown, read, engine, surface: 'console', modules });
  assert.ok(console_.tools.some((t) => t.name === 'echo_words'));
  // Its result is held to the output checks the build compiled; this one was never compiled, so its
  // call ends as a contract failure, after its handler ran.
  await assert.rejects(console_.call('echo_words', { words: 'hi' }), (e) => e instanceof ContractError && /not the one its checks were compiled from/.test(e.message));
  assert.equal(ran, true);
  const mcp = toolbox({ registry: grown, read, engine, surface: 'mcp', modules });
  assert.ok(!mcp.tools.some((t) => t.name === 'echo_words'));
  await assert.rejects(mcp.call('echo_words', { words: 'hi' }), (e) => e instanceof ToolError && codeOf(e) === 'not_offered' && /'echo_words' is not offered on mcp/.test(e.message));
  // Every capability is offered on the surfaces it names, and only there.
  assert.ok(registry.tools.every((x) => Array.isArray(x.exposure)));
  for (const t of registry.tools) {
    for (const surface of ['console', 'webmcp', 'mcp']) {
      const offered = toolbox({ registry, read, engine, surface }).tools.some((x) => x.name === t.name);
      assert.equal(offered, t.exposure.includes(surface), `${t.name} on ${surface}`);
    }
  }
});

test('the output contract is compiled from the composed modules alone, in their order', async () => {
  const { declared } = await import('./tool-outputs.mjs');
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-caps-'));
  const write = (file, text) => { fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true }); fs.writeFileSync(path.join(root, file), text); };
  write('registry/capabilities.toml', 'modules = ["b", "a"]\n');
  write('registry/capabilities/a.toml', '[[capability]]\nname = "from_a"\noutput = "{}"\n');
  write('registry/capabilities/b.toml', '[[capability]]\nname = "from_b"\noutput = "{}"\n');
  // A record left in the tools file is no capability: the generator refuses it (CAP021), and the
  // output contract never compiles it.
  write('registry/tools.toml', '[[tool]]\nname = "stray"\noutput = "{}"\n');
  assert.deepEqual(declared(root).map((t) => t.name), ['from_b', 'from_a']);
  write('registry/capabilities/a.toml', '[[capability]]\nname = "from_b"\noutput = "{}"\n');
  assert.throws(() => declared(root), /two capabilities are named from_b/);
  write('registry/capabilities.toml', 'modules = ["c"]\n');
  assert.throws(() => declared(root), /ENOENT/);
  fs.rmSync(root, { recursive: true });
  // The repository's own, in the composition's order.
  assert.deepEqual(declared().map((t) => t.name), boxes.en.registry.tools.map((t) => t.name));
  assert.deepEqual(declared().map((t) => t.name), ['list_entities', 'get_entity', 'search_site', 'describe_api', 'validate_plan', 'list_connectors', 'describe_connector', 'check_connector_binding', 'simulate_scenario', 'explain_run']);
});

test('the API describes itself with the very document the site publishes', async () => {
  const published = JSON.parse(fs.readFileSync(path.join(SITE, 'api/v1/openapi.json'), 'utf8'));
  for (const lang of ['cs', 'en']) assert.deepEqual(await call('describe_api', {}, lang), published);
});

test('a file or an engine that cannot be loaded is told apart from a refusal and from a defect', async () => {
  const { registry } = boxes.en;
  const gone = async () => { throw new Error('HTTP 503'); };
  const code = (box, name, args) => box.call(name, args).then(() => 'answered', codeOf);
  const offline = toolbox({ registry, read: gone, engine: () => engine, surface: 'mcp' });
  assert.equal(await code(offline, 'describe_api', {}), 'data_unavailable');
  await assert.rejects(offline.call('describe_api', {}), (e) => e instanceof DataError && e.message === 'HTTP 503' && e.cause.message === 'HTTP 503');
  assert.equal(await code(toolbox({ registry, read: gone, engine: gone, surface: 'mcp' }), 'validate_plan', { plan: '{}' }), 'data_unavailable');
  assert.equal(await code(boxes.en.box, 'get_entity', { kind: 'rules', id: 'no-such-rule' }), 'refused');
  assert.equal(codeOf(new Error('anything')), 'defect');
});

test('a cancelled call stops', async () => {
  await assert.rejects(boxes.en.box.call('list_entities', { kind: 'rules' }, { signal: AbortSignal.abort() }), { name: 'AbortError' });
});

// I0471: a result is checked against the tool's output schema before anybody gets it, on every
// surface, because every surface calls the same toolbox.
const lying = (lang, change) => {
  const read = (file) => {
    const doc = JSON.parse(fs.readFileSync(path.join(SITE, file), 'utf8'));
    return file.endsWith('/index.json') ? change(doc) : doc;
  };
  return toolbox({ registry: boxes[lang].registry, read, engine: checking(() => { throw new Error('not asked'); }), surface: 'mcp' });
};

test('a result outside its output schema is a contract failure, not a result', async () => {
  const box = lying('en', (doc) => ({ ...doc, count: 'many' }));
  await assert.rejects(box.call('list_entities', { kind: 'rules' }), (e) => e instanceof ContractError
    && !(e instanceof ToolError) && /list_entities returned a result outside its output schema: \/count must be integer/.test(e.message)
    && !e.message.includes('many'));
  // One missing field of one item, deep in the result.
  const deep = lying('en', (doc) => ({ ...doc, items: doc.items.map(({ title, ...rest }, i) => (i ? { title, ...rest } : rest)) }));
  await assert.rejects(deep.call('list_entities', { kind: 'rules' }), (e) => e instanceof ContractError && /\/items\/0 must have required property 'title'/.test(e.message));
  // The same data unchanged is a result.
  assert.ok((await lying('en', (doc) => doc).call('list_entities', { kind: 'rules' })).count > 0);
});

test('a registry whose output schema is not the compiled one is refused', async () => {
  const registry = structuredClone(boxes.cs.registry);
  registry.tools.find((t) => t.name === 'list_entities').outputSchema.properties.count = { type: 'string' };
  const box = toolbox({ registry, read: (f) => JSON.parse(fs.readFileSync(path.join(SITE, f), 'utf8')), engine: () => engine, surface: 'mcp' });
  await assert.rejects(box.call('list_entities', { kind: 'rules' }), (e) => e instanceof ContractError
    && /the output schema of list_entities is not the one its checks were compiled from/.test(e.message));
});

test('an MCP client gets a contract failure as an internal error, never as a result', async () => {
  const box = lying('en', (doc) => ({ ...doc, count: 'many' }));
  const receive = session({ registry: boxes.en.registry, box });
  await receive(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 't', version: '1' } } }));
  const reply = JSON.parse(await receive(JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'list_entities', arguments: { kind: 'rules' } } })));
  assert.equal(reply.error.code, -32603);
  assert.match(reply.error.message, /outside its output schema/);
  assert.equal(reply.result, undefined);
});

test('the compiled output checks are current and import nothing', async () => {
  const { moduleFor, declared, OUT } = await import('./tool-outputs.mjs');
  const text = moduleFor(declared());
  assert.equal(fs.readFileSync(path.join(ROOT, OUT), 'utf8'), text);
  assert.doesNotMatch(text, /\brequire\(|^import /m);
  // Every declared tool has its check, and nothing else does.
  const mod = await import(path.join(ROOT, OUT));
  assert.deepEqual(Object.keys(mod.SCHEMAS).sort(), declared().map((t) => t.name).sort());
  for (const t of declared()) assert.equal(typeof mod[t.name], 'function', t.name);
});

test('the engine gets the operation that was checked, whatever the request carries', () => {
  assert.deepEqual(engineRequest('plan_report', { op: 'sign_test', plan: 'p' }), { op: 'plan_report', plan: 'p' });
  assert.deepEqual(engineRequest('simulate', undefined), { op: 'simulate' });
});
