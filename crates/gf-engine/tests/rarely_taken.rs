//! The ways through the engine that no published scenario takes: a channel down before its
//! challenge, an answer counted once, a slot missed because a cycle ran long, input without a
//! time, and what the runtime does when a caller hands it a plan the validator would have refused.

use gf_engine::adapters::{Clock, VirtualClock};
use gf_engine::eval::{evaluate, evaluate_with, Trace, MAX_CYCLES};
use gf_engine::policy::{Ctx, CtxValue, Policy};
use gf_engine::sim::{first_of, parse_scenario, run, Act, SimResult};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::time::{format_instant, parse_instant, DAY, HOUR};
use gf_model::validate::{authorize, parse_and_validate, validate};
use gf_model::*;
use serde_json::{json, Value};

fn json_of(id: &str) -> Value {
    let path = format!(
        "{}/../../fixtures/plans/{id}.plan.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The reference plan with a change, signed again; it stays valid.
fn plan(change: impl FnOnce(&mut Value)) -> Plan {
    let mut v = json_of("journalist");
    change(&mut v);
    let p: Plan = serde_json::from_value(v).unwrap();
    let key = test_signing_key(&p.principal.verifier);
    let (p, r) = parse_and_validate(&serde_json::to_string(&authorize(p, &key)).unwrap());
    assert!(r.ok, "{:?}", r.errors);
    p.unwrap()
}

fn first(p: &Plan) -> i64 {
    let NodeSpec::Schedule { first, .. } = &p.schedule().unwrap().spec else {
        unreachable!()
    };
    parse_instant(first).unwrap()
}

/// A changed plan evaluated with the report of the unchanged one: what a caller gets who skips
/// the validator.
fn unjudged(id: &str, days: i64, change: impl FnOnce(&mut Value)) -> Trace {
    let v = json_of(id);
    let sound: Plan = serde_json::from_value(v.clone()).unwrap();
    let mut v = v;
    change(&mut v);
    let bent: Plan = serde_json::from_value(v).unwrap();
    let now = first(&sound) + days * DAY;
    evaluate_with(&bent, &validate(&sound), &[], now)
}

fn edge<'a>(p: &'a mut Value, from: &str, on: &str) -> &'a mut Value {
    let edges = p["edges"].as_array_mut().unwrap();
    edges
        .iter_mut()
        .find(|e| e["from"] == from && e["on"] == on)
        .unwrap()
}

fn drop_edge(p: &mut Value, from: &str, on: &str) {
    let edges = p["edges"].as_array_mut().unwrap();
    edges.retain(|e| !(e["from"] == from && e["on"] == on));
}

fn play(p: &Plan, until: &str, events: Value) -> SimResult {
    let s = json!({"schema": "grand-finale.scenario/v1", "id": "case", "title": "A case", "summary": "",
        "plan": p.id, "until": until, "events": events});
    run(p, &parse_scenario(&s.to_string()).unwrap())
}

fn healthy(span: &str) -> Vec<Value> {
    ["ch.email", "ch.sms", "ch.git"]
        .map(|c| {
            json!({"cycle": 0, "after": "0m", "do": "health", "channel": c, "span": span,
                "status": "healthy"})
        })
        .to_vec()
}

fn with(mut events: Vec<Value>, more: Value) -> Value {
    events.extend(more.as_array().unwrap().iter().cloned());
    events.into()
}

fn count(t: &Trace, rule: &str) -> usize {
    t.events.iter().filter(|e| e.rule == rule).count()
}

fn entry(seq: u64, at: &str, evidence: Evidence) -> LogEntry {
    LogEntry {
        seq,
        at: at.into(),
        source: "simulator".into(),
        evidence,
    }
}

/// Every channel reported down an hour before the first challenge, for a day.
fn all_down(p: &Plan) -> Vec<LogEntry> {
    let from = format_instant(first(p) - HOUR);
    let to = format_instant(first(p) + DAY);
    let report = |channel: &str| Evidence::ChannelHealth {
        channel: channel.into(),
        from: from.clone(),
        to: to.clone(),
        status: HealthStatus::Down,
        complete: true,
    };
    let channels = p.channels.iter().enumerate();
    channels
        .map(|(i, c)| entry(i as u64, &from, report(&c.id)))
        .collect()
}

