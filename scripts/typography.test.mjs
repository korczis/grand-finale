// The type scale: a wrong configuration is refused by name, a size typed beside the scale is found,
// and the command line writes, checks and prints over a tree of its own.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { CONFIG, OUT, SOURCES, load, render, scale, typed } from './typography.mjs';

const SCRIPT = path.join(import.meta.dirname, 'typography.mjs');
const TEXT = fs.readFileSync(path.join(import.meta.dirname, '..', CONFIG), 'utf8');

test('a configuration that cannot give a scale is refused by name', () => {
  const broken = (change) => { const c = JSON.parse(TEXT); change(c); return () => load(JSON.stringify(c)); };
  assert.throws(broken((c) => { c.moon = 1; }), /unknown key 'moon'/);
  assert.throws(broken((c) => { delete c.print; }), /'print' is missing/);
  assert.throws(broken((c) => { delete c.steps.base; }), /no 'base'/);
  assert.throws(broken((c) => { c.steps = { base: 1, lg: 0 }; }), /must grow/);
  assert.throws(broken((c) => { c.print = { body: '12px' }; }), /no size in points: '12px'/);
  assert.throws(broken((c) => { c.prose = { h1: 'moon' }; }), /names no step 'moon'/);
});

test('every step has its size and line height, and the prose takes its headings from them', () => {
  const s = scale(load(TEXT));
  const css = render(s);
  for (const [k, v] of Object.entries(s.steps)) assert.ok(css.includes(`  --text-${k}: ${v.fontSize};`), k);
  for (const h of Object.keys(s.prose)) assert.ok(css.includes(`.format :where(${h}) {`), h);
});

test('a size typed beside the scale is found by file and line', () => {
  const css = 'a { font-size: var(--text-lg); }\nb { font-size: 13px; }\n/* font-size: 1px; */\n';
  assert.deepEqual(typed('x.css', css), ['x.css:2: font-size: 13px']);
  assert.deepEqual(typed('y.html', '<p class="text-[17px] text-base">'), ['y.html:1: text-[17px]']);
});

test('the command writes the file, checks it, prints the scale and refuses the rest', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-typography-'));
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { env: { ...process.env, GF_ROOT: root }, encoding: 'utf8' });
  try {
    for (const d of ['registry', ...SOURCES]) fs.mkdirSync(path.join(root, d), { recursive: true });
    fs.writeFileSync(path.join(root, CONFIG), TEXT);
    const missing = run('--check');
    assert.equal(missing.status, 1);
    assert.match(missing.stderr, /is stale/);
    assert.match(run().stdout, /written \(\d+ steps\)/);
    assert.ok(fs.existsSync(path.join(root, OUT)));
    assert.equal(run('--check').status, 0);
    fs.writeFileSync(path.join(root, SOURCES[1], 'a.html'), '<p class="text-[9px]">');
    const beside = run('--check');
    assert.equal(beside.status, 1);
    assert.match(beside.stderr, /a\.html:1: text-\[9px\]/);
    assert.equal(JSON.parse(run('--json').stdout).root, JSON.parse(TEXT).baseFontSize);
    assert.equal(run('--dance').status, 2);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
