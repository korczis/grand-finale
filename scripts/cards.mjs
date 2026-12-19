#!/usr/bin/env node
// Every social card `cargo xtask cards` wrote (SVG) becomes the 1200x630 PNG a share preview
// shows: rsvg-convert draws the card, and a card that names a photograph (data-photo, data-left)
// is laid over it. A photograph as a full-colour PNG weighs up to 1 MB, and messengers drop a large
// picture that heavy, so every card is a PNG with a palette of 256 colours: a photograph weighs
// about 200 kB, a drawn card about 60. A card over MAX_BYTES or a photograph that is not there is
// refused. No picture of this site is a JPEG (owner order 2026-12-19; scripts/pictures.mjs).
//   node scripts/cards.mjs <static dir>
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import sharp from 'sharp';

const WIDTH = 1200;
const HEIGHT = 630;
export const MAX_BYTES = 300_000;
const draw = promisify(execFile);

/** The photograph a card names and where its frame begins, or null. */
export function photoOf(svg) {
  const m = /<svg data-photo="([^"]+)" data-left="(\d+)"/.exec(svg);
  return m && { file: m[1], left: Number(m[2]) };
}

/** The PNG of one card, as bytes. */
export async function render(file, dir) {
  const photo = photoOf(fs.readFileSync(file, 'utf8'));
  const { stdout: card } = await draw('rsvg-convert', ['--width', `${WIDTH}`, '--height', `${HEIGHT}`, '--format', 'png', file],
    { encoding: 'buffer', maxBuffer: 64 * 1024 * 1024 });
  const layers = [{ input: card }];
  if (photo) {
    const input = await sharp(path.join(dir, photo.file)).resize(WIDTH - photo.left, HEIGHT, { fit: 'cover' }).toBuffer();
    layers.unshift({ input, left: photo.left, top: 0 });
  }
  const blank = { create: { width: WIDTH, height: HEIGHT, channels: 3, background: '#0b1533' } };
  const full = await sharp(blank).composite(layers).png({ compressionLevel: 0 }).toBuffer();
  const png = await sharp(full).png({ palette: true, colours: 256, effort: 10, compressionLevel: 9 }).toBuffer();
  if (png.length > MAX_BYTES) throw new Error(`${file}: ${png.length} bytes, over ${MAX_BYTES}`);
  return png;
}

/** Turns every card under `<dir>/social` into its PNG and removes the SVG. Returns how many. */
export async function main(dir) {
  const social = path.join(dir, 'social');
  const queue = fs.readdirSync(social, { recursive: true }).filter((f) => f.endsWith('.svg')).sort();
  const all = queue.length;
  await Promise.all(Array.from({ length: Math.max(2, Math.floor(os.availableParallelism() / 2)) }, async () => {
    while (queue.length) {
      const svg = path.join(social, queue.shift());
      fs.writeFileSync(svg.replace(/\.svg$/, '.png'), await render(svg, dir));
      fs.rmSync(svg);
    }
  }));
  return all;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) console.log(`cards: ${await main(process.argv[2])} social card(s) rendered as PNG`);
