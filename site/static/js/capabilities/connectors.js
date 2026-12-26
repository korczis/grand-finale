// The connectors module (ADR 0025): what a tool may ask about the connector contract (ADR 0018).
// The engine answers from its own registry, the one the command line prints; each export is the
// handler of the capability of the same name in registry/capabilities/connectors.toml. Nothing here
// connects anywhere: a binding names a secret and never holds one.

// The page of each connector, by id: what a person calls it and where to set it up.
async function pages(lang, read) {
  const { items } = await read(`api/v1/${lang}/connectors/index.json`);
  return Object.fromEntries(items.map(({ id, title, url }) => [id, { title, url }]));
}

export async function list_connectors({ direction, state, lang }, { ask, read }) {
  const { connectors, ...rest } = await ask('connectors', {});
  const page = await pages(lang, read);
  const wanted = connectors.filter((c) => (!direction || c.direction === direction) && (!state || c.state === state));
  return { ...rest, count: wanted.length, connectors: wanted.map((c) => ({ ...c, ...page[c.id] })) };
}

export async function describe_connector({ connector, lang }, { ask, read, refuse }) {
  const { connectors } = await ask('connectors', {});
  const known = connectors.find((c) => c.id === connector || c.aliases.includes(connector));
  if (!known) return refuse(`there is no connector '${connector}'; list_connectors names them all`);
  const about = await ask('connector', { id: known.id });
  const page = await pages(lang, read);
  return { ...about, ...page[known.id], example: known.state === 'built' ? await read(`gen/bindings/${known.id}.json`) : null };
}

export async function check_connector_binding({ plan, binding }, { ask }) {
  return ask('binding_check', { plan, binding });
}
