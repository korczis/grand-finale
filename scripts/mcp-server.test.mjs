// The MCP server over the built site: both protocol eras, every refusal, and a real client-side
// conversation over stdio under Node's permission model (reads allowed, writes and programs not).
// scripts/site-build.mjs runs this after the build.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { Readable } from 'node:stream';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { fed } from './fed.mjs';
import { ERROR, LEGACY, MODERN, main, open, session } from './mcp-server.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SITE = path.join(ROOT, 'site/public');
const SERVER = path.join(ROOT, 'scripts/mcp-server.mjs');
const M = 'io.modelcontextprotocol/';
const meta = { [`${M}protocolVersion`]: MODERN[0], [`${M}clientCapabilities`]: {} };
const opened = open(SITE, 'en');
const request = (id, method, params = {}, _meta = meta) => JSON.stringify({ jsonrpc: '2.0', id, method, params: { ...params, ...(_meta && { _meta }) } });
const ask = async (receive, ...args) => JSON.parse(await receive(request(...args)));

test('the stateless protocol: discover, list, call, with the required fields', async () => {
  const receive = session(opened);
  const found = (await ask(receive, 1, 'server/discover')).result;
  assert.deepEqual([found.resultType, found.supportedVersions, found.capabilities, found.cacheScope], ['complete', MODERN, { tools: {} }, 'public']);
  assert.equal(found._meta[`${M}serverInfo`].name, 'grand-finale');
  const list = (await ask(receive, 'two', 'tools/list')).result;
  assert.deepEqual(list.tools.map((t) => t.name), opened.registry.tools.map((t) => t.name));
  for (const t of list.tools) {
    assert.deepEqual(Object.keys(t).sort(), ['annotations', 'description', 'inputSchema', 'name', 'outputSchema', 'title']);
    assert.deepEqual([t.annotations.readOnlyHint, t.annotations.destructiveHint, t.annotations.openWorldHint], [true, false, false]);
  }
  const reply = await ask(receive, 3, 'tools/call', { name: 'simulate_scenario', arguments: { scenario: 'late-confirmation' } });
  assert.equal(reply.id, 3);
  assert.equal(reply.result.isError, false);
  assert.deepEqual(JSON.parse(reply.result.content[0].text), reply.result.structuredContent);
  assert.equal(reply.result.structuredContent.as_published, true);
});

test('every connector is listed and read by a client', async () => {
  const receive = session(opened);
  const use = async (name, args) => (await ask(receive, 1, 'tools/call', { name, arguments: args })).result.structuredContent;
  const { items } = await use('list_entities', { kind: 'connectors' });
  const inventory = JSON.parse(fs.readFileSync(path.join(SITE, 'data/connectors.json'), 'utf8')).connectors;
  assert.deepEqual(items.map((i) => i.id).sort(), inventory.map((c) => c.id).sort());
  // data/connectors.json names the registry's address (registry/site.toml), the API the address the
  // site was built for (--base-url): the page is the same when the path after each base is (I0490).
  const registry = /^base_url\s*=\s*"([^"]+)"/m.exec(fs.readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8'))[1].replace(/\/?$/, '/');
  const built = JSON.parse(fs.readFileSync(path.join(SITE, 'api/v1/index.json'), 'utf8')).openapi.replace(/api\/v1\/openapi\.json$/, '');
  for (const c of inventory) {
    const doc = await use('get_entity', { kind: 'connectors', id: c.id });
    assert.ok(c.url.en.startsWith(registry) && doc.url.startsWith(built), `${c.url.en} / ${doc.url}`);
    assert.deepEqual([doc.data.status, doc.url.slice(built.length), doc.title], [c.status, c.url.en.slice(registry.length), doc.title]);
  }
});

test('an earlier client opens with initialize and is served without metadata', async () => {
  for (const asked of [...LEGACY, '2024-11-05']) {
    const receive = session(opened);
    const hello = (await ask(receive, 1, 'initialize', { protocolVersion: asked, capabilities: {} }, null)).result;
    assert.equal(hello.protocolVersion, LEGACY.includes(asked) ? asked : LEGACY[0]);
    assert.equal(hello.resultType, undefined);
    assert.equal(await receive(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })), null);
    assert.deepEqual((await ask(receive, 2, 'ping', {}, null)).result, {});
    assert.ok((await ask(receive, 3, 'tools/list', {}, null)).result.tools.length);
    assert.equal((await ask(receive, 4, 'server/discover', {}, null)).error.code, -32601);
  }
});

