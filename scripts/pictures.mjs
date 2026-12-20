#!/usr/bin/env node
// No picture of this site is a JPEG (owner order 2026-12-19: "nikde nechceme jpeh, chceme png").
// Refuses a tracked or built file that is a JPEG by its name or by its first bytes, and a source or
// a built page that names one. Rule: project.every-page-has-its-own-social-card.
//   node scripts/pictures.mjs [<built site>]
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const NAMED = /[\w/-]+\.jpe?g\b|image\/jpeg/gi;
const TEXT = /\.(html|css|js|mjs|json|toml|md|rs|svg|xml|txt)$/;
// What speaks about the format and serves none: records, rules, and this check with its test.
const SPEAKS = /^(\.ai\/|scripts\/pictures(\.test)?\.mjs$)/;
// A library copied from node_modules can read and write any format; it names no picture of the site.
const LIBRARY = /(^|\/)vendor\//;

/** What is wrong with the files `rels` under `dir`. */
export function problems(dir, rels) {
  const out = [];
  for (const rel of rels.filter((r) => !SPEAKS.test(r))) {
    const bytes = fs.readFileSync(path.join(dir, rel));
    if (/\.jpe?g$/i.test(rel) || (bytes[0] === 0xff && bytes[1] === 0xd8)) out.push(`${rel} is a JPEG`);
    else if (TEXT.test(rel) && !LIBRARY.test(rel)) for (const name of new Set(bytes.toString('utf8').match(NAMED))) out.push(`${rel} names ${name}`);
  }
  return out;
}

/** The files a build wrote. */
export function built(dir) {
  return fs.readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile())
    .map((e) => path.relative(dir, path.join(e.parentPath, e.name)));
}

export function main(argv, root = ROOT) {
  const tracked = execFileSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 26 }).split('\0')
    .filter((f) => f && fs.existsSync(path.join(root, f)) && fs.statSync(path.join(root, f)).isFile());
  const found = problems(root, tracked);
  if (argv[0]) found.push(...problems(argv[0], built(argv[0])).map((p) => `${argv[0]}/${p}`));
  for (const p of found) console.error(`pictures: ${p}; a picture here is a PNG`);
  if (!found.length) console.log(`pictures: no JPEG among ${tracked.length} tracked files${argv[0] ? ' and the built site' : ''}`);
  return found.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
