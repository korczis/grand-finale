//! A simulation's own flowchart: what happened in that one run, derived from the engine's trace.
//! Two runs of one plan share the plan's graph, so that graph cannot tell them apart; this one
//! shows the decisions the run made, in order, and every piece of evidence entering the decision
//! it was weighed in. Nothing is typed per scenario: a new fixture draws itself, and `twins`
//! refuses two runs that would draw the same picture (rule project.every-simulation-is-its-own).

use super::{
    node_kind, offset, topology, who_label, ArchEdge, ArchNode, Ctx, Kind, Page, Registry, Sim,
};
use gf_engine::eval::Event;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The file of a run's flowchart, under `site/static/`.
pub fn src(scenario: &str, lang: &str) -> String {
    format!("gen/graph/run-{scenario}.{lang}.json")
}

/// A run as the graph component and the player read it: the projection and, for every step of the
/// trace, the node it is on and the edge that led there.
pub struct Run {
    pub graph: Value,
    pub nodes: Vec<String>,
    pub edges: Vec<String>,
}

impl Run {
    /// What the drawing calls the node of step `i`.
    pub fn name(&self, i: usize) -> &str {
        let nodes = self.graph["nodes"].as_array();
        nodes
            .into_iter()
            .flatten()
            .find(|n| n["id"] == self.nodes[i].as_str())
            .and_then(|n| n["kind_name"].as_str())
            .unwrap_or_default()
    }
}

/// One decision of a run: the steps the engine took at one place of the plan until it decided.
struct Beat {
    place: String,
    cycle: Option<u32>,
    steps: Vec<usize>,
    closed: bool,
}

/// Evidence and records: they enter a decision, they are never one.
fn is_evidence(e: &Event) -> bool {
    matches!(
        e.kind.as_str(),
        "accepted" | "rejected" | "ignored" | "late"
    )
}

/// Put the pause after failed rounds where it happened. The engine records it before the rounds it
/// speaks of, with the time they began; a reader would see the plan pause and then go on asking.
/// It stands behind the last record of its cycle, at that record's time. Every page reads the run
/// after this, so no two of them tell it in a different order. The answer is the engine's own
/// record, for the view that promises it: for each entry the step it became and its time.
pub fn settle(events: &mut Vec<Event>) -> Vec<(usize, String)> {
    let mut record: Vec<(usize, String)> = events
        .iter()
        .enumerate()
        .map(|(i, e)| (i, e.at.clone()))
        .collect();
    let Some(at) = events.iter().position(|e| e.rule == "coordination.pause") else {
        return record;
    };
    let mut pause = events.remove(at);
    match events.iter().rposition(|e| e.cycle == pause.cycle) {
        Some(last) if last >= at => {
            pause.at = events[last].at.clone();
            events.insert(last + 1, pause);
            record[at].0 = last + 1;
            for r in &mut record[at + 1..=last + 1] {
                r.0 -= 1;
            }
        }
        _ => events.insert(at, pause),
    }
    record
}

/// The steps as the engine recorded them, when a page tells them in another order; none when the
/// two are the same.
pub fn record(sim: &Sim, steps: &[Value]) -> Option<Vec<Value>> {
    if sim.record.iter().enumerate().all(|(i, (n, _))| i == *n) {
        return None;
    }
    let entry = |(n, at): &(usize, String)| {
        let mut s = steps[*n].clone();
        s["at"] = json!(at);
        s["offset"] = json!(offset(sim, at));
        s
    };
    Some(sim.record.iter().map(entry).collect())
}

