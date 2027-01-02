// One tool, one answer, whatever asks (ADR 0028). Every case below is generated from the tools' own
// schemas and put to four surfaces: the form of the API page (site/static/js/gf-console.js itself,
// in a page made of stubs), WebMCP (gf-webmcp.js with an injected tool manager, no browser's own),
// the MCP server over its protocol, and the command line as a program. The answers are compared in
// canonical form, the refusals by their code and their words.
//
// Four surfaces can agree on a wrong answer, so three things are held apart from the comparison:
// which arguments are valid is Ajv's verdict, what some answers must be is written or computed here
// without the engine, and a planted fault, in one surface and in all of them, has to be caught.
//
// scripts/site-build.mjs runs this after the build. GF_SITE names another built site, GF_CLI a built
// command line.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import Ajv2020 from 'ajv/dist/2020.js';
import { canonical, codeOf, toolbox } from '../site/static/js/gf-tools.js';
import { engineFrom } from '../site/static/js/gf-wasm.js';
import { ERROR, MODERN, open, session } from './mcp-server.mjs';

const ROOT = path.resolve(import.meta.dirname, '..');
const SITE = path.resolve(process.env.GF_SITE || path.join(ROOT, 'site/public'));
const read = (file) => JSON.parse(fs.readFileSync(path.join(ROOT, file), 'utf8'));
const published = (file) => JSON.parse(fs.readFileSync(path.join(SITE, file), 'utf8'));
const opened = open(SITE, 'en');
const { registry } = opened;
const { operations } = JSON.parse(fs.readFileSync(path.join(SITE, 'api/v1/capabilities.json'), 'utf8'));
const exits = Object.fromEntries(registry.errors.map((e) => [e.id, e.exit]));
const plan = read('fixtures/plans/journalist.plan.json');
const walk = read('fixtures/safety/walk-home.session.json');
const arrives = read('fixtures/safety/walk-home/arrives-and-confirms.scenario.json');
const arrived = read('fixtures/safety/walk-home/arrives-and-confirms.trace.json');
const binding = read('fixtures/bindings/journalist.email-check-in.binding.json');

// An outcome every surface can state: the answer in canonical form, or the code and the words.
const answered = (value) => ({ answer: canonical(value) });
const refused = (code, message) => ({ code, message });

// The page: what gf-console.js and gf-webmcp.js use of a browser, and files instead of a network.
const held = new Map();
const forms = {};
let fetched = 0;
let started = null;
Object.assign(globalThis, {
  document: { body: { dataset: { lang: 'en', base: 'https://site.test/' } }, baseURI: 'https://site.test/', addEventListener: (_, run) => { started = run; } },
  window: {
    Alpine: { data: (name, make) => { forms[name] = make; } },
    location: { href: 'https://site.test/en/api/', search: '' },
    history: { replaceState: () => {} },
    toolManager: { registerTool: async (t) => { held.set(t.name, t); }, waitForToolsUntil: () => {} },
  },
  fetch: async (url) => {
    fetched += 1;
    const file = path.join(SITE, new URL(url).pathname);
    if (!fs.existsSync(file)) return { ok: false, status: 404 };
    const bytes = fs.readFileSync(file);
    return { ok: true, json: async () => JSON.parse(bytes), arrayBuffer: async () => bytes };
  },
});
await import('../site/static/js/gf-console.js');
started();
await (await import('../site/static/js/gf-webmcp.js')).offer();

// The command line, built once.
const commandLine = (() => {
  if (process.env.GF_CLI) return process.env.GF_CLI;
  execFileSync('cargo', ['build', '--quiet', '--locked', '-p', 'gf-cli'], { cwd: ROOT, stdio: 'inherit' });
  return path.join(process.env.CARGO_TARGET_DIR || path.join(ROOT, 'target'), 'debug/grand-finale');
})();

