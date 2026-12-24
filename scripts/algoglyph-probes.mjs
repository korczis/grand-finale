// The AlgoGlyph uses whose answers stand in no report (I0500). The engine is asked questions made
// from the fixture (a plan at other dates, health reports with a gap, one fix beside a fence, a
// jittery walk), its trace is read, and the package's own oracle says what the answer had to be.
// Nothing here is a second implementation: the geometry, the calendar, the cover and the filter
// that judge are AlgoGlyph's contract modules. scripts/algoglyph-conformance.mjs runs these.

const DAY = 86400;
const EARTH = 'geofence-margin';

/** What the oracle's own preconditions say against a question; empty when it may be asked. */
export const refusals = (oracle, input) => Object.entries(oracle.VALIDATORS ?? {})
  .map(([id, v]) => [id, v.check(input)]).filter(([, m]) => m)
  .map(([id, m]) => `the question breaks the precondition ${id}: ${m}`);

/**
 * The failures of one property on one question. A question the oracle's own preconditions refuse
 * is the adapter's fault and is said as such, never judged.
 */
export function judged(oracle, property, input, answer) {
  const p = oracle.PROPERTIES?.[property];
  if (!p) return [`the oracle has no property ${property}`];
  const refused = refusals(oracle, input);
  if (refused.length) return refused;
  const m = p.check(input, answer);
  return m ? [`${property}: ${m}`] : [];
}

/** A canonical instant as its date and its second of the day. */
export function dated(instant) {
  const m = /^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)Z$/.exec(instant);
  if (!m) throw new Error(`"${instant}" is not an instant`);
  const [year, month, day, h, mi, s] = m.slice(1).map(Number);
  return { date: { year, month, day }, second: h * 3600 + mi * 60 + s };
}

/** A canonical instant `s` seconds after another, by JavaScript's calendar: only asks, never judges. */
export const later = (instant, s) => new Date(Date.parse(instant) + s * 1000).toISOString()
  .replace('.000Z', 'Z');

/** What an adapter returns when the fixture gives it nothing to ask. */
const NOTHING = { checks: 0, failures: [] };

const stepOf = (plan, type) => plan.nodes.find((n) => n.spec.type === type);

// ---- The calendar (civil-days) -----------------------------------------------------------------

/** Days on either side of every rule of the Gregorian calendar, and the ends of the range. */
export const DATES = ['1970-01-01', '2027-12-31', '2028-02-28', '2028-02-29', '2099-12-31',
  '2100-02-28', '2400-02-29', '9998-12-31'];
/** Days that exist only by the leap rule, or never. */
export const DOUBTFUL = ['2027-02-29', '2028-02-29', '2100-02-29', '2400-02-29', '2027-04-31',
  '2027-12-31'];

const startingAt = (plan, first) => ({
  ...plan,
  nodes: plan.nodes.map((n) => (n.spec.type === 'schedule'
    ? { ...n, spec: { ...n.spec, first } } : n)),
});

/**
 * The plan starts on another date; the challenge expires a known span later. The date the engine
 * writes must have the day number that counting whole years and months gives. A date that does not
 * exist must be refused, and one that exists must not.
 */
