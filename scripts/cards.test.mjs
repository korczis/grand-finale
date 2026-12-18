// The cards a share preview shows: a photograph lies where the card says, a drawn card stays as
// drawn, and a card too heavy or without its photograph is refused.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import sharp from 'sharp';
import { MAX_BYTES, main, photoOf, render } from './cards.mjs';

const svg = (attrs, body) => `<svg ${attrs}xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 630">${body}</svg>`;
const PHOTO = 'data-photo="img/red.webp" data-left="600" ';
const box = '<rect width="300" height="630" fill="#00ff00"/>';

async function site(cards) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-cards-'));
  fs.mkdirSync(path.join(dir, 'social/cs'), { recursive: true });
  fs.mkdirSync(path.join(dir, 'img'));
  await sharp({ create: { width: 800, height: 500, channels: 3, background: '#ff0000' } }).webp().toFile(path.join(dir, 'img/red.webp'));
  for (const [name, text] of Object.entries(cards)) fs.writeFileSync(path.join(dir, 'social/cs', name), text);
  return dir;
}
async function colour(file, left) {
  const { data } = await sharp(file).extract({ left, top: 300, width: 1, height: 1 }).raw().toBuffer({ resolveWithObject: true });
  return [...data].map((v) => (v > 128 ? 1 : 0)).join('');
}

test('a photograph fills its frame, the card lies over it and the SVG is gone', async () => {
  const dir = await site({ 'a.svg': svg(PHOTO, box), 'b.svg': svg('', box) });
  assert.equal(await main(dir), 2);
  const [a, b] = ['a.jpg', 'b.jpg'].map((f) => path.join(dir, 'social/cs', f));
  assert.deepEqual(fs.readdirSync(path.dirname(a)), ['a.jpg', 'b.jpg']);
  const { width, height, format } = await sharp(a).metadata();
  assert.deepEqual([width, height, format], [1200, 630, 'jpeg']);
  assert.deepEqual([await colour(a, 100), await colour(a, 450), await colour(a, 900)], ['010', '000', '100']);
  assert.equal(await colour(b, 900), '000');
  fs.rmSync(dir, { recursive: true });
});

test('a card without its photograph and a card too heavy are refused', async () => {
  const dir = await site({ 'a.svg': svg('data-photo="img/none.webp" data-left="0" ', box), 'c.svg': svg('data-photo="img/noise.webp" data-left="0" ', '') });
  assert.deepEqual(photoOf(svg(PHOTO, '')), { file: 'img/red.webp', left: 600 });
  await assert.rejects(render(path.join(dir, 'social/cs/a.svg'), dir), /none\.webp/);
  await sharp({ create: { width: 1200, height: 630, channels: 3, background: '#000', noise: { type: 'gaussian', mean: 128, sigma: 90 } } })
    .webp({ lossless: true }).toFile(path.join(dir, 'img/noise.webp'));
  await assert.rejects(render(path.join(dir, 'social/cs/c.svg'), dir), new RegExp(`over ${MAX_BYTES}`));
  fs.rmSync(dir, { recursive: true });
});
