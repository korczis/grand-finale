//! I0137: an alert says what is known and unknown, and never claims delivery without evidence.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::alert::*;
use gf_model::safety::point::Point;
use gf_model::safety::session::{Precision, SafetySession};
use gf_model::time::parse_instant;
use support::*;

fn session() -> SafetySession {
    let mut s = draft();
    s.parties.push(party("friend", "Friend"));
    s.recipients.push(gf_model::safety::session::Recipient {
        party: "friend".into(),
        precision: Precision::Coarse,
    });
    signed(s)
}

fn at(offset_s: i64) -> i64 {
    parse_instant("2027-03-01T15:00:00Z").unwrap() + offset_s
}

fn fix() -> LastFix {
    LastFix {
        point: Point::new(1_012_345, 1_056_789),
        accuracy_m: 12,
        at: at(30 * 60),
    }
}

/// Every event for every recipient, with and without what is known.
fn every_alert(s: &SafetySession) -> Vec<SafetyAlert> {
    let mut out = vec![];
    for event in AlertEvent::ALL {
        for recipient in ["parent", "aunt", "friend"] {
            for known in [false, true] {
                let a = compose(
                    s,
                    recipient,
                    event,
                    at(50 * 60),
                    known.then(|| at(31 * 60)),
                    known.then(fix),
                )
                .unwrap();
                out.push(a);
            }
        }
    }
    out
}

#[test]
fn every_alert_renders_simulated_and_its_unknowns() {
    let s = session();
    let all = every_alert(&s);
    assert_eq!(all.len(), AlertEvent::ALL.len() * 3 * 2);
    for a in &all {
        check_alert(&s, a).unwrap();
        let text = a.render();
        assert!(text.starts_with("SIMULATED"), "{text}");
        assert!(
            text.contains("Delivery: simulated: nothing was sent"),
            "{text}"
        );
        assert!(!text.to_lowercase().contains("accident"), "{text}");
        if a.last_observation_at.is_none() {
            assert!(text.contains("Last observation: unknown"), "{text}");
        }
        if a.location.is_none() {
            assert!(
                text.contains("Location: not shared with you, or unknown"),
                "{text}"
            );
        }
        if a.certainty != Certainty::Verified {
            assert!(
                text.contains("unknown") || text.contains("unconfirmed"),
                "{text}"
            );
        }
        assert_eq!(a.next_step, a.event.next_step());
    }
}

#[test]
fn certainty_follows_the_evidence() {
    assert_eq!(AlertEvent::Sos.certainty(), Certainty::Verified);
    assert_eq!(
        AlertEvent::IncidentCandidate.certainty(),
        Certainty::Unconfirmed
    );
    for e in [
        AlertEvent::Reminder,
        AlertEvent::Overdue,
        AlertEvent::ContactLost,
    ] {
        assert_eq!(e.certainty(), Certainty::Unknown);
    }
    // an SOS still calls the incident a candidate with an unknown cause
    assert!(AlertEvent::Sos.headline().contains("candidate"));
    assert!(AlertEvent::Sos.headline().contains("unknown"));
}

#[test]
fn a_location_goes_only_where_allowed_and_at_that_precision() {
    let s = session();
    let alert = |r: &str| {
        compose(
            &s,
            r,
            AlertEvent::Overdue,
            at(3000),
            Some(at(1860)),
            Some(fix()),
        )
        .unwrap()
    };
    assert_eq!(alert("parent").location.unwrap().point, fix().point);
    assert_eq!(alert("aunt").location, None);
    let coarse = alert("friend").location.unwrap();
    assert_eq!(coarse.precision, Precision::Coarse);
    assert_eq!(coarse.point, Point::new(1_000_000, 1_100_000));
    assert_eq!(coarse.accuracy_m, 12 + COARSE_ERROR_M);
    assert!(alert("friend")
        .render()
        .contains("coarse 1000000, 1100000 (lat_e7, lon_e7), within 800 m, "));
    let mut sharp = alert("friend");
    sharp.location.as_mut().unwrap().accuracy_m = 12;
    assert_eq!(
        check_alert(&s, &sharp).unwrap_err().code,
        "alert_location_accuracy"
    );
    // ADR 0015 decision 5: the alert says how old what it knows is
    let text = alert("parent").render();
    assert!(
        text.contains("within 12 m, fix at 2027-03-01T15:30:00Z (20 min old)"),
        "{text}"
    );
    assert!(
        text.contains("Last observation: 2027-03-01T15:31:00Z (19 min old)"),
        "{text}"
    );
    let mut odd = alert("parent");
    odd.last_observation_at = Some("2027-03-01T16:00:00Z".into());
    assert!(odd.render().contains("(age unknown)"));
    // a finer location than allowed is refused
    let mut leak = alert("friend");
    leak.location = alert("parent").location;
    assert_eq!(
        check_alert(&s, &leak).unwrap_err().code,
        "alert_location_scope"
    );
    let mut leak = alert("aunt");
    leak.location = alert("friend").location;
    assert_eq!(
        check_alert(&s, &leak).unwrap_err().code,
        "alert_location_scope"
    );
    let mut fake = alert("friend");
    fake.location.as_mut().unwrap().point = fix().point;
    assert_eq!(
        check_alert(&s, &fake).unwrap_err().code,
        "alert_location_scope"
    );
    // the grid rounds to the nearest line, negatives included
    assert_eq!(
        coarsen(Point::new(-1_050_001, 49_999)),
        Point::new(-1_100_000, 0)
    );
}