const calendar = {
  asks: (plan) => (stepOf(plan, 'window') ? null : 'the plan has no window whose end is a date'),
  judge({ plan, oracle, engine, seconds }) {
    if (!stepOf(plan, 'window')) return NOTHING;
    const { first } = stepOf(plan, 'schedule').spec;
    const span = seconds(stepOf(plan, 'window').spec.duration);
    const failures = [];
    const clock = first.slice(10);
    for (const start of [first, ...DATES.map((d) => d + clock)]) {
      const moved = engine({ op: 'sign_test', plan: startingAt(plan, start) });
      const { requests } = engine({ op: 'evaluate', plan: moved, log: [], now: start });
      const { opened_at: opened, expires_at: ends } = requests[0];
      const from = dated(start);
      const to = dated(ends);
      const { year, month, day } = from.date;
      const total = from.second + span;
      const days = Number(oracle.daysCounted(year, month, day)) + Math.floor(total / DAY);
      if (opened !== start) failures.push(`${start} opens at ${opened}`);
      if (to.second !== total % DAY) failures.push(`${start} plus ${span} s ends at ${ends}`);
      failures.push(...judged(oracle, 'days-by-year-counting', to.date, { days })
        .map((f) => `${start} plus ${span} s ends at ${ends}: ${f}`));
    }
    for (const day of DOUBTFUL) {
      const missing = oracle.VALIDATORS['civil-date-exists'].check(dated(day + clock).date) !== null;
      const { errors } = engine({ op: 'validate', plan: startingAt(plan, day + clock) });
      const refused = errors.some((e) => /is not an instant/.test(e.message));
      if (missing !== refused) {
        failures.push(`${day} is missing: ${missing} for the oracle, ${refused} for the validator`);
      }
    }
    return { checks: 1 + DATES.length + DOUBTFUL.length, failures };
  },
};

// ---- Coverage of a window (interval-cover) -----------------------------------------------------

/**
 * Health reports as twelfths of the window, in the order they arrive: `[from, to]`, or
 * `[from, to, received]` when the report is received before its own end. The rest arrive after the
 * window closed.
 */
export const REPORTS = {
  none: [],
  whole: [[0, 12]],
  'early and late': [[-1, 4], [4, 13]],
  'a gap filled last': [[0, 3], [6, 12], [3, 6]],
  'a gap never filled': [[0, 3], [6, 12]],
  'out of order': [[9, 12], [6, 9], [3, 6], [0, 3]],
  'one inside another': [[0, 8], [2, 5], [7, 11]],
  'starts late': [[1, 12]],
  'touching ends': [[0, 5], [5, 7], [7, 12]],
  'promises more than it saw': [[0, 12, 5]],
  'promised, then seen': [[0, 12, 5], [5, 12]],
};

/** Up to where the engine says a channel is covered: the window's end when it names no gap. */
export function coveredTo(detail, channel, end) {
  const said = detail.split('; ').find((s) => s.startsWith(`${channel} has no report from `));
  return said ? said.slice(`${channel} has no report from `.length, -' on'.length) : end;
}

/**
 * Every channel of the first challenge gets the same reports. How far the engine says they cover
 * the window is what a sorted sweep reaches, and whether they cover it whole is what the
 * elementary segments say.
 */
const coverage = {
  asks: (plan) => (stepOf(plan, 'window') ? null : 'the plan has no window a report could cover'),
  judge({ plan, oracle, engine, seconds }) {
    if (!stepOf(plan, 'window')) return NOTHING;
    const window = stepOf(plan, 'window');
    const { first } = stepOf(plan, 'schedule').spec;
    const { channels } = plan.nodes.find((n) => n.id === window.spec.challenge).spec;
    const span = seconds(window.spec.duration);
    const at = (twelfths) => (span / 12) * twelfths;
    const end = later(first, span);
    const failures = [];
    let checks = 0;
    for (const [name, reports] of Object.entries(REPORTS)) {
      const log = reports.flatMap(([from, to, seen], i) => channels.map((channel) => ({
        at: later(first, seen === undefined ? span + 60 * (i + 1) : at(seen)),
        source: 'simulator',
        evidence: {
          type: 'channel_health', channel, from: later(first, at(from)), to: later(first, at(to)),
          status: 'healthy', complete: true,
        },
      }))).map((e, seq) => ({ seq, ...e }));
      const { events } = engine({ op: 'evaluate', plan, log, now: later(end, 2 * 3600) });
      const said = events.find((e) => e.node === window.id && e.kind === 'outcome');
      const lo = Date.parse(first) / 1000;
      const input = {
        lo, hi: lo + span, intervals: reports.map(([a, b, seen]) => [lo + at(a), lo + at(seen ?? b)]),
      };
      const whole = oracle.answersBySegments(input.lo, input.hi, input.intervals).at(-1) ?? false;
      if (whole !== (said.rule === 'window.elapsed_healthy')) {
        failures.push(`${name}: covered is ${whole} for the segments, the engine says ${said.rule}`);
      }
      for (const channel of channels) {
        checks += 1;
        const reach = Date.parse(coveredTo(said.detail, channel, end)) / 1000;
        // The engine names no reach past the window's end, so a cover of the whole is judged above.
        failures.push(...(whole ? refusals(oracle, input)
          : judged(oracle, 'reach-by-sorted-sweep', input, { reach }))
          .map((f) => `${name}, ${channel}: ${f}`));
      }
    }
    return { checks: checks + Object.keys(REPORTS).length, failures };
  },
};

