// One SHA-256 over a folder: every file's path and bytes, in the order of the paths, without the files
// named after the folder. Two trees with one digest are the same tree, so the site the browser walked can
// be compared with the site that is deployed (ADR 0023).
//   node scripts/tree-digest.mjs <dir> [<path in it to leave out> ...]
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export function treeDigest(dir, without = []) {
  const files = fs.readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => !e.isDirectory())
    .map((e) => path.relative(dir, path.join(e.parentPath, e.name))).sort();
  const lost = without.filter((f) => !files.includes(f));
  if (lost.length || !files.length) throw new Error(`${dir}: no ${lost.join(', ') || 'files'}`);
  const sha = (x) => createHash('sha256').update(x).digest('hex');
  const rows = files.filter((f) => !without.includes(f)).map((f) => [f, sha(fs.readFileSync(path.join(dir, f)))]);
  return sha(JSON.stringify(rows));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) console.log(treeDigest(process.argv[2], process.argv.slice(3)));
