// A JPEG is refused by its name, by its bytes and where a text names one; a PNG and a record that
// only speaks about the format are not.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { built, main, problems } from './pictures.mjs';

function tree(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-pictures-'));
  for (const [rel, body] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
    fs.writeFileSync(path.join(dir, rel), body);
  }
  return dir;
}
const JPEG = Buffer.from([0xff, 0xd8, 0xff, 0xe0]);

test('a JPEG is refused by name, by its bytes and by whoever names it', () => {
  const dir = tree({
    'a.jpg': 'x', 'b.png': JPEG, 'c.html': '<img src="img/d.jpeg"><meta content="image/jpeg">',
    'ok.png': Buffer.from([0x89, 0x50]), 'ok.html': '<img src="ok.png">', 'bin.wasm': 'x.jpg', '.ai/rule.md': 'no a.jpg',
    'vendor/lib.js': 'toDataURL("image/jpeg")', 'vendor/photo.jpg': 'x',
  });
  assert.deepEqual(problems(dir, built(dir)).sort(),
    ['a.jpg is a JPEG', 'b.png is a JPEG', 'c.html names image/jpeg', 'c.html names img/d.jpeg', 'vendor/photo.jpg is a JPEG']);
  fs.rmSync(dir, { recursive: true });
});

test('the check fails on a tracked or a built JPEG and passes without one', () => {
  const root = tree({ 'a.md': 'a picture', 'public/x.html': '<p>none</p>' });
  execFileSync('git', ['init', '-q'], { cwd: root });
  execFileSync('git', ['add', 'a.md'], { cwd: root });
  const out = path.join(root, 'public');
  assert.equal(main([], root), 0);
  assert.equal(main([out], root), 0);
  fs.writeFileSync(path.join(out, 'y.png'), JPEG);
  assert.equal(main([out], root), 1);
  fs.writeFileSync(path.join(root, 'a.md'), 'see b.jpg');
  assert.equal(main([], root), 1);
  fs.rmSync(root, { recursive: true });
});
