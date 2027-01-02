// A program is fed from a file, which always ends, and a call that does not end is stopped by name
// (I0538): twice a command line waited for ever for the end of its input in scripts/parity.test.mjs.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fed } from './fed.mjs';

const node = (code, input, options) => fed(process.execPath, ['-e', code], input, options);

test('the input comes whole from a file, and no socket stands between', () => {
  const input = 'ř'.repeat(200_000);
  const ran = node("const fs = require('fs'); process.stderr.write(String(fs.fstatSync(0).isFile())); process.stdout.write(fs.readFileSync(0))", input);
  assert.deepEqual([ran.status, ran.stderr, ran.stdout === input], [0, 'true', true]);
  // Bytes stay bytes, and the caller reads the exit code itself unless it asks for a strict run.
  assert.deepEqual(node('process.stdout.write(require("fs").readFileSync(0))', Buffer.from([0, 255]), { encoding: 'buffer' }).stdout, Buffer.from([0, 255]));
  assert.equal(node('process.exit(3)', '').status, 3);
  assert.throws(() => node('console.error("why"); process.exit(3)', '', { strict: true }), /exit 3: node -e .*\nwhy/s);
});

test('a call without an end is stopped and named, and one that cannot start too', () => {
  assert.throws(() => node('setInterval(() => {}, 1000)', '', { timeout: 500 }), /no end within 0\.5 s: node -e setInterval/);
  assert.throws(() => fed('no-such-program', ['tool', 'call'], ''), /ENOENT: no-such-program tool call/);
  // A file that cannot be written is an error of its own.
  assert.throws(() => fed('cat', [], 7), /must be of type string/);
});

// What a program reads is given to it by fed() alone, so none of them can wait on a socket.
test('no script hands spawnSync an input of its own', () => {
  const scripts = import.meta.dirname;
  const own = fs.readdirSync(scripts).filter((f) => f.endsWith('.mjs'))
    .filter((f) => fs.readFileSync(path.join(scripts, f), 'utf8').split('\n').some((l) => /(spawnSync|execFileSync|execSync)\(/.test(l) && /[{,] *input\b/.test(l)));
  assert.deepEqual(own, []);
});
