#!/usr/bin/env node
// The MCP server of the public tools (I0065, I0080): newline-delimited JSON-RPC on stdin and
// stdout, over the files of the built site and the WASM engine, with no dependency. The tools are
// the ones the browser gets: the same api/v1/<lang>/tools.json, run by the same
// site/static/js/gf-tools.js. The server reads files below one directory; it opens no connection,
// writes no file and starts no process (scripts/mcp-server.test.mjs runs it under Node's
// permission model, which forbids all three).
//
//   node scripts/mcp-server.mjs [--lang cs|en] [--site <dir>]   default: en, the built site/public
//
// It speaks the stateless protocol 2026-07-28 (a version and the client's capabilities in every
// request's _meta) and, for clients that open with `initialize`, the revisions before it.
import fs from 'node:fs';
import path from 'node:path';
import readline from 'node:readline';
import { fileURLToPath } from 'node:url';
import { ToolError, codeOf, toolbox } from '../site/static/js/gf-tools.js';
import { engineFrom } from '../site/static/js/gf-wasm.js';

const SITE = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../site/public');
export const MODERN = ['2026-07-28'];
export const LEGACY = ['2025-11-25', '2025-06-18'];
const META = 'io.modelcontextprotocol/';
const HOUR = 3600000;
// Where a failed call carries its code of the registry's list.
export const ERROR = 'dev.ifever.grand-finale/error';
// A tool this server does not offer is no tool of the protocol, so its error is the protocol's.
const ABSENT = ['unknown_tool', 'not_offered'];

class RpcError extends Error {
  constructor(code, message, data) {
    super(message);
    Object.assign(this, { code, data });
  }
}

// The tools over the files of one built site.
export function open(site, lang) {
  const read = (file) => JSON.parse(fs.readFileSync(path.join(site, file), 'utf8'));
  let engine;
  const registry = read(`api/v1/${lang}/tools.json`);
  const box = toolbox({ registry, read, surface: 'mcp', engine: () => (engine ??= engineFrom(fs.readFileSync(path.join(site, 'wasm/gf_wasm.wasm')))) });
  return { registry, box };
}

// One client's conversation: `receive(line)` resolves to the reply line, or null for none.
export function session({ registry, box }) {
  const info = registry.server;
  const running = new Map();
  let legacy = false;

  // Whether the request is of the stateless protocol; refuses what neither era allows.
  const era = (method, params) => {
    const meta = params._meta ?? {};
    const version = meta[`${META}protocolVersion`];
    if (version === undefined) {
      if (legacy || method === 'initialize') return false;
      throw new RpcError(-32602, `_meta needs ${META}protocolVersion (${MODERN.join(', ')}), or open with initialize (${LEGACY.join(', ')})`);
    }
    if (!MODERN.includes(version)) throw new RpcError(-32022, 'Unsupported protocol version', { supported: [...MODERN, ...LEGACY], requested: version });
    if (typeof meta[`${META}clientCapabilities`] !== 'object') throw new RpcError(-32602, `_meta needs ${META}clientCapabilities`);
    return true;
  };

  const described = () => box.tools.map(({ name, title, description, inputSchema, outputSchema, annotations: a }) => ({
    name, title, description, inputSchema, outputSchema,
    annotations: { readOnlyHint: a.readOnlyHint, destructiveHint: a.destructiveHint, idempotentHint: a.idempotentHint, openWorldHint: a.openWorldHint },
  }));

  const methods = {
    initialize: (params) => {
      legacy = true;
      return {
        protocolVersion: LEGACY.includes(params.protocolVersion) ? params.protocolVersion : LEGACY[0],
        capabilities: { tools: {} }, serverInfo: info, instructions: registry.instructions,
      };
    },
    ping: () => ({}),
    'server/discover': () => ({
      supportedVersions: MODERN, capabilities: { tools: {} }, instructions: registry.instructions, ttlMs: HOUR, cacheScope: 'public',
    }),
    'tools/list': () => ({ tools: described(), ttlMs: HOUR, cacheScope: 'public' }),
    'tools/call': async ({ name, arguments: args }, signal) => {
      try {
        const result = await box.call(name, args, { signal });
        return { content: [{ type: 'text', text: JSON.stringify(result) }], structuredContent: result, isError: false };
      } catch (e) {
        const code = codeOf(e);
        if (ABSENT.includes(code)) throw new RpcError(-32602, `Unknown tool: ${name}`, { code });
        if (!(e instanceof ToolError)) throw new RpcError(-32603, e.message, { code });
        return { content: [{ type: 'text', text: e.message }], isError: true, _meta: { [ERROR]: { code } } };
      }
    },
  };

  const answer = async ({ id, method, params = {} }) => {
    const abort = new AbortController();
    running.set(id, abort);
    try {
      const modern = era(method, params);
      const known = modern ? method !== 'initialize' && method !== 'ping' : method !== 'server/discover';
      if (!known || !Object.hasOwn(methods, method)) throw new RpcError(-32601, `Method not found: ${method}`);
      const result = await methods[method](params, abort.signal);
      return { jsonrpc: '2.0', id, result: modern ? { resultType: 'complete', ...result, _meta: { ...result._meta, [`${META}serverInfo`]: info } } : result };
    } catch (e) {
      if (abort.signal.aborted) return null;
      const error = e instanceof RpcError ? { code: e.code, message: e.message, ...(e.data && { data: e.data }) } : { code: -32603, message: e.message };
      return { jsonrpc: '2.0', id, error };
    } finally {
      running.delete(id);
    }
  };

  const reply = (message) => {
    const valid = message?.jsonrpc === '2.0' && typeof message.method === 'string';
    if (!valid) return { jsonrpc: '2.0', id: message?.id ?? null, error: { code: -32600, message: 'Invalid Request' } };
    if ('id' in message) return answer(message);
    if (message.method === 'notifications/cancelled') running.get(message.params?.requestId)?.abort();
    return null;
  };

  return async (line) => {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return JSON.stringify({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } });
    }
    const out = await reply(message);
    return out && JSON.stringify(out);
  };
}

// Serves until the input closes. Returns the exit code.
export async function main(args, { input, output, log }) {
  const option = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
  const lang = option('--lang', 'en');
  const site = path.resolve(option('--site', SITE));
  if (!['cs', 'en'].includes(lang)) {
    log(`mcp-server: --lang is cs or en, not ${lang}`);
    return 2;
  }
  let receive;
  try {
    receive = session(open(site, lang));
  } catch (e) {
    log(`mcp-server: ${e.message}\nBuild the site first: npm ci && node scripts/site-build.mjs`);
    return 1;
  }
  const replies = [];
  for await (const line of readline.createInterface({ input })) {
    if (line.trim()) replies.push(receive(line).then((r) => r && output.write(`${r}\n`)));
  }
  await Promise.all(replies);
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv.slice(2), { input: process.stdin, output: process.stdout, log: console.error });
}