// ---- Whether one step leads to another (dijkstra) ----------------------------------------------

/** Whether a quorum of the plan can be asked again for fewer friends. */
const weakened = (plan) => stepOf(plan, 'quorum')?.spec.threshold > 1;

/** The plan with a second, weaker quorum after the first, joined by `edges(first, second)`. */
function askedAgain(plan, edges) {
  const first = stepOf(plan, 'quorum');
  const id = 'asked-again';
  const second = { ...first, id, spec: { ...first.spec, threshold: first.spec.threshold - 1 } };
  delete second.spec.raise;
  const joined = edges(first.id, id);
  const replaced = new Set(joined.map((e) => `${e.from} ${e.on}`));
  return {
    first: first.id,
    second: id,
    plan: {
      ...plan,
      nodes: [...plan.nodes, second],
      edges: [...plan.edges.filter((e) => !replaced.has(`${e.from} ${e.on}`)), ...joined],
    },
  };
}

/** Whether a route leads from the outcome `on` of `node` to `goal`, by the oracle's certificate. */
function leads({ plan, oracle }, node, on, goal) {
  const answers = plan.edges.filter((e) => e.from === node && e.on === on).map((e) => {
    if (e.to === goal) return true;
    const edges = plan.edges.map(({ from, to }) => ({ from, to, cost: 0 }));
    const input = { edges, start: e.to, target: goal };
    const refused = refusals(oracle, input);
    if (refused.length) throw new Error(refused.join('; '));
    const none = { status: 'no_path', cost: null, path: [] };
    return judged(oracle, 'certified-by-potentials', input, none).length > 0;
  });
  return answers.includes(true);
}

/**
 * The validator warns of a weaker quorum exactly when the stricter one's `unmet` leads to it and
 * its own `met` leads to an effect. The fixture is asked with one added in three places, so each
 * half of the question is once true and once false.
 */
const routes = {
  asks: (plan) => (weakened(plan) ? null : 'the plan has no quorum a weaker one could follow'),
  judge({ plan, oracle, engine }) {
    if (!weakened(plan)) return NOTHING;
    const effect = stepOf(plan, 'action').id;
    const rest = stepOf(plan, 'pause').id;
    const failures = [];
    const places = {
      'asked again, then the effect': (q, again) => [{ from: q, on: 'unmet', to: again },
        { from: again, on: 'met', to: effect }, { from: again, on: 'unmet', to: rest }],
      'asked again, then a pause': (q, again) => [{ from: q, on: 'unmet', to: again },
        { from: again, on: 'met', to: rest }, { from: again, on: 'unmet', to: rest }],
      'asked only after agreement': (q, again) => [{ from: q, on: 'met', to: again },
        { from: again, on: 'met', to: effect }, { from: again, on: 'unmet', to: rest }],
    };
    for (const [name, edges] of Object.entries(places)) {
      const asked = askedAgain(plan, edges);
      const effects = asked.plan.nodes.filter((n) => n.spec.type === 'action');
      const q = { plan: asked.plan, oracle };
      const want = leads(q, asked.first, 'unmet', asked.second)
        && effects.some((a) => leads(q, asked.second, 'met', a.id));
      const { warnings } = engine({ op: 'validate', plan: asked.plan });
      const said = warnings.some((w) => w.code === 'weaker_quorum');
      if (said !== want) failures.push(`${name}: ${want} for the oracle, ${said} for the validator`);
    }
    return { checks: Object.keys(places).length, failures };
  },
};

