//! I0138: the session lifecycle, apart from observation and delivery, and `safety_evaluate`.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::alert::{AlertEvent, DeliveryState};
use gf_model::safety::evaluate::*;
use gf_model::safety::lifecycle::{check_transition, Phase};
use gf_model::safety::observe::Provenance;
use gf_model::safety::point::Point;
use gf_model::safety::session::{ConfirmationKind, SafetySession};
use gf_model::safety::signal::*;
use gf_model::time::{format_instant, parse_instant};
use support::*;

fn t(offset_s: i64) -> String {
    format_instant(parse_instant("2027-03-01T15:00:00Z").unwrap() + offset_s)
}

const MIN: i64 = 60;

fn signal(
    s: &SafetySession,
    seq: u64,
    offset_s: i64,
    kind: SignalKind,
    from: &str,
    n: Option<u32>,
) -> SafetyEntry {
    SafetyEntry {
        seq,
        at: t(offset_s),
        item: Item::Signal(
            SafetySignal {
                schema: SAFETY_SIGNAL_SCHEMA.into(),
                session: s.id.clone(),
                session_digest: s.digest(),
                kind,
                from: from.into(),
                seq,
                challenge: n.map(|n| challenge(s, n)),
                sensor: (kind == SignalKind::IncidentCandidate).then(|| Sensor {
                    detector: "fall_detector".into(),
                    provenance: Provenance::Synthetic,
                }),
                sensor_time: t(offset_s),
                signature: String::new(),
            }
            .signed(&test_signing_key(from)),
        ),
    }
}

fn stop(
    s: &SafetySession,
    seq: u64,
    offset_s: i64,
    by: &str,
    kind: StopKind,
    candidate: Option<u64>,
) -> SafetyEntry {
    SafetyEntry {
        seq,
        at: t(offset_s),
        item: Item::Stop(
            StopRequest {
                session: s.id.clone(),
                session_digest: s.digest(),
                by: by.into(),
                kind,
                candidate,
                signature: String::new(),
            }
            .signed(&test_signing_key(by)),
        ),
    }
}

fn geo(s: &SafetySession, seq: u64, offset_s: i64, p: Point, accuracy_m: u32) -> SafetyEntry {
    let e = fix_entry(s, "phone", seq, offset_s, p, accuracy_m);
    SafetyEntry {
        seq,
        at: e.at,
        item: Item::Geo(e.observation),
    }
}

fn eval(s: &SafetySession, log: &[SafetyEntry], now: i64) -> SafetyTrace {
    let tr = safety_evaluate(s, log, &t(now)).unwrap();
    for w in tr.transitions.windows(2) {
        assert_eq!(w[0].to, w[1].from);
    }
    for x in &tr.transitions {
        check_transition(x.from, x.to).unwrap();
    }
    tr
}

fn path(tr: &SafetyTrace) -> Vec<(String, Phase)> {
    tr.transitions
        .iter()
        .map(|x| (x.at[11..16].to_string(), x.to))
        .collect()
}

fn alerts(tr: &SafetyTrace) -> Vec<(String, AlertEvent, String)> {
    tr.alerts
        .iter()
        .map(|a| {
            (
                a.raised_at[11..16].to_string(),
                a.event,
                a.recipient.clone(),
            )
        })
        .collect()
}

fn rules(tr: &SafetyTrace) -> Vec<&str> {
    tr.events.iter().map(|e| e.rule.as_str()).collect()
}

fn p(h: &str, ph: Phase) -> (String, Phase) {
    (h.to_string(), ph)
}

#[test]
fn illegal_moves_are_refused() {
    use Phase::*;
    let legal = [
        (Draft, Authorized),
        (Authorized, Scheduled),
        (Authorized, Cancelled),
        (Scheduled, Active),
        (Scheduled, Cancelled),
        (Scheduled, Expired),
        (Active, CheckinPending),
        (PausedUnknown, Escalating),
        (Escalating, Active),
        (Attention, Resolved),
        (CheckinPending, Expired),
    ];
    for (a, b) in legal {
        check_transition(a, b).unwrap();
    }
    let illegal = [
        (Draft, Active),
        (Draft, Scheduled),
        (Authorized, Active),
        (Scheduled, Resolved),
        (Scheduled, Escalating),
        (Active, Draft),
        (Active, Scheduled),
        (Escalating, Authorized),
        (Active, Active),
    ];
    for (a, b) in illegal {
        assert_eq!(
            check_transition(a, b).unwrap_err().code,
            "illegal_transition"
        );
    }
    for end in [Resolved, Expired, Cancelled] {
        for to in Phase::ALL {
            assert!(check_transition(end, to).is_err(), "{end:?} -> {to:?}");
        }
    }
    let count = Phase::ALL
        .iter()
        .flat_map(|a| Phase::ALL.iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| a.can_move_to(*b))
        .count();
    // 1 + 2 + 3 from the set-up phases, each of 5 live phases to 4 live and 3 terminal
    assert_eq!(count, 6 + 5 * 7);
}