const meta = { 'io.modelcontextprotocol/protocolVersion': MODERN[0], 'io.modelcontextprotocol/clientCapabilities': {} };
const overMcp = (box) => {
  const receive = session({ registry, box });
  return async (name, args, text = JSON.stringify(args)) => {
    const request = JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, _meta: meta } });
    const { result, error } = JSON.parse(await receive(text === undefined ? request : request.replace('"params":{', () => `"params":{"arguments":${text},`)));
    if (error) return refused(error.data.code, error.message);
    if (result.isError) return refused(result._meta[ERROR].code, result.content[0].text);
    assert.equal(canonical(JSON.parse(result.content[0].text)), canonical(result.structuredContent));
    return answered(result.structuredContent);
  };
};

const SURFACES = {
  // A form holds text: a document as its JSON, a number as its digits, an empty field as nothing.
  console: async (name, args) => {
    const properties = registry.tools.find((t) => t.name === name)?.inputSchema.properties ?? {};
    const types = Object.fromEntries(Object.entries(properties).map(([k, s]) => [k, [s.type].flat().includes('object') ? 'plan' : s.type]));
    const form = forms.gfTool(name, types, {});
    form.init();
    // The answers are compared, not their view: that needs a page (tests/e2e/tool-results.spec.mjs).
    form.tell = () => {};
    for (const [k, v] of Object.entries(args)) form.values[k] = typeof v === 'object' ? JSON.stringify(v) : String(v);
    await form.run();
    return form.code ? refused(form.code, form.error) : answered(form.result);
  },
  webmcp: async (name, args) => {
    // An agent can call only what was registered.
    if (!held.has(name)) return refused('unknown_tool', name);
    return held.get(name).execute(args, { signal: new AbortController().signal }).then(answered, (e) => refused(codeOf(e), e.message));
  },
  mcp: overMcp(opened.box),
  cli: async (name, args, text = JSON.stringify(args)) => {
    const r = spawnSync(commandLine, ['tool', 'call', name, '--site', SITE, '--input', '-'], { input: text, encoding: 'utf8', maxBuffer: 1 << 26 });
    if (r.status === 0) return answered(JSON.parse(r.stdout));
    const { code, message } = JSON.parse(r.stderr).error;
    assert.equal(r.status, exits[code], `${name}: the exit code of ${code}`);
    return refused(code, message);
  },
};
const NAMES = Object.keys(SURFACES);

// Whether a form can hold these arguments: an object of texts, whole numbers and documents.
const plainObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const formable = (tool, args) => plainObject(args) && Object.entries(args).every(([k, v]) => {
  const type = [tool.inputSchema.properties[k]?.type ?? 'string'].flat();
  if (type.includes('integer')) return Number.isInteger(v);
  return (typeof v === 'string' && v !== '') || (type.includes('object') && plainObject(v)) || (type.includes('array') && Array.isArray(v));
});
const asks = (tool, args) => NAMES.filter((s) => tool.exposure.includes(s) && (s !== 'console' || formable(tool, args)));

// Every case of one tool, from its schema: the kind of the case and its arguments.
const SAMPLE = { plan, binding };
const WRONG = [null, true, 1.5, 7, 'text', [], {}];
function cases(tool) {
  const { properties, required } = tool.inputSchema;
  const good = Object.fromEntries(Object.entries(tool.example).map(([k, v]) => [k, SAMPLE[k] ?? v]));
  const out = [['valid', tool.example], ['valid', good]];
  const add = (kind, change) => out.push([kind, { ...good, ...change }]);
  for (const [name, s] of Object.entries(properties)) {
    if (['object', 'array'].some((t) => [s.type].flat().includes(t))) add('valid', { [name]: JSON.stringify(good[name]) });
    for (const v of s.enum ?? []) add('boundary', { [name]: v });
    for (const [limit, step] of [['minimum', -1], ['maximum', 1]]) {
      if (limit in s) for (const v of [s[limit], s[limit] + step]) add('boundary', { [name]: v });
    }
    for (const [limit, step] of [['minLength', -1], ['maxLength', 1]]) {
      if (limit in s) for (const n of [s[limit], s[limit] + step]) add('boundary', { [name]: 'ř'.repeat(n) });
    }
    if (s.pattern) for (const v of ['', ' ', '\n', '../a', 'a'.repeat(300)]) add('boundary', { [name]: v });
    for (const v of WRONG) add('malformed', { [name]: v });
    if (required.includes(name)) out.push(['malformed', Object.fromEntries(Object.entries(good).filter(([k]) => k !== name))]);
  }
  add('malformed', { nobody_declared_this: 'x' });
  for (const v of WRONG) out.push(['malformed', v]);
  return out;
}