/// The decisions of a run in order and, for each piece of evidence, the decision it entered; none
/// when it came after the last one.
fn beats(sim: &Sim) -> (Vec<Beat>, Vec<(usize, Option<usize>)>) {
    let events = &sim.trace.events;
    let opening = |place: &str| node_kind(&sim.plan, Some(place)) == Some("schedule");
    let mut out: Vec<Beat> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    let mut entered: Vec<(usize, Option<usize>)> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if is_evidence(e) {
            waiting.push(i);
            continue;
        }
        let place = match (&e.node, out.last()) {
            (Some(n), _) => n.clone(),
            (None, Some(b)) => b.place.clone(),
            (None, None) => String::new(),
        };
        // Opening a cycle and sending its challenge are one thing to a reader.
        let goes_on = out.last().is_some_and(|b| {
            !b.closed && b.cycle == e.cycle && (b.place == place || opening(&b.place))
        });
        if !goes_on {
            out.push(Beat {
                place: place.clone(),
                cycle: e.cycle,
                steps: Vec::new(),
                closed: false,
            });
        }
        let at = out.len() - 1;
        let beat = &mut out[at];
        beat.place = place;
        beat.steps.push(i);
        // A question and what came of it are two moments: the answers stand between them.
        beat.closed = matches!(e.kind.as_str(), "request" | "outcome" | "status" | "intent");
        entered.extend(waiting.drain(..).map(|w| (w, Some(at))));
    }
    entered.extend(waiting.into_iter().map(|w| (w, None)));
    (out, entered)
}

/// Who a piece of evidence came from or through, in plain words; empty when the trace names nobody.
fn source(reg: &Registry, lang: &str, e: &Event) -> String {
    if let Some((_, rest)) = e.detail.split_once("activity (") {
        let what = rest.split(')').next().unwrap_or_default();
        return reg.ui(lang, &format!("run_activity_{what}"));
    }
    if e.kind == "rejected" && e.detail.starts_with("cancellation ") {
        return reg.ui(lang, "run_stand_down");
    }
    for word in e
        .detail
        .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_'))
    {
        match word.split_once('.') {
            Some(("friend", _)) => return who_label(reg, lang, word),
            Some(("coord", id)) => {
                return reg
                    .ui(lang, "run_server")
                    .replace("{id}", &id.to_uppercase())
            }
            Some(("ch", id)) => return reg.ui(lang, &format!("run_channel_{id}")),
            _ => {}
        }
    }
    String::new()
}

/// What a piece of evidence was: a refusal names its reason, the rest its step's own label.
fn evidence_text(reg: &Registry, lang: &str, e: &Event, label: &str) -> String {
    let what = match e.rule.strip_prefix("evidence.rejected.") {
        Some(reason) => reg.ui(lang, &format!("run_refused_{reason}")),
        None if e.rule == "attestation.conflicting" => reg.ui(lang, "run_conflicting"),
        // A repeated record says what it repeats: an answer, or only a report about a channel.
        None if e.rule == "evidence.duplicate" => {
            let inside = e
                .detail
                .split_once('(')
                .and_then(|(_, r)| r.split_once(')'));
            let of = inside.map(|(what, _)| what).unwrap_or_default();
            reg.ui(lang, &format!("run_duplicate_{of}"))
        }
        None => label.to_string(),
    };
    match source(reg, lang, e) {
        s if s.is_empty() => what,
        s => format!("{s}: {what}"),
    }
}

/// The kind a piece of evidence is drawn as. A record that contradicts another is refused by the
/// engine too, but it decides something: the friend's vote is void, the servers' round fails.
fn evidence_kind(e: &Event) -> &str {
    match e.rule.as_str() {
        "attestation.conflicting" | "coordination.disagreement" => "conflict",
        _ => &e.kind,
    }
}

