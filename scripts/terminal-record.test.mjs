// The recorder of the README's terminal: what it writes is what the commands print, a cut is said,
// and a recording that is no longer true, or a command that fails, is refused.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

const SCRIPT = path.join(import.meta.dirname, 'terminal-record.mjs');

test('a session is recorded, stays true, and is refused once it is not', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-terminal-'));
  const file = path.join(root, 'scripts/terminal-session.json');
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { env: { ...process.env, GF_ROOT: root }, encoding: 'utf8' });
  const commands = (...list) => fs.writeFileSync(file, JSON.stringify({ description: 'd', title: 't', commands: list, lines: [] }));
  const lines = () => JSON.parse(fs.readFileSync(file, 'utf8')).lines.map((l) => `${l.kind}: ${l.text}`);
  try {
    fs.mkdirSync(path.dirname(file));
    fs.writeFileSync(path.join(root, 'five'), 'one\ntwo  \n\nthree\nfour\nfive\n');
    fs.writeFileSync(path.join(root, 'wide'), 'ř'.repeat(200));
    commands({ run: 'cat five', head: 1, tail: 1 }, { run: 'cat five', head: 4, tail: 0 }, { run: 'cat five', head: 3, tail: 2 }, { run: 'cat wide', head: 1, tail: 0 });
    assert.equal(run('--check').status, 1, 'an empty recording is not true');
    assert.match(run().stdout, /18 lines of 4 commands written/);
    assert.deepEqual(lines().slice(0, 9), ['cmd: cat five', 'out: one', 'cut: … 3 more lines', 'out: five', 'cmd: cat five', 'out: one', 'out: two', 'out: three', 'out: four']);
    assert.equal(lines()[9], 'cut: … 1 more line');
    assert.equal(lines().at(-1), `out: ${'ř'.repeat(91)}…`);
    assert.match(run('--check').stdout, /print what the picture shows/);
    fs.writeFileSync(path.join(root, 'five'), 'one\ntwo\nthree\nfour\nsix\n');
    const stale = run('--check');
    assert.equal(stale.status, 1);
    assert.match(stale.stderr, /line 4 is recorded as "five" and is now "six"/);
    // What it recorded is there to be kept: the same file a run without --check writes.
    run();
    assert.equal(stale.stdout, fs.readFileSync(file, 'utf8'));
    // A line too many is no recording either.
    commands({ run: 'cat wide', head: 1, tail: 0 });
    run();
    const longer = JSON.parse(fs.readFileSync(file, 'utf8'));
    longer.lines.push({ kind: 'out', text: 'by hand' });
    fs.writeFileSync(file, JSON.stringify(longer));
    assert.match(run('--check').stderr, /line 3 is recorded as "by hand"/);
    commands({ run: 'cat gone', head: 1, tail: 0 });
    assert.match(run().stderr, /'cat gone' ended with 1: .*gone/);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