// ---- Positions (geofence-margin, one-euro-filter) ----------------------------------------------

const RAD = Math.PI / 180 / 1e7;
const pair = (p) => [p.lat_e7, p.lon_e7];
const point = ([lat, lon]) => ({ lat_e7: lat, lon_e7: lon });

/** The planar frame both projects state: metres east and north of an origin. */
export function frameAt(origin, R) {
  const k = Math.cos(origin[0] * RAD);
  return {
    to: (p) => [(p[1] - origin[1]) * RAD * R * k, (p[0] - origin[0]) * RAD * R],
    from: ([x, y]) => [Math.round(origin[0] + y / (RAD * R)),
      Math.round(origin[1] + x / (RAD * R * k))],
  };
}

/** A fence and a position as AlgoGlyph's package asks for them. */
export function shapeOf(fence, at, accuracy = 0) {
  const [geometry, size] = {
    circle: () => [[[pair(fence.center)]], fence.radius_m],
    polygon: () => [fence.rings.map((r) => r.map(pair)), 0],
    corridor: () => [[fence.path.map(pair)], fence.half_width_m],
  }[fence.kind]();
  return {
    shape: fence.kind, geometry, size_m: size, point: at, hysteresis_m: fence.hysteresis_m,
    accuracy_m: accuracy,
  };
}

/**
 * The margin AlgoGlyph's oracle gives, and how far one in whole metres may stand from it. A circle is
 * measured on the sphere. A polygon or a corridor is measured by areas in the frame the package
 * states, where only rounding is allowed: against the sphere, the slack of a corridor tens of
 * kilometres long is hundreds of metres, and nearly any answer would pass.
 */
export function marginOf(oracle, input) {
  const round = input.shape === 'circle';
  const margin = oracle.marginFrom(input,
    round ? oracle.sphericalDistances(input) : oracle.planarDistances(input));
  return [margin, 0.5 + (round ? oracle.sphereTolerance(input) : oracle.planarTolerance(margin))];
}

/** The session with other fences and bounds, approved again by everyone who has to. */
function reopened(engine, session, change) {
  return session.authorizing.reduce((s, by) => engine({ op: 'safety_sign_test', session: s, by }),
    { ...session, ...change, authorization: [] });
}

/** A signed log of one observer's fixes: `[seconds after the start, position, accuracy]`. */
function fixes(engine, session, list) {
  return list.map(([t, at, accuracy], seq) => ({
    seq,
    at: later(session.start, t),
    observation: engine({
      op: 'geo_sign_test',
      observation: {
        schema: 'grand-finale.geo-evidence/v1', session: session.id,
        plan_digest: session.plan.digest, observer: session.observers[0], nonce: `probe-${seq}`,
        seq, kind: 'fix', position: point(at), accuracy_m: accuracy, provenance: 'synthetic',
        sensor_time: later(session.start, t), signature: '',
      },
    }),
  }));
}

const replay = (engine, session, entries) => engine({
  op: 'geo_evaluate', session, entries, now: entries.at(-1).at,
});

/** Where the first fence of a session stands. */
const anchorOf = (fence) => pair(fence.center ?? fence.path?.[0] ?? fence.rings[0][0]);

/** A square with a square hole around a place, so every session is asked about a polygon too. */
function ringAround(anchor, R) {
  const { from } = frameAt(anchor, R);
  const square = (m) => [[-m, -m], [m, -m], [m, m], [-m, m]].map((xy) => point(from(xy)));
  return {
    id: 'probe-ring', kind: 'polygon', role: 'zone', label: 'Probe ring', hysteresis_m: 10,
    min_dwell_s: 0, rings: [square(400), square(150)],
  };
}

