// Tests of scripts/images.mjs (I0401): every kind of broken record in scripts/fixtures/images/ is
// refused for its own reason, the valid fixture holds and reproduces, and the crop, the canonical
// TOML and the projection gf/parts/photo.html reads are what they claim.
//
//   node --test scripts/images.test.mjs

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { parse } from 'smol-toml';
import {
  ROOT, check, cropBox, load, main, normalised, plan, project, ratioOf, sniff, stringify, uses,
} from './images.mjs';

const FX = path.join(ROOT, 'scripts/fixtures/images');
const quiet = () => {
  const said = { log: [], error: [] };
  return { said, log: { log: (s) => said.log.push(s), error: (s) => said.error.push(s) } };
};

test('the valid fixture holds, and its variants are reproducible from the master', async () => {
  assert.deepEqual(await check(FX, { manifest: 'valid.manifest.toml', reproduce: true }), []);
});

// One fixture per kind of refusal the brief names, and the words its finding must carry.
const REFUSED = {
  'invalid-schema': /schema: \/asset\/0\/fictional must be equal to constant/,
  'unknown-slot': /unknown slot 'banner'/,
  'crop-outside': /crop outside \[0,1\]: x\+w = 1\.5/,
  'focal-outside': /schema: \/asset\/0\/focal\/x must be <= 1/,
  'missing-alt': /schema: \/asset\/0\/alt must have required property 'en'/,
  'hash-mismatch': /hash mismatch/,
  'mime-mismatch': /MIME mismatch: image\/webp recorded, image\/png by content/,
  dimensions: /dimensions 64x40 decoded, 64x41 recorded/,
  undecodable: /undecodable files\/v-broken\.webp/,
  'missing-file': /missing file files\/v-gone\.webp/,
  'not-ready-used': /uses\/page\.toml: uses asset 'fx' as ready, its status is reviewed/,
  'over-budget': /over the byte budget: \d+ > 1000/,
};

for (const [name, finding] of Object.entries(REFUSED)) {
  test(`a fixture with ${name} is refused`, async () => {
    const found = await check(FX, { manifest: `${name}.manifest.toml` });
    assert.ok(found.some((f) => finding.test(f)), `${name}: ${found.join('\n')}`);
  });
}

test('every fixture file is one of the refused kinds or the valid one', () => {
  const cases = fs.readdirSync(FX).filter((f) => f.endsWith('.manifest.toml')).map((f) => f.replace('.manifest.toml', ''));
  assert.deepEqual(cases.sort(), [...Object.keys(REFUSED), 'valid'].sort());
});

/** A copy of the fixture folder in a temporary directory, with the valid manifest changed. */
function variantOf(change, { style } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-images-'));
  fs.cpSync(FX, dir, { recursive: true });
  const m = parse(fs.readFileSync(path.join(FX, 'valid.manifest.toml'), 'utf8'));
  change(m);
  fs.writeFileSync(path.join(dir, 'valid.manifest.toml'), stringify(m));
  if (style) fs.writeFileSync(path.join(dir, 'style.toml'), style(fs.readFileSync(path.join(FX, 'style.toml'), 'utf8')));
  return dir;
}
const findings = (dir, opts = {}) => check(dir, { manifest: 'valid.manifest.toml', ...opts });

test('the canonical TOML round-trips the valid fixture', () => {
  const text = fs.readFileSync(path.join(FX, 'valid.manifest.toml'), 'utf8');
  assert.equal(stringify(parse(text)), text);
});

test('a duplicate asset, a foreign style, a missing reference and a misplaced master are refused', async () => {
  const dir = variantOf((m) => {
    m.asset[0].style = 'other@2';
    m.asset[0].references.push('files/nowhere.png');
    m.asset[0].master.path = 'elsewhere/m-fx.png';
    m.asset.push(structuredClone(m.asset[0]));
  });
  const found = (await findings(dir)).join('\n');
  assert.match(found, /duplicate asset_id/);
  assert.match(found, /style other@2, the contract is fixture@1/);
  assert.match(found, /missing reference files\/nowhere\.png/);
  assert.match(found, /master elsewhere\/m-fx\.png is not under files\/m-/);
});

