// node --test scripts/api-gate.test.mjs: the API gate on a small planted site, each defect alone.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test, { after } from 'node:test';
import { fileURLToPath } from 'node:url';
import { check, main } from './api-gate.mjs';

const SITE = 'https://x.test/s/';
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-api-gate-'));
after(() => fs.rmSync(TMP, { recursive: true }));
const put = (dir, files) => {
  for (const [f, body] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true });
    fs.writeFileSync(path.join(dir, f), typeof body === 'string' ? body : JSON.stringify(body));
  }
};
const api = (f) => `${SITE}api/v1/${f}`;
const open = { type: 'object' };

// One rule, one term and one scenario in two languages, complete and correct.
function planted() {
  const docs = { 'index.json': {}, 'schemas/index.json': { ...open }, 'schemas/tools.json': { ...open }, 'schemas/capabilities.json': { ...open } };
  const fingerprint = `sha256:${'0'.repeat(64)}`;
  const facts = { id: 'gf.m.look', version: 1, module: 'm', behavior: { class: 'simulation', effects: 'none' }, exposure: ['console', 'mcp'] };
  docs['capabilities.json'] = {
    operations: [{ op: 'plan_report', class: 'read', public: true, kept: null }, { op: 'simulate', class: 'simulate', public: true, kept: null },
      { op: 'validate', class: 'read', public: false, kept: 'within:plan_report' }, { op: 'sign_test', class: 'test_sign', public: false, kept: 'signs' },
      ...['connectors', 'connector', 'binding_check', 'safety_validate', 'safety_simulate', 'geo_evaluate', 'geo_to_geojson', 'geo_from_geojson',
        'statement', 'evaluate', 'project', 'describe', 'registry'].map((op) => ({ op, class: 'read', public: true, kept: null }))],
    capabilities: [{ ...facts, name: 'look', engine: [{ op: 'simulate', class: 'simulate' }], output: open,
      input: { type: 'object', properties: { id: { type: 'string' } } }, untrusted: false, aliases: {}, answer: null }], errors: [{ id: 'defect', exit: 5 }], fingerprint,
  };
  const pages = {};
  const content = {};
  const kinds = { rules: 'r', terms: 't', scenarios: 's' };
  for (const k of Object.keys(kinds)) docs[`schemas/${k}.json`] = { type: 'object', required: ['title', 'url'] };
  for (const lang of ['cs', 'en']) {
    const url = { rules: `${SITE}${lang}/r/`, terms: `${SITE}${lang}/g/#t`, scenarios: `${SITE}${lang}/r/?case=s` };
    const items = [];
    for (const [k, id] of Object.entries(kinds)) {
      const file = `${lang}/${k}/${id}.json`;
      const text = k === 'terms' ? { title: 'T', description: 'A term' } : { title: `${k} ${lang}`, description: 'D' };
      docs[file] = { ...text, url: url[k], api: api(file), data: { see: `[r](${SITE}${lang}/r/)` } };
      docs[`${lang}/${k}/index.json`] = { count: 1, items: [{ api: api(file) }] };
      items.push({ api: api(file) });
    }
    docs[`${lang}/index.json`] = { count: 3, items };
    docs[`${lang}/tools.json`] = { fingerprint, errors: [{ id: 'defect', exit: 5, text: lang }], tools: [{ name: 'look', ...facts, answer: null, inputSchema: { type: 'object', properties: { id: { type: 'string' } } }, outputSchema: open, engine: ['simulate'], annotations: { readOnlyHint: true, consequentialHint: false, untrustedContentHint: false } }] };
    pages[`${lang}/r/index.html`] = `<link href="${api(`${lang}/rules/r.json`)}"><main><h1>rules ${lang}</h1></main>`;
    pages[`${lang}/g/index.html`] = '<main><p id="t">T</p></main>';
    content[`${lang}/r.md`] = `+++\ntitle = "rules ${lang}"\ndescription = "D"\n[extra]\nkind = "rule"\nid = "r"\nlang = "${lang}"\npath = "${lang}/r/"\n+++\n`;
    content[`${lang}/g.md`] = `+++\ntitle = "G"\n[extra]\nkind = "glossary"\nlang = "${lang}"\npath = "${lang}/g/"\n[[extra.groups]]\n[[extra.groups.terms]]\nid = "t"\nname = "T"\ndefinition = "A term"\n+++\n`;
  }
  const lang = { name: 'lang', schema: { enum: ['cs', 'en'] } };
  const get = (ref) => ({ get: { responses: { 200: { content: { 'application/json': { schema: ref ? { $ref: `./schemas/${ref}.json` } : open } } } } } });
  const paths = { '/index.json': get(), '/openapi.json': get(), '/capabilities.json': get('capabilities'), '/{lang}/index.json': { ...get('index'), parameters: [lang] }, '/{lang}/tools.json': { ...get('tools'), parameters: [lang] },
    '/schemas/{name}.json': { ...get(), parameters: [{ name: 'name', schema: { enum: [...Object.keys(kinds), 'index', 'tools', 'capabilities'] } }] } };
  for (const [k, id] of Object.entries(kinds)) paths[`/{lang}/${k}/{id}.json`] = { ...get(k), parameters: [lang, { name: 'id', schema: { enum: [id, 'index'] } }] };
  docs['openapi.json'] = { openapi: '3.1.1', servers: [{ url: `${SITE}api/v1` }], paths };
  return { docs, pages, content, scenarios: { 's.scenario.json': {} } };
}