test('what the protocol does not allow is refused with its code', async () => {
  const receive = session(opened);
  const code = async (...args) => (await ask(receive, ...args)).error;
  assert.match((await code(1, 'tools/list', {}, null)).message, /protocolVersion \(2026-07-28\), or open with initialize/);
  const old = await code(2, 'tools/list', {}, { ...meta, [`${M}protocolVersion`]: '1900-01-01' });
  assert.deepEqual([old.code, old.data.requested, old.data.supported], [-32022, '1900-01-01', [...MODERN, ...LEGACY]]);
  assert.match((await code(3, 'tools/list', {}, { [`${M}protocolVersion`]: MODERN[0] })).message, /clientCapabilities/);
  for (const method of ['nothing', 'ping', 'initialize', 'toString']) assert.equal((await code(4, method)).code, -32601, method);
  assert.deepEqual((await code(5, 'tools/call', { name: 'release_now' })), { code: -32602, message: 'Unknown tool: release_now', data: { code: 'unknown_tool' } });
  assert.equal(JSON.parse(await receive('{')).error.code, -32700);
  for (const bad of ['[]', '1', 'null', '{"id":7}', '{"jsonrpc":"2.0","id":7}']) assert.equal(JSON.parse(await receive(bad)).error.code, -32600, bad);
  const wrong = (await ask(receive, 6, 'tools/call', { name: 'list_entities', arguments: { kind: 'x' } })).result;
  assert.deepEqual([wrong.isError, /kind must be one of/.test(wrong.content[0].text)], [true, true]);
  // Its code travels beside the server's own name, in either era.
  assert.equal(wrong._meta[ERROR].code, 'input_invalid');
  assert.equal(wrong._meta[`${M}serverInfo`].name, 'grand-finale');
});

test('a defect is an internal error, and a cancelled request gets no reply', async () => {
  let release;
  const slow = new Promise((r) => { release = r; });
  const tools = opened.registry.tools;
  const broken = session({ registry: opened.registry, box: { tools, call: async () => { throw new Error('engine gone'); } } });
  assert.deepEqual((await ask(broken, 1, 'tools/call', { name: tools[0].name })).error, { code: -32603, message: 'engine gone', data: { code: 'defect' } });
  const receive = session({ registry: opened.registry, box: { tools, call: async (_, __, { signal }) => { await slow; signal.throwIfAborted(); } } });
  const pending = receive(request('slow', 'tools/call', { name: tools[0].name }));
  assert.equal(await receive(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/cancelled', params: { requestId: 'slow' } })), null);
  assert.equal(await receive(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/cancelled' })), null);
  release();
  assert.equal(await pending, null);
});

test('the command line: languages, a missing site and a conversation until the input closes', async () => {
  const run = async (args, lines = []) => {
    const out = [];
    const log = [];
    const code = await main(args, { input: Readable.from(lines.map((l) => `${l}\n`)), output: { write: (s) => out.push(s) }, log: (s) => log.push(s) });
    return { code, out, log };
  };
  const czech = await run(['--lang', 'cs'], [request(1, 'tools/list'), '', JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })]);
  assert.equal(czech.code, 0);
  assert.equal(czech.out.length, 1);
  assert.equal(JSON.parse(czech.out[0]).result.tools[0].title, open(SITE, 'cs').registry.tools[0].title);
  assert.equal((await run(['--lang', 'de'])).code, 2);
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-mcp-'));
  const none = await run(['--site', empty]);
  assert.equal(none.code, 1);
  assert.match(none.log[0], /Build the site first/);
  fs.rmSync(empty, { recursive: true });
});

test('a client over stdio, with a server that may only read', () => {
  const input = [request(1, 'server/discover'), request(2, 'tools/call', { name: 'explain_run', arguments: { scenario: 'late-confirmation' } })].join('\n');
  const r = fed(process.execPath, ['--permission', `--allow-fs-read=${ROOT}`, SERVER], input, { cwd: ROOT });
  assert.equal(r.status, 0, r.stderr);
  const replies = r.stdout.trim().split('\n').map((l) => JSON.parse(l)).sort((a, b) => a.id - b.id);
  assert.deepEqual(replies.map((x) => x.id), [1, 2]);
  assert.ok(replies[1].result.structuredContent.steps.length > 0);
  assert.equal(spawnSync(process.execPath, [SERVER, '--lang', 'de'], { encoding: 'utf8' }).status, 2);
});