/// What a decision came to, in plain words.
fn beat_text(
    reg: &Registry,
    sim: &Sim,
    lang: &str,
    beat: &Beat,
    first: bool,
    label: &str,
) -> String {
    let e = &sim.trace.events[beat.steps[beat.steps.len() - 1]];
    // The first decision names the plan: runs of two plans can go the same way to the end.
    if first && e.rule == "challenge.issued" {
        if let Some(t) = reg.templates.iter().find(|t| t.id == sim.plan.id) {
            return format!("{}: {label}", t.title.get(lang));
        }
    }
    if let Some(i) = sim
        .trace
        .intents
        .iter()
        .find(|i| e.kind == "intent" && e.detail.starts_with(&i.effect_id))
    {
        let who: Vec<String> = i
            .recipients
            .iter()
            .map(|r| who_label(reg, lang, r))
            .collect();
        let what = reg.ui(lang, &format!("intent_{}", i.kind));
        return format!("{what}: {}", who.join(", "));
    }
    if e.rule.starts_with("cycle.") {
        return reg.ui(lang, &format!("run_{}", e.rule.replace('.', "_")));
    }
    if node_kind(&sim.plan, Some(&beat.place)) == Some("branch") {
        let way = sim
            .trace
            .cycles
            .iter()
            .filter(|c| Some(c.cycle) == beat.cycle)
            .flat_map(|c| &c.path)
            .find(|s| s.node == beat.place)
            .map(|s| s.outcome.clone())
            .unwrap_or_default();
        return reg.ui(lang, &format!("run_route_{way}"));
    }
    if matches!(e.rule.as_str(), "quorum.met" | "quorum.unmet") {
        let count: Vec<&str> = e
            .detail
            .split(|c: char| !c.is_ascii_digit())
            .filter(|w| !w.is_empty())
            .collect();
        if let [have, need, ..] = count[..] {
            let of = reg.ui(lang, "run_count");
            let of = of.replace("{have}", have).replace("{need}", need);
            return format!("{label} ({of})");
        }
    }
    label.to_string()
}

/// The kind a decision is drawn as: the plan node's own, but for the parts of an effect, where one
/// node holds the servers' rounds, the pause and the effect itself, and for the results: what the
/// friends answered and how many of them it was are named without promising the outcome.
fn beat_kind<'a>(sim: &'a Sim, beat: &Beat) -> &'a str {
    let e = &sim.trace.events[beat.steps[beat.steps.len() - 1]];
    match e.rule.as_str() {
        _ if e.kind == "intent" => "effect",
        "coordination.pause" => "pause",
        "coordination.round_opened" => "round",
        "attestation.collected" | "attestation.contact_confirmed" => "replies",
        r if r.starts_with("cycle.") => "complete",
        r if r.starts_with("coordination.") => "check",
        r if r.starts_with("quorum.") => "count",
        _ => node_kind(&sim.plan, Some(&beat.place)).unwrap_or("pause"),
    }
}

/// The flowchart of a scenario's run; `steps` are its steps as the page shows them.
pub fn of(ctx: &Ctx, scenario: &str, steps: &[Value], lang: &str) -> Run {
    project(ctx.reg, &ctx.sims[scenario], steps, lang, |p| ctx.gh(p))
}

