// The digest that ties the deployed tree to the tested one: any other byte, name or file changes it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { treeDigest } from './tree-digest.mjs';

test('a tree is known by every path and byte, without what is left out by name', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-tree-'));
  const put = (f, text) => { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.writeFileSync(path.join(dir, f), text); };
  put('a/index.html', 'one'); put('b.txt', 'two');
  const [all, rest] = [treeDigest(dir), treeDigest(dir, ['b.txt'])];
  put('b.txt', 'three');
  assert.notEqual(treeDigest(dir), all);
  assert.equal(treeDigest(dir, ['b.txt']), rest);
  // A name that only starts like one left out is another file.
  put('b.txt backup', 'x');
  assert.notEqual(treeDigest(dir, ['b.txt']), rest);
  const script = fileURLToPath(new URL('./tree-digest.mjs', import.meta.url));
  assert.equal(execFileSync(process.execPath, [script, dir], { encoding: 'utf8' }).trim(), treeDigest(dir));
  assert.throws(() => treeDigest(dir, ['gone']), /no gone/);
  fs.rmSync(dir, { recursive: true });
});
