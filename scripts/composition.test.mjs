// The composition gate (rule project.composition-is-one-component): the site passes, and each
// thing it must refuse is refused by name.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { byHand, check, COMPONENT } from './composition.mjs';

const SCRIPT = fileURLToPath(new URL('./composition.mjs', import.meta.url));
const ONE = '{% include "gf/parts/graph.html" %}';

// A site of the component and one more template.
function site(t, { html = '', component = ONE }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'composition-'));
  t.after(() => fs.rmSync(root, { recursive: true }));
  const put = (f, text) => {
    fs.mkdirSync(path.join(root, path.dirname(f)), { recursive: true });
    fs.writeFileSync(path.join(root, f), text);
  };
  if (component !== null) put(COMPONENT, component);
  put('site/templates/gf/a.html', html);
  return root;
}

test('the site shows every part and connection through the one component', () => {
  assert.deepEqual(check(), []);
});

test('a drawing, a projection and a list of parts typed by hand are found', () => {
  const found = (html) => byHand('a', html).map(([, what]) => what);
  assert.deepEqual(found('{%- include "gf/parts/graph.html" %}'), ['drawing']);
  assert.deepEqual(found('{% set g = load_data(path="static/" ~ ex.graph_src, format="json") %}'), ['projection']);
  assert.deepEqual(found('{% for n in g.nodes %}<li>{{ n.label }}</li>{% endfor %}'), ['list of parts']);
  assert.deepEqual(found('{%- for e in g.edges | filter(attribute="from", value=n.id) %}'), ['list of parts']);
  assert.deepEqual(found('<template x-for="n in graph.nodes" :key="n.id">'), ['list of parts']);
  assert.deepEqual(found('<template x-for="e in topology.edges.filter((x) => x.from === id)">'), ['list of parts']);
  // Each kind is said once, however often a template does it.
  assert.deepEqual(found(`${ONE}${ONE}{% for n in g.nodes %}{% for e in g.edges %}`), ['drawing', 'list of parts']);
});

test('what is no projection, and what a comment says, are left alone', () => {
  const found = (html) => byHand('a', html).map(([, what]) => what);
  assert.deepEqual(found(`<template x-for="(n, i) in plan ? plan.nodes : []" :key="n.id">
    {% set nav = load_data(path="static/gen/nav/sidebar." ~ lang ~ ".json") %}{% for s in ex.steps %}
    {% include "gf/parts/composition.html" %}{# {% include "gf/parts/graph.html" %} {% for n in g.nodes %} #}`), []);
});

test('a template with parts by hand is refused, and so is a component without its one drawing', (t) => {
  assert.match(check(site(t, { html: ONE })).join(), /site\/templates\/gf\/a\.html: a drawing by hand; show parts and connections through/);
  assert.deepEqual(check(site(t, { html: '{% include "gf/parts/composition.html" %}' })), []);
  assert.match(check(site(t, { component: '' })).join(), /includes gf\/parts\/graph\.html 0 times, not once/);
  assert.match(check(site(t, { component: `${ONE}${ONE}` })).join(), /2 times, not once/);
  assert.match(check(site(t, { component: null })).join(), /composition\.html: missing/);
});

test('the command says what is wrong and exits 1, or exits 0', (t) => {
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });
  const bad = run(site(t, { html: '{% for e in g.edges %}' }));
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /composition: site\/templates\/gf\/a\.html: a list of parts by hand/);
  const good = run();
  assert.equal(good.status, 0, good.stderr);
  assert.match(good.stdout, /the one component/);
});