/**
 * One fix beside each fence, at growing distances in four directions and with two accuracies. The
 * first fix of a log passes the filter unchanged, so the margin the trace names in whole metres
 * is the geometry's. The side is judged wherever half a metre could not change it.
 */
const side = {
  asks: () => null,
  judge({ session, oracle, engine }) {
    const anchor = anchorOf(session.geofences[0]);
    const asked = reopened(engine, session, {
      geofences: [...session.geofences, ringAround(anchor, oracle.R)],
    });
    const failures = [];
    let checks = 0;
    const { from } = frameAt(anchor, oracle.R);
    const places = [0, 40, 75, 160, 390, 430, 980, 1100].flatMap((m) => [[m, 0], [0, m],
      [-m * 0.6, m * 0.8], [m * 0.8, -m * 0.6]]);
    for (const [i, xy] of places.entries()) {
      const at = from(xy);
      const accuracy = i % 2 ? 25 : 3;
      const trace = replay(engine, asked, fixes(engine, asked, [[60, at, accuracy]]));
      for (const [k, fence] of asked.geofences.entries()) {
        checks += 1;
        const said = trace.fences[k];
        const input = shapeOf(fence, at, accuracy);
        const where = `${fence.id} at ${at}`;
        const refused = refusals(oracle, input);
        if (refused.length) {
          failures.push(...refused.map((f) => `${where}: ${f}`));
          continue;
        }
        const [margin, slack] = marginOf(oracle, input);
        if (Math.abs(said.margin_m - margin) > slack) {
          failures.push(`${where}: the margin is ${said.margin_m} m, the oracle's is ${margin}`);
        }
        const band = fence.hysteresis_m + accuracy;
        const want = oracle.sideOf(margin, band);
        const clear = Math.abs(Math.abs(margin) - band) > slack;
        if (clear && said.latest !== want) {
          failures.push(`${where}: the side is ${said.latest}, the margin ${margin} says ${want}`);
        }
      }
    }
    return { checks, failures };
  },
};

/**
 * Two fixes a second apart, farther than anyone moves: the refusal names the speed, which over one
 * second is the distance between them in whole metres.
 */
const distance = {
  asks: () => null,
  judge({ session, oracle, engine }) {
    const a = anchorOf(session.geofences[0]);
    const far = [[0, 5e6], [5e6, 0], [-3e7, 4e7], [4.5e8, -9e8], [-8e8, 1.7e9]];
    const failures = [];
    for (const [north, east] of far) {
      const b = [a[0] + north, a[1] + east];
      const { events } = replay(engine, session, fixes(engine, session, [[60, a, 0], [61, b, 0]]));
      const said = events.find((e) => e.kind === 'implausible_jump')?.speed_mps;
      const want = oracle.sphereDistance(a, b);
      if (!(Math.abs(said - want) <= 0.5 + 1e-6 * want)) {
        failures.push(`${a} to ${b} is ${said} m, on the sphere ${want}`);
      }
    }
    return { checks: far.length, failures };
  },
};