#[test]
fn a_completion_before_the_deadline_resolves_it() {
    let s = signed(draft());
    let tr = eval(
        &s,
        &[signal(
            &s,
            0,
            38 * MIN,
            SignalKind::Completion,
            "child",
            None,
        )],
        60 * MIN,
    );
    assert_eq!(tr.phase, Phase::Resolved);
    // no fix at all: the home fence is unknown three minutes in (max_fix_age_s), never danger
    assert_eq!(
        path(&tr),
        vec![
            p("15:00", Phase::Active),
            p("15:03", Phase::PausedUnknown),
            p("15:38", Phase::Resolved)
        ]
    );
    assert!(tr.alerts.is_empty());
}

#[test]
fn silence_reminds_at_15_45_escalates_at_15_50_and_expires_at_16_30() {
    let s = signed(draft());
    let tr = eval(&s, &[], 120 * MIN);
    assert_eq!(
        path(&tr),
        vec![
            p("15:00", Phase::Active),
            p("15:03", Phase::PausedUnknown),
            p("15:40", Phase::CheckinPending),
            p("15:45", Phase::Attention),
            p("15:50", Phase::Escalating),
            p("16:30", Phase::Expired),
        ]
    );
    assert_eq!(
        alerts(&tr),
        vec![
            ("15:45".into(), AlertEvent::Reminder, "child".into()),
            ("15:50".into(), AlertEvent::Overdue, "parent".into()),
            ("15:50".into(), AlertEvent::Overdue, "aunt".into()),
        ]
    );
    assert!(tr
        .alerts
        .iter()
        .all(|a| a.delivery == DeliveryState::Simulated));
    // nothing is known: no observation, no location
    assert!(tr
        .alerts
        .iter()
        .all(|a| a.location.is_none() && a.last_observation_at.is_none()));
    // an earlier now shows the same history up to it
    assert_eq!(eval(&s, &[], 47 * MIN).phase, Phase::Attention);
    assert_eq!(eval(&s, &[], -MIN).phase, Phase::Scheduled);
}

#[test]
fn an_expired_session_emits_nothing_new() {
    let s = signed(draft());
    let at_expiry = eval(&s, &[], 90 * MIN);
    let late = [
        signal(&s, 0, 95 * MIN, SignalKind::Sos, "child", None),
        signal(&s, 1, 96 * MIN, SignalKind::Completion, "child", None),
        stop(&s, 2, 97 * MIN, "parent", StopKind::Cancel, None),
        geo(&s, 3, 98 * MIN, Point::new(1_000_000, 1_000_000), 10),
    ];
    let later = eval(&s, &late, 600 * MIN);
    assert_eq!(later.phase, Phase::Expired);
    assert_eq!(later.alerts, at_expiry.alerts);
    assert_eq!(later.transitions, at_expiry.transitions);
    assert_eq!(
        rules(&later)
            .iter()
            .filter(|r| **r == "evidence.after_end")
            .count(),
        3
    );
}

#[test]
fn an_unauthorized_session_stays_a_draft() {
    let s = draft();
    let tr = eval(
        &s,
        &[signal(&s, 0, MIN, SignalKind::Sos, "child", None)],
        120 * MIN,
    );
    assert_eq!(tr.phase, Phase::Draft);
    assert!(tr.alerts.is_empty() && tr.transitions.is_empty());
    assert_eq!(tr.events[0].code.as_deref(), Some("session_unauthorized"));
    assert!(safety_evaluate(&s, &[], "soon").is_err());
}

#[test]
fn an_overdue_alert_carries_the_last_fix_at_each_recipients_precision() {
    let s = signed(draft());
    let log = [geo(&s, 0, 30 * MIN, Point::new(1_004_000, 1_004_000), 10)];
    let tr = eval(&s, &log, 55 * MIN);
    let parent = tr.alerts.iter().find(|a| a.recipient == "parent").unwrap();
    assert_eq!(
        parent.location.as_ref().unwrap().point,
        Point::new(1_004_000, 1_004_000)
    );
    assert_eq!(
        parent.last_observation_at.as_deref(),
        Some("2027-03-01T15:30:00Z")
    );
    let aunt = tr.alerts.iter().find(|a| a.recipient == "aunt").unwrap();
    assert_eq!(aunt.location, None);
    assert!(parent.render().contains("(20 min old)"));
    assert_eq!(tr.geo.as_ref().unwrap().admitted, 1);
}

/// A session that watches no place, so the lifecycle shows the deadlines alone.
fn checkin_session() -> SafetySession {
    let mut s = draft();
    s.geofences.clear();
    s.checkin.cadence_s = 10 * 60;
    s.checkin.accepted = vec![
        ConfirmationKind::DeliberateCheckin,
        ConfirmationKind::SafeCompletion,
    ];
    signed(s)
}

