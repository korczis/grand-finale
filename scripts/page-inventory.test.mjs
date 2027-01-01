// node --test scripts/page-inventory.test.mjs: the page inventory on planted sites, each defect alone.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { PRIORITY, REPAIR, bar, covered, decode, depths, inventory, journeys, measure, readRecords, refusals, relations, summary, textOf, untranslated } from './page-inventory.mjs';

const SITE = 'https://x.test/s/';
const policy = { min_in: 1, min_out: 1, exempt: {} };
const LANGS = ['cs', 'en'];
const pathOf = (id, lang) => `${lang === 'en' ? 'en/' : ''}${id ? `things/${id}/` : ''}`;

// A healthy site of a home page and three rules, in both languages, every page linking every other
// and its navigation linking its counterpart.
// `edit` plants one defect: it may change a page's html parts or a record before they are built.
function site(edit = () => {}) {
  const records = new Map();
  const pages = new Map();
  const ids = ['', 'a', 'b', 'c'];
  for (const lang of LANGS) {
    for (const id of ids) {
      const others = ids.filter((o) => o !== id);
      const spec = {
        id, lang, main: (id ? `<img src="gen/${id}.svg" alt="${lang}">` : '') + others.map((o) => `<a href="${SITE}${pathOf(o, lang)}">${o || 'home'}</a>`).join(''),
        head: '', h1: `<h1>${lang} ${id || 'home'}</h1>`, title: `${lang} title ${id}`, description: `${lang} description ${id}`,
        canonical: `${SITE}${pathOf(id, lang)}`, card: `${SITE}card.png`, ld: '<script type="application/ld+json">{}</script>',
        alternates: LANGS.map((l) => `<link rel="alternate" hreflang="${l}" href="${SITE}${pathOf(id, l)}">`).join(''),
        record: true, page: true,
        extra: { kind: id ? 'rule' : 'home', ...(id ? { id } : {}), lang, path: pathOf(id, lang), related: others.filter(Boolean).map((o) => ({ id: o, path: pathOf(o, lang) })) },
      };
      edit(spec);
      if (spec.record) records.set(spec.extra.path, { file: `${lang}-${id || 'home'}.md`, front: { title: spec.title, description: spec.description, template: 'gf/rule.html', extra: spec.extra } });
      if (spec.page) {
        pages.set(`${SITE}${pathOf(id, lang)}`, `<html><head><title>${spec.title}</title><meta name="description" content="${spec.description}">`
          + `<link rel="canonical" href="${spec.canonical}">${spec.alternates}<meta property="og:image" content="${spec.card}">${spec.ld}${spec.head}</head>`
          + `<body><nav>${LANGS.map((l) => `<a href="${SITE}${pathOf(id, l)}">${l}</a>`).join('')}</nav><main>${spec.h1}${spec.main}</main></body></html>`);
      }
    }
  }
  return { records, pages, site: SITE, policy, specs: { 'things.spec.mjs': 'page.goto(`${BASE}things/a/`); page.goto(`${BASE}en/things/a/`)' }, exists: (rel) => rel === 'card.png' || pages.has(SITE + rel) };
}
const findings = (edit, entity = 'rule:a') => inventory(site(edit)).rows.find((r) => r.entity === entity).findings;
const on = (id, lang, change) => (spec) => { if (spec.id === id && (!lang || spec.lang === lang)) change(spec); };
const classes = (list) => [...new Set(list.map((f) => f.class))];

test('a healthy site is sufficient everywhere and refuses nothing', () => {
  const { rows, unrecorded, journeys: walks } = inventory(site());
  assert.equal(rows.length, 4);
  assert.deepEqual(rows.flatMap((r) => r.findings), []);
  assert.deepEqual(rows.map((r) => r.verdict), Array(4).fill(['sufficient']));
  assert.equal(rows[0].priority, null);
  assert.deepEqual(walks, []);
  assert.deepEqual(refusals({ rows, journeys: walks }), []);
  assert.deepEqual(unrecorded, []);
  const a = rows.find((r) => r.entity === 'rule:a');
  assert.deepEqual(a.pages.cs.relations.map((r) => r.to), ['rule:b', 'rule:c']);
  assert.deepEqual(a.pages.cs.one_way, []);
  assert.deepEqual(a.pages.en.tests, ['things.spec.mjs']);
  assert.equal(a.pages.cs.depth, 1);
});

test('text, entities and attributes are read as a reader sees them', () => {
  assert.equal(decode('a &amp; b &lt;&#39;'), "a & b <'");
  assert.equal(textOf('<p>one</p><script>no</script> two&nbsp;three'), 'one two three');
});

