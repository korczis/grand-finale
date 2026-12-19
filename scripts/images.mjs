#!/usr/bin/env node
// The image manifest (I0401): registry/images/manifest.toml is the one source for every editorial
// photograph, its provenance, its served variants and their crops; registry/images/style.toml is
// the style contract it is made under. One schema, registry/images/manifest.schema.json, states
// the shape of both.
//
//   node scripts/images.mjs --check              validate; exit 1 with every finding
//   node scripts/images.mjs --check --reproduce  also rebuild each variant in memory and compare
//   node scripts/images.mjs --build [id...]      (re)make the variants of the named (or every
//                                                non-planned) asset from its master and rewrite
//                                                their records in the manifest
//   node scripts/images.mjs --project <file>     write the projection gf/parts/photo.html reads
//   --root <dir>                                 the root every path is relative to (default:
//                                                this checkout); the schema is always this one's
//   --manifest <file>                            the manifest, relative to the root
//
// --check refuses: a manifest or contract that breaks the schema; a variant of an unknown slot; a
// crop or focal point outside [0,1] or not following from the master; a missing alt; a missing,
// undecodable or changed file (bytes, sha256, MIME type, pixel size); a variant over its slot's
// byte budget; a ready asset without every variant its slots ask for; and a use of an asset
// (style.toml [uses]) that is unknown or not ready.

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import sharp from 'sharp';
import { parse } from 'smol-toml';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const MANIFEST = 'registry/images/manifest.toml';
export const SCHEMA = 'registry/images/manifest.schema.json';
const EPS = 0.01;

/** The schema's validators: the manifest and the style contract (always this checkout's schema). */
export function validators() {
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
  ajv.addSchema(JSON.parse(fs.readFileSync(path.join(ROOT, SCHEMA), 'utf8')), 'images');
  return { manifest: ajv.getSchema('images'), style: ajv.getSchema('images#/$defs/style') };
}

const schemaErrors = (where, errors) =>
  errors.map((e) => `${where}: schema: ${e.instancePath || '/'} ${e.message}`);

/** "16:10" -> 1.6 */
export const ratioOf = (r) => {
  const [w, h] = r.split(':').map(Number);
  return w / h;
};

const round4 = (n) => Math.round(n * 10000) / 10000;
const round6 = (n) => Math.round(n * 1e6) / 1e6;
const clamp = (n, lo, hi) => Math.min(Math.max(n, lo), hi);

/**
 * The pixels of a W x H master a variant of `ratio` shows: the largest box of that ratio, divided
 * by `zoom`, placed so that the focal point lands on `anchor`, then clamped inside the master.
 */
export function cropBox(W, H, ratio, zoom, focal, anchor) {
  let cw = W / H > ratio ? H * ratio : W;
  cw = Math.floor(cw / zoom);
  const ch = Math.min(H, Math.round(cw / ratio));
  const left = Math.round(clamp(focal.x * W - anchor.x * cw, 0, W - cw));
  const top = Math.round(clamp(focal.y * H - anchor.y * ch, 0, H - ch));
  return { left, top, width: cw, height: ch };
}

/** The normalised crop and the focal point in the variant's coordinates, as recorded. */
export function normalised(box, W, H, focal) {
  return {
    crop: { x: round6(box.left / W), y: round6(box.top / H), w: round6(box.width / W), h: round6(box.height / H) },
    focal: {
      x: round4(clamp((focal.x * W - box.left) / box.width, 0, 1)),
      y: round4(clamp((focal.y * H - box.top) / box.height, 0, 1)),
    },
  };
}

/** Every variant a slot asks for: [{ screen, width, height, zoom }]. */
export function plan(slot) {
  const r = ratioOf(slot.ratio);
  const one = (screen, zoom) => (w) => ({ screen, width: w, height: Math.round(w / r), zoom });
  return [
    ...slot.widths.map(one('any', slot.zoom)),
    ...(slot.phone_widths ?? []).map(one('phone', slot.zoom * (slot.phone_zoom ?? 1))),
  ];
}

