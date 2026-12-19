// The list gate (rule project.lists-are-one-component): the site passes, and each thing it must
// refuse is refused by name.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { judge, read, typedLists } from './lists.mjs';

const SCRIPT = fileURLToPath(new URL('./lists.mjs', import.meta.url));
const TYPED = `{# a list
   typed by hand #}
<ul class="grid gap-4 sm:grid-cols-2">
  {%- for it in ex.items %}
  <li><a href="{{ base }}{{ it.path }}">{{ it.title }}</a></li>
  {%- endfor %}
</ul>`;

// A site of one template, with the listed exceptions.
function site(t, { html, list = '' }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'lists-'));
  t.after(() => fs.rmSync(root, { recursive: true }));
  for (const [f, text] of [['site/templates/gf/a.html', html], ['registry/lists.toml', list]]) {
    fs.mkdirSync(path.join(root, path.dirname(f)), { recursive: true });
    fs.writeFileSync(path.join(root, f), text);
  }
  return root;
}

test('the site draws every index with the one list, beside its listed exceptions', () => {
  const { templates, exempt } = read();
  assert.deepEqual(judge(templates, exempt), []);
});

test('a grid whose loop links each item to its page is a list typed by hand, found at its line', () => {
  assert.deepEqual(typedLists(TYPED), [3]);
  // Two in one template, one nested in the other's item: both are found.
  assert.deepEqual(typedLists(`${TYPED}\n<ol class="grid">{% for x in xs %}<li><ol class="grid"><li></li></ol><a href="{{ base }}{{ x.path }}"></a></li>{% endfor %}</ol>`), [3, 8]);
});

test('a list that is no grid, has no loop, links elsewhere or uses the item component is none', () => {
  assert.deepEqual(typedLists(TYPED.replace('class="grid gap-4 sm:grid-cols-2"', 'class="flex gap-4"')), []);
  assert.deepEqual(typedLists('<ul class="grid"><li><a href="{{ base }}{{ it.path }}"></a></li></ul>'), []);
  assert.deepEqual(typedLists(TYPED.replace('{{ it.path }}', '{{ it.source }}')), []);
  assert.deepEqual(typedLists(TYPED.replace('<a href="{{ base }}{{ it.path }}">{{ it.title }}</a>', '<a href="{{ base }}{{ it.path }}"></a>{% include "gf/parts/list_item.html" %}')), []);
  // A list inside a comment is none either, and an unclosed one is read to the end of the file.
  assert.deepEqual(typedLists(`{# ${TYPED.split('\n').slice(2).join('\n')} #}`), []);
  assert.deepEqual(typedLists(TYPED.replace('</ul>', '')), [3]);
});

test('the component itself may draw lists', () => {
  assert.deepEqual(judge({ 'gf/parts/collection.html': TYPED, 'gf/parts/list_item.html': TYPED }, {}), []);
});

test('a typed list is refused unless listed, a listed one that went is refused, and so is a reason left out', () => {
  assert.match(judge({ 'gf/a.html': TYPED }, {})[0], /gf\/a\.html: 1 list\(s\) typed by hand at line\(s\) 3, 0 allowed/);
  assert.deepEqual(judge({ 'gf/a.html': TYPED }, { 'gf/a.html': { lists: 1, because: 'A reason.' } }), []);
  assert.match(judge({ 'gf/a.html': '' }, { 'gf/a.html': { lists: 1, because: 'A reason.' } })[0], /allowed 1 list\(s\) and holds 0; lower the number/);
  assert.match(judge({ 'gf/a.html': TYPED }, { 'gf/a.html': { lists: 1, because: ' ' } })[0], /gives no reason/);
  assert.match(judge({}, { 'gf/b.html': { lists: 1, because: 'A reason.' } })[0], /gf\/b\.html does not exist/);
});

test('the command passes a clean site, names what it refuses and exits 1', (t) => {
  const clean = site(t, { html: '<p></p>' });
  const ok = spawnSync(process.execPath, [SCRIPT], { cwd: clean, encoding: 'utf8', env: { ...process.env, GF_LISTS_ROOT: clean } });
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(ok.stdout, /every index is the one list; 0 typed list\(s\) left/);
  const bad = site(t, { html: TYPED });
  const no = spawnSync(process.execPath, [SCRIPT], { cwd: bad, encoding: 'utf8', env: { ...process.env, GF_LISTS_ROOT: bad } });
  assert.equal(no.status, 1);
  assert.match(no.stderr, /lists: gf\/a\.html: 1 list\(s\) typed by hand/);
  const listed = site(t, { html: TYPED, list: '[[exempt]]\nfile = "gf/a.html"\nlists = 1\nbecause = "A reason."\n' });
  const kept = spawnSync(process.execPath, [SCRIPT], { cwd: listed, encoding: 'utf8', env: { ...process.env, GF_LISTS_ROOT: listed } });
  assert.equal(kept.status, 0, kept.stderr);
  assert.match(kept.stdout, /1 typed list\(s\) left/);
});