/** One case on every surface that offers the tool: the outcome they share, or an error naming the
 *  one that differs. */
async function agree(surfaces, tool, args) {
  const [first, ...rest] = asks(tool, args);
  const said = await surfaces[first](tool.name, args);
  for (const s of rest) {
    assert.deepEqual(await surfaces[s](tool.name, args), said, `${tool.name}: ${s} differs from ${first} on ${JSON.stringify(args)?.slice(0, 300)}`);
  }
  return said;
}

const ajv = new Ajv2020({ strict: true, strictRequired: false, allowUnionTypes: true });

test('every surface gives the same answer, or the same refusal, in every case the schemas make', async (t) => {
  const seen = { valid: 0, boundary: 0, malformed: 0 };
  const asked = Object.fromEntries(NAMES.map((s) => [s, 0]));
  for (const tool of registry.tools) {
    const valid = ajv.compile(tool.inputSchema);
    for (const [kind, args] of cases(tool)) {
      const on = asks(tool, args);
      assert.ok(on.length >= 2, `${tool.name}: a comparison needs two surfaces`);
      const outcome = await agree(SURFACES, tool, args);
      // Which arguments are sound is not the engine's word alone.
      const at = `${tool.name} ${JSON.stringify(args)?.slice(0, 200)}: ${JSON.stringify(outcome).slice(0, 200)}`;
      assert.equal(outcome.code === 'input_invalid', !valid(args), at);
      if (kind === 'valid') assert.ok(outcome.answer, at);
      assert.notEqual(outcome.code, 'defect', at);
      seen[kind] += 1;
      for (const s of on) asked[s] += 1;
    }
  }
  t.diagnostic(`cases: ${JSON.stringify(seen)}, by surface: ${JSON.stringify(asked)}`);
  // None of the kinds or surfaces is compared by name only.
  for (const [what, n] of [...Object.entries(seen), ...Object.entries(asked)]) assert.ok(n >= 20, `${what}: ${n} cases`);
  assert.ok(fetched > 0, 'the page read its files itself');
});

// JSON.stringify never writes 2.0, so the text itself is sent: the same bytes, the same answer.
test('a whole number written as 2.0 is that number on every surface that reads text', async () => {
  const text = JSON.stringify(plan).replace(/"threshold":(\d+)/g, '"threshold":$1.0');
  assert.match(text, /"threshold":2\.0/);
  const said = await SURFACES.cli('validate_plan', null, `{"plan":${text}}`);
  assert.equal(JSON.parse(said.answer).ok, true);
  assert.deepEqual(said, await SURFACES.mcp('validate_plan', null, `{"plan":${text}}`));
  assert.deepEqual(said, await SURFACES.webmcp('validate_plan', { plan }));
  // Past 2^53 too: an editor position far away is the same number everywhere.
  const far = JSON.stringify(plan).replace(/"x":\d+/, '"x":1e16');
  assert.match(far, /"x":1e16/);
  const there = await SURFACES.cli('validate_plan', null, `{"plan":${far}}`);
  assert.equal(JSON.parse(there.answer).ok, true);
  assert.deepEqual(there, await SURFACES.mcp('validate_plan', null, `{"plan":${far}}`));
});

test('a tool a surface does not offer, and a name nobody has, are refused by code there', async () => {
  // No tool lacks the command line; crates/gf-cli tests the code for one a registry takes away.
  assert.ok(registry.tools.every((x) => x.exposure.includes('cli')));
  // Nor does one lack the three others, so a registry that takes one away shows the code there.
  for (const surface of ['console', 'webmcp', 'mcp']) {
    const tools = registry.tools.map((x) => (x.name === 'validate_plan' ? { ...x, exposure: ['cli'] } : x));
    const box = toolbox({ registry: { ...registry, tools }, read: () => null, engine: () => null, surface });
    assert.equal(await box.call('validate_plan', { plan }).catch(codeOf), 'not_offered');
  }
  for (const s of NAMES) assert.equal((await SURFACES[s]('nothing_like_it', {})).code, 'unknown_tool', s);
});