export const variantPath = (served, asset, slot, screen, width) =>
  `${served}${asset}-${slot}${screen === 'phone' ? '-phone' : ''}-${width}.webp`;

/** The MIME type a file's first bytes declare, or null. */
export function sniff(buf) {
  if (buf.length >= 8 && buf.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]))) {
    return 'image/png';
  }
  if (buf.length >= 12 && buf.toString('latin1', 0, 4) === 'RIFF' && buf.toString('latin1', 8, 12) === 'WEBP') {
    return 'image/webp';
  }
  return null;
}

export const sha256 = (buf) => crypto.createHash('sha256').update(buf).digest('hex');

/** Encode one variant from the master's bytes. Deterministic for one sharp version. */
export async function encode(masterBuf, box, width, height, quality) {
  return sharp(masterBuf)
    .extract(box)
    .resize(width, height, { fit: 'fill', kernel: 'lanczos3' })
    .webp({ quality, effort: 6, smartSubsample: true })
    .toBuffer();
}

/** Check one recorded file against the disk; returns findings and the decoded size. */
async function checkFile(root, where, rec) {
  const abs = path.join(root, rec.path);
  if (!fs.existsSync(abs)) return [`${where}: missing file ${rec.path}`];
  const buf = fs.readFileSync(abs);
  const out = [];
  if (buf.length !== rec.bytes) out.push(`${where}: bytes ${buf.length} on disk, ${rec.bytes} recorded (${rec.path})`);
  const sum = sha256(buf);
  if (sum !== rec.sha256) out.push(`${where}: hash mismatch: ${sum} on disk, ${rec.sha256} recorded (${rec.path})`);
  const kind = sniff(buf);
  const byExt = { '.png': 'image/png', '.webp': 'image/webp' }[path.extname(rec.path)];
  if (kind !== rec.mime || byExt !== rec.mime) {
    out.push(`${where}: MIME mismatch: ${rec.mime} recorded, ${kind ?? 'unknown'} by content, ${byExt ?? 'unknown'} by extension (${rec.path})`);
  }
  try {
    const { info } = await sharp(buf).raw().toBuffer({ resolveWithObject: true });
    if (info.width !== rec.width || info.height !== rec.height) {
      out.push(`${where}: dimensions ${info.width}x${info.height} decoded, ${rec.width}x${rec.height} recorded (${rec.path})`);
    }
  } catch (e) {
    out.push(`${where}: undecodable ${rec.path}: ${e.message}`);
  }
  return out;
}

/**
 * The uses of assets under the contract's roots: [{ id, file }]. A README.md documents a folder and
 * is never a page, so a key it quotes (`photo = "fx"` in a fixture's README) is not a use.
 */
export function uses(root, style) {
  const keys = style.uses.keys.join('|');
  const re = new RegExp(`(?:^|[^A-Za-z0-9_])(?:${keys})\\s*=\\s*"([a-z0-9-]+)"`, 'gm');
  const found = [];
  const walk = (rel) => {
    const abs = path.join(root, rel);
    if (!fs.existsSync(abs)) return;
    if (fs.statSync(abs).isDirectory()) {
      for (const e of fs.readdirSync(abs).sort()) walk(path.join(rel, e));
    } else if (/\.(toml|html|md|json)$/.test(rel) && path.basename(rel) !== 'README.md') {
      for (const m of fs.readFileSync(abs, 'utf8').matchAll(re)) found.push({ id: m[1], file: rel });
    }
  };
  for (const r of style.uses.roots) walk(r);
  return found;
}

/** The manifest and the style contract it names, parsed. */
export function load(root = ROOT, file = MANIFEST) {
  const manifest = parse(fs.readFileSync(path.join(root, file), 'utf8'));
  const stylePath = typeof manifest.style === 'string' ? manifest.style : 'registry/images/style.toml';
  const style = parse(fs.readFileSync(path.join(root, stylePath), 'utf8'));
  return { manifest, style };
}