test('a page is measured: visuals with their alt, components, disclosures', () => {
  const m = measure('<title>T</title><main><h1>x</h1><img src="a.svg" alt=""><img src="b.svg"><svg role="img" aria-label="plan"></svg><svg role="img"></svg>'
    + '<svg aria-hidden="true"></svg><figure data-graph="g.json" aria-label="graph"></figure>'
    + `<figure x-data="gfGraph('h.json', 'node')" data-graph="h.json"></figure><figure></figure>`
    + '<div x-data="gfSim(1)"></div><details></details></main><img src="outside.png">');
  assert.deepEqual(m.visuals.map((v) => [v.type, v.source, v.alt]), [
    ['img', 'a.svg', ''], ['img', 'b.svg', null], ['svg', 'inline', 'plan'], ['svg', 'inline', '(labelled inside)'],
    ['graph', 'g.json', 'graph'], ['graph', 'h.json#node', '(text version)']]);
  assert.deepEqual([m.components, m.disclosures, m.h1, m.description, m.canonical, m.json_ld], [['gfGraph', 'gfSim'], 1, 1, null, null, 0]);
});

test('typed relations skip the crumbs and links out, and are named by their field', () => {
  assert.deepEqual(relations({
    crumbs: [{ path: 'no/' }], adr: { path: 'adrs/1.md', url: 'https://f.test/' }, sim_path: 'sim/', use_path: 3,
    rules: [{ path: 'r/', steps: [{ path: 'deep/' }] }, { path: 'r/' }],
  }), [{ type: 'sim', path: 'sim/' }, { type: 'rules', path: 'r/' }, { type: 'rules', path: 'deep/' }]);
});

test('broken: relations, links, fragments, cards and pages that lead nowhere', () => {
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.extra.rules = [{ path: 'gone/' }]; })).filter((f) => f.class === 'broken'),
    [{ class: 'broken', lang: 'cs', detail: 'relation rules -> gone/' }]);
  // A relation may name a moment on its page; only the page has to be there.
  const step = (to) => findings(on('a', 'cs', (s) => { s.extra.proof = { path: `${to}?step=4#s4` }; })).filter((f) => f.class === 'broken').map((f) => f.detail);
  assert.deepEqual(step(pathOf('b', 'cs')), []);
  assert.deepEqual(step('gone/'), ['relation proof -> gone/?step=4#s4']);
  const links = `<a href="${SITE}gone/">x</a><a href="#nope">x</a><a href="#yes">x</a><p id="yes"></p><a href="http://[bad">x</a><a>x</a><a href="https://other.test/">x</a><a href="${SITE}card.png">x</a>`;
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.main += links; })).map((f) => f.detail),
    [`link ${SITE}gone/`, 'fragment #nope', 'link http://[bad']);
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.card = `${SITE}lost.png`; })).map((f) => f.detail), [`social card ${SITE}lost.png`]);
  const result = inventory(site(on('a', 'cs', (s) => { s.page = false; })));
  assert.ok(refusals(result).includes('rule:a (cs): cs-a.md is not in the built sitemap'));
});

test('missing: the other language, the H1, the metadata', () => {
  assert.ok(findings(on('a', 'en', (s) => { s.record = false; })).some((f) => f.class === 'missing' && f.detail === 'no page in this language'));
  const bare = findings(on('a', 'cs', (s) => { Object.assign(s, { title: '', canonical: '', card: '', h1: '', ld: '', alternates: '' }); }));
  assert.deepEqual(bare.filter((f) => f.class === 'missing').map((f) => f.detail),
    ['title', 'canonical', 'og_image', 'one H1 (has 0)', 'JSON-LD', 'hreflang cs', 'hreflang en']);
});

test('missing and redundant visuals: an entity page shows one of its own', () => {
  assert.deepEqual(findings(on('a', null, (s) => { s.main = s.main.replace(/<img[^>]*>/, ''); })).map((f) => [f.class, f.detail]),
    [['missing', 'a visual or a component'], ['missing', 'a visual or a component']]);
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.main = s.main.replace('gen/a.svg', '/s/gen/b.svg'); })), []);
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.main = s.main.replace('gen/a.svg', 'gen/b.svg'); })),
    [{ class: 'redundant', lang: 'cs', detail: 'visual gen/b.svg also shown by rule:b' }]);
  const plan = (focus, sim) => (s) => {
    if (!['a', 'b'].includes(s.id)) return;
    if (sim) s.extra.sim = { scenario: s.id };
    s.main += `<figure x-data="gfGraph('p.json', '${focus ? s.id : ''}', 0, false)" data-graph="p"></figure>`;
  };
  const shared = (edit) => findings(edit).filter((f) => f.class === 'redundant' && f.lang === 'cs').map((f) => f.detail);
  assert.deepEqual(shared(plan(false, false)), ['visual p also shown by rule:b']);
  assert.deepEqual(shared(plan(true, false)), []);
  assert.deepEqual(shared(plan(false, true)), []);
});

