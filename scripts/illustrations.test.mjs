// The generated drawings: written once, the same bytes every time, and a changed one is named.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

const REPO = path.resolve(import.meta.dirname, '..');
const SCRIPT = path.join(REPO, 'scripts/illustrations.mjs');
const IMG = 'site/static/img';

test('the drawings are written, are the ones committed, and a changed one is refused by name', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-drawings-'));
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { env: { ...process.env, GF_ROOT: root }, encoding: 'utf8' });
  try {
    fs.mkdirSync(path.join(root, 'scripts'));
    fs.copyFileSync(path.join(REPO, 'scripts/terminal-session.json'), path.join(root, 'scripts/terminal-session.json'));
    assert.equal(run('--check').status, 1);
    assert.match(run().stdout, /\d+ SVG written/);
    const drawn = fs.readdirSync(path.join(root, IMG));
    assert.ok(drawn.length > 10, `${drawn.length} drawings`);
    for (const f of drawn) assert.equal(fs.readFileSync(path.join(root, IMG, f), 'utf8'), fs.readFileSync(path.join(REPO, IMG, f), 'utf8'), f);
    assert.match(run('--check').stdout, /current/);
    fs.appendFileSync(path.join(root, IMG, 'banner-dark.svg'), '<!-- by hand -->');
    const changed = run('--check');
    assert.equal(changed.status, 1);
    assert.match(changed.stderr, /stale .*: banner-dark\.svg$/m);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