/// A run's flowchart in one language.
fn project(
    reg: &Registry,
    sim: &Sim,
    steps: &[Value],
    lang: &str,
    gh: impl Fn(&str) -> String,
) -> Run {
    let events = &sim.trace.events;
    // A card names who spoke before the words (`source`), so it takes the words alone.
    let said = |i: usize| steps[i].get("said").unwrap_or(&steps[i]["label"]);
    let label = |i: usize| said(i).as_str().unwrap_or_default();
    let (beats, entered) = beats(sim);
    let node = |id: &str, kind: &str, text: String, status: &str| ArchNode {
        id: id.into(),
        kind: kind.into(),
        status: status.into(),
        source: "crates/gf-engine/src/eval.rs".into(),
        cs: text.clone(),
        en: text,
    };
    let edge = |from: &str, to: &str, words: String| ArchEdge {
        from: from.into(),
        to: to.into(),
        cs: words.clone(),
        en: words,
    };
    let mut on = vec![String::new(); events.len()];
    let mut by = vec![String::new(); events.len()];
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut visits: BTreeMap<&str, usize> = BTreeMap::new();
    let mut ids: Vec<String> = Vec::new();
    for b in &beats {
        let n = visits.entry(b.place.as_str()).or_default();
        *n += 1;
        ids.push(if *n == 1 {
            b.place.clone()
        } else {
            format!("{}.{n}", b.place)
        });
    }
    for (k, b) in beats.iter().enumerate() {
        // Evidence stands before the decision it entered, so a drawing reads in the run's order.
        for (i, _) in entered.iter().filter(|(_, to)| *to == Some(k)) {
            on[*i] = format!("step-{}", i + 1);
            by[*i] = format!("{}:{}", on[*i], ids[k]);
            let text = evidence_text(reg, lang, &events[*i], label(*i));
            nodes.push(node(
                &on[*i],
                evidence_kind(&events[*i]),
                text,
                "implemented",
            ));
            edges.push(edge(&on[*i], &ids[k], offset(sim, &events[*i].at)));
        }
        let last = b.steps[b.steps.len() - 1];
        let kind = beat_kind(sim, b);
        let status = if kind == "effect" {
            "simulated"
        } else {
            "implemented"
        };
        let text = beat_text(reg, sim, lang, b, k == 0, label(last));
        nodes.push(node(&ids[k], kind, text, status));
        let mut came = String::new();
        if k > 0 {
            // The way into a decision says when it was reached: its first step, not its last.
            let words = offset(sim, &events[b.steps[0]].at);
            edges.push(edge(&ids[k - 1], &ids[k], words));
            came = format!("{}:{}", ids[k - 1], ids[k]);
        }
        for i in &b.steps {
            on[*i] = ids[k].clone();
            by[*i] = came.clone();
        }
    }
    for (i, _) in entered.iter().filter(|(_, to)| to.is_none()) {
        let Some(last) = ids.last() else { break };
        on[*i] = format!("step-{}", i + 1);
        by[*i] = format!("{last}:{}", on[*i]);
        let text = evidence_text(reg, lang, &events[*i], label(*i));
        nodes.push(node(
            &on[*i],
            evidence_kind(&events[*i]),
            text,
            "implemented",
        ));
        edges.push(edge(last, &on[*i], offset(sim, &events[*i].at)));
    }
    let mut graph = topology(
        &format!("run-{}", sim.scenario),
        &nodes,
        &edges,
        lang,
        |k| reg.ui(lang, k),
        gh,
        |s| super::status_label(reg, lang, s),
    );
    // Evidence came after the decision before the one it entered: the drawing keeps that order.
    for n in graph["nodes"].as_array_mut().into_iter().flatten() {
        let into = entered
            .iter()
            .find(|(i, _)| n["id"] == json!(on[*i]))
            .and_then(|(_, to)| *to);
        if let Some(k) = into.filter(|k| *k > 0) {
            n["after"] = json!(ids[k - 1]);
        }
    }
    // The player names an edge by its two ends, the way it names a step's way in.
    for e in graph["edges"].as_array_mut().into_iter().flatten() {
        e["id"] = json!(format!(
            "{}:{}",
            e["from"].as_str().unwrap_or_default(),
            e["to"].as_str().unwrap_or_default()
        ));
    }
    Run {
        graph,
        nodes: on,
        edges: by,
    }
}

