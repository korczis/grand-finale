// The catalog module (ADR 0025): what a tool may read from the site's published entries. Each export
// is the handler of the capability of the same name in registry/capabilities/catalog.toml, and
// nothing else is exported (the generator refuses a handler without its declaration, and the
// reverse).
//
// A handler gets its arguments and `{ read, ask, refuse }` from the executor (gf-tools.js), the only
// door to the site's public JSON. These ask the engine for nothing, and the file imports nothing.

// Letter case and accents do not matter when searching.
const plain = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

export async function list_entities({ kind, lang }, { read }) {
  const { count, items } = await read(`api/v1/${lang}/${kind}/index.json`);
  return { kind, lang, count, items };
}

export async function get_entity({ kind, id, lang }, { read, refuse }) {
  const { items } = await read(`api/v1/${lang}/${kind}/index.json`);
  if (!items.some((i) => i.id === id)) refuse(`there is no '${id}' among ${kind}; list_entities gives their ids`);
  return read(`api/v1/${lang}/${kind}/${id}.json`);
}

export async function search_site({ query, kind, limit = 20, lang }, { read }) {
  const words = plain(query).split(/\s+/).filter(Boolean);
  const { items } = await read(`api/v1/${lang}/index.json`);
  const inTitle = (i) => words.every((w) => plain(i.title).includes(w));
  const found = items.filter((i) => (!kind || i.kind === kind)
    && words.every((w) => plain(`${i.title} ${i.description} ${i.id}`).includes(w)));
  const ranked = [...found.filter(inTitle), ...found.filter((i) => !inTitle(i))];
  return { query, lang, count: found.length, items: ranked.slice(0, limit) };
}

// The API's own description, the very file the site publishes.
export async function describe_api(_, { read }) {
  return read('api/v1/openapi.json');
}
