// A tool's answer as a person reads it: built from the answer and its output schema, never from the
// tool's name (rule project.public-data-has-an-api). A field that holds one thing is a line with
// its name in words, a list of records is a list, a sentence is a sentence, a text made for a
// machine stands in a box with a button that copies it. The names and the allowed values in words
// come from registry/tools.toml; an empty name is a field the registry hides with a reason,
// and a key no schema declares keeps its own name. The steps and connections of a plan are left to
// the one graph component, which the page mounts beside this.
const el = (tag, className = '', ...inside) => {
  const e = document.createElement(tag);
  e.className = className;
  e.append(...inside);
  return e;
};
const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const isPlain = (v) => (Array.isArray(v) ? v.every((x) => x === null || typeof x !== 'object') : v === null || typeof v !== 'object');
const isEmpty = (v) => v === null || v === undefined || v === '' || (isObject(v) && !Object.keys(v).length);
// What a record is called, the first it has, and what is said about it under that.
const TITLE = ['title', 'label', 'what', 'name', 'message', 'why', 'detail', 'reason', 'kind', 'action', 'fence', 'id'];
const PROSE = ['description', 'summary', 'about'];
const LINK = 'inline-flex min-h-11 items-center font-medium text-fg-brand underline hover:no-underline';
const TIME = /^\d{4}-\d\d-\d\dT\d\d:\d\d(:\d\d)?Z$/;
// Longer lists scroll inside their own box, so the next tool stays near.
const LONG = 8;

/** The answer as elements. `words` holds `names`, `values` and the console's own words. Returns the
 * elements and whether they say anything; if not, the page opens the whole reply instead. */