test('a variant outside the served folder, a lost or drifted focal point and a wrong ratio are refused', async () => {
  const dir = variantOf((m) => {
    const [hero, phone, card] = m.asset[0].variant;
    hero.focal = { x: 0.1, y: 0.4 };
    phone.crop = { x: 0, y: 0, w: 0.2, h: 0.2 };
    card.path = 'files/elsewhere.webp';
  });
  const found = (await findings(dir)).join('\n');
  assert.match(found, /focal \(0\.1, 0\.4\) does not follow from the crop/);
  assert.match(found, /the crop loses the focal point/);
  assert.match(found, /crop ratio 1\.6 is not the variant's 1\.3333/);
  assert.match(found, /crop ratio 1\.6 is not the slot's 4:3/);
  assert.match(found, /files\/elsewhere\.webp is not under files\/v-/);
});

test('a phone variant of a width the slot does not offer to phones is refused', async () => {
  const dir = variantOf((m) => {
    m.asset[0].variant[2].screen = 'phone';
  });
  assert.match((await findings(dir)).join('\n'), /a phone variant of a width the slot does not offer to phones/);
});

test('a variant that --build would not make is refused under --reproduce', async () => {
  const dir = variantOf(() => {}, { style: (s) => s.replace(/quality = 76\n\n\[slots\.card\]/, 'quality = 40\n\n[slots.card]') });
  assert.match((await findings(dir, { reproduce: true })).join('\n'), /variant 0 \(hero\/any\/96\): not reproducible/);
});

test('a ready asset needs an accepted review, a non-empty alt and every variant of its slots', async () => {
  const dir = variantOf((m) => {
    m.asset[0].review.verdict = 'pending';
    m.asset[0].alt.cs = ' '.repeat(24);
    m.asset[0].variant.pop();
  });
  const found = (await findings(dir)).join('\n');
  assert.match(found, /ready, but its review verdict is pending/);
  assert.match(found, /missing alt \(cs\)/);
  assert.match(found, /ready without its card\/any\/64 variant/);
});

test('a planned asset needs no files, and a use of an unknown asset is refused', async () => {
  const dir = variantOf((m) => {
    const a = m.asset[0];
    m.asset[0] = { asset_id: 'later', entities: a.entities, kind: a.kind, fictional: true, style: a.style, status: 'planned', references: a.references, prompt: a.prompt, negative: a.negative };
  }, { style: (s) => s.replace('roots = ["no-uses-here"]', 'roots = ["uses"]') });
  assert.deepEqual(await findings(dir), ["uses/page.toml: uses unknown asset 'fx'"]);
});

test('a manifest that does not parse is reported, not thrown', async () => {
  const dir = variantOf(() => {});
  fs.writeFileSync(path.join(dir, 'valid.manifest.toml'), 'schema = ');
  const found = await findings(dir);
  assert.equal(found.length, 1);
  assert.match(found[0], /^valid\.manifest\.toml: /);
});

test('a style contract that breaks the schema is refused', async () => {
  const dir = variantOf(() => {}, { style: (s) => s.replace('version = 1', 'version = 0') });
  assert.match((await findings(dir)).join('\n'), /style\.toml: schema: \/version must be >= 1/);
});

test('uses are found by key, in every root and file kind the contract names', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-uses-'));
  fs.mkdirSync(path.join(dir, 'r/sub'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'r/a.toml'), 'photo = "one"\nnot_photo = "no"\n');
  fs.writeFileSync(path.join(dir, 'r/sub/b.html'), '{% set photo_id = "two" %}');
  fs.writeFileSync(path.join(dir, 'r/c.txt'), 'photo = "ignored"');
  const style = { uses: { roots: ['r', 'absent'], keys: ['photo', 'photo_id'] } };
  assert.deepEqual(uses(dir, style), [{ id: 'one', file: 'r/a.toml' }, { id: 'two', file: 'r/sub/b.html' }]);
});

test('a crop keeps the ratio, places the focal point on the anchor and stays inside the master', () => {
  const box = cropBox(1586, 992, ratioOf('4:3'), 1, { x: 0.55, y: 0.4 }, { x: 0.5, y: 0.45 });
  assert.deepEqual(box, { left: 211, top: 0, width: 1322, height: 992 });
  const edge = cropBox(1586, 992, ratioOf('20:21'), 1, { x: 0.95, y: 0.4 }, { x: 0.62, y: 0.42 });
  assert.equal(edge.left + edge.width, 1586);
  const tall = cropBox(1000, 2000, ratioOf('16:10'), 1, { x: 0.5, y: 0.5 }, { x: 0.5, y: 0.5 });
  assert.deepEqual(tall, { left: 0, top: 688, width: 1000, height: 625 });
  const n = normalised(box, 1586, 992, { x: 0.55, y: 0.4 });
  assert.ok(Math.abs(n.focal.x - 0.5) < 0.001);
  assert.equal(n.crop.h, 1);
});

test('a slot plans its widths for every screen and its phone widths with the tighter crop', () => {
  const slot = { ratio: '4:3', widths: [960, 1280], phone_widths: [480], phone_zoom: 1.12, zoom: 1 };
  assert.deepEqual(plan(slot), [
    { screen: 'any', width: 960, height: 720, zoom: 1 },
    { screen: 'any', width: 1280, height: 960, zoom: 1 },
    { screen: 'phone', width: 480, height: 360, zoom: 1.12 },
  ]);
  assert.deepEqual(plan({ ratio: '16:10', widths: [64], zoom: 1.25 }), [{ screen: 'any', width: 64, height: 40, zoom: 1.25 }]);
});

test('MIME types are read from the content', () => {
  assert.equal(sniff(fs.readFileSync(path.join(FX, 'files/m-fx.png'))), 'image/png');
  assert.equal(sniff(fs.readFileSync(path.join(FX, 'files/v-fx-card-64.webp'))), 'image/webp');
  assert.equal(sniff(Buffer.from('GIF89a')), null);
});

test('the projection gives each ready asset its sources per slot, phones their own', () => {
  const { manifest, style } = load(FX, 'valid.manifest.toml');
  manifest.asset.push({ ...manifest.asset[0], asset_id: 'not-yet', status: 'reviewed' });
  const p = project(manifest, style);
  assert.deepEqual(Object.keys(p.assets), ['fx']);
  const { hero, card } = p.assets.fx.slots;
  assert.equal(hero.src, 'files/v-fx-hero-96.webp');
  assert.deepEqual(hero.phone, { media: '(max-width: 639px)', set: [{ src: 'files/v-fx-hero-phone-48.webp', w: 48 }] });
  assert.equal(hero.position, '51.88% 40%');
  assert.equal(card.phone, null);
  assert.equal(p.assets.fx.alt.en, "Synthetic coloured blocks for the validator's test data.");
});

test('a master too small for a slot is refused by --build', async () => {
  const dir = variantOf(() => {}, { style: (s) => s.replace('widths = [64]', 'widths = [64, 400]') });
  await assert.rejects(main(['--build', '--root', dir, '--manifest', 'valid.manifest.toml'], quiet().log), /too small for card\/any\/400/);
});

test('the command line checks, builds, projects and explains itself', async () => {
  const dir = variantOf((m) => {
    m.asset.push({ asset_id: 'later', entities: ['x'], kind: 'photograph', fictional: true, style: 'fixture@1', status: 'planned', references: [], prompt: 'A prompt that is long enough to pass the schema check.', negative: 'nothing of this kind' });
  });
  const ok = quiet();
  assert.equal(await main(['--check', '--root', dir, '--manifest', 'valid.manifest.toml'], ok.log), 0);
  assert.deepEqual(ok.said.log, ['images: valid.manifest.toml holds']);
  const built = quiet();
  assert.equal(await main(['--build', 'fx', '--root', dir, '--manifest', 'valid.manifest.toml'], built.log), 0);
  assert.deepEqual(built.said.log, ['images: fx: 3 variant(s)']);
  assert.equal(await main(['--build', 'other', '--root', dir, '--manifest', 'valid.manifest.toml'], quiet().log), 0);
  const out = path.join(dir, 'out/images.json');
  assert.equal(await main(['--project', out, '--root', dir, '--manifest', 'valid.manifest.toml'], quiet().log), 0);
  assert.deepEqual(Object.keys(JSON.parse(fs.readFileSync(out, 'utf8')).assets), ['fx']);
  const bad = quiet();
  assert.equal(await main(['--check', '--root', FX, '--manifest', 'missing-file.manifest.toml'], bad.log), 1);
  assert.match(bad.said.log[0], /1 finding\(s\) in missing-file\.manifest\.toml/);
  const usage = quiet();
  assert.equal(await main([], usage.log), 2);
  assert.match(usage.said.error[0], /^usage: /);
});

test('the repository manifest holds', async () => {
  assert.deepEqual(await check(ROOT), []);
});

test('gf/parts/photo.html renders the projection: phone source, srcset, size, position, priority', () => {
  const site = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-photo-part-'));
  fs.mkdirSync(path.join(site, 'templates/gf/parts'), { recursive: true });
  fs.mkdirSync(path.join(site, 'static/data'), { recursive: true });
  fs.mkdirSync(path.join(site, 'content'));
  fs.copyFileSync(path.join(ROOT, 'site/templates/gf/parts/photo.html'), path.join(site, 'templates/gf/parts/photo.html'));
  const { manifest, style } = load(FX, 'valid.manifest.toml');
  fs.writeFileSync(path.join(site, 'static/data/images.json'), JSON.stringify(project(manifest, style)));
  fs.writeFileSync(path.join(site, 'config.toml'), 'base_url = "https://example.org/x"\ntitle = "t"\n');
  const page = (id) => `{% set base = "/x/" %}{% set lang = "cs" %}
{% set photo_id = "${id}" %}{% set photo_slot = "hero" %}{% set photo_first = true %}{% include "gf/parts/photo.html" %}
{% set photo_slot = "card" %}{% set photo_first = false %}{% set photo_decorative = true %}{% include "gf/parts/photo.html" %}`;
  fs.writeFileSync(path.join(site, 'templates/index.html'), page('fx'));
  execFileSync('zola', ['--root', site, 'build'], { stdio: 'pipe' });
  const html = fs.readFileSync(path.join(site, 'public/index.html'), 'utf8');
  const [hero, card] = html.split('</picture>');
  assert.match(hero, /<source media="\(max-width: 639px\)" srcset="\/x\/files\/v-fx-hero-phone-48\.webp 48w" sizes="96px" type="image\/webp">/);
  assert.match(hero, /src="\/x\/files\/v-fx-hero-96\.webp" srcset="\/x\/files\/v-fx-hero-96\.webp 96w" sizes="96px" width="96" height="72"/);
  assert.match(hero, /alt="Syntetické barevné bloky pro testovací data validátoru\."/);
  assert.match(hero, /style="object-position: 51\.88% 40%" fetchpriority="high"/);
  assert.doesNotMatch(hero, /loading="lazy"/);
  assert.doesNotMatch(card, /<source/);
  assert.match(card, /alt="" aria-hidden="true"/);
  assert.match(card, /loading="lazy"/);
  assert.doesNotMatch(card, /fetchpriority/);
  // An id the projection does not carry (not ready, or unknown) stops the build.
  fs.writeFileSync(path.join(site, 'templates/index.html'), page('nope'));
  assert.throws(() => execFileSync('zola', ['--root', site, 'build'], { stdio: 'pipe' }));
});