test('misleading: a status the page does not show', () => {
  const status = (shown) => on('a', null, (s) => { s.extra.status_label = 'simulated'; if (shown) s.main += '<b>simulated</b>'; });
  assert.deepEqual(classes(findings(status(false))), ['misleading']);
  assert.deepEqual(findings(status(true)), []);
});

test('inconsistent: the languages differ, or the Czech page shows English', () => {
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.main += '<img src="x" alt="y">'; })).map((f) => f.detail), ['visuals differ']);
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.extra.related.pop(); })).map((f) => f.detail), ['relations differ']);
  const label = on('a', null, (s) => { s.extra.nodes = [{ id: 'the id of it', label: 'Every 14 days' }]; s.main += '<b>Every 14 days</b>'; });
  assert.deepEqual(findings(label).map((f) => f.detail), ['left in English: "Every 14 days"']);
  const trace = on('a', null, (s) => { s.extra.nodes = [{ label: 'Every 14 days' }]; s.main += '<details class="x" data-engineers><b>Every 14 days</b></details>'; });
  assert.deepEqual(findings(trace), []);
  const field = on('a', null, (s) => { s.extra.nodes = [{ label: 'Every 14 days' }]; s.main += '<textarea rows="8">{"label": "Every 14 days"}</textarea>'; });
  assert.deepEqual(findings(field), []);
  assert.deepEqual(findings(on('a', null, (s) => { s.main += '<svg role="img" aria-label="plan graph"></svg>'; })).map((f) => f.detail),
    ['visual named the same in both languages: "plan graph"']);
  assert.deepEqual(untranslated({ a: 'Grand Finale', b: 'the plan', c: 'word' }, { a: 'Grand Finale', b: 'the plan', c: 'word' }, 'Grand Finale word'), []);
});

