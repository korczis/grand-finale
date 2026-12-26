// The compiled output checks: the command writes them from the registry it is given, notices a stale
// file, and refuses two capabilities of one name.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { pathToFileURL } from 'node:url';
import { OUT, declared } from './tool-outputs.mjs';

const SCRIPT = path.join(import.meta.dirname, 'tool-outputs.mjs');
const tool = (name) => `[[capability]]\nname = "${name}"\noutput = '{"type": "object", "required": ["ok"], "properties": {"ok": {"type": "boolean"}}}'\n`;

test('the command writes the checks, says when they are stale and refuses a name twice', async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-outputs-'));
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { env: { ...process.env, GF_ROOT: root }, encoding: 'utf8' });
  const registry = (text) => fs.writeFileSync(path.join(root, 'registry/capabilities/one.toml'), text);
  try {
    fs.mkdirSync(path.join(root, 'registry/capabilities'), { recursive: true });
    fs.writeFileSync(path.join(root, 'registry/capabilities.toml'), 'modules = ["one"]\n');
    registry(tool('ask'));
    const missing = run('--check');
    assert.equal(missing.status, 1);
    assert.match(missing.stderr, /is not current/);
    assert.match(run().stdout, /written/);
    assert.match(run('--check').stdout, /current/);
    const checks = await import(pathToFileURL(path.join(root, OUT)).href);
    assert.equal(checks.ask({ ok: true }), true);
    assert.equal(checks.ask({ ok: 'yes' }), false);
    registry(tool('ask') + tool('ask'));
    assert.throws(() => declared(root), /two capabilities are named ask/);
    assert.equal(run().status, 1);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
