//! End-to-end semantics over the versioned fixtures: every scenario, determinism, out-of-order
//! input, restart and replay, authorization, the static and runtime safety invariants, policy
//! bounds, cancellation ordering, export/reimport, and property tests over adversarial noise.

use gf_engine::adapters::{apply_intents, sync_log, MemoryStore, OutboxSink, Store};
use gf_engine::eval::{evaluate, evaluate_with, Intent, Trace};
use gf_engine::sim::{parse_scenario, run, run_until, Act, Scenario, SimEvent};
use gf_model::crypto::verify_statement;
use gf_model::time::{parse_instant, parse_span, DAY, HOUR};
use gf_model::validate::{parse_and_validate, validate, AuthState, Issue};
use gf_model::*;
use proptest::prelude::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn plan(id: &str) -> Plan {
    let text =
        std::fs::read_to_string(root().join(format!("fixtures/plans/{id}.plan.json"))).unwrap();
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{id}: {:?}", r.errors);
    assert_eq!(r.authorization, AuthState::Valid, "{id} must be signed");
    p.unwrap()
}

fn scenario(id: &str) -> Scenario {
    parse_scenario(
        &std::fs::read_to_string(root().join(format!("fixtures/scenarios/{id}.scenario.json")))
            .unwrap(),
    )
    .unwrap()
}