#[test]
fn a_challenge_no_channel_can_carry_is_unknown_and_pauses() {
    let declared = plan(|_| {});
    let t = evaluate(&declared, &all_down(&declared), first(&declared) + HOUR);
    assert_eq!(count(&t, "challenge.no_channel"), 1);
    assert_eq!(count(&t, "pause.declared"), 1);
    assert_eq!(t.status.state, "paused");
    assert!(t.intents.is_empty(), "nobody is asked over a dead channel");

    // The same without an edge for it: the pause is implied, never a refusal to stop.
    let implied = plan(|p| drop_edge(p, "challenge", "unknown"));
    let t = evaluate(&implied, &all_down(&implied), first(&implied) + HOUR);
    assert_eq!(count(&t, "pause.implicit_unknown"), 1);
    assert_eq!(t.status.state, "paused");
    assert!(t.status.reason.contains("implicit safe pause"));
}

#[test]
fn an_entry_without_a_receive_time_is_refused_and_named() {
    let p = plan(|_| {});
    let garbage = Evidence::Malformed { reason: "x".into() };
    let t = evaluate(&p, &[entry(0, "noon", garbage)], first(&p) + HOUR);
    assert_eq!(count(&t, "evidence.rejected.bad_time"), 1);
    assert_eq!(t.status.state, "awaiting");
}

/// Each fact an answer names is checked by itself. The property tests meet these only by chance.
#[test]
fn an_answer_with_one_wrong_fact_is_refused_by_that_fact() {
    let p = plan(|_| {});
    for wrong in [
        "wrong_cycle",
        "wrong_nonce",
        "wrong_purpose",
        "wrong_expiry",
    ] {
        let answer = json!([{"cycle": 0, "after": "1h", "do": "confirm", "channel": "ch.email",
            "tamper": wrong}]);
        let r = play(&p, "2h", with(healthy("2h"), answer));
        let rule = format!("evidence.rejected.{wrong}");
        assert_eq!(count(&r.trace, &rule), 1, "{wrong}: {:?}", r.trace.events);
        assert_eq!(r.trace.status.state, "awaiting");
    }
}

#[test]
fn a_second_attestation_of_one_friend_counts_once_and_a_wrong_one_not_at_all() {
    let p = plan(|_| {});
    let ana = |after: &str, tamper: Value| {
        json!({"cycle": 0, "after": after, "do": "attest", "friend": "friend.ana",
            "observation": "no_contact", "tamper": tamper})
    };
    let told = with(
        healthy("7d"),
        json!([ana("7d2h", Value::Null), ana("7d3h", "wrong_expiry".into())]),
    );
    let r = play(&p, "9d", told);
    assert_eq!(
        count(&r.trace, "attestation.no_contact"),
        1,
        "{:?}",
        r.trace.events
    );
    assert_eq!(count(&r.trace, "evidence.rejected.wrong_expiry"), 1);

    // The same friend again, having learnt it another way; then for another cycle.
    let mut log = r.log.clone();
    let of = |e: &LogEntry| matches!(&e.evidence, Evidence::Attestation { friend, .. } if friend == "friend.ana");
    let given = log.iter().find(|e| of(e)).unwrap().evidence.clone();
    let digest = validate(&p).digest.unwrap();
    let Evidence::Attestation {
        friend,
        nonce,
        observation,
        expires_at,
        ..
    } = given
    else {
        unreachable!()
    };
    for (hours, cycle) in [(4, 0), (5, 1)] {
        let basis_digest = gf_model::canonical::sha256_tagged(b"another basis");
        let st = attestation_statement(
            &digest,
            cycle,
            &nonce,
            &friend,
            observation,
            &basis_digest,
            &expires_at,
        );
        let again = Evidence::Attestation {
            friend: friend.clone(),
            cycle,
            nonce: nonce.clone(),
            observation,
            basis_digest,
            expires_at: expires_at.clone(),
            signature: sign_statement(&test_signing_key(&friend), &st),
        };
        let at = format_instant(first(&p) + 7 * DAY + hours * HOUR);
        log.push(entry(log.len() as u64, &at, again));
    }
    let t = evaluate(&p, &log, first(&p) + 9 * DAY);
    assert_eq!(count(&t, "evidence.counted_once"), 1, "{:?}", t.events);
    assert_eq!(count(&t, "evidence.rejected.wrong_cycle"), 1);
}

