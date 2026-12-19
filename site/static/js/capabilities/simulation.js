// The simulation module (ADR 0025): what a tool may ask about the published scenarios. Each export
// is the handler of the capability of the same name in registry/capabilities/simulation.toml, and
// nothing else is exported (the generator refuses a handler without its declaration, and the
// reverse).
//
// A handler gets its arguments and `{ read, ask, refuse }` from the executor (gf-tools.js), the only
// door to the site's public JSON and to the engine; the file imports nothing. The engine replays the
// published plan and evidence, so every effect in an answer is simulated.

// The published run of a scenario, replayed by the engine up to `until` when it is given, and
// whether the replay is the run that was published.
async function play(id, until, { read, ask }) {
  const run = await read(`sim/${id}.json`);
  const { trace } = await ask('simulate', { plan: run.plan, scenario: run.scenario, ...(until && { until }) });
  return { trace, same: trace.trace_digest === run.expect.trace_digest };
}

// The scenario's entry in the API: its title and the address of its page.
const entry = async (id, lang, read) => (await read(`api/v1/${lang}/scenarios/index.json`)).items.find((i) => i.id === id);

export async function simulate_scenario({ scenario, until, lang }, ctx) {
  const { trace, same } = await play(scenario, until, ctx);
  return {
    scenario,
    plan: trace.plan,
    plan_digest: trace.plan_digest,
    trace_digest: trace.trace_digest,
    as_published: until ? null : same,
    now: trace.now,
    state: trace.status.state,
    reason: trace.status.reason,
    cycles: trace.cycles.map(({ cycle, result }) => ({ cycle, result })),
    simulated_effects: trace.intents.map(({ at, cycle, kind, reason }) => ({ at, cycle, kind, reason })),
    url: (await entry(scenario, lang, ctx.read)).url,
  };
}

export async function explain_run({ scenario, lang }, ctx) {
  const { trace, same } = await play(scenario, '', ctx);
  if (!same) ctx.refuse(`the run of ${scenario} differs from the explained one (${trace.trace_digest}), so its explanation does not apply`);
  const [told, shown, rules] = await Promise.all([
    ctx.read(`gen/cases/${scenario}.${lang}.json`),
    entry(scenario, lang, ctx.read),
    ctx.read(`api/v1/${lang}/rules/index.json`),
  ]);
  const step = (s) => {
    const rule = s.rule && rules.items.find((r) => r.url.endsWith(`/${s.rule.path}`));
    return {
      n: s.n, at: s.at, offset: s.offset, what: s.label, where: s.node_name, then: s.then, who_can_step_in: s.intervene,
      engine_rule: s.engine_rule, ...(rule && { rule: { title: rule.title, url: rule.url } }),
    };
  };
  return { scenario, title: told.title, end: told.end_label, trace_digest: trace.trace_digest, decided: step(told.decided), steps: told.steps.map(step), url: shown.url };
}