let n = 0;
// The findings after one change to the planted site.
function judged(change = () => {}) {
  const t = planted();
  change(t);
  const root = path.join(TMP, String(n++));
  put(path.join(root, 'public/api/v1'), t.docs);
  put(path.join(root, 'public'), t.pages);
  put(path.join(root, 'content'), t.content);
  put(path.join(root, 'scenarios'), t.scenarios);
  const at = { dir: path.join(root, 'public'), site: SITE, content: path.join(root, 'content'), scenarios: path.join(root, 'scenarios'), pageKinds: { rule: 'rules' } };
  return { at, findings: check(at) };
}
const finds = (pattern, change) => {
  const { findings } = judged(change);
  assert.ok(findings.some((f) => pattern.test(f)), `${pattern} not in:\n${findings.join('\n')}`);
};

test('a complete API passes', () => assert.deepEqual(judged().findings, []));

test('an entry without its document is refused, whatever kind it is', () => {
  for (const f of ['en/rules/r.json', 'cs/terms/t.json', 'en/scenarios/s.json']) finds(new RegExp(`^${f}: the entry has no document`), (t) => delete t.docs[f]);
  finds(/^cs\/scenarios\/new.json: the entry has no document/, (t) => { t.scenarios['new.scenario.json'] = {}; });
  finds(/a page of kind moon has an id and no kind of document/, (t) => { t.content['en/m.md'] = t.content['en/r.md'].replace('"rule"', '"moon"').replace('en/r/', 'en/m/'); });
  finds(/the site has no API/, (t) => delete t.docs['index.json']);
});