/** Shapes on both sides of every limit of the geometry: a pole, the antimeridian, too few points. */
const LIMITS = [
  { kind: 'circle', center: [899_000_000, 0], radius_m: 5000 },
  { kind: 'circle', center: [899_000_000, 0], radius_m: 20_000 },
  { kind: 'circle', center: [0, 1_799_900_000], radius_m: 500 },
  { kind: 'circle', center: [0, 1_799_900_000], radius_m: 5000 },
  { kind: 'circle', center: [600_000_000, -1_799_900_000], radius_m: 500 },
  { kind: 'circle', center: [600_000_000, -1_799_900_000], radius_m: 700 },
  { kind: 'corridor', path: [[0, 0], [0, 1_000_000]], half_width_m: 100 },
  { kind: 'corridor', path: [[0, 0], [0, 0]], half_width_m: 100 },
  { kind: 'corridor', path: [[0, -1_700_000_000], [0, 1_700_000_000]], half_width_m: 100 },
  { kind: 'corridor', path: [[0, 0], [899_999_000, 0]], half_width_m: 100 },
  { kind: 'polygon', rings: [[[0, 0], [0, 1_000_000], [1_000_000, 0]]] },
  { kind: 'polygon', rings: [[[0, 0], [0, 1_000_000], [0, 0]]] },
  { kind: 'polygon', rings: [[[0, -1_700_000_000], [0, 1_700_000_000], [1_000_000, 0]]] },
  { kind: 'polygon', rings: [[[900_000_000, 0], [0, 1_000_000], [1_000_000, 0]]] },
].map(({ center, path, rings, ...f }, i) => ({
  id: `limit-${i}`, role: f.kind === 'corridor' ? 'route' : 'zone', label: 'Limit',
  hysteresis_m: 0, min_dwell_s: 0, ...f,
  ...(center && { center: point(center) }),
  ...(path && { path: path.map(point) }),
  ...(rings && { rings: rings.map((r) => r.map(point)) }),
}));

/** The session refuses exactly the shapes AlgoGlyph's precondition refuses. */
const domain = {
  asks: () => null,
  judge({ session, oracle, engine }) {
    const failures = [];
    const all = [...session.geofences, ...LIMITS];
    for (const fence of all) {
      const { problems } = engine({
        op: 'safety_validate', session: { ...session, geofences: [fence] },
      });
      const said = problems.filter((p) => p.code.startsWith('fence_')).map((p) => p.code);
      const input = shapeOf(fence, [0, 0]);
      const want = oracle.VALIDATORS['geofence-shape-in-domain'].check(input);
      if ((want !== null) !== said.length > 0) {
        failures.push(`${fence.id}: the oracle says ${want ?? 'in domain'}, the session [${said}]`);
      }
    }
    return { checks: all.length, failures };
  },
};

/** The edges of open rings as segments `[x1, y1, x2, y2]`, and whether two are neighbours in one. */
export function outlineOf(rings) {
  const edges = rings.flatMap((ring, r) => ring.map((a, i) => (
    { r, i, n: ring.length, s: [a, ring[(i + 1) % ring.length]].flatMap(([lat, lon]) => [lon, lat]) })));
  const beside = ([a, b]) => edges[a].r === edges[b].r
    && [1, edges[a].n - 1].includes(edges[b].i - edges[a].i);
  return { segments: edges.map((e) => e.s), beside };
}

/** Outlines that turn corners, touch, cross or lie one in another, on a grid of ten metres or so. */
export const OUTLINES = {
  square: [[[0, 0], [0, 9], [9, 9], [9, 0]]],
  'a corner turned inwards': [[[0, 0], [0, 9], [4, 3], [9, 9], [9, 0]]],
  'a corner on a straight side': [[[0, 0], [0, 4], [0, 9], [9, 0]]],
  'a star in one stroke': [[[10, 0], [-8, 6], [3, -9], [3, 9], [-8, -6]]],
  'a bow tie': [[[0, 0], [9, 9], [0, 9], [9, 0]]],
  'a spike along its own edge': [[[0, 0], [0, 9], [0, 5], [9, 5]]],
  'two loops in one point': [[[0, 0], [0, 8], [4, 4], [8, 8], [8, 0], [4, 4]]],
  'a miss by one': [[[0, 0], [0, 900], [899, 451], [899, 900], [900, 900], [900, 0]]],
  'a hole inside': [[[0, 0], [0, 9], [9, 9], [9, 0]], [[3, 3], [3, 6], [6, 6], [6, 3]]],
  'a hole that touches': [[[0, 0], [0, 9], [9, 9], [9, 0]], [[0, 3], [3, 6], [6, 3]]],
  'a hole across': [[[0, 0], [0, 9], [9, 9], [9, 0]], [[3, 3], [3, 12], [6, 12], [6, 3]]],
};