fn all_scenarios() -> Vec<Scenario> {
    let mut v: Vec<_> = std::fs::read_dir(root().join("fixtures/scenarios"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".scenario.json"))
        .collect();
    v.sort();
    v.iter()
        .map(|p| parse_scenario(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

fn first(p: &Plan) -> i64 {
    match &p.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!(),
    }
}

fn rules(t: &Trace) -> Vec<&str> {
    t.events.iter().map(|e| e.rule.as_str()).collect()
}

#[test]
fn every_fixture_scenario_meets_its_expectation() {
    let all = all_scenarios();
    assert!(all.len() >= 12, "the fixture set shrank");
    for s in all {
        assert!(s.expect.is_some(), "{} declares no expectation", s.id);
        let r = run(&plan(&s.plan), &s);
        assert!(r.failures.is_empty(), "{}: {:?}", s.id, r.failures);
        assert!(
            r.unmaterialized.iter().all(|u| !u.contains("tamper")),
            "{}: {:?}",
            s.id,
            r.unmaterialized
        );
    }
}

#[test]
fn evaluation_is_deterministic_and_replays_from_the_log() {
    for s in all_scenarios() {
        let p = plan(&s.plan);
        let a = run(&p, &s);
        let b = run(&p, &s);
        assert_eq!(a.trace.trace_digest, b.trace.trace_digest, "{}", s.id);
        // Replay: evaluating the recorded log alone gives the same trace.
        let replay = evaluate(&p, &a.log, parse_instant(&a.trace.now).unwrap());
        assert_eq!(replay, a.trace, "{}", s.id);
    }
}

#[test]
fn event_order_in_the_input_does_not_change_decisions() {
    for id in [
        "silent-release",
        "forged-and-replayed",
        "partition-recovery",
    ] {
        let s = scenario(id);
        let p = plan(&s.plan);
        let mut rev = s.clone();
        rev.events.reverse();
        assert_eq!(run(&p, &s).trace.events, run(&p, &rev).trace.events, "{id}");
    }
}

#[test]
fn restart_replays_the_log_and_runs_each_effect_once() {
    let s = scenario("silent-release");
    let p = plan(&s.plan);
    let t0 = first(&p);
    let straight = run_until(&p, &s, t0 + 12 * DAY);

    let mut store = MemoryStore::default();
    let mut sink = OutboxSink::default();
    // Before the decision boundary: nothing released yet.
    let early = run_until(&p, &s, t0 + 10 * DAY + 12 * HOUR);
    sync_log(&mut store, &early.log).unwrap();
    apply_intents(&early.trace.intents, &mut sink, &mut store).unwrap();
    assert!(sink.outbox.iter().all(|i| i.kind != "simulated_release"));

    // "Restart": a new process reads the stored log and continues.
    let stored = store.log();
    let resumed = evaluate(&p, &stored, t0 + 10 * DAY + 12 * HOUR);
    assert_eq!(
        resumed.trace_digest, early.trace.trace_digest,
        "replay after restart"
    );
    let late = run_until(&p, &s, t0 + 12 * DAY);
    assert_eq!(late.trace.trace_digest, straight.trace.trace_digest);
    sync_log(&mut store, &late.log).expect("the stored log is a prefix");
    let n = apply_intents(&late.trace.intents, &mut sink, &mut store).unwrap();
    assert_eq!(n, 1, "only the release is new");
    assert_eq!(
        apply_intents(&late.trace.intents, &mut sink, &mut store).unwrap(),
        0,
        "a second apply executes nothing"
    );
    let releases: Vec<_> = sink
        .outbox
        .iter()
        .filter(|i| i.kind == "simulated_release")
        .collect();
    assert_eq!(releases.len(), 1);
    // The effect id is stable across runs.
    assert_eq!(
        releases[0].effect_id,
        straight
            .trace
            .intents
            .iter()
            .find(|i| i.kind == "simulated_release")
            .unwrap()
            .effect_id
    );
}

#[test]
fn unauthorized_or_stale_revisions_pause() {
    let s = scenario("silent-release");
    let mut p = plan("journalist");
    p.authorization = None;
    let r = run(&p, &s);
    assert_eq!(r.trace.status.state, "paused");
    assert!(rules(&r.trace).contains(&"plan.unauthorized"));
    assert!(r.trace.intents.is_empty());

    // An edit after signing (a shorter window) makes the signature stale.
    let mut p = plan("journalist");
    for n in &mut p.nodes {
        if let NodeSpec::Window { duration, .. } = &mut n.spec {
            *duration = "1d".into();
        }
    }
    assert!(matches!(
        validate(&p).authorization,
        AuthState::Invalid { .. }
    ));
    assert_eq!(run(&p, &s).trace.status.state, "paused");

    // Moving a node in the editor does not.
    let mut p = plan("journalist");
    p.nodes[0].ui = Some(Ui { x: 999, y: 1 });
    assert_eq!(validate(&p).authorization, AuthState::Valid);
}

type Mutation = Box<dyn Fn(&mut Plan)>;

#[test]
fn static_invariant_s1_refuses_unsafe_graphs() {
    let base = plan("journalist");
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "unmet quorum to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "quorum" && e.on == "unmet")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
        (
            "unknown window to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "window" && e.on == "unknown")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
        (
            "policy route straight to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "policy" && e.on == "escalate")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
    ];
    for (name, f) in cases {
        let mut p = base.clone();
        f(&mut p);
        let r = validate(&p);
        assert!(
            r.errors.iter().any(|e| e.code == "unsafe_path"),
            "{name}: {:?}",
            r.errors
        );
    }
    // A cycle in one cycle's graph is refused (through AlgoGlyph's topological order).
    let mut p = base.clone();
    p.edges
        .iter_mut()
        .filter(|e| e.from == "quorum" && e.on == "unmet")
        .for_each(|e| e.to = "window".into());
    assert!(validate(&p).errors.iter().any(|e| e.code == "cycle"));
}

/// Confirmations are counted once per channel, so a plan that asks for more of them than its
/// challenge has channels could never be confirmed; the validator refuses it.
#[test]
fn confirmations_never_exceed_the_channels_that_can_carry_them() {
    for (channels, needed, ok) in [(3, 3, true), (2, 2, true), (2, 3, false), (1, 2, false)] {
        let mut p = plan("journalist");
        for n in &mut p.nodes {
            match &mut n.spec {
                NodeSpec::Challenge { channels: c, .. } => c.truncate(channels),
                NodeSpec::Window {
                    required_confirmations,
                    min_healthy_channels,
                    ..
                } => {
                    *required_confirmations = needed;
                    *min_healthy_channels = 1;
                }
                _ => {}
            }
        }
        let r = validate(&p);
        let found = r.errors.iter().find(|e| e.code == "bad_confirmations");
        assert_eq!(
            found.is_none(),
            ok,
            "{needed} of {channels}: {:?}",
            r.errors
        );
        if let Some(e) = found {
            assert_eq!(e.message, format!("1..={channels}"));
        }
    }
}

/// A quorum counts the attestation it names and a window waits for the challenge it names. A plan
/// in which a route passes another step instead is valid and can never hand anything over, so the
/// validator warns; a step that is gone is told apart from a step of the wrong kind.
#[test]
fn a_reference_to_a_step_that_a_route_does_not_pass_is_reported() {
    for s in all_scenarios() {
        let r = validate(&plan(&s.plan));
        let skipped = |w: &&Issue| w.code == "reference_not_passed";
        assert_eq!(r.warnings.iter().find(skipped), None, "{}", s.plan);
    }
    for (from, to, named, at) in [
        ("schedule", "window", "challenge", "spec.challenge"),
        ("policy", "quorum", "friends", "spec.attestation"),
    ] {
        // The same step under another name, with every connection to it moved there.
        let mut p = plan("journalist");
        let mut copy = p.node(named).unwrap().clone();
        copy.id = format!("{named}-2");
        p.nodes.push(copy);
        for e in p.edges.clone().iter().filter(|e| e.from == named) {
            p.edges.push(Edge {
                from: format!("{named}-2"),
                ..e.clone()
            });
        }
        for e in p
            .edges
            .iter_mut()
            .filter(|e| e.from == from && e.to == named)
        {
            e.to = format!("{named}-2");
        }
        let r = validate(&p);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let w = r.warnings.iter().find(|w| w.code == "reference_not_passed");
        let w = w.unwrap_or_else(|| panic!("{named}: {:?}", r.warnings));
        assert!(w.path.ends_with(at), "{}", w.path);
        assert!(w.message.contains(&format!("'{named}'")), "{}", w.message);

        let rename = |to: &str| {
            let mut p = plan("journalist");
            for n in &mut p.nodes {
                match &mut n.spec {
                    NodeSpec::Window { challenge: r, .. } if at == "spec.challenge" => {
                        *r = to.into()
                    }
                    NodeSpec::Quorum { attestation: r, .. } if at == "spec.attestation" => {
                        *r = to.into()
                    }
                    _ => {}
                }
            }
            let errors = validate(&p).errors;
            errors
                .into_iter()
                .find(|e| e.path.ends_with(at))
                .map(|e| e.code)
        };
        assert_eq!(rename("nobody").as_deref(), Some("missing_reference"));
        assert_eq!(rename("release").as_deref(), Some("bad_reference"));
        assert_eq!(rename(named), None);
        assert!(p.node(to).is_some());
    }
}

/// What [`Evidence::statement`] gives a signer is what the evaluator verifies: every signature in
/// every fixture run verifies over it with the signer's registered key, or the run says it was
/// rejected.
#[test]
fn a_statement_to_sign_is_the_statement_that_is_verified() {
    let mut kinds = std::collections::BTreeMap::new();
    for s in all_scenarios() {
        let p = plan(&s.plan);
        let digest = validate(&p).digest.unwrap();
        let r = run(&p, &s);
        for e in &r.log {
            let Some((signer, st)) = e.evidence.statement(&p, &digest) else {
                continue;
            };
            let v = serde_json::to_value(&e.evidence).unwrap();
            let sig = v.get("signature").or(v.get("proof")).unwrap();
            // A signer the plan does not register has no key here, so it must have been refused.
            let good = p.verifier(&signer).is_some_and(|v| {
                verify_statement(&v.public_key, &st, sig.as_str().unwrap()).is_ok()
            });
            let refused = r
                .trace
                .events
                .iter()
                .any(|x| x.evidence == Some(e.seq) && x.rule.starts_with("evidence.rejected"));
            assert!(good || refused, "{} entry {}", s.id, e.seq);
            *kinds.entry(e.evidence.kind()).or_insert(0) += usize::from(good);
        }
    }
    // No fixture sends an SOS; its statement is held by class_a.rs.
    for kind in ["response", "attestation", "ack", "cancel"] {
        assert!(kinds.get(kind).is_some_and(|n| *n > 0), "{kind}: {kinds:?}");
    }
}

#[test]
fn runtime_invariant_r1_holds_even_if_validation_is_bypassed() {
    let mut p = plan("journalist");
    p.edges
        .iter_mut()
        .filter(|e| e.from == "quorum" && e.on == "unmet")
        .for_each(|e| e.to = "release".into());
    let mut report = validate(&p);
    report.ok = true;
    report.errors.clear();
    report.authorization = AuthState::Valid;
    let s = scenario("forged-attestations"); // quorum unmet
    let r = run(&plan("journalist"), &s);
    let trace = evaluate_with(&p, &report, &r.log, parse_instant(&r.trace.now).unwrap());
    assert!(
        rules(&trace).contains(&"invariant.r1"),
        "{:?}",
        rules(&trace)
    );
    assert!(trace.intents.iter().all(|i| i.kind != "simulated_release"));
}

fn with_policy(src: &str) -> Plan {
    let mut p = plan("journalist");
    for pol in &mut p.policies {
        if pol.id == "policy.escalate" {
            pol.source = src.into();
        }
    }
    let key = gf_model::crypto::test_signing_key("key.principal");
    gf_model::validate::authorize(p, &key)
}

#[test]
fn policies_only_propose_and_the_host_enforces_bounds() {
    let s = scenario("silent-release");
    let cases = [
        (
            r#"fn route(ctx) { "release_now" } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.route",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn grace_hours(ctx) { 9999 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.grace_hours",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 1 }"#,
            "rhai.policy.escalate.threshold",
        ),
        (
            r#"fn route(ctx) { loop {} } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.route.operation_limit",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.grace_hours.missing_function",
        ),
    ];
    for (src, rule) in cases {
        let r = run(&with_policy(src), &s);
        let v: Vec<_> = r
            .trace
            .events
            .iter()
            .filter(|e| e.kind == "violation")
            .map(|e| e.rule.as_str())
            .collect();
        assert!(v.contains(&rule), "{rule}: {v:?}");
        assert_eq!(r.trace.status.state, "paused", "{rule}");
        assert!(
            r.trace
                .intents
                .iter()
                .all(|i| i.kind != "simulated_release"),
            "{rule}"
        );
    }
}

#[test]
fn two_policies_change_behavior_without_recompiling() {
    let mut s = scenario("silent-release");
    let a = run(&plan("journalist"), &s);
    s.plan = "journalist-cautious".into();
    let b = run(&plan("journalist-cautious"), &s);
    assert_eq!(a.trace.status.state, "effected");
    assert_ne!(b.trace.status.state, "effected");
    assert_eq!(b.trace.cycles[0].result, "missed");
}

#[test]
fn cancellation_versus_decision_ordering() {
    let p = plan("journalist");
    let base = scenario("silent-release");
    let release = run(&p, &base);
    let effect_at = parse_instant(
        &release
            .trace
            .intents
            .iter()
            .find(|i| i.kind == "simulated_release")
            .unwrap()
            .at,
    )
    .unwrap();
    let open = first(&p);
    // (offset from the effect instant in seconds, expected state)
    for (offset, expected) in [(-HOUR, "awaiting"), (0, "awaiting"), (60, "effected")] {
        let mut s = base.clone();
        let after = effect_at + offset - open;
        s.events.push(SimEvent {
            cycle: 0,
            after: gf_model::time::format_span(after),
            act: Act::Cancel {
                of_cycle: None,
                tamper: None,
            },
            repeat: 1,
        });
        s.until = "20d".into();
        let r = run(&p, &s);
        let st = if r.trace.cycles[0].result == "cancelled" {
            "awaiting"
        } else {
            r.trace.status.state.as_str()
        };
        assert_eq!(st, expected, "cancel at effect{offset:+}s");
        if expected == "effected" {
            assert!(rules(&r.trace).contains(&"cancel.after_effect"));
        }
    }
}

/// I0196: a stand-down sent before its cycle opens stops nothing yet, and must not make the engine
/// drop the same one when it arrives again in time. Votes sent twice still count once.
#[test]
fn an_early_stand_down_does_not_swallow_the_same_one_in_time() {
    let p = plan("journalist");
    let s = scenario("early-stand-down");
    let held = run(&p, &s);
    assert_eq!(held.trace.cycles[1].result, "cancelled");
    // Without the second copy the early one alone stops nothing: the same plan releases.
    let mut alone = s.clone();
    alone
        .events
        .retain(|e| !(e.cycle == 1 && matches!(e.act, Act::Cancel { .. })));
    assert_eq!(run(&p, &alone).trace.cycles[1].result, "effected");
    // A friend's attestation delivered twice is still one voice.
    let mut one_friend = alone.clone();
    one_friend
        .events
        .retain(|e| !matches!(&e.act, Act::Attest { friend, .. } if friend == "friend.ben"));
    for e in &mut one_friend.events {
        if matches!(e.act, Act::Attest { .. }) {
            e.repeat = 2;
        }
    }
    let t = run(&p, &one_friend).trace;
    assert!(rules(&t).contains(&"evidence.duplicate"));
    assert_eq!(t.cycles[1].result, "paused");
    assert!(t.intents.iter().all(|i| i.kind != "simulated_release"));
}

/// Asking again for fewer friends after a quorum failed is the author's choice, and the validator
/// says what it costs; asking again for as many is not reported.
#[test]
fn a_weaker_quorum_behind_a_failed_one_is_reported() {
    let base = plan("journalist");
    let quorum = base
        .nodes
        .iter()
        .find(|n| matches!(n.spec, NodeSpec::Quorum { .. }))
        .unwrap()
        .clone();
    let found = |threshold: u32| {
        let mut p = base.clone();
        let mut again = quorum.clone();
        again.id = "quorum_again".into();
        if let NodeSpec::Quorum { threshold: t, .. } = &mut again.spec {
            *t = threshold;
        }
        let out: Vec<Edge> = p
            .edges
            .iter()
            .filter(|e| e.from == quorum.id)
            .cloned()
            .collect();
        for mut e in out {
            e.from = again.id.clone();
            p.edges.push(e);
        }
        for e in &mut p.edges {
            if e.from == quorum.id && e.on == "unmet" {
                e.to = again.id.clone();
            }
        }
        p.nodes.push(again);
        let r = validate(&p);
        assert!(r.ok, "{:?}", r.errors);
        r.warnings
            .iter()
            .filter(|w| w.code == "weaker_quorum")
            .map(|w| w.message.clone())
            .collect::<Vec<_>>()
    };
    let NodeSpec::Quorum { threshold, .. } = quorum.spec else {
        unreachable!()
    };
    assert_eq!(threshold, 2);
    let weaker = found(1);
    assert_eq!(weaker.len(), 1);
    assert!(
        weaker[0].contains(&format!("'{}'", quorum.id)),
        "{weaker:?}"
    );
    assert!(found(2).is_empty());
    assert!(validate(&base)
        .warnings
        .iter()
        .all(|w| w.code != "weaker_quorum"));
}

/// The promise of every page and of the README: the principal stops the plan at any moment before
/// the hold ends, by a signed stand-down or by a valid reply, whatever the servers are doing. It is
/// swept hour by hour over every fixture that ends in an effect, a release or a safety notice alike,
/// and over rounds in which a server
/// saw a different position or voted hold, because the rest of such a round once went unread.
#[test]
fn a_stand_down_at_any_hour_before_the_hold_ends_prevents_the_release() {
    const EFFECTS: [&str; 2] = ["simulated_release", "simulated_safety_notice"];
    let releases = |t: &Trace| {
        let is_effect = |i: &&Intent| EFFECTS.contains(&i.kind.as_str());
        t.intents.iter().filter(is_effect).count()
    };
    let mut runs: Vec<(String, Scenario)> = all_scenarios()
        .into_iter()
        .filter(|s| s.expect.as_ref().is_some_and(|x| x.state == "effected"))
        .map(|s| (s.id.clone(), s))
        .collect();
    let mut hold_vote = scenario("partition-recovery");
    hold_vote.coordinators = serde_json::from_value(serde_json::json!({
        "coord.b": {"hold_rounds": [0]}, "coord.c": {"offline_rounds": [0]}
    }))
    .unwrap();
    runs.push(("a server votes hold in the first round".into(), hold_vote));
    assert!(runs.len() >= 4, "the fixtures that end in an effect shrank");
    let mut lost = Vec::new();
    for (name, base) in runs {
        let p = plan(&base.plan);
        let t = run(&p, &base).trace;
        let effect = t
            .intents
            .iter()
            .find(|i| EFFECTS.contains(&i.kind.as_str()));
        let at = parse_instant(&effect.expect("ends in an effect").at).unwrap();
        let channel = &p.channels.last().expect("a channel to answer on").id;
        for hour in 0..=(at - first(&p)) / HOUR {
            for act in [
                serde_json::json!({"do": "cancel"}),
                serde_json::json!({"do": "confirm", "channel": channel}),
            ] {
                let mut event = act.clone();
                event["cycle"] = 0.into();
                event["after"] = format!("{hour}h").into();
                let mut s = base.clone();
                // A stand-down the fixture itself holds is not what is tested here.
                s.events.retain(|e| !matches!(e.act, Act::Cancel { .. }));
                s.events.push(serde_json::from_value(event).unwrap());
                if releases(&run(&p, &s).trace) > 0 {
                    lost.push(format!("{name}: {} at +{hour}h", act["do"]));
                }
            }
        }
    }
    assert!(
        lost.is_empty(),
        "an effect ran in spite of the principal:\n{}",
        lost.join("\n")
    );
}

#[test]
fn export_and_reimport_keep_semantics() {
    let p = plan("journalist");
    let exported = serde_json::to_string_pretty(&p).unwrap();
    let (back, report) = parse_and_validate(&exported);
    let back = back.unwrap();
    assert_eq!(report.authorization, AuthState::Valid);
    assert_eq!(back, p);
    let s = scenario("partition-recovery");
    assert_eq!(
        run(&p, &s).trace.trace_digest,
        run(&back, &s).trace.trace_digest
    );
}

#[test]
fn unknown_fields_and_bad_inputs_are_refused() {
    let p = plan("journalist");
    let mut v = serde_json::to_value(&p).unwrap();
    v["surprise"] = serde_json::json!(1);
    assert!(!parse_and_validate(&v.to_string()).1.ok);
    assert!(!parse_and_validate("{not json").1.ok);
    let mut v = serde_json::to_value(&p).unwrap();
    v["schema"] = serde_json::json!("grand-finale.plan/v0");
    assert!(parse_and_validate(&v.to_string())
        .1
        .errors
        .iter()
        .any(|e| e.code == "schema_version"));
}

#[test]
fn non_monotonic_and_misnumbered_entries_are_refused() {
    let s = scenario("timely-confirmation");
    let p = plan("journalist");
    let r = run(&p, &s);
    let mut log = r.log.clone();
    let mut early = log[0].clone();
    early.seq = log.len() as u64;
    early.at = "2027-01-04T09:00:00Z".into();
    early.evidence = Evidence::Activity {
        source: "clock_skew".into(),
    };
    log.push(early);
    let t = evaluate(&p, &log, parse_instant(&r.trace.now).unwrap());
    assert!(rules(&t).contains(&"evidence.rejected.non_monotonic"));
    let mut log = r.log.clone();
    log[0].seq = 7;
    assert!(
        rules(&evaluate(&p, &log, parse_instant(&r.trace.now).unwrap()))
            .contains(&"evidence.rejected.bad_position")
    );
}

fn noise() -> impl Strategy<Value = SimEvent> {
    let after = (0i64..(13 * 24)).prop_map(|h| gf_model::time::format_span(h * HOUR));
    let channel =
        prop_oneof![Just("ch.email"), Just("ch.sms"), Just("ch.git")].prop_map(String::from);
    let friend = prop_oneof![
        Just("friend.ana"),
        Just("friend.ben"),
        Just("friend.cyril"),
        Just("friend.mallory")
    ]
    .prop_map(String::from);
    let tamper = prop_oneof![
        Just("wrong_nonce"),
        Just("wrong_key"),
        Just("bad_proof"),
        Just("wrong_digest"),
        Just("wrong_cycle"),
        Just("wrong_expiry")
    ]
    .prop_map(String::from);
    let act = prop_oneof![
        Just(Act::Activity {
            source: "git_commit".into()
        }),
        Just(Act::Activity {
            source: "scheduled_social_post".into()
        }),
        channel.clone().prop_map(|c| Act::LinkFetch { channel: c }),
        Just(Act::Malformed {
            reason: "noise".into()
        }),
        (channel.clone(), tamper.clone()).prop_map(|(c, t)| Act::Confirm {
            channel: c,
            tamper: Some(t)
        }),
        (
            channel.clone(),
            prop_oneof![Just(HealthStatus::Healthy), Just(HealthStatus::Down)],
            any::<bool>()
        )
            .prop_map(|(c, s, complete)| Act::Health {
                channel: c,
                span: "3d".into(),
                status: s,
                complete
            }),
        (
            friend,
            any::<bool>(),
            proptest::option::of(
                prop_oneof![Just("wrong_digest"), Just("wrong_key"), Just("wrong_nonce")]
                    .prop_map(String::from)
            )
        )
            .prop_map(|(f, nc, t)| Act::Attest {
                friend: f,
                observation: if nc {
                    Observation::NoContact
                } else {
                    Observation::Contact
                },
                tamper: t
            }),
    ];
    (after, act).prop_map(|(after, act)| SimEvent {
        cycle: 0,
        after,
        act,
        repeat: 1,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// I1/I2/I3: whatever noise arrives, a release happens only on the full path, and invalid
    /// evidence or activity never confirms.
    #[test]
    fn no_release_without_the_full_path(extra in proptest::collection::vec(noise(), 0..14), keep_base in any::<bool>()) {
        let p = plan("journalist");
        let mut s = scenario("silent-release");
        if !keep_base {
            s.events.clear();
        }
        s.events.extend(extra);
        s.expect = None;
        let r = run(&p, &s);
        let rs = rules(&r.trace);
        if r.trace.intents.iter().any(|i| i.kind == "simulated_release") {
            prop_assert!(rs.contains(&"window.elapsed_healthy"));
            prop_assert!(rs.contains(&"quorum.met"));
            prop_assert!(rs.contains(&"coordination.agreed"));
            prop_assert!(!rs.contains(&"window.unknown_observation"));
        }
        // Only untampered responses exist nowhere in the noise, so nothing may confirm.
        prop_assert!(!rs.contains(&"window.confirmed"));
        prop_assert!(!rs.contains(&"evidence.accepted.deliberate_confirmation"));
        // Replay gives the same decision.
        let again = evaluate(&p, &r.log, parse_instant(&r.trace.now).unwrap());
        prop_assert_eq!(again.trace_digest, r.trace.trace_digest);
    }

    /// A time shift of the whole scenario's `until` never moves a past decision.
    #[test]
    fn past_decisions_are_stable_as_time_advances(h in 0i64..(6 * 24)) {
        let p = plan("journalist");
        let s = scenario("partition-recovery");
        let t0 = first(&p);
        let a = run_until(&p, &s, t0 + 13 * DAY);
        let b = run_until(&p, &s, t0 + 13 * DAY + h * HOUR);
        let cut = |t: &Trace| t.events.iter().filter(|e| parse_instant(&e.at).unwrap() <= t0 + 13 * DAY).cloned().collect::<Vec<_>>();
        prop_assert_eq!(cut(&a.trace), cut(&b.trace));
    }
}

#[test]
fn spans_in_fixtures_parse() {
    for s in all_scenarios() {
        assert!(parse_span(&s.until).is_ok());
    }
}