test('a document that is not what the page says is refused', () => {
  const rule = (change) => (t) => change(t.docs['en/rules/r.json'], t);
  finds(/its title is not the page's/, rule((d) => { d.title = 'Other'; }));
  finds(/its description is not the page's/, rule((d) => { d.description = 'Other'; }));
  finds(/its address is/, rule((d) => { d.url = `${SITE}en/g/`; }));
  finds(/its page does not point to it/, rule((d, t) => { t.pages['en/r/index.html'] = '<main>rules en</main>'; }));
  finds(/its page does not show its title/, rule((d, t) => { t.pages['en/r/index.html'] = `<link href="${d.api}"><main></main>`; }));
});

test('a list that misses a document, miscounts or names nothing is refused', () => {
  finds(/en\/index.json does not list it/, (t) => { t.docs['en/index.json'].items.pop(); });
  finds(/it counts 3 and lists 2/, (t) => { t.docs['en/index.json'].items.pop(); });
  finds(/no page or fixture has this entry/, (t) => { t.docs['en/rules/x.json'] = t.docs['en/rules/r.json']; });
  finds(/nothing answers .*gone\//, (t) => { t.docs['en/rules/r.json'].data = { url: `${SITE}en/gone/` }; });
  finds(/nothing answers .*#gone/, (t) => { t.docs['en/rules/r.json'].data = { text: `see [x](${SITE}en/g/#gone)` }; });
  finds(/nothing answers .*no.svg/, (t) => { t.docs['en/rules/r.json'].data = { url: `${SITE}no.svg` }; });
});

test('a document outside its schema and a schema nobody wrote are refused', () => {
  finds(/en\/rules\/r.json: \/ must have required property 'extra'/, (t) => { t.docs['schemas/rules.json'].required.push('extra'); });
  finds(/there is no schema rules/, (t) => { delete t.docs['schemas/rules.json']; });
});

test('an OpenAPI that describes other files is refused', () => {
  const spec = (change) => (t) => change(t.docs['openapi.json']);
  finds(/not OpenAPI 3.1/, spec((s) => { s.openapi = '3.0.0'; }));
  finds(/there is no en\/rules\/more.json/, spec((s) => { s.paths['/{lang}/rules/{id}.json'].parameters[1].schema.enum.push('more'); }));
  finds(/openapi.json does not describe it/, spec((s) => { delete s.paths['/{lang}/tools.json']; }));
  finds(/no schema .\/schemas\/gone.json/, spec((s) => { s.paths['/index.json'].get.responses[200].content['application/json'].schema = { $ref: './schemas/gone.json' }; }));
});

test('a tool without a schema, with an effect or with a key is refused', () => {
  const tool = (change) => (t) => ['cs', 'en'].forEach((l) => change(t.docs[`${l}/tools.json`].tools[0]));
  finds(/tool look: inputSchema/, tool((t) => { delete t.inputSchema; }));
  finds(/tool look: outputSchema/, tool((t) => { t.outputSchema = { type: 'nothing' }; }));
  finds(/'release' names an effect or a secret/, tool((t) => { t.name = 'release_now'; }));
  finds(/'key' names an effect or a secret/, tool((t) => { t.inputSchema.properties.private_key = { type: 'string' }; }));
  finds(/it asks the engine to sign_test/, tool((t) => { t.engine = ['sign_test']; }));
  finds(/not declared read-only/, tool((t) => { t.annotations.readOnlyHint = false; }));
  finds(/the languages have different tools/, (t) => { t.docs['cs/tools.json'].tools = []; });
});

test('the capability registry is published, holds its schema and agrees with every tools.json', () => {
  finds(/^capabilities.json: the site publishes no capability registry/, (t) => { delete t.docs['capabilities.json']; });
  finds(/^capabilities.json: \/ must have required property 'more'/, (t) => { t.docs['schemas/capabilities.json'] = { type: 'object', required: ['more'] }; });
  finds(/^en\/tools.json: its fingerprint is not the registry's/, (t) => { t.docs['en/tools.json'].fingerprint = `sha256:${'1'.repeat(64)}`; });
  finds(/^capabilities.json: gf.m.gone is no tool of cs\/tools.json/, (t) => { t.docs['capabilities.json'].capabilities.push({ id: 'gf.m.gone', name: 'gone', version: 1 }); });
  finds(/^capabilities.json: gf.m.look is no tool of en\/tools.json/, (t) => { t.docs['en/tools.json'].tools[0].version = 2; });
  finds(/^cs\/tools.json: tool look is no capability of the registry/, (t) => { t.docs['capabilities.json'].capabilities = []; });
  // The operations offered to tools are the pinned ones, whatever the registry says: no more, no fewer.
  const ops = (t) => t.docs['capabilities.json'].operations;
  finds(/^capabilities.json: it offers tools the operations binding_check, connector, connectors, describe, evaluate, geo_evaluate, geo_from_geojson, geo_to_geojson, plan_report, project, registry, safety_simulate, safety_validate, sign_test, simulate, statement, not/, (t) => { ops(t)[3].public = true; });
  finds(/^capabilities.json: it offers tools the operations binding_check, connector, connectors, describe, evaluate, geo_evaluate, geo_from_geojson, geo_to_geojson, plan_report, project, registry, safety_simulate, safety_validate, simulate, statement, validate, not/, (t) => { ops(t)[2].public = true; });
  finds(/^capabilities.json: it offers tools the operations binding_check, connector, connectors, describe, evaluate, geo_evaluate, geo_from_geojson, geo_to_geojson, project, registry, safety_simulate, safety_validate, simulate, statement, not binding_check/, (t) => { ops(t)[0].public = false; });
  finds(/tool look: it asks the engine to validate/, (t) => { ops(t)[2].public = true; ['cs', 'en'].forEach((l) => { t.docs[`${l}/tools.json`].tools[0].engine = ['validate']; }); });
  // Every fact of a tool is the registry's, in every language.
  const told = (change) => (t) => change(t.docs['en/tools.json'].tools[0]);
  finds(/^en\/tools.json: tool look: its exposure is not the registry's/, told((x) => { x.exposure = ['console', 'webmcp', 'mcp']; }));
  finds(/^en\/tools.json: tool look: its engine is not the registry's/, told((x) => { x.engine = []; }));
  finds(/^en\/tools.json: tool look: its outputSchema is not the registry's/, told((x) => { x.outputSchema = { type: 'object', required: ['x'] }; }));
  finds(/^en\/tools.json: tool look: its module is not the registry's/, told((x) => { x.module = 'n'; }));
  finds(/^en\/tools.json: tool look: its behavior is not the registry's/, told((x) => { x.behavior = { ...x.behavior, effects: 'some' }; }));
  finds(/^en\/tools.json: tool look: its answer is not the registry's/, told((x) => { x.answer = 'simulate'; }));
  finds(/^cs\/tools.json: its errors are not the registry's/, (t) => { t.docs['cs/tools.json'].errors[0].exit = 0; });
  // The order of an object's keys is no difference.
  assert.deepEqual(judged(told((x) => { x.behavior = { effects: 'none', class: 'simulation' }; })).findings, []);
});

test('the input and the untrusted hint of a tool are its capability\'s, words aside', () => {
  const told = (change) => (t) => change(t.docs['en/tools.json'].tools[0]);
  const cap = (change) => (t) => change(t.docs['capabilities.json'].capabilities[0]);
  finds(/^en\/tools.json: tool look: its inputSchema is not the registry's/, told((x) => { x.inputSchema.properties.id.type = 'integer'; }));
  finds(/^en\/tools.json: tool look: its inputSchema is not the registry's/, told((x) => { delete x.inputSchema; }));
  finds(/^en\/tools.json: tool look: its inputSchema is not the registry's/, told((x) => { x.inputSchema.properties.id = null; }));
  finds(/^cs\/tools.json: tool look: its inputSchema is not the registry's/, cap((c) => { c.input.properties.id.enum = ['r']; }));
  finds(/^en\/tools.json: tool look: its untrustedContentHint is not the registry's/, told((x) => { x.annotations.untrustedContentHint = true; }));
  finds(/^cs\/tools.json: tool look: its untrustedContentHint is not the registry's/, cap((c) => { c.untrusted = true; }));
  // A property's title and description differ by language, so they are no difference.
  assert.deepEqual(judged(told((x) => { Object.assign(x.inputSchema.properties.id, { title: 'Id', description: 'Which one' }); })).findings, []);
});

test('an alias renames a capability only where it is offered and not called by its name', () => {
  const cap = (change) => (t) => change(t.docs['capabilities.json'].capabilities[0]);
  finds(/^capabilities.json: gf.m.look: an alias on mcp, where its tool name is its name/, cap((c) => { c.aliases = { mcp: 'other' }; }));
  finds(/^capabilities.json: gf.m.look: an alias on cli, which does not offer it/, cap((c) => { c.aliases = { cli: 'check' }; }));
  finds(/^capabilities.json: gf.m.look: 'exposure' is not a list/, cap((c) => { c.aliases = { cli: 'check' }; c.exposure = 'cli'; }));
  assert.deepEqual(judged((t) => {
    const offered = [t.docs['capabilities.json'].capabilities[0], ...['cs', 'en'].map((l) => t.docs[`${l}/tools.json`].tools[0])];
    for (const x of offered) x.exposure = [...x.exposure, 'cli'];
    offered[0].aliases = { cli: 'check' };
  }).findings, []);
});

test('a tool or a capability listed twice is refused, so none escapes behind the first', () => {
  finds(/^cs\/tools.json: tool look is listed 2 times/, (t) => {
    const tools = t.docs['cs/tools.json'].tools;
    tools.push({ ...tools[0], outputSchema: { type: 'string' } });
  });
  finds(/^capabilities.json: the capability gf.m.look is listed 2 times/, (t) => {
    const all = t.docs['capabilities.json'].capabilities;
    all.push({ ...all[0] });
  });
});

test('a list of the wrong shape is named, and the gate goes on', () => {
  finds(/^tool look: 'engine' is not a list/, (t) => { t.docs['en/tools.json'].tools[0].engine = 7; });
  finds(/^capabilities.json: gf.m.look: 'engine' is not a list/, (t) => { t.docs['capabilities.json'].capabilities[0].engine = { op: 'simulate' }; });
  finds(/^en\/tools.json: 'tools' is not a list/, (t) => { t.docs['en/tools.json'].tools = {}; });
  finds(/^capabilities.json: 'capabilities' is not a list/, (t) => { t.docs['capabilities.json'].capabilities = 'all'; });
  finds(/^capabilities.json: 'operations' is not a list/, (t) => { t.docs['capabilities.json'].operations = null; });
  // A missing list is the schema's finding and the comparison's, not a shape.
  const { findings } = judged((t) => { delete t.docs['en/tools.json'].tools; });
  assert.ok(findings.includes('capabilities.json: gf.m.look is no tool of en/tools.json'), findings.join('\n'));
  assert.ok(!findings.some((f) => /is not a list/.test(f)), findings.join('\n'));
});

test('nothing private is published', () => {
  const leak = (s, what) => finds(what, (t) => { t.docs['en/rules/r.json'].data = { s }; });
  leak('/Users/someone/x', /a local path/);
  leak('printer.local', /a machine name/);
  leak('10.1.2.3', /a network address/);
  leak('someone@mail.test', /a mail address/);
});

test('the command line reports and exits', () => {
  const said = [];
  const log = (s) => said.push(s);
  assert.equal(main([], log, log), 2);
  const good = judged().at;
  const args = (at) => [at.dir, '--site', SITE, '--content', at.content, '--scenarios', at.scenarios];
  assert.equal(main(args(good), log, log), 0);
  assert.equal(main(args(judged((t) => delete t.docs['en/rules/r.json']).at), log, log), 1);
  assert.match(said.at(-1), /finding\(s\)/);
  assert.equal(spawnSync(process.execPath, [fileURLToPath(new URL('./api-gate.mjs', import.meta.url))]).status, 2);
});