#[test]
fn a_check_in_answers_its_own_challenge_only() {
    let s = checkin_session();
    let log = [
        signal(&s, 0, 11 * MIN, SignalKind::Checkin, "child", Some(0)),
        // challenge 1 opens at 15:20; an answer to challenge 0 is a replay
        signal(&s, 1, 21 * MIN, SignalKind::Checkin, "child", Some(0)),
        signal(&s, 2, 22 * MIN, SignalKind::Checkin, "child", Some(1)),
        // a heartbeat is not an answer
        signal(&s, 3, 31 * MIN, SignalKind::Heartbeat, "phone", None),
    ];
    let tr = eval(&s, &log, 37 * MIN);
    assert_eq!(
        path(&tr),
        vec![
            p("15:00", Phase::Active),
            p("15:10", Phase::CheckinPending),
            p("15:11", Phase::Active),
            p("15:20", Phase::CheckinPending),
            p("15:22", Phase::Active),
            p("15:30", Phase::CheckinPending),
            p("15:35", Phase::Attention),
        ]
    );
    let refused: Vec<_> = tr
        .events
        .iter()
        .filter(|e| e.rule == "signal.refused")
        .map(|e| e.code.clone().unwrap())
        .collect();
    assert_eq!(refused, vec!["signal_wrong_challenge"]);
    // the last deadline takes only a completion
    let late = [signal(
        &s,
        4,
        41 * MIN,
        SignalKind::Checkin,
        "child",
        Some(3),
    )];
    let tr = eval(&s, &late, 51 * MIN);
    assert!(rules(&tr).contains(&"signal.refused"));
    assert_eq!(tr.phase, Phase::Escalating);
}

#[test]
fn missed_check_ins_are_folded_and_never_stack_alerts() {
    let s = checkin_session();
    let tr = eval(&s, &[], 41 * MIN);
    assert_eq!(
        rules(&tr)
            .iter()
            .filter(|r| **r == "deadline.folded")
            .count(),
        3
    );
    let overdue = tr
        .alerts
        .iter()
        .filter(|a| a.event == AlertEvent::Overdue)
        .count();
    assert_eq!(overdue, 2); // once, to each recipient
                            // a late check-in for the open challenge makes it active again
    let tr = eval(
        &s,
        &[signal(
            &s,
            0,
            25 * MIN,
            SignalKind::Checkin,
            "child",
            Some(0),
        )],
        26 * MIN,
    );
    assert_eq!(tr.phase, Phase::Active);
}

#[test]
fn an_sos_escalates_at_once_and_a_check_in_does_not_clear_it() {
    let s = checkin_session();
    let log = [
        signal(&s, 0, 5 * MIN, SignalKind::Sos, "child", None),
        signal(&s, 1, 11 * MIN, SignalKind::Checkin, "child", Some(0)),
    ];
    let tr = eval(&s, &log, 12 * MIN);
    assert_eq!(tr.phase, Phase::Escalating);
    assert_eq!(
        alerts(&tr),
        vec![
            ("15:05".into(), AlertEvent::Sos, "parent".into()),
            ("15:05".into(), AlertEvent::Sos, "aunt".into()),
        ]
    );
    // the SOS from anyone else is refused and changes nothing
    let tr = eval(
        &s,
        &[signal(&s, 0, 5 * MIN, SignalKind::Sos, "parent", None)],
        6 * MIN,
    );
    assert_eq!(tr.phase, Phase::Active);
    assert!(tr.alerts.is_empty());
}

#[test]
fn an_incident_candidate_waits_its_grace_for_a_dismissal() {
    let s = checkin_session(); // grace 60 s
    let raised = signal(&s, 0, 5 * MIN, SignalKind::IncidentCandidate, "phone", None);
    let tr = eval(&s, std::slice::from_ref(&raised), 7 * MIN);
    assert_eq!(
        alerts(&tr),
        vec![
            (
                "15:06".into(),
                AlertEvent::IncidentCandidate,
                "parent".into()
            ),
            ("15:06".into(), AlertEvent::IncidentCandidate, "aunt".into()),
        ]
    );
    assert_eq!(tr.phase, Phase::Escalating);
    // dismissed within the grace: nothing goes out
    let dismissed = [
        raised.clone(),
        stop(&s, 1, 5 * MIN + 30, "child", StopKind::Dismiss, Some(0)),
    ];
    let tr = eval(&s, &dismissed, 7 * MIN);
    assert!(tr.alerts.is_empty());
    assert!(rules(&tr).contains(&"candidate.dismissed"));
    assert_eq!(tr.phase, Phase::Active);
    // a dismissal of another candidate, or after the grace, is refused
    for (by, at, cand, code) in [
        ("child", 5 * MIN + 30, 7, "candidate_not_open"),
        ("child", 6 * MIN + 30, 0, "candidate_not_open"),
        ("aunt", 5 * MIN + 30, 0, "stop_not_allowed"),
    ] {
        let tr = eval(
            &s,
            &[
                raised.clone(),
                stop(&s, 1, at, by, StopKind::Dismiss, Some(cand)),
            ],
            7 * MIN,
        );
        let e = tr.events.iter().find(|e| e.rule == "stop.refused").unwrap();
        assert_eq!(e.code.as_deref(), Some(code));
        assert_eq!(tr.alerts.len(), 2);
    }
    // a check-in within the grace answers it too
    let tr = eval(
        &s,
        &[
            raised,
            signal(&s, 1, 5 * MIN + 20, SignalKind::Completion, "child", None),
        ],
        7 * MIN,
    );
    assert_eq!(tr.phase, Phase::Resolved);
    assert!(tr.alerts.is_empty());
}