#[test]
fn a_cycle_that_runs_past_the_next_slot_opens_at_the_first_one_after_it() {
    let p = plan(|p| {
        p["nodes"][0]["spec"]["every"] = "3d".into();
        // An answered attestation closes the cycle long after two slots have passed.
    });
    let contact = json!([{"cycle": 0, "after": "8d", "do": "attest", "friend": "friend.ana",
        "observation": "contact"}]);
    let r = play(&p, "10d", with(healthy("7d"), contact));
    let opened: Vec<i64> = r
        .trace
        .cycles
        .iter()
        .map(|c| parse_instant(&c.opened_at).unwrap())
        .collect();
    assert_eq!(
        opened,
        [first(&p), first(&p) + 9 * DAY],
        "{:?}",
        r.trace.status
    );
}

#[test]
fn a_plan_nobody_judged_still_reaches_no_effect() {
    // Each is refused by the validator; here the runtime stands alone.
    let t = unjudged("journalist", 1, |p| {
        edge(p, "schedule", "due")["to"] = "window".into()
    });
    assert_eq!(count(&t, "window.no_challenge"), 1);
    assert_eq!(
        (t.status.state.as_str(), count(&t, "pause.declared")),
        ("paused", 1)
    );

    let t = unjudged("journalist", 1, |p| {
        edge(p, "schedule", "due")["to"] = "window".into();
        drop_edge(p, "window", "unknown");
    });
    assert_eq!(count(&t, "pause.implicit_unknown"), 1);

    let t = unjudged("journalist", 1, |p| {
        edge(p, "schedule", "due")["to"] = "window".into();
        edge(p, "window", "unknown")["to"] = "release".into();
    });
    assert_eq!(count(&t, "pause.unknown"), 1);
    assert_eq!(t.status.state, "paused");

    let t = unjudged("journalist", 1, |p| {
        edge(p, "challenge", "issued")["to"] = "challenge".into()
    });
    assert!(
        t.status.reason.contains("exceeded the node count"),
        "{}",
        t.status.reason
    );

    // A quorum over no attestation, asked straight away, with a policy that is not there.
    for (policy, code) in [
        ("policy.none", "missing_policy"),
        ("policy.broken", "compile"),
    ] {
        let t = unjudged("journalist", 1, |p| {
            edge(p, "schedule", "due")["to"] = "quorum".into();
            let spec = &mut p["nodes"][5]["spec"];
            spec["attestation"] = "review".into();
            spec["raise"]["policy"] = policy.into();
            let broken = json!({"id": "policy.broken", "language": "rhai", "version": "1",
                "source": "fn ("});
            p["policies"].as_array_mut().unwrap().push(broken);
        });
        assert_eq!(
            count(&t, &format!("rhai.{policy}.threshold.{code}")),
            1,
            "{:?}",
            t.events
        );
        assert_eq!(t.status.state, "paused");
    }
    // What nobody is told, in any of them.
    let t = unjudged("evening-walk", 1, |p| {
        let action = p["nodes"].as_array().unwrap().iter();
        let id = action
            .clone()
            .find(|n| n["spec"]["type"] == "action")
            .unwrap()["id"]
            .clone();
        let window = action
            .clone()
            .find(|n| n["spec"]["type"] == "window")
            .unwrap()["id"]
            .clone();
        edge(p, window.as_str().unwrap(), "unknown")["to"] = id;
    });
    assert_eq!(count(&t, "invariant.r1a"), 1, "{:?}", t.events);
    assert!(t
        .intents
        .iter()
        .all(|i| i.kind != "simulated_safety_notice"));
}

#[test]
fn an_evaluation_ends_at_its_last_cycle_and_says_so() {
    // Every cycle ends unknown and is counted as missed, which the validator would refuse.
    let t = unjudged("journalist", 14 * (i64::from(MAX_CYCLES) + 5), |p| {
        edge(p, "window", "unknown")["to"] = "missed".into()
    });
    assert_eq!(t.cycles.len(), MAX_CYCLES as usize);
    assert_eq!(t.status.state, "paused");
    assert!(
        t.status.reason.contains("split the log"),
        "{}",
        t.status.reason
    );
}