/** Every finding of --check, as strings; empty when the manifest holds. */
export async function check(root = ROOT, { manifest: file = MANIFEST, reproduce = false } = {}) {
  const MANIFEST = file;
  const v = validators();
  let manifest;
  let style;
  try {
    ({ manifest, style } = load(root, file));
  } catch (e) {
    return [`${file}: ${e.message}`];
  }
  const out = [];
  if (!v.style(style)) out.push(...schemaErrors(manifest.style, v.style.errors));
  if (!v.manifest(manifest)) out.push(...schemaErrors(file, v.manifest.errors));
  if (out.length) return out;
  const contract = `${style.id}@${style.version}`;
  const ids = new Map();
  for (const a of manifest.asset) {
    const where = `${MANIFEST} ${a.asset_id}`;
    if (ids.has(a.asset_id)) out.push(`${where}: duplicate asset_id`);
    ids.set(a.asset_id, a);
    if (a.style !== contract) out.push(`${where}: style ${a.style}, the contract is ${contract}`);
    for (const r of a.references) {
      if (!fs.existsSync(path.join(root, r))) out.push(`${where}: missing reference ${r}`);
    }
    if (a.status === 'planned') continue;
    for (const lang of ['cs', 'en']) {
      if (!a.alt[lang]?.trim()) out.push(`${where}: missing alt (${lang})`);
    }
    if (!a.master.path.startsWith(style.paths.masters)) {
      out.push(`${where}: master ${a.master.path} is not under ${style.paths.masters}`);
    }
    out.push(...(await checkFile(root, `${where} master`, a.master)));
    const masterBuf = reproduce && fs.existsSync(path.join(root, a.master.path))
      ? fs.readFileSync(path.join(root, a.master.path))
      : null;
    const seen = new Set();
    for (const [i, x] of a.variant.entries()) {
      const vw = `${where} variant ${i} (${x.slot}/${x.screen}/${x.width})`;
      const slot = style.slots[x.slot];
      if (!slot) {
        out.push(`${vw}: unknown slot '${x.slot}', the contract has ${Object.keys(style.slots).join(', ')}`);
        continue;
      }
      seen.add(`${x.slot}/${x.screen}/${x.width}`);
      if (!x.path.startsWith(style.paths.served)) out.push(`${vw}: ${x.path} is not under ${style.paths.served}`);
      if (x.crop.x + x.crop.w > 1 + 1e-6 || x.crop.y + x.crop.h > 1 + 1e-6) {
        out.push(`${vw}: crop outside [0,1]: x+w = ${round4(x.crop.x + x.crop.w)}, y+h = ${round4(x.crop.y + x.crop.h)}`);
      }
      const shown = (x.crop.w * a.master.width) / (x.crop.h * a.master.height);
      if (Math.abs(shown / (x.width / x.height) - 1) > EPS) {
        out.push(`${vw}: crop ratio ${round4(shown)} is not the variant's ${round4(x.width / x.height)}`);
      }
      if (Math.abs(shown / ratioOf(slot.ratio) - 1) > EPS) {
        out.push(`${vw}: crop ratio ${round4(shown)} is not the slot's ${slot.ratio}`);
      }
      const fx = (a.focal.x - x.crop.x) / x.crop.w;
      const fy = (a.focal.y - x.crop.y) / x.crop.h;
      if (fx < 0 || fx > 1 || fy < 0 || fy > 1) {
        out.push(`${vw}: the crop loses the focal point (${a.focal.x}, ${a.focal.y})`);
      } else if (Math.abs(fx - x.focal.x) > EPS || Math.abs(fy - x.focal.y) > EPS) {
        out.push(`${vw}: focal (${x.focal.x}, ${x.focal.y}) does not follow from the crop, expected (${round4(fx)}, ${round4(fy)})`);
      }
      if (x.bytes > slot.max_bytes) {
        out.push(`${vw}: over the byte budget: ${x.bytes} > ${slot.max_bytes} (${x.path})`);
      }
      if (x.screen === 'phone' && !(slot.phone_widths ?? []).includes(x.width)) {
        out.push(`${vw}: a phone variant of a width the slot does not offer to phones`);
      }
      const found = await checkFile(root, vw, x);
      out.push(...found);
      if (masterBuf && !found.length) {
        const box = {
          left: Math.round(x.crop.x * a.master.width),
          top: Math.round(x.crop.y * a.master.height),
          width: Math.round(x.crop.w * a.master.width),
          height: Math.round(x.crop.h * a.master.height),
        };
        const again = await encode(masterBuf, box, x.width, x.height, slot.quality);
        if (sha256(again) !== x.sha256) out.push(`${vw}: not reproducible from the master by --build (${x.path})`);
      }
    }
    if (a.status === 'ready') {
      if (a.review.verdict !== 'accepted') out.push(`${where}: ready, but its review verdict is ${a.review.verdict}`);
      for (const [name, slot] of Object.entries(style.slots)) {
        for (const p of plan(slot)) {
          if (!seen.has(`${name}/${p.screen}/${p.width}`)) {
            out.push(`${where}: ready without its ${name}/${p.screen}/${p.width} variant`);
          }
        }
      }
    }
  }
  for (const u of uses(root, style)) {
    const a = ids.get(u.id);
    if (!a) out.push(`${u.file}: uses unknown asset '${u.id}'`);
    else if (a.status !== 'ready') out.push(`${u.file}: uses asset '${u.id}' as ready, its status is ${a.status}`);
  }
  return out;
}

