// The one table (gf/parts/table.html) stands alone or in a list: a page that names neither `table_id`
// nor `t_views` gets the plain table, with nothing of a list or of a figure of parts in it, and the
// two optional inputs add exactly what they say. Zola renders the real template here.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PARTS = 'templates/gf/parts';
const COLUMNS = [
  { key: 'name', label: 'Name', align: 'start', sortable: true, facets: [] },
  { key: 'status', label: 'Status', align: 'start', sortable: true, facets: ['Built'] },
  { key: 'play', label: 'Plays', align: 'end', sortable: false, facets: [] },
];
const row = (more = {}) => ({
  data: { item: 'one' },
  cells: [
    { kind: 'link', text: 'One', sort: 'one', zero: false, href: 'one/', away: false },
    { kind: 'badge', text: 'Built', sort: 'built', zero: false },
    { kind: 'number', text: '0', sort: '0', zero: true },
  ],
  ...more,
});
const model = (more = {}) => ({ id: 'things', caption: 'Things', columns: COLUMNS, rows: [row()], tools: true, ...more });

/** What Zola makes of the table for `table`, with the optional inputs `sets`. */
function render(table, sets = '') {
  const site = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-table-part-'));
  fs.mkdirSync(path.join(site, PARTS), { recursive: true });
  fs.mkdirSync(path.join(site, 'content'));
  fs.mkdirSync(path.join(site, 'static'));
  for (const f of ['table.html', 'views.html']) fs.copyFileSync(path.join(ROOT, 'site', PARTS, f), path.join(site, PARTS, f));
  // The site's own words, without the rest of its configuration.
  const words = fs.readFileSync(path.join(ROOT, 'site/config.toml'), 'utf8').match(/^\[translations\]\n(?:(?!\[).*\n?)*/m)[0];
  fs.writeFileSync(path.join(site, 'config.toml'), `base_url = "https://example.org"\ntitle = "t"\ndefault_language = "cs"\n${words}`);
  fs.writeFileSync(path.join(site, 'static/table.json'), JSON.stringify(table));
  fs.writeFileSync(path.join(site, 'templates/index.html'),
    `{% set base = "/x/" %}{% set table = load_data(path="static/table.json", format="json") %}${sets}{% include "gf/parts/table.html" %}`);
  execFileSync('zola', ['--root', site, 'build'], { stdio: 'pipe' });
  const html = fs.readFileSync(path.join(site, 'public/index.html'), 'utf8');
  fs.rmSync(site, { recursive: true });
  return html;
}
// What only a list, or only a figure of parts, puts into the table.
const EXTRA = /data-list-view|data-twin|data-table-sort|data-look=|data-view-select|data-edge|data-locate|aria-\[current|group-target|view ===|<tr id=/;

test('without table_id and t_views the table is the plain one, under its own id', () => {
  const html = render(model());
  assert.doesNotMatch(html, EXTRA);
  assert.match(html, /id="things-table" data-table="things" x-data="gfTable\('things'\)"/);
  assert.match(html, /<div x-ref="box" class="relative overflow-x-auto" tabindex="0" role="region" aria-labelledby="things-caption">/);
  assert.match(html, /<p x-show="wide" x-cloak [^>]*data-table-wide>Tabulka je širší/);
  assert.match(html, /placeholder="Hledat v tabulce" data-table-search/);
  assert.match(html, /<span>Řádků<\/span> <b class="text-heading" x-text="shown">1<\/b>/);
  assert.match(html, /<div class="flex items-center gap-2">\s*<label for="things-f-status"/);
  assert.match(html, /sm:text-sm md:w-auto" data-table-facet="status"/);
  assert.match(html, /data-item="one"/);
  assert.match(html, /<a href="\/x\/one\/"/);
  // A short one has no tools at all.
  assert.doesNotMatch(render(model({ tools: false })), /data-table-tools|data-table-count|data-table-none/);
});

test('an empty t_views or table_id is the same as none', () => {
  assert.equal(render(model(), '{% set t_views = [] %}{% set table_id = "" %}'), render(model()));
});

test('table_id names the table on its page, and its rows are anchors when the model says so', () => {
  const html = render(model({ rows: [row({ anchor: 'one' })] }), '{% set table_id = "part" %}');
  assert.match(html, /id="part-table" data-table="part"/);
  assert.match(html, /<tr id="part-one" class="group [^"]*" data-table-row/);
  assert.match(html, /group-target:bg-brand-softer/);
});

test('t_views puts the table into a list: the switch, the sort of the cards and the words of a list', () => {
  const html = render(model(), '{% set t_views = ["cards", "table"] %}');
  for (const has of [/id="things-view-table"[^>]*data-list-view="table" data-twin/, /data-look="cards"/, /data-table-sort/,
    /placeholder="Hledat v seznamu"/, /<span>Položek<\/span>/]) assert.match(html, has);
  // A short list keeps the switch and gets nothing to search or sort with.
  const short = render(model({ tools: false }), '{% set t_views = ["cards", "table"] %}');
  assert.match(short, /data-look="table"/);
  assert.doesNotMatch(short, /data-table-search|data-table-sort|data-table-count/);
});

// An id of one long word would make the whole table wider than its page (I0431).
test('a name may break after an underscore, and is still escaped', () => {
  const named = row();
  named.cells[0] = { ...named.cells[0], text: 'inv_one_<two>' };
  assert.match(render(model({ rows: [named] })), />inv_<wbr>one_<wbr>&lt;two&gt;<\/a>/);
});
