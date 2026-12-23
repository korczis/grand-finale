// The plan module (ADR 0025): what a tool may ask about a plan the caller hands over. Each export is
// the handler of the capability of the same name in registry/capabilities/plan.toml, and nothing
// else is exported (the generator refuses a handler without its declaration, and the reverse).
//
// A handler gets its arguments and `{ read, ask, refuse }`: `read(path)` for the site's public
// JSON it may read, `ask(op, request)` for the engine operations its declaration binds, and
// `refuse(message)` to turn the caller's request down. It imports nothing, so the executor
// (gf-tools.js) is the only door to the site's data and to the engine.

export async function validate_plan({ plan }, { ask }) {
  const r = await ask('validate', { plan });
  const issues = (list) => list.map(({ code, path, message }) => ({ code, path, message }));
  const { soonest, waits, routes } = r.inferred;
  // The same question in the form AlgoGlyph's own server reads: a client that has it connected
  // can ask there and compare. Nothing is called from here.
  const question = ({ action, route }) => ({
    tool: 'algoglyph_graph_dijkstra',
    arguments: { input: { kind: 'graph', graph: { edges: waits } }, params: { start: route[0].node, target: action } },
  });
  // Invariant S1 the same way: AlgoGlyph counts the routes to every step by the flags they pass, and
  // each flag set it finds at an effect must be one of `may_pass`. The engine wrote every flag here.
  const safety = routes && {
    effects: routes.effects.map(({ action, may_pass }) => ({ action, vertex: routes.steps.indexOf(action), may_pass })),
    second_opinion: {
      tool: 'algoglyph_dag-path-labels',
      arguments: { edges: routes.edges, source: routes.source, vertices: routes.steps.length },
    },
  };
  return {
    ok: r.ok,
    digest: r.digest,
    authorization: r.authorization.state,
    errors: issues(r.errors),
    warnings: issues(r.warnings),
    soonest: soonest.map((s) => ({ ...s, second_opinion: question(s) })),
    routes: safety,
  };
}