#[test]
fn a_lost_heartbeat_is_unknown_first_and_contact_lost_after_the_tolerance() {
    let mut s = draft();
    s.geofences.clear();
    s.checkin.heartbeat_s = Some(15 * 60);
    s.checkin.accepted = vec![
        ConfirmationKind::DeliberateCheckin,
        ConfirmationKind::SafeCompletion,
    ];
    let s = signed(s);
    let log = [signal(
        &s,
        0,
        10 * MIN,
        SignalKind::Heartbeat,
        "phone",
        None,
    )];
    let tr = eval(&s, &log, 36 * MIN);
    assert_eq!(
        path(&tr),
        vec![
            p("15:00", Phase::Active),
            p("15:25", Phase::PausedUnknown),
            p("15:35", Phase::Escalating),
        ]
    );
    assert_eq!(
        alerts(&tr),
        vec![
            ("15:35".into(), AlertEvent::ContactLost, "parent".into()),
            ("15:35".into(), AlertEvent::ContactLost, "aunt".into()),
        ]
    );
    // contact restored clears it; what was sent stays sent
    let more = [
        log[0].clone(),
        signal(&s, 1, 37 * MIN, SignalKind::Heartbeat, "phone", None),
    ];
    let tr = eval(&s, &more, 38 * MIN);
    assert_eq!(tr.phase, Phase::Active);
    assert!(rules(&tr).contains(&"contact.restored"));
    assert_eq!(tr.alerts.len(), 2);
}

#[test]
fn a_stop_ends_the_session_only_for_who_may_stop_it() {
    let mut s = draft();
    s.geofences.clear();
    let s = signed(s);
    let refused = |tr: &SafetyTrace| {
        let e = tr.events.iter().find(|e| e.rule == "stop.refused").unwrap();
        e.code.clone().unwrap()
    };
    let tr = eval(
        &s,
        &[stop(&s, 0, 10 * MIN, "parent", StopKind::Cancel, None)],
        60 * MIN,
    );
    assert_eq!(tr.phase, Phase::Cancelled);
    let tr = eval(
        &s,
        &[stop(
            &s,
            0,
            10 * MIN,
            "child",
            StopKind::EmergencyStop,
            None,
        )],
        60 * MIN,
    );
    assert!(rules(&tr).contains(&"session.emergency_stop"));
    assert_eq!(tr.phase, Phase::Cancelled);
    let mut forged = stop(&s, 0, 10 * MIN, "aunt", StopKind::Cancel, None);
    let tr = eval(&s, std::slice::from_ref(&forged), 20 * MIN);
    assert_eq!(refused(&tr), "stop_not_allowed");
    if let Item::Stop(r) = &mut forged.item {
        r.by = "parent".into();
    }
    let tr = eval(&s, &[forged], 20 * MIN);
    assert_eq!(refused(&tr), "stop_forged");
    assert_eq!(tr.phase, Phase::Active);
}

#[test]
fn the_replay_is_deterministic_and_the_trace_round_trips() {
    let s = checkin_session();
    let log = [
        signal(&s, 1, 11 * MIN, SignalKind::Checkin, "child", Some(0)),
        geo(&s, 0, 3 * MIN, Point::new(1_000_000, 1_000_000), 10),
    ];
    let a = eval(&s, &log, 120 * MIN);
    let mut reversed = log.to_vec();
    reversed.reverse();
    assert_eq!(a, eval(&s, &reversed, 120 * MIN));
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<SafetyTrace>(&json).unwrap(), a);
    // the same log position twice is refused
    let twice = [log[0].clone(), log[0].clone()];
    let tr = eval(&s, &twice, 30 * MIN);
    assert!(tr
        .events
        .iter()
        .any(|e| e.code.as_deref() == Some("seq_reused")));
}