// ADR 0025: the operations are kept from tools by the engine's table, whatever a surface was
// served. Here is what that is worth from outside.
test('no surface reaches an operation the engine keeps from tools', async () => {
  const kept = operations.filter((o) => !o.public).map((o) => o.op);
  assert.ok(kept.includes('sign_test') && kept.includes('trial_open') && kept.length > 5, kept.join());
  for (const op of kept) for (const s of NAMES) {
    assert.equal((await SURFACES[s](op, { plan })).code, 'unknown_tool', `${op} on ${s}`);
    const beside = await SURFACES[s]('validate_plan', { plan, op });
    assert.deepEqual(beside, refused('input_invalid', 'there is no parameter op'), `${op} beside a plan on ${s}`);
  }
  for (const tool of registry.tools) for (const op of [...tool.engine, tool.answer]) assert.ok(!kept.includes(op), `${tool.name}: ${op}`);
});

// What an answer must be, without asking the engine: written here, or computed here.
const turned = (v) => (Array.isArray(v) ? v.map(turned)
  : plainObject(v) ? Object.fromEntries(Object.entries(v).reverse().map(([k, x]) => [k, turned(x)])) : v);
const without = (o, key) => Object.fromEntries(Object.entries(o).filter(([k]) => k !== key));
const digestOf = (p) => {
  const signed = { ...without(p, 'authorization'), nodes: p.nodes.map((n) => without(n, 'ui')) };
  return `sha256:${createHash('sha256').update(canonical(signed)).digest('hex')}`;
};
const unsigned = without(plan, 'authorization');
const moved = { ...plan, nodes: plan.nodes.map((n, i) => ({ ...n, ui: { x: 7 * i, y: 900 - i } })) };
const retitled = { ...plan, title: `${plan.title}!` };
const EXPECTED = [
  ['the signed plan', 'validate_plan', { plan }, { ok: true, authorization: 'valid', digest: digestOf(plan), errors: [] }],
  ['without its signature', 'validate_plan', { plan: unsigned }, { authorization: 'missing', digest: digestOf(plan) }],
  ['with another title', 'validate_plan', { plan: retitled }, { authorization: 'invalid', digest: digestOf(retitled) }],
  ['with its boxes moved', 'validate_plan', { plan: moved }, { ok: true, authorization: 'valid', digest: digestOf(plan) }],
  ['with its members in another order', 'validate_plan', { plan: turned(plan) }, { ok: true, authorization: 'valid', digest: digestOf(plan) }],
  ['without its connections', 'validate_plan', { plan: { ...plan, edges: [] } }, { ok: false, soonest: [] }],
  ['no plan at all', 'validate_plan', { plan: 'nonsense' }, { ok: false, digest: null }],
  ['a binding made for the plan', 'check_connector_binding', { plan, binding }, { ok: true, connector: 'email-check-in' }],
  ['a binding of another plan', 'check_connector_binding', { plan: retitled, binding }, { ok: false }],
  ['the rules in English', 'list_entities', { kind: 'rules' }, { kind: 'rules', lang: 'en', count: published('api/v1/en/rules/index.json').items.length }],
  ['one rule in Czech', 'get_entity', { kind: 'rules', id: 'hold-and-stand-down', lang: 'cs' }, { id: 'hold-and-stand-down', kind: 'rules', lang: 'cs' }],
  ['a search nothing fits', 'search_site', { query: 'zzzz qqqq' }, { query: 'zzzz qqqq', lang: 'en', count: 0, items: [] }],
  ['the API itself', 'describe_api', {}, { openapi: published('api/v1/openapi.json').openapi }],
  ['the connectors nobody will build', 'list_connectors', { state: 'declined' }, { schema: 'grand-finale.connector-contract/v1' }],
  ['a connector by the name of its page', 'describe_connector', { connector: 'potvrzeni-e-mailem' }, { id: 'email-check-in', direction: 'inbound', state: 'built' }],
  ['a run as it was published', 'simulate_scenario', { scenario: 'late-confirmation' }, { as_published: true, trace_digest: published('sim/late-confirmation.json').expect.trace_digest }],
  ['the same run explained', 'explain_run', { scenario: 'late-confirmation' }, { scenario: 'late-confirmation', trace_digest: published('sim/late-confirmation.json').expect.trace_digest }],
  ['a plan in words', 'describe_plan', { plan }, { schema: 'grand-finale.plan-in-words/v1', plan: digestOf(plan), valid: true, note: '' }],
  ['a plan as a graph', 'draw_plan', { plan }, { plan: plan.id, plan_digest: digestOf(plan), source: `${plan.id}.plan.json` }],
  ['a plan before it starts', 'evaluate_plan', { plan, log: [], now: '2020-01-01T00:00:00Z' }, { plan: plan.id, plan_digest: digestOf(plan), cycles: [], intents: [], requests: [] }],
  ['what approves a plan', 'statement_text', { plan }, { signer: plan.principal.verifier, digest: digestOf(plan) }],
  ['what a plan is built of', 'list_building_blocks', {}, { limits: { max_operations: 20000, max_modules: 0 } }],
  ['a sound journey', 'check_session', { session: walk }, { ok: true, problems: [] }],
  ['a journey longer than it allows itself', 'check_session', { session: { ...walk, max_duration_s: 1 } }, { ok: false }],
  ['a walk that ends well', 'simulate_session', { session: walk, scenario: arrives }, { trace: arrived, failures: [] }],
  ['no positions at all', 'evaluate_positions', { session: walk, entries: [], now: '2027-03-01T15:30:00Z' }, { admitted: 0, events: [] }],
  ['no zones', 'zones_to_geojson', { geofences: [] }, { type: 'FeatureCollection', features: [] }],
  ['an empty map', 'zones_from_geojson', { geojson: { type: 'FeatureCollection', features: [] } }, { geofences: [], problems: [] }],
  ['a binding of no connector', 'check_connector_binding', { plan, binding: { ...binding, connector: 'nothing' } }, { ok: false }],
];
async function expected(surface) {
  for (const [what, name, args, wanted] of EXPECTED) {
    const { answer, code } = await surface(name, args);
    assert.equal(code, undefined, what);
    assert.partialDeepStrictEqual(JSON.parse(answer), wanted, what);
  }
}