#[test]
fn a_scenario_says_what_it_cannot_play() {
    let p = plan(|_| {});
    let at = |after: &str, act: Value| {
        let mut e = json!({"cycle": 0, "after": after});
        e.as_object_mut()
            .unwrap()
            .extend(act.as_object().unwrap().clone());
        e
    };
    let typo = "worng_key";
    let events = with(
        healthy("7d"),
        json!([
            at("1h", json!({"do": "cancel", "tamper": typo})),
            at("1h", json!({"do": "sos", "tamper": typo})),
            at(
                "1h",
                json!({"do": "confirm", "channel": "ch.git", "tamper": typo})
            ),
            at(
                "1h",
                json!({"do": "health", "channel": "ch.git", "span": "long", "status": "down"})
            ),
            at(
                "1h",
                json!({"do": "confirm", "channel": "ch.email", "tamper": "wrong_key"})
            ),
            at(
                "7d2h",
                json!({"do": "attest", "friend": "friend.ana", "observation": "contact",
                "tamper": typo})
            ),
        ]),
    );
    let r = play(&p, "9d", events);
    let said = |what: &str| r.unmaterialized.iter().filter(|u| u.contains(what)).count();
    assert_eq!(
        said("unknown tamper 'worng_key'"),
        4,
        "{:?}",
        r.unmaterialized
    );
    assert_eq!(said("long"), 1, "{:?}", r.unmaterialized);
    // A code has no key to swap. Only a random scenario of semantics.rs asked for it before, so
    // whether the line ran depended on the draw.
    assert_eq!(
        said("needs a channel answered with a key; ch.email carries a code"),
        1,
        "{:?}",
        r.unmaterialized
    );
    assert_eq!(
        count(&r.trace, "cancel.stand_down"),
        0,
        "a typo stands nothing down"
    );
}

#[test]
fn a_scenario_text_is_read_strictly_and_written_back_the_same() {
    let text = |schema: &str, repeat: u32| {
        json!({"schema": schema, "id": "a", "title": "A", "summary": "", "plan": "journalist", "until": "1d",
            "events": [{"cycle": 0, "after": "1h", "do": "activity", "source": "git",
                "repeat": repeat}]})
        .to_string()
    };
    let v1 = "grand-finale.scenario/v1";
    assert!(parse_scenario(&text("other/v1", 1))
        .unwrap_err()
        .contains("expected grand-finale"));
    assert_eq!(parse_scenario(&text(v1, 6)).unwrap_err(), "repeat is 1..=5");
    for (repeat, written) in [(1, false), (2, true)] {
        let s = parse_scenario(&text(v1, repeat)).unwrap();
        assert!(matches!(s.events[0].act, Act::Activity { .. }));
        let back = serde_json::to_string(&s).unwrap();
        assert_eq!(back.contains("repeat"), written);
        assert_eq!(parse_scenario(&back).unwrap(), s);
    }
}

#[test]
fn a_policy_answers_with_the_type_asked_for_or_is_refused() {
    let ctx = Ctx::from([("on".into(), CtxValue::Bool(true))]);
    let p = Policy::load("p", "fn flag(ctx) { if ctx.on { \"yes\" } else { 7 } }").unwrap();
    assert_eq!(p.call_str("flag", &ctx).unwrap(), "yes");
    let e = p.call_int("flag", &ctx).unwrap_err();
    assert_eq!(e.code, "wrong_type");
    assert!(e.message.contains("expected an integer"));
    let deep = format!("fn f(ctx) {{ {}1{} }}", "(".repeat(500), ")".repeat(500));
    assert_eq!(
        Policy::load("deep", &deep).err().unwrap().code,
        "depth_limit"
    );
}

#[test]
fn an_answer_on_a_channel_nobody_was_asked_on_confirms_nothing() {
    let p = plan(|p| p["nodes"][1]["spec"]["channels"] = json!(["ch.email", "ch.sms"]));
    let r = play(
        &p,
        "1d",
        json!([{"cycle": 0, "after": "1h", "do": "confirm", "channel": "ch.git"}]),
    );
    let refused = "evidence.rejected.channel_not_challenged";
    assert_eq!(count(&r.trace, refused), 1, "{:?}", r.trace.events);
    assert_eq!(first_of(&p), Some(first(&p)));
    let mut without = p;
    without.nodes.remove(0);
    assert_eq!(first_of(&without), None);
}

#[test]
fn a_virtual_clock_stands_where_it_was_set() {
    assert_eq!(VirtualClock(7).now(), 7);
}