/** The session refuses an outline exactly when two edges meet that are not neighbours in a ring. */
const outline = {
  asks: () => null,
  judge({ session, oracle, engine }) {
    const failures = [];
    for (const [name, small] of Object.entries(OUTLINES)) {
      const rings = small.map((r) => r.map(([lat, lon]) => [lat * 1000, lon * 1000]));
      const fence = {
        id: 'outline', kind: 'polygon', role: 'zone', label: name, hysteresis_m: 0, min_dwell_s: 0,
        rings: rings.map((r) => r.map(point)),
      };
      const { problems } = engine({
        op: 'safety_validate', session: { ...session, geofences: [fence] },
      });
      const said = problems.some((p) => p.code === 'fence_ring_crosses');
      const { segments, beside } = outlineOf(rings);
      failures.push(...refusals(oracle, { segments }).map((f) => `${name}: ${f}`));
      const met = oracle.meetingPairs(segments).filter((p) => !beside(p));
      if (said !== met.length > 0) {
        failures.push(`${name}: the oracle finds edges ${JSON.stringify(met)} meeting, `
          + `the session ${said ? 'refuses' : 'accepts'} the outline`);
      }
    }
    return { checks: Object.keys(OUTLINES).length, failures };
  },
};

/**
 * A walk past the first fence with jitter, a fix every minute. The recording is what the filter
 * gets (metres east and north of the first fix, as 32-bit numbers); the oracle's weighted sums say
 * where the walker is, and the margin of that place is what the trace must name. A walk on which
 * smoothing changes no margin by more than the tolerance would prove nothing and is said to.
 */
const smooth = {
  asks: () => null,
  judge({ session, oracle, oracles, engine }) {
    const earth = oracles.get(EARTH);
    if (!earth) return { checks: 0, failures: [`AlgoGlyph has no oracle for ${EARTH}`] };
    const [fence] = session.geofences;
    const anchor = anchorOf(fence);
    const { from } = frameAt(anchor, earth.R);
    const jitter = [0, 38, -27, 31, -40, 22, -35, 40, -18, 29, -33, 12];
    const list = jitter.map((j, k) => [60 * (k + 1), from([-300 + 50 * k + j, j * 0.7]), 5]);
    const entries = fixes(engine, session, list);
    const frame = frameAt(list[0][1], earth.R);
    const metres = list.map(([, at]) => frame.to(at).map(Math.fround));
    const { min_cutoff_mhz: f, beta_micro: b, d_cutoff_mhz: d } = session.location.smoothing;
    const input = {
      t_ms: list.map(([t]) => t * 1000), channels: [0, 1].map((c) => metres.map((m) => m[c])),
      missing: [], min_cutoff: f / 1e3, beta: b / 1e6, d_cutoff: d / 1e3,
    };
    const refused = refusals(oracle, input);
    if (refused.length) return { checks: 1, failures: refused };
    const [east, north] = [0, 1].map((c) => oracle.reference(input, c));
    const marginAt = (at) => marginOf(earth, shapeOf(fence, at));
    const failures = [];
    let changed = 0;
    list.forEach(([, raw], k) => {
      const said = replay(engine, session, entries.slice(0, k + 1)).fences[0].margin_m;
      // Both frames round a place to 10^-7 degrees, about a centimetre each way.
      const [want, rounding] = marginAt(frame.from([east[k].y, north[k].y]));
      const slack = rounding + 0.05;
      if (Math.abs(said - want) > slack) {
        failures.push(`fix ${k + 1}: the margin is ${said} m, the smoothed place has ${want}`);
      }
      if (Math.abs(marginAt(raw)[0] - want) > 2 * slack) changed += 1;
    });
    if (!changed) failures.push('smoothing changed no margin of the walk: the probe proves nothing');
    return { checks: list.length, failures };
  },
};

/** The adapters by node of registry/architecture.toml, and what each is asked with. */
export const PLAN_PROBES = { routes, calendar, coverage };
export const SESSION_PROBES = { smooth, distance, side, domain, outline };
