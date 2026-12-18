// node --test scripts/language-parity.test.mjs: the language-parity gate on a planted pair, each defect alone.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { elements, foreign, judge, leaks, less } from './language-parity.mjs';

const SITE = 'https://x.test/s/';
const URLS = { cs: `${SITE}strana/`, en: `${SITE}en/page/` };
const TABLES = {
  cs: { play: 'Přehrát', sources: 'Zdroje', name: 'Grand Finale', note: 'Pouze simulace' },
  en: { play: 'Play', sources: 'Sources', name: 'Grand Finale', note: 'Simulation only' },
};
const BODY = {
  cs: `<h1>Ahoj</h1><h2 id="limits">Meze</h2><h2 id="dve-otazky">Dvě otázky</h2>
    <a href="/s/strana/#dve-otazky">níž</a><a href="/s/slovnik/#plan">plán</a>
    <button type="button" data-play aria-label="Přehrát">▶</button><div x-data="sim('a')" data-kind="x"></div>
    <span data-status="simulated">Simulace</span><p role="note" data-at-risk>Pouze simulace</p><img src="a.png" alt="Obrázek">`,
  en: `<h1>Hello</h1><h2 id="limits">Limits</h2><h2 id="two-questions">Two questions</h2>
    <a href="/s/en/page/#two-questions">below</a><a href="/s/en/glossary/#hold">hold</a>
    <button type="button" data-play aria-label="Play">▶</button><div x-data="sim('b')" data-kind="x"></div>
    <span data-status="simulated">Simulated</span><p role="note" data-at-risk>Simulation only</p><img src="a.png" alt="Picture">`,
};
const doc = (lang, body, { cs = URLS.cs, en = URLS.en, title = lang, description = `about ${lang}` } = {}) => `<title>${title}</title>
  <meta name="description" content="${description}"><link rel="alternate" hreflang="cs" href="${cs}"><link rel="alternate" hreflang="en" href="${en}">
  <link rel="alternate" hreflang="x-default" href="${cs}"><nav>Play</nav><main>${body}</main>`;
const glossary = { cs: `${SITE}slovnik/`, en: `${SITE}en/glossary/` };
const POLICY = { by_words: { '/slovnik/': 'made from words' }, exempt: {} };
const pages = ({ cs = BODY.cs, en = BODY.en, meta = {} } = {}) => new Map([
  [URLS.cs, doc('cs', cs, meta.cs)], [URLS.en, doc('en', en, meta.en)],
  [glossary.cs, doc('cs', '<h1>Slovník</h1>', glossary)], [glossary.en, doc('en', '<h1>Glossary</h1>', glossary)],
]);
const found = (change, policy = POLICY) => judge(pages(change), TABLES, policy, SITE).refused.map((f) => `${f.page} ${f.facet}: ${f.detail}`);

test('a pair that says the same passes, and both pairs are compared', () => {
  assert.deepEqual(judge(pages(), TABLES, POLICY, SITE), { pairs: 2, refused: [] });
});