#[test]
fn an_unauthorized_recipient_is_refused() {
    let s = session();
    for r in ["phone", "stranger"] {
        let e = compose(&s, r, AlertEvent::Sos, at(60), None, None).unwrap_err();
        assert_eq!(e.code, "alert_unauthorized_recipient");
    }
    // the subject gets a reminder, without a location, and nothing else
    let reminder = compose(
        &s,
        "child",
        AlertEvent::Reminder,
        at(45 * 60),
        None,
        Some(fix()),
    )
    .unwrap();
    assert_eq!(reminder.location, None);
    assert!(compose(&s, "child", AlertEvent::Overdue, at(60), None, None).is_err());
    let mut retarget = compose(&s, "parent", AlertEvent::Sos, at(60), None, None).unwrap();
    retarget.recipient = "stranger".into();
    assert_eq!(
        check_alert(&s, &retarget).unwrap_err().code,
        "alert_unauthorized_recipient"
    );
}

#[test]
fn no_alert_claims_delivery_without_evidence() {
    let s = session();
    let base = compose(&s, "parent", AlertEvent::Overdue, at(3000), None, None).unwrap();
    for state in [
        DeliveryState::Attempted,
        DeliveryState::Acknowledged,
        DeliveryState::Failed,
    ] {
        let mut a = base.clone();
        a.delivery = state;
        assert_eq!(
            check_alert(&s, &a).unwrap_err().code,
            "alert_delivery_unproven"
        );
    }
    // an attempt with the adapter's record stands
    let mut a = base.clone();
    a.delivery = DeliveryState::Attempted;
    a.receipts.push(Receipt {
        state: DeliveryState::Attempted,
        at: "2027-03-01T15:50:01Z".into(),
        record: Some("outbox/000001".into()),
        signature: None,
    });
    check_alert(&s, &a).unwrap();
    assert!(a.render().contains("attempted; not known to be received"));
    // an acknowledgement stands only on the recipient's own signature over this alert
    let mut a = base.clone();
    a.delivery = DeliveryState::Acknowledged;
    a.receipts
        .push(base.acknowledge(&test_signing_key("aunt"), at(3010)));
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_receipt");
    let other = compose(&s, "parent", AlertEvent::Sos, at(3000), None, None).unwrap();
    a.receipts = vec![other.acknowledge(&test_signing_key("parent"), at(3010))];
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_receipt");
    a.receipts = vec![base.acknowledge(&test_signing_key("parent"), at(3010))];
    check_alert(&s, &a).unwrap();
    assert!(a.render().contains("acknowledged by the recipient"));
    // receipts never change what the alert says
    assert_eq!(a.digest(), base.digest());
    // a record-less failure, or a "simulated" receipt, is no evidence
    let mut a = base.clone();
    a.delivery = DeliveryState::Failed;
    a.receipts.push(Receipt {
        state: DeliveryState::Failed,
        at: "2027-03-01T15:50:01Z".into(),
        record: Some(String::new()),
        signature: None,
    });
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_receipt");
    a.receipts[0].state = DeliveryState::Simulated;
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_receipt");
    // a recorded failure stands, and the alert says it failed
    a.receipts[0].state = DeliveryState::Failed;
    a.receipts[0].record = Some("outbox/000002".into());
    check_alert(&s, &a).unwrap();
    assert!(a.render().ends_with("Delivery: failed"));
}

#[test]
fn derived_fields_and_the_binding_cannot_be_written() {
    let s = session();
    let base = compose(&s, "parent", AlertEvent::ContactLost, at(3000), None, None).unwrap();
    let mut a = base.clone();
    a.certainty = Certainty::Verified;
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_derived");
    let mut a = base.clone();
    a.next_step = "Relax.".into();
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_derived");
    let mut a = base.clone();
    a.session_digest = "sha256:00".into();
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_session");
    let mut a = base.clone();
    a.last_observation_at = Some("never".into());
    assert_eq!(check_alert(&s, &a).unwrap_err().code, "alert_malformed");
    let mut v = serde_json::to_value(&base).unwrap();
    v["delivered"] = true.into();
    assert!(serde_json::from_value::<SafetyAlert>(v).is_err());
}