/** (Re)make every variant of an asset from its master; returns the new variant records. */
export async function buildAsset(root, style, a) {
  const buf = fs.readFileSync(path.join(root, a.master.path));
  const { width: W, height: H } = await sharp(buf).metadata();
  const records = [];
  for (const [name, slot] of Object.entries(style.slots)) {
    for (const p of plan(slot)) {
      const box = cropBox(W, H, ratioOf(slot.ratio), p.zoom, a.focal, slot.anchor);
      if (box.width < p.width) {
        throw new Error(`${a.asset_id}: the master (${W}x${H}) is too small for ${name}/${p.screen}/${p.width} (crop ${box.width} px wide)`);
      }
      const webp = await encode(buf, box, p.width, p.height, slot.quality);
      const rel = variantPath(style.paths.served, a.asset_id, name, p.screen, p.width);
      fs.mkdirSync(path.dirname(path.join(root, rel)), { recursive: true });
      fs.writeFileSync(path.join(root, rel), webp);
      records.push({
        slot: name,
        screen: p.screen,
        path: rel,
        mime: 'image/webp',
        width: p.width,
        height: p.height,
        bytes: webp.length,
        sha256: sha256(webp),
        ...normalised(box, W, H, a.focal),
      });
    }
  }
  return records;
}

// --- A canonical TOML writer for the manifest's own shape, so --build can rewrite it. ---------

const INLINE = new Set(['focal', 'crop']);
const multiline = (s) => s.includes('\n') && !s.includes("'''");
function scalar(v) {
  if (typeof v === 'string') return multiline(v) ? `'''\n${v}'''` : JSON.stringify(v);
  if (Array.isArray(v)) {
    const items = v.map(scalar);
    const one = `[${items.join(', ')}]`;
    return one.length <= 90 ? one : `[\n${items.map((i) => `  ${i},`).join('\n')}\n]`;
  }
  if (v && typeof v === 'object') return `{ ${Object.entries(v).map(([k, x]) => `${k} = ${scalar(x)}`).join(', ')} }`;
  return String(v);
}
const isTable = (k, v) => v && typeof v === 'object' && !Array.isArray(v) && !INLINE.has(k);
const isTables = (v) => Array.isArray(v) && v.length > 0 && v.every((x) => x && typeof x === 'object');

function table(lines, prefix, obj) {
  for (const [k, v] of Object.entries(obj)) {
    if (!isTable(k, v) && !isTables(v)) lines.push(`${k} = ${scalar(v)}`);
  }
  for (const [k, v] of Object.entries(obj)) {
    if (isTable(k, v)) {
      lines.push('', `[${prefix}${k}]`);
      table(lines, `${prefix}${k}.`, v);
    }
  }
  for (const [k, v] of Object.entries(obj)) {
    if (isTables(v)) {
      for (const item of v) {
        lines.push('', `[[${prefix}${k}]]`);
        table(lines, `${prefix}${k}.`, item);
      }
    }
  }
}