test('the answers are the right ones, not only the same ones', async () => {
  assert.notEqual(digestOf(retitled), digestOf(plan));
  for (const s of NAMES) await expected(SURFACES[s]);
  // Moving a box or the order of members changes no part of the answer.
  const whole = await SURFACES.mcp('validate_plan', { plan });
  for (const same of [moved, turned(plan)]) assert.deepEqual(await SURFACES.mcp('validate_plan', { plan: same }), whole);
});

test('a planted fault is caught, in one surface and in all of them', async () => {
  const engine = await engineFrom(fs.readFileSync(path.join(SITE, 'wasm/gf_wasm.wasm')));
  const faulty = (change) => overMcp(toolbox({ registry, read: () => null, engine: () => (request) => change(request, engine(request)), surface: 'mcp' }));
  const validate = registry.tools.find((x) => x.name === 'validate_plan');
  // One surface that no longer checks its arguments.
  const lax = faulty((request, reply) => (reply.error?.code === 'input_invalid' ? engine({ ...request, args: { plan } }) : reply));
  await assert.rejects(agree({ ...SURFACES, mcp: lax }, validate, { plan, more: 'x' }), /validate_plan: mcp differs from console/);
  // One surface whose engine drops a finding.
  const mute = faulty((request, reply) => ({ result: { ...reply.result, errors: [] } }));
  await assert.rejects(agree({ ...SURFACES, mcp: mute }, validate, { plan: { ...plan, edges: [] } }), /mcp differs from console/);
  // The same wrong answer everywhere: the surfaces agree, and the expected results do not.
  const wrong = faulty((request, reply) => ({ result: { ...reply.result, authorization: 'valid' } }));
  await agree(Object.fromEntries(NAMES.map((s) => [s, wrong])), validate, { plan: unsigned });
  await assert.rejects(expected(wrong), /without its signature/);
});