for (const [name, change, want] of [
  ['a section in one language', { en: BODY.en.replace('<h2 id="limits">Limits</h2>', '') }, '/strana/ sections: only in Czech: h2#limits'],
  ['sections in another order', { en: BODY.en.replace('<h2 id="limits">Limits</h2>', '').replace('<h1>', '<h2 id="limits">Limits</h2><h1>') }, '/strana/ sections: the same, in another order'],
  ['a link in one language', { cs: `${BODY.cs}<a href="/s/slovnik/">vše</a>` }, '/strana/ links: only in Czech: /slovnik/'],
  ['a link whose address is broken', { en: `${BODY.en}<a href="http://[bad">x</a>` }, '/strana/ links: only in English: http://[bad'],
  ['a query in one language', { en: `${BODY.en}<a href="/s/en/page/?step=2">x</a>` }, '/strana/ links: only in English: /strana/?step=2'],
  ['a control in one language', { en: BODY.en.replace(/<button[\s\S]*?<\/button>/, '') }, '/strana/ controls: only in Czech: button[button] data-play'],
  ['a component of another kind', { en: BODY.en.replace("sim('b')", "graph('b')") }, '/strana/ controls: only in English: div graph data-kind=x'],
  ['another status', { en: BODY.en.replace('data-status="simulated"', 'data-status="working"') }, '/strana/ statuses: only in English: working'],
  ['a safety notice in one language', { en: BODY.en.replace(' role="note"', '') }, '/strana/ notices: only in Czech: note data-at-risk'],
  ['an English text on the Czech page', { cs: `${BODY.cs}<p>Sources:</p>` }, '/strana/ words: left in English: "Sources:" (sources)'],
  ['an English label on the Czech page', { cs: BODY.cs.replace('aria-label="Přehrát"', 'aria-label="Play"') }, '/strana/ words: left in English: "Play" (play)'],
  ['a Czech alt on the English page', { en: BODY.en.replace('alt="Picture"', 'alt="Zdroje"') }, '/en/page/ words: left in Czech: "Zdroje" (sources)'],
  ['a missing title', { meta: { en: { title: '' } } }, '/en/page/ metadata: no title'],
  ['a missing description', { meta: { cs: { description: ' ' } } }, '/strana/ metadata: no description'],
  ['one description for both', { meta: { cs: { description: 'same' }, en: { description: 'same' } } }, '/strana/ metadata: the same description in both languages'],
  ['no page in the other language', { meta: { cs: { en: `${SITE}en/gone/` } } }, '/strana/ alternates: its other language, https://x.test/s/en/gone/, is not a page of the site'],
  ['a counterpart that names another page', { meta: { en: { cs: glossary.cs } } }, '/strana/ alternates: /en/page/ does not name it back'],
  ['a page that does not name itself', { meta: { cs: { cs: `${SITE}jina/` } } }, '/strana/ alternates: no hreflang link names the page itself'],
]) {
  test(`${name} is refused`, () => assert.ok(found(change).includes(want), `${want}\n got ${found(change).join('\n     ')}`));
}

test('ids that name each other as their pair are one place, and a one-sided name is not', () => {
  const body = (id, alt, link) => `<ul><li id="${id}" data-alt-id="${alt}">x</li></ul><a href="#${link}">x</a>`;
  assert.deepEqual(found({ cs: body('poslat', 'send', 'poslat'), en: body('send', 'poslat', 'send') }, { exempt: {} }), []);
  assert.deepEqual(found({ cs: body('poslat', 'send', 'poslat'), en: body('send', 'jiny', 'send') }, { exempt: {} }),
    ['/strana/ links: only in Czech: /strana/#poslat', '/strana/ links: only in English: /strana/#send']);
});

test('code, raw data, scripts and text marked with the other language are no interface', () => {
  const quiet = '<table><tr><td><code>Play</code></td></tr></table><code>Play</code><pre>Sources</pre><details data-engineers><p>Play</p></details><span lang="en">Play</span><script>Play</script><!-- Play -->';
  assert.deepEqual(leaks(`<main>${quiet}</main>`, 'cs', foreign(TABLES, 'cs')), []);
  assert.deepEqual(leaks('<main><b lang="cs">Play</b></main>', 'cs', foreign(TABLES, 'cs')), ['"Play" (play)']);
});

test('a file per language is one file, unless a page links the other language\'s', () => {
  const file = (lang) => `<a href="/s/gen/plan.${lang}.json">JSON</a>`;
  assert.deepEqual(found({ cs: BODY.cs + file('cs'), en: BODY.en + file('en') }), []);
  assert.deepEqual(found({ cs: BODY.cs + file('en'), en: BODY.en + file('en') }), [
    '/strana/ links: only in Czech: /gen/plan.en.json', '/strana/ links: only in English: /gen/plan.*.json']);
  const inFolder = (lang) => `<a href="/s/api/${lang}/plan.json">JSON</a>`;
  assert.deepEqual(found({ cs: BODY.cs + inFolder('cs'), en: BODY.en + inFolder('en') }), []);
  assert.deepEqual(found({ cs: BODY.cs + inFolder('en'), en: BODY.en + inFolder('en') }), [
    '/strana/ links: only in Czech: /api/en/plan.json', '/strana/ links: only in English: /api/*/plan.json']);
});