const HEADER = `# The image manifest of Grand Finale (I0401): one record per editorial photograph, with its
# provenance, its master and the variants served from it. Schema: registry/images/manifest.schema.json;
# style contract: registry/images/style.toml. Edit the asset fields, then run
# \`node scripts/images.mjs --build <asset_id>\`: it remakes the variants from the master and rewrites
# this file in its canonical form (comments other than this header are not kept).
# Coordinates are normalised to [0,1], origin top-left, x to the right, y down.`;

/** The manifest as canonical TOML. */
export function stringify(manifest) {
  const lines = [HEADER, ''];
  table(lines, '', manifest);
  return `${lines.join('\n')}\n`;
}

/** The data gf/parts/photo.html reads: per asset its words and, per slot, its sources. */
export function project(manifest, style) {
  const assets = {};
  for (const a of manifest.asset) {
    if (a.status !== 'ready') continue;
    const slots = {};
    for (const [name, slot] of Object.entries(style.slots)) {
      const of = (screen) => a.variant
        .filter((x) => x.slot === name && x.screen === screen)
        .sort((p, q) => p.width - q.width)
        .map((x) => ({ src: x.path.replace(/^site\/static\//, ''), w: x.width, h: x.height, focal: x.focal }));
      const any = of('any');
      const phone = of('phone');
      const top = any.at(-1);
      slots[name] = {
        src: top.src,
        width: top.w,
        height: top.h,
        position: `${round4(top.focal.x * 100)}% ${round4(top.focal.y * 100)}%`,
        sizes: slot.sizes,
        set: any.map(({ src, w }) => ({ src, w })),
        phone: phone.length ? { media: style.phone.media, set: phone.map(({ src, w }) => ({ src, w })) } : null,
      };
    }
    assets[a.asset_id] = { alt: a.alt, caption: a.caption, entities: a.entities, slots };
  }
  return { schema: 'grand-finale.images.projection/v1', style: `${style.id}@${style.version}`, assets };
}

export async function main(argv, log = console) {
  const opt = (name, fallback) => {
    const i = argv.indexOf(name);
    return i >= 0 ? argv[i + 1] : fallback;
  };
  const root = path.resolve(opt('--root', ROOT));
  const file = opt('--manifest', MANIFEST);
  const rest = argv.filter((a, i) => !['--root', '--manifest'].includes(a) && !['--root', '--manifest'].includes(argv[i - 1]));
  if (rest[0] === '--check') {
    const found = await check(root, { manifest: file, reproduce: rest.includes('--reproduce') });
    for (const f of found) log.error(f);
    log.log(found.length ? `images: ${found.length} finding(s) in ${file}` : `images: ${file} holds`);
    return found.length ? 1 : 0;
  }
  if (rest[0] === '--build') {
    const { manifest, style } = load(root, file);
    const only = rest.slice(1);
    for (const a of manifest.asset) {
      if (a.status === 'planned' || (only.length && !only.includes(a.asset_id))) continue;
      a.variant = await buildAsset(root, style, a);
      log.log(`images: ${a.asset_id}: ${a.variant.length} variant(s)`);
    }
    fs.writeFileSync(path.join(root, file), stringify(manifest));
    return 0;
  }
  if (rest[0] === '--project' && rest[1]) {
    const { manifest, style } = load(root, file);
    const out = path.resolve(rest[1]);
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, `${JSON.stringify(project(manifest, style), null, 2)}\n`);
    log.log(`images: wrote ${path.relative(process.cwd(), out)}`);
    return 0;
  }
  log.error('usage: images.mjs --check [--reproduce] | --build [asset_id...] | --project <file> [--root <dir>] [--manifest <file>]');
  return 2;
}

/* node:coverage ignore next 3 */
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv.slice(2));
}