export function answer(root, result, words) {
  let said = false;
  const deref = (s = {}) => (s.$ref ? root.$defs[s.$ref.split('/').pop()] : s);
  const nameOf = (key) => words.names[key] ?? key;

  // One value in a line: a yes, a time, a digest, a link or the text itself.
  const leaf = (schema, v, key) => {
    said = true;
    if (Array.isArray(v)) return el('span', '', ...v.flatMap((x, i) => [i ? ', ' : '', leaf(schema.items ?? {}, x, key)]));
    if (typeof v === 'boolean') return v ? words.yes : words.no;
    const text = String(v);
    if (TIME.test(text)) {
      const time = el('time', '', `${text.slice(0, 10)} ${text.slice(11).replace(/(:00)?Z$/, '')} UTC`);
      time.dateTime = text;
      return time;
    }
    if (/^https?:\/\//.test(text)) return link(text, text);
    if (/^sha256:/.test(text)) return el('code', 'break-all', text);
    return words.values[text] && (schema.enum || key === 'state') ? words.values[text] : text;
  };
  const link = (url, text) => {
    said = true;
    const a = el('a', `${LINK} min-w-0 ${text === url ? 'break-all' : 'break-words'}`, el('span', 'min-w-0', text));
    a.href = url;
    return a;
  };
  // A text whose every character counts: shown as it is and copied whole.
  const exact = (text) => {
    said = true;
    const code = el('code', 'whitespace-pre-wrap break-all', text);
    const copy = el('button', 'mt-2 inline-flex min-h-11 items-center rounded-base border border-default px-4 text-base font-medium text-heading hover:bg-neutral-secondary-soft', words.copy);
    copy.type = 'button';
    copy.dataset.copy = '';
    copy.addEventListener('click', async () => {
      // A refused clipboard says so and selects the text, so the reader can copy it by hand.
      await navigator.clipboard.writeText(text).then(() => { copy.textContent = words.copied; }, () => {
        copy.textContent = words.copy_failed;
        getSelection().selectAllChildren(code);
      });
    });
    return el('div', '', el('pre', 'mt-2 max-h-96 overflow-auto rounded-base bg-neutral-secondary-medium p-3 text-sm text-heading', code), copy);
  };
  const fact = (key, ...inside) => {
    const line = el('div', 'flex flex-wrap items-baseline gap-x-2', el('dt', key in words.names ? 'text-body' : 'font-mono text-sm text-body', `${nameOf(key)}:`), el('dd', 'min-w-0 break-words text-heading', ...inside));
    line.dataset.answer = key;
    return line;
  };

  // The fields of an object, in the order of its schema, then those the schema leaves open.
  const fields = (schema, v, without = []) => {
    const own = schema.properties ?? {};
    return [...Object.keys(own).filter((k) => k in v), ...Object.keys(v).filter((k) => !(k in own))]
      .filter((k) => words.names[k] !== '' && !without.includes(k) && !isEmpty(v[k]) && deref(own[k]).const === undefined)
      .map((k) => [k, deref(own[k]), v[k]]);
  };

  const object = (schema, v, { without = [], depth = 0 } = {}) => {
    const facts = el('dl', 'mt-2 space-y-1 text-base');
    const parts = [];
    // A record with a page of its own says the rest there: here it keeps what a reader chooses by.
    const shown = fields(schema, v, without).filter(([, s, x]) => !depth || (!(Array.isArray(x) && !x.length) && (!(v.title && v.url) || s.enum)));
    // What is alone under its record's title needs no name of its own.
    const named = (key) => (depth && shown.length === 1 ? [] : [heading(key, depth)]);
    for (const [key, s, x] of shown) {
      if (Array.isArray(x) && !x.length) {
        const none = fact(key, words.none);
        none.dataset.none = '';
        facts.append(none);
        said = true;
      } else if (isPlain(x)) {
        // Only a text at the top of an answer is a document to copy; deeper, it is a sentence.
        if (key === 'text' && !depth) parts.push(...named(key), exact(x));
        else facts.append(fact(key, leaf(s, x, key)));
      } else if (Array.isArray(x) && x.every(isObject)) {
        parts.push(...named(key), list(deref(s.items), x, key, depth, v));
      } else if (isObject(x) && x.title && x.url) {
        facts.append(fact(key, link(x.url, x.title)));
      } else if (isObject(x) && (s.properties || Object.values(x).every(isPlain))) {
        parts.push(...named(key), object(s, x, { depth: depth + 1 }));
      } else {
        // Open data of any depth: how much there is. It says too little to stand for the answer.
        facts.append(fact(key, `${words.entries_in} ${Object.keys(x).length}`));
      }
    }
    return el('div', '', ...(facts.children.length ? [facts] : []), ...parts);
  };
  const heading = (key, depth) => el(depth ? 'p' : 'h5', `mt-3 ${depth ? 'font-medium' : 'text-base font-semibold'} text-heading`, nameOf(key));

  // One record of a list. A record with a `text` is that sentence; what it points at is for programs.
  const record = (schema, v, depth) => {
    if (typeof v.text === 'string') {
      said = true;
      return [el('p', 'text-body', v.text)];
    }
    const title = TITLE.find((k) => typeof v[k] === 'string' && v[k]);
    const prose = PROSE.find((k) => k !== title && typeof v[k] === 'string' && v[k]);
    const without = [title, prose, ...(title && v.url ? ['url'] : []), ...(title && title !== 'id' ? ['id'] : []), ...(v.at ? ['at'] : [])];
    const head = el('p', 'flex flex-wrap items-baseline gap-x-2');
    if (v.at) head.append(el('span', 'text-body', leaf({}, v.at)));
    if (title) head.append(v.url ? link(v.url, v[title]) : el('span', 'font-medium text-heading', leaf(schema.properties?.[title] ?? {}, v[title], title)));
    return [
      ...(head.children.length ? [head] : []),
      ...(prose ? [el('p', 'text-body', v[prose])] : []),
      object(schema, v, { without, depth: depth + 1 }),
    ];
  };
  const list = (schema, items, key, depth, parent) => {
    const sentences = items.every((i) => typeof i.text === 'string');
    const ul = el('ul', `mt-2 ${sentences ? 'space-y-1' : 'grid gap-2 lg:grid-cols-2'}`);
    ul.dataset.answer = key;
    for (const item of items) {
      const li = el('li', sentences ? '' : depth ? 'min-w-0 border-s-2 border-default ps-3 text-base' : 'gf-card min-w-0 text-base', ...record(schema, item, depth));
      li.dataset.item = '';
      // A field of the same answer that is one of these records is said here, on that record.
      const told = Object.keys(parent).find((k) => isObject(parent[k]) && JSON.stringify(parent[k]) === JSON.stringify(item));
      if (told) {
        li.classList.add('border-brand', 'bg-brand-softer');
        li.dataset.told = told;
        li.prepend(el('p', 'text-sm font-semibold text-fg-brand', nameOf(told)));
      }
      ul.append(li);
    }
    if (depth || items.length <= LONG) return ul;
    const box = el('div', 'max-h-[32rem] overflow-auto', ul);
    box.tabIndex = 0;
    box.setAttribute('role', 'region');
    box.setAttribute('aria-label', nameOf(key));
    return box;
  };

  const out = el('div');
  const verdict = ['ok', 'valid'].find((k) => typeof result[k] === 'boolean');
  if (verdict) {
    const line = el('p', 'mt-2 text-base font-semibold text-heading', result[verdict] ? `✓ ${words.good}` : `✕ ${words.bad}`);
    line.dataset.verdict = String(result[verdict]);
    out.append(line);
    said = true;
  }
  if (result.title) out.append(el('p', 'mt-2 text-lg font-medium text-heading', result.url ? link(result.url, result.title) : result.title));
  if (result.description) out.append(el('p', 'mt-1 text-base text-body', result.description));
  const drawn = Array.isArray(result.nodes) && Array.isArray(result.edges);
  const same = Object.keys(result).filter((k) => isObject(result[k])
    && Object.values(result).some((x) => Array.isArray(x) && x.some((i) => JSON.stringify(i) === JSON.stringify(result[k]))));
  const without = [verdict, 'title', 'description', ...(result.title ? ['url'] : []), ...(drawn ? ['nodes', 'edges', 'kinds'] : []), ...same];
  out.append(object(root, result, { without }));
  return { view: out, said: said || drawn || Boolean(result.title), drawn };
}