test('disconnected: under the floor, and unreachable from the home page', () => {
  const alone = (s) => { if (s.id === 'a') s.main = '<img src="gen/a.svg" alt="">'; else s.main = s.main.replace(/<a [^>]*things\/a\/">a<\/a>/, ''); };
  assert.deepEqual(findings(alone).filter((f) => f.lang === 'cs').map((f) => f.detail), ['0 in, 0 out (floor 1/1)', 'unreachable from the home page']);
  assert.ok(refusals(inventory(site(alone))).includes('rule:a (cs): unreachable from the home page'));
  assert.equal(depths(site(alone).pages, SITE).has(`${SITE}things/a/`), false);
});

test('a relation the target does not return is listed as one-way', () => {
  const s = site((x) => { if (x.id === 'b') x.main = x.main.replace(/<a [^>]*things\/a\/">a<\/a>/, ''); });
  assert.deepEqual(inventory(s).rows.find((r) => r.entity === 'rule:a').pages.cs.one_way, ['rule:b']);
});

test('inaccessible, redundant, non-interactive and untested', () => {
  assert.deepEqual(classes(findings(on('a', null, (s) => { s.main += '<img src="x.svg">'; }))), ['inaccessible']);
  assert.deepEqual(findings(on('a', 'cs', (s) => { s.title = 'cs title b'; })), [{ class: 'redundant', lang: 'cs', detail: 'title shared with things/b/' }]);
  const trace = (html) => on('a', null, (s) => { s.extra.steps = [{ engine_rule: 'schedule.due' }]; s.main += html; });
  assert.deepEqual(classes(findings(trace(''))), ['non-interactive']);
  assert.deepEqual(findings(trace('<div x-data="gfSim(1)"></div>')), []);
  const s = { ...site(on('a', null, (x) => { x.main += '<div x-data="gfSim(1)"></div>'; })), specs: { 'home.spec.mjs': 'goto(BASE)' } };
  const { rows } = inventory(s);
  assert.deepEqual(classes(rows.find((r) => r.entity === 'rule:a').findings), ['untested']);
  assert.deepEqual(rows.find((r) => r.entity === 'home').pages.cs.tests, ['home.spec.mjs']);
});

test('a spec may name the kind of page it walks, and only one that exists', () => {
  assert.deepEqual(covered('// @covers entry catalog\nx\n// @covers topic\n'), ['entry', 'catalog', 'topic']);
  const s = (specs) => inventory({ ...site(on('a', null, (x) => { x.main += '<div x-data="gfSim(1)"></div>'; })), specs });
  assert.deepEqual(s({ 'a.spec.mjs': '// @covers rule' }).rows.find((r) => r.entity === 'rule:a').findings, []);
  assert.deepEqual(refusals(s({ 'a.spec.mjs': '// @covers rule ghost' })), ['a browser spec says @covers ghost, and no page is of that kind']);
});

test('a list is named by its guide kind or facet, and shared pictures of a person are no finding', () => {
  const named = (extra) => inventory(site(on('a', null, (s) => { delete s.extra.id; Object.assign(s.extra, extra); }))).rows.map((r) => r.entity);
  assert.ok(named({ kind: 'catalog', catalog_key: 'people' }).includes('catalog:people'));
  assert.ok(named({ kind: 'facet', family: 'release', facet: 'role', value: 'x' }).includes('facet:release/role/x'));
  const person = (s) => { if (['a', 'b'].includes(s.id)) s.main += '<img src="/s/gen/audience-nodes.svg" alt="">'; };
  assert.deepEqual(findings(person), []);
});

test('code and text marked as English are not left untranslated', () => {
  const said = (html) => findings(on('a', null, (s) => { s.extra.note = 'the next cycle opens'; s.main += html; }));
  assert.deepEqual(said('<p>the next cycle opens</p>').map((f) => f.class), ['inconsistent']);
  assert.deepEqual(said('<p lang="en">the next cycle opens</p>'), []);
  assert.deepEqual(said('<code>the next cycle opens</code>'), []);
});

test('the bar refuses a new finding and an allowance that is no longer needed', () => {
  const worse = inventory(site(on('a', 'cs', (s) => { s.title = 'cs title b'; })));
  assert.deepEqual(bar(worse, {}), ['rule:a (cs) redundant: title shared with things/b/', 'rule:b (cs) redundant: title shared with things/a/']);
  assert.deepEqual(bar(worse, { 'rule:a': ['redundant'], 'rule:b': ['redundant'] }), []);
  assert.deepEqual(bar(inventory(site()), { 'rule:a': ['redundant'], gone: ['missing'] }),
    ['site/page-bar.json still allows rule:a redundant, which is gone; remove it', 'site/page-bar.json still allows gone missing, which is gone; remove it']);
});

// A reader's path in one language, every step in place; `cut` breaks one page's links.
function walk(cut = () => {}) {
  const html = {
    '': '<a href="/s/for/">x</a>', 'for/': '<a href="/s/for/j/">x</a>', 'for/j/': '<a href="/s/use/u/">x</a>',
    'use/u/': '<a href="/s/rules/r/">x</a><a href="/s/sim/u/">x</a>', 'rules/r/': '<a href="/s/sim/u/?step=2#s2">x</a>',
    'sim/u/': '<p id="s2"></p><a href="/s/sim/">x</a>', 'sim/': '',
  };
  const extra = {
    '': { kind: 'home' }, 'for/': { kind: 'list-audiences' }, 'for/j/': { kind: 'audience', id: 'j', use_case: { path: 'use/u/' } },
    'use/u/': { kind: 'use_case', sim_path: 'sim/u/', rules: [{ path: 'rules/r/' }] }, 'rules/r/': { kind: 'rule' },
    'sim/u/': { kind: 'simulation' }, 'sim/': { kind: 'list-simulate' },
  };
  cut(html, extra);
  return journeys({
    site: SITE, pages: new Map(Object.entries(html).map(([p, h]) => [SITE + p, `<main>${h}</main>`])),
    records: new Map(Object.entries(extra).map(([p, e]) => [p, { front: { extra: { lang: 'cs', path: p, ...e } } }])),
  })[0];
}
const stops = (cut) => walk(cut).steps.filter((s) => !s.ok).map((s) => s.step);

test('a journey holds when every step is a link, and names the step where it stops', () => {
  assert.deepEqual([walk().ok, walk().use_case, walk().simulation], [true, 'use/u/', 'sim/u/']);
  assert.equal(walk((h) => { h[''] = '<a href="/s/for/j/">x</a>'; }).ok, true);
  assert.deepEqual(stops((h) => { h['for/'] = ''; }), ['home leads to the audience']);
  assert.deepEqual(stops((h) => { h['for/j/'] = ''; }), ['the audience leads to its use case']);
  assert.deepEqual(stops((h) => { h['rules/r/'] = '<a href="/s/sim/u/?step=9#s9">x</a><a>x</a>'; }), ['a rule leads to the step where it decided']);
  assert.deepEqual(stops((h) => { h['sim/u/'] = '<p id="s2"></p>'; }), ['the simulation leads to the editor']);
  assert.deepEqual(stops((h) => { h['use/u/'] = ''; }), ['the use case leads to a rule it rests on', 'a rule leads to the step where it decided', 'the use case leads to its simulation']);
  const lost = walk((h, e) => { delete e['for/j/'].use_case; });
  assert.deepEqual([lost.ok, lost.use_case, lost.simulation], [false, null, null]);
  const bad = walk((h) => { h['for/'] = ''; });
  assert.deepEqual(refusals({ rows: [], journeys: [bad] }), ['journey j (cs) stops: home leads to the audience']);
  assert.match(summary({ rows: [], unrecorded: [], journeys: [bad] }), /0 of 1 audience journeys[^\n]*\n- \*\*j\*\* \(cs\) stops: home leads to the audience/);
});

test('every finding class has a priority and a repair, and the worst comes first', () => {
  assert.deepEqual(Object.keys(PRIORITY).sort(), Object.keys(REPAIR).sort());
  const { rows } = inventory(site((s) => {
    if (s.id === 'b' && s.lang === 'cs') s.title = 'cs title c';
    if (s.id === 'c' && s.lang === 'cs') s.main += '<a href="#nope">x</a>';
  }));
  assert.deepEqual([rows[0].entity, rows[0].priority, rows[0].verdict], ['rule:c', 1, ['broken', 'redundant']]);
  assert.deepEqual(rows[0].proposal, [REPAIR.broken, REPAIR.redundant]);
});

test('the summary names the families, the findings and the pages without a record', () => {
  assert.match(summary(inventory(site())), /4 entities on 8 pages; 4 sufficient, 0 with a finding\.\n[\s\S]*None\.\n$/);
  const s = site(on('a', null, (x) => { x.record = false; }));
  const md = summary(inventory(s));
  assert.match(md, /2 page\(s\) no record describes: things\/a\/, en\/things\/a\//);
  assert.match(md, /- \*\*rule:b\*\* \(priority 1\)\n  - broken, cs: relation related -> things\/a\//);
});

test('records are read from TOML front matter; a README and a page without a path are not pages', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'page-inventory-'));
  fs.mkdirSync(path.join(dir, 'en'));
  fs.writeFileSync(path.join(dir, 'en/a.md'), '+++\ntitle = "A"\n[extra]\npath = "en/a/"\n+++\nbody');
  fs.writeFileSync(path.join(dir, 'b.md'), '+++\ntitle = "B"\n+++\n');
  fs.writeFileSync(path.join(dir, 'c.md'), 'no front matter');
  fs.writeFileSync(path.join(dir, 'README.md'), '+++\n[extra]\npath = "r/"\n+++\n');
  assert.deepEqual([...readRecords(dir)].map(([p, r]) => [p, r.file, r.front.title]), [['en/a/', 'en/a.md', 'A']]);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('the command writes both reports and exits by the verdict', () => {
  const cli = path.join(path.dirname(fileURLToPath(import.meta.url)), 'page-inventory.mjs');
  const run = (...args) => spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8' });
  assert.equal(run().status, 2);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'page-inventory-'));
  fs.writeFileSync(path.join(dir, 'sitemap.xml'), `<loc>${SITE}</loc>`);
  fs.writeFileSync(path.join(dir, 'index.html'), '<main><h1>home</h1></main>');
  assert.equal(run(dir, '--site', 'https://none.test').status, 2);
  // The committed records against a site that serves only its home page: every other page is refused.
  const [json, md] = ['r.json', 'r.md'].map((f) => path.join(dir, f));
  const r = run(dir, '--site', SITE.slice(0, -1), '--json', json, '--md', md);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /page-inventory: \d+ entities, 1 pages, 0 sufficient/);
  assert.match(r.stderr, /is not in the built sitemap/);
  assert.equal(JSON.parse(fs.readFileSync(json, 'utf8')).schema, 'grand-finale.page-inventory/v1');
  assert.match(fs.readFileSync(md, 'utf8'), /^# Page inventory/);
  // A bar that allows nothing adds what the command alone does not refuse, and says nothing twice.
  const bar = path.join(dir, 'bar.json');
  fs.writeFileSync(bar, '{"allowed": []}');
  const barred = run(dir, '--site', SITE.slice(0, -1), '--bar', bar);
  assert.equal(barred.status, 1);
  const said = barred.stderr.trim().split('\n');
  assert.ok(said.length >= r.stderr.trim().split('\n').length);
  assert.equal(new Set(said).size, said.length);
  fs.rmSync(dir, { recursive: true, force: true });
});