/// What a reader sees of a flowchart: its words and how they connect, without ids and names.
fn picture(g: &Value) -> String {
    let words: BTreeMap<&str, &str> = g["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| Some((n["id"].as_str()?, n["sub"].as_str()?)))
        .collect();
    let mut seen: Vec<String> = words.values().map(|w| w.to_string()).collect();
    for e in g["edges"].as_array().into_iter().flatten() {
        let end = |k: &str| words.get(e[k].as_str().unwrap_or_default()).copied();
        seen.push(format!(
            "{:?} {} {:?}",
            end("from"),
            e["outcome"],
            end("to")
        ));
    }
    seen.sort();
    seen.join("\n")
}

/// The runs no reader could tell apart and the words a flowchart lacks, as build problems.
pub fn problems(graphs: &[(String, Value)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    for (name, g) in graphs {
        if g.to_string().contains("[[missing ui.") {
            out.push(format!(
                "{name}: its flowchart lacks words in registry/site.toml"
            ));
        }
        if let Some(other) = seen.insert(picture(g), name) {
            out.push(format!(
                "{name} and {other} draw the same flowchart: every simulation is its own"
            ));
        }
    }
    out
}

/// The pages whose subject is a plan: only they may draw its graph, which many runs share. On the
/// page walked with the reader's own keys no run exists before the reader signs: its drawing is the
/// plan with the place the reader has reached, and `repeated` leaves that plan to it alone.
fn about_a_plan(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::How | Kind::Simulate | Kind::Paper | Kind::OwnKeys
    )
}

/// What a page draws: its own diagram, its simulation's flowchart and those it lets play.
fn drawings(p: &Page) -> (Option<String>, BTreeSet<String>) {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    let own = text(p.extra.get("graph_src")).or_else(|| {
        let run = matches!(p.kind, Kind::Simulation | Kind::UseCase);
        run.then(|| text(p.extra.get("sim").and_then(|s| s.get("graph"))))
            .flatten()
    });
    let played = p.extra.get("graphs").and_then(Value::as_array);
    let played = played.into_iter().flatten().filter_map(Value::as_str);
    (own, played.map(str::to_string).collect())
}

/// The pages that show a drawing which is not theirs: one diagram repeated across pages explains
/// none of them. A scenario and its simulation are two views of one run and share it.
pub fn repeated(pages: &[Page], plans: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut owner: BTreeMap<String, &Page> = BTreeMap::new();
    let mut sets: BTreeMap<(&str, BTreeSet<String>), &Page> = BTreeMap::new();
    let walked: BTreeMap<String, &Page> = pages
        .iter()
        .filter(|p| p.kind == Kind::OwnKeys)
        .filter_map(|p| Some((drawings(p).0?, p)))
        .collect();
    for p in pages {
        let (own, played) = drawings(p);
        if let Some(w) = own.as_ref().and_then(|g| walked.get(g)) {
            if w.path != p.path && about_a_plan(p.kind) {
                out.push(format!(
                    "{} draws the plan the reader walks on {}",
                    p.path, w.path
                ));
            }
        }
        if !about_a_plan(p.kind) {
            for g in own.iter().chain(&played).filter(|g| plans.contains(*g)) {
                out.push(format!(
                    "{}: draws the plan graph {g}, which every run of that plan shares",
                    p.path
                ));
            }
        }
        let twins = |a: Kind, b: Kind| {
            matches!(
                (a, b),
                (Kind::Simulation, Kind::UseCase) | (Kind::UseCase, Kind::Simulation)
            )
        };
        if let Some(g) = own.filter(|g| !plans.contains(g)) {
            match owner.get(&g) {
                Some(o) if !twins(o.kind, p.kind) => {
                    out.push(format!("{} and {} draw the same {g}", o.path, p.path));
                }
                Some(_) => {}
                None => {
                    owner.insert(g, p);
                }
            }
        }
        if p.kind == Kind::AcademyLesson && !played.is_empty() {
            if let Some(o) = sets.insert((p.lang.as_str(), played), p) {
                out.push(format!("{} and {} play the same runs", o.path, p.path));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn registry() -> Registry {
        Registry::load(&root()).expect("the registry loads")
    }

    /// Every fixture the engine runs as a cycle scenario, never a typed list.
    fn scenarios() -> Vec<Sim> {
        let mut ids: Vec<String> = std::fs::read_dir(root().join("fixtures/scenarios"))
            .unwrap()
            .filter_map(|f| f.unwrap().file_name().into_string().ok())
            .filter_map(|f| f.strip_suffix(".scenario.json").map(str::to_string))
            .collect();
        ids.sort();
        ids.iter()
            .filter_map(|id| super::super::simulate(&root(), id).ok())
            .collect()
    }

    fn drawn(reg: &Registry, sim: &Sim, lang: &str) -> Run {
        let label = |e: &Event| reg.label(&e.rule, lang).unwrap_or_default();
        let steps: Vec<Value> = sim
            .trace
            .events
            .iter()
            .map(|e| json!({"label": label(e)}))
            .collect();
        project(reg, sim, &steps, lang, |p| p.to_string())
    }

    fn ids(g: &Value, key: &str) -> Vec<String> {
        let of = g[key].as_array().unwrap().iter();
        of.map(|x| x["id"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn every_step_stands_on_its_own_run() {
        let reg = registry();
        let sims = scenarios();
        assert!(sims.len() > 12, "{} scenarios", sims.len());
        for lang in super::super::LANGS {
            let mut all = Vec::new();
            for sim in &sims {
                let run = drawn(&reg, sim, lang);
                let (nodes, edges) = (ids(&run.graph, "nodes"), ids(&run.graph, "edges"));
                let unique: BTreeSet<&String> = nodes.iter().chain(&edges).collect();
                assert_eq!(unique.len(), nodes.len() + edges.len(), "{}", sim.scenario);
                assert_eq!(run.nodes.len(), sim.trace.events.len());
                for (n, e) in run.nodes.iter().zip(&run.edges) {
                    assert!(nodes.contains(n), "{}: step on '{n}'", sim.scenario);
                    assert!(e.is_empty() || edges.contains(e), "{}: {e}", sim.scenario);
                }
                // A step is named by what its node says, never by the plan's word for the place.
                assert!(run.nodes.iter().enumerate().all(|(i, id)| {
                    let mut all = run.graph["nodes"].as_array().unwrap().iter();
                    let name = all.find(|n| n["id"] == id.as_str()).unwrap()["kind_name"].as_str();
                    !run.name(i).is_empty() && Some(run.name(i)) == name
                }));
                // Every part is a step of this run: none of the plan's other branches is drawn.
                let visited: BTreeSet<&String> = run.nodes.iter().collect();
                assert_eq!(visited.len(), nodes.len(), "{}", sim.scenario);
                all.push((sim.scenario.clone(), run.graph));
            }
            assert_eq!(problems(&all), Vec::<String>::new());
        }
    }

    #[test]
    fn a_run_shows_what_was_refused_and_what_it_came_to() {
        let reg = registry();
        let sim = |id: &str| super::super::simulate(&root(), id).unwrap();
        let words = |id: &str| {
            let run = drawn(&reg, &sim(id), "en");
            let of = run.graph["nodes"].as_array().unwrap().iter();
            of.map(|n| {
                format!(
                    "{}|{}",
                    n["kind"].as_str().unwrap(),
                    n["sub"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
        };
        let forged = words("forged-and-replayed");
        assert!(
            forged.contains(&"threat|SMS: a wrong code".to_string()),
            "{forged:?}"
        );
        let outage = words("channel-outage");
        assert_eq!(outage.len(), 3, "{outage:?}");
        let released = words("silent-release");
        assert!(
            released.last().unwrap().starts_with("effect|"),
            "{released:?}"
        );
        assert!(
            released
                .iter()
                .any(|w| w.contains("(confirmed: 2, needed: 2)")),
            "{released:?}"
        );
        let has =
            |id: &str, w: &str| assert!(words(id).contains(&w.to_string()), "{:?}", words(id));
        // The first decision names the plan, also when a stray record came before it.
        has(
            "malformed-and-duplicates",
            "challenge|A journalist on assignment: Challenge issued (simulated)",
        );
        has(
            "cancel-after-effect",
            "threat|Stand-down: the signature does not match",
        );
        has(
            "malformed-and-duplicates",
            "pause|The same answer came twice; it counts once",
        );
        assert!(words("conflicting-attestations")
            .iter()
            .any(|w| w.starts_with("threat|Ana: ")));
        assert!(
            words("early-stand-down").contains(&"complete|Stopped by you, nothing happens".into())
        );
    }

    #[test]
    fn evidence_follows_the_decision_before_it_and_a_late_one_trails() {
        let reg = registry();
        let run = |id: &str| drawn(&reg, &super::super::simulate(&root(), id).unwrap(), "cs");
        let forged = run("forged-and-replayed");
        let nodes = forged.graph["nodes"].as_array().unwrap();
        assert!(nodes.iter().any(|n| n["after"] == "challenge.2"));
        let late = run("cancel-after-effect");
        let last = late.nodes.last().unwrap();
        let edge = late.edges.last().unwrap();
        assert!(edge.ends_with(&format!(":{last}")), "{edge}");
        assert!(last.starts_with("step-"), "{last}");
    }

    #[test]
    fn the_pause_stands_behind_the_last_failed_round() {
        let sim = super::super::simulate(&root(), "no-agreement").unwrap();
        let events = &sim.trace.events;
        let at = |r: &str| events.iter().rposition(|e| e.rule == r).unwrap();
        let (pause, failed) = (at("coordination.pause"), at("coordination.round_failed"));
        assert_eq!(pause, failed + 1);
        assert_eq!(events[pause].at, events[failed].at);
        // The record keeps the engine's order and time: the pause first, every step exactly once.
        let recorded = sim.record.iter().position(|(n, _)| *n == pause).unwrap();
        assert!(recorded < failed && sim.record[recorded].1 < events[pause].at);
        let mut all: Vec<usize> = sim.record.iter().map(|(n, _)| *n).collect();
        all.sort_unstable();
        assert_eq!(all, (0..events.len()).collect::<Vec<_>>());
        let steps: Vec<Value> = (0..events.len()).map(|n| json!({"n": n + 1})).collect();
        let told = record(&sim, &steps).unwrap();
        assert_eq!(told[recorded]["n"], pause + 1);
        assert_eq!(told[recorded]["offset"], "+10d");
        let plain = super::super::simulate(&root(), "silent-release").unwrap();
        assert!(record(&plain, &steps).is_none());
        // A pause with nothing behind it, and a run without one, stay as the engine wrote them.
        let mut alone = vec![events[pause].clone()];
        settle(&mut alone);
        assert_eq!(alone.len(), 1);
        alone[0].rule = "pause.declared".into();
        settle(&mut alone);
        assert_eq!(alone[0].rule, "pause.declared");
    }

    #[test]
    fn a_question_comes_before_its_answers_and_the_result_after_them() {
        let reg = registry();
        for sim in scenarios() {
            let run = drawn(&reg, &sim, "en");
            let nodes = run.graph["nodes"].as_array().unwrap();
            let of = |i: usize| {
                nodes
                    .iter()
                    .position(|n| n["id"] == run.nodes[i].as_str())
                    .unwrap()
            };
            let events = &sim.trace.events;
            for (i, e) in events.iter().enumerate().filter(|(_, e)| {
                e.rule.starts_with("attestation.") && is_evidence(e)
                    || matches!(
                        e.rule.as_str(),
                        "coordination.ack" | "coordination.disagreement"
                    )
            }) {
                let asked = if e.rule.starts_with("coord") {
                    "coordination.round_opened"
                } else {
                    "attestation.escalated"
                };
                let q = events[..i].iter().rposition(|x| x.rule == asked).unwrap();
                assert!(
                    of(q) < of(i),
                    "{}: {} before its question",
                    sim.scenario,
                    e.detail
                );
                assert_eq!(
                    nodes[of(i)]["after"],
                    nodes[of(q)]["id"],
                    "{}",
                    sim.scenario
                );
            }
            // The way into every decision carries the time its first step was recorded with.
            for (i, e) in events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.kind == "request")
            {
                let wires = run.graph["edges"].as_array().unwrap();
                if let Some(w) = wires.iter().find(|w| w["id"] == run.edges[i].as_str()) {
                    assert_eq!(w["outcome"], offset(&sim, &e.at), "{}", sim.scenario);
                }
            }
        }
        let late = super::super::simulate(&root(), "late-confirmation").unwrap();
        let run = drawn(&reg, &late, "en");
        let at = |r: &str| late.trace.events.iter().position(|e| e.rule == r).unwrap();
        assert_eq!(run.name(at("attestation.escalated")), "Friends are asked");
        assert_eq!(run.name(at("cycle.stood_down")), "End of the cycle");
    }

    #[test]
    fn two_runs_with_one_picture_are_refused() {
        let reg = registry();
        let sim = super::super::simulate(&root(), "channel-outage").unwrap();
        let one = drawn(&reg, &sim, "en").graph;
        let mut two = one.clone();
        two["plan"] = json!("run-a-copy");
        let said = problems(&[("a".into(), one.clone()), ("b".into(), two)]).join("\n");
        assert!(said.contains("b and a draw the same flowchart"), "{said}");
        let mut lost = one;
        lost["nodes"][0]["sub"] = json!("[[missing ui.en.x]]");
        assert!(problems(&[("a".into(), lost)])[0].contains("lacks words"));
    }

    #[test]
    fn a_repeated_diagram_is_refused() {
        let page = |kind: Kind, path: &str, extra: Value| Page {
            kind,
            lang: "cs".into(),
            path: path.into(),
            alt: String::new(),
            title: String::new(),
            description: String::new(),
            template: "",
            weight: None,
            crumbs: Vec::new(),
            social: None,
            extra: extra.as_object().unwrap().clone(),
            body: String::new(),
        };
        let plans = BTreeSet::from(["plan".to_string(), "plan-walked".to_string()]);
        let sim = |g: &str| json!({"sim": {"graph": g}});
        let fine = [
            page(
                Kind::How,
                "how",
                json!({"graph_src": "plan", "graphs": ["plan"]}),
            ),
            page(Kind::Simulation, "sim", sim("run-a")),
            page(Kind::UseCase, "story", sim("run-a")),
            page(
                Kind::Feature,
                "feature",
                json!({"graph_src": "f", "graphs": ["run-a"]}),
            ),
            page(Kind::AcademyLesson, "one", json!({"graphs": ["run-a"]})),
            page(Kind::OwnKeys, "own", json!({"graph_src": "plan-walked"})),
        ];
        assert_eq!(repeated(&fine, &plans), Vec::<String>::new());
        let broken = |last: Page| {
            let mut all = Vec::from(
                fine.each_ref()
                    .map(|p| page(p.kind, &p.path, json!(p.extra))),
            );
            all.push(last);
            repeated(&all, &plans).join("\n")
        };
        let plan = broken(page(Kind::Simulation, "x", sim("plan")));
        assert!(plan.contains("x: draws the plan graph plan"), "{plan}");
        let played = broken(page(Kind::CatalogEntry, "x", json!({"graphs": ["plan"]})));
        assert!(played.contains("x: draws the plan graph"), "{played}");
        let walked = broken(page(Kind::Paper, "x", json!({"graph_src": "plan-walked"})));
        assert_eq!(walked, "x draws the plan the reader walks on own");
        let twice = broken(page(Kind::Simulation, "x", sim("run-a")));
        assert!(twice.contains("sim and x draw the same run-a"), "{twice}");
        let same = broken(page(Kind::Rule, "x", json!({"graph_src": "f"})));
        assert!(same.contains("feature and x draw the same f"), "{same}");
        let lesson = broken(page(
            Kind::AcademyLesson,
            "two",
            json!({"graphs": ["run-a"]}),
        ));
        assert!(
            lesson.contains("one and two play the same runs"),
            "{lesson}"
        );
    }
}