test('a name both tables share is no word of the other language', () => {
  assert.equal(foreign(TABLES, 'cs').has('grand finale'), false);
});

test('an element keeps its attributes in any quoting, its nested text and its place', () => {
  const list = elements(`<main><p data-a='1' data-b=2 hidden>x &amp; <b>y</b></p></div><br/><i>z</i></main>`, 'cs');
  assert.deepEqual(list.map((e) => e.tag), ['main', 'p', 'b', 'br', 'i']);
  assert.deepEqual(list[1].attrs, { 'data-a': '1', 'data-b': '2', hidden: '' });
  assert.equal(list[1].text, 'x & y');
});

test('what appears twice is not matched by one', () => assert.deepEqual(less(['a', 'a', 'b'], ['a']), ['a', 'b']));

test('an exception needs a reason and must still be needed', () => {
  const en = BODY.en.replace(' role="note"', '');
  const exempt = (reason) => ({ ...POLICY, exempt: { '/strana/': { notices: reason } } });
  assert.deepEqual(found({ en }, exempt('a law of one country')), []);
  assert.deepEqual(found({ en }, exempt(' ')), ['/strana/ notices: its exception has no reason']);
  assert.deepEqual(found({}, exempt('a law of one country')), ['/strana/ notices: passes now, remove its exception']);
  assert.deepEqual(found({}, { by_words: { '/slovnik/': '' } }), ['/slovnik/ links: its by_words entry has no reason']);
  assert.deepEqual(found({}, { by_words: { ...POLICY.by_words, '/jina/': 'x' } }), ['/jina/ links: no link made from words leads here, remove it from by_words']);
});

test('a document with an address per language is one document, linked by each language at its own', () => {
  const [cs, en] = ['https://law.example/cs/27/', 'https://law.example/27/'];
  const link = (u) => `<a href="${u}">27</a>`;
  const both = { cs: BODY.cs + link(cs), en: BODY.en + link(en) };
  const twins = (reason) => ({ ...POLICY, twins: [{ cs, en, reason }] });
  assert.deepEqual(found(both, twins('one text of the law in two languages')), []);
  assert.equal(found(both).length, 2, 'undeclared, the two addresses are two links');
  assert.deepEqual(found(both, twins(' ')), [`${en} links: its twins entry has no reason`]);
  assert.deepEqual(found({}, twins('x')), [`${en} links: no English page links it, remove it from twins`]);
  assert.deepEqual(found({ cs: BODY.cs + link(en), en: BODY.en + link(en) }, twins('x')),
    [`/strana/ links: only in Czech: ${en}`, `/strana/ links: only in English: ${cs}`]);
});

test('the command judges a built site with the translation table of this repository', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'parity-'));
  const script = fileURLToPath(new URL('./language-parity.mjs', import.meta.url));
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });
  const write = (all) => {
    for (const [url, html] of all) {
      const to = path.join(dir, url.slice(SITE.length));
      fs.mkdirSync(to, { recursive: true });
      fs.writeFileSync(path.join(to, 'index.html'), html);
    }
    fs.writeFileSync(path.join(dir, 'sitemap.xml'), [...all.keys()].map((u) => `<url><loc>${u}</loc></url>`).join(''));
  };
  const policy = path.join(dir, 'policy.json');
  fs.writeFileSync(policy, JSON.stringify(POLICY));
  const args = [dir, '--site', SITE, '--policy', policy];
  try {
    assert.equal(run().status, 2);
    write(pages());
    const good = run(...args);
    assert.equal(good.status, 0, good.stderr);
    assert.match(good.stdout, /2 page\(s\) compared in Czech and English, 0 difference/);
    write(pages({ en: BODY.en.replace(' role="note"', '') }));
    const json = path.join(dir, 'out.json');
    const bad = run(...args, '--json', json);
    assert.equal(bad.status, 1);
    assert.match(bad.stderr, /\/strana\/ notices: only in Czech: note data-at-risk/);
    assert.equal(JSON.parse(fs.readFileSync(json, 'utf8')).refused.length, 1);
    write(new Map([[`${SITE}sama/`, '<main><h1>x</h1></main>']]));
    assert.equal(run(...args).status, 2);
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
});
