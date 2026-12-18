//! The guardian grant (I0124): a guardian organizes a session only within the grant a principal
//! gave, which is time-limited and cannot be widened; material_changes names each changed field.

mod support;

use gf_model::safety::grant::*;
use gf_model::safety::point::Point;
use gf_model::safety::session::*;
use support::{draft, signed};

/// The parent authorizes; the aunt is a guardian who organizes within her grant.
fn guarded() -> SafetySession {
    let mut s = draft();
    s.organizer = "aunt".into();
    s.recipients[0].precision = Precision::Coarse;
    s.guardians = vec![GuardianGrant {
        schema: GUARDIAN_GRANT_SCHEMA.into(),
        guardian: "aunt".into(),
        granted_by: "parent".into(),
        version: 1,
        not_before: "2027-03-01T00:00:00Z".into(),
        not_after: "2027-03-02T00:00:00Z".into(),
        scope: GrantScope {
            recipients: vec!["parent".into(), "aunt".into()],
            max_precision: Precision::Coarse,
            max_duration_s: 2 * 3600,
        },
    }];
    s
}

fn codes(s: SafetySession) -> Vec<String> {
    signed(s).validate().into_iter().map(|p| p.code).collect()
}

fn refused(s: SafetySession, code: &str) {
    let c = codes(s);
    assert!(c.iter().any(|x| x == code), "expected {code}, got {c:?}");
}

#[test]
fn a_guardian_within_the_grant_is_valid() {
    assert_eq!(codes(guarded()), Vec::<String>::new());
    // without a grant the same organizer is refused
    let mut s = guarded();
    s.guardians.clear();
    refused(s, "organizer_not_authorized");
}

#[test]
fn an_expired_or_foreign_grant_is_refused() {
    let mut s = guarded();
    s.guardians[0].not_after = "2027-03-01T16:00:00Z".into();
    refused(s, "grant_expired");
    let mut s = guarded();
    s.guardians[0].not_before = "2027-03-01T15:30:00Z".into();
    refused(s, "grant_expired");
    let mut s = guarded();
    s.guardians[0].granted_by = "aunt".into();
    refused(s, "grant_not_by_principal");
    let mut s = guarded();
    s.guardians[0].version = 0;
    refused(s, "grant_version");
    let mut s = guarded();
    s.guardians[0].schema = "grand-finale.plan/v1".into();
    refused(s, "grant_schema");
    let mut s = guarded();
    s.guardians[0].not_after = "tomorrow".into();
    refused(s, "session_instant");
    let mut s = guarded();
    s.guardians[0].guardian = "stranger".into();
    refused(s, "party_unknown");
}

#[test]
fn a_guardian_cannot_widen_what_was_granted() {
    let mut s = guarded();
    s.recipients.push(Recipient {
        party: "phone".into(),
        precision: Precision::None,
    });
    refused(s, "grant_widens_recipients");
    let mut s = guarded();
    s.recipients[0].precision = Precision::Exact;
    refused(s, "grant_widens_precision");
    let mut s = guarded();
    s.guardians[0].scope.max_duration_s = 3600;
    refused(s, "grant_widens_duration");
}

#[test]
fn material_changes_name_each_changed_field() {
    let old = signed(draft());
    assert!(!material_change(&old, &old.clone()));

    let mut new = old.clone();
    new.recipients.pop();
    assert_eq!(material_changes(&old, &new), vec!["recipients"]);

    let mut new = old.clone();
    new.recipients[1].precision = Precision::Exact;
    assert_eq!(material_changes(&old, &new), vec!["precision"]);

    let mut new = old.clone();
    new.geofences[0].center = Some(Point::new(1_000_000, 1_000_500));
    assert_eq!(material_changes(&old, &new), vec!["geofences"]);

    let mut new = old.clone();
    new.observers.push("aunt".into());
    assert_eq!(material_changes(&old, &new), vec!["observers"]);

    let mut new = old.clone();
    new.expiry = "2027-03-01T16:45:00Z".into();
    assert_eq!(material_changes(&old, &new), vec!["duration"]);

    let mut new = old.clone();
    new.guardians = guarded().guardians;
    assert_eq!(material_changes(&old, &new), vec!["guardians"]);

    let mut new = old.clone();
    new.authorizing.push("aunt".into());
    assert_eq!(material_changes(&old, &new), vec!["authorizing"]);

    // a material change also invalidates the signature until the principals sign again
    let mut new = old.clone();
    new.recipients[1].precision = Precision::Exact;
    let c: Vec<String> = new.validate().into_iter().map(|p| p.code).collect();
    assert!(c.contains(&"authorization_stale".to_string()), "{c:?}");
    assert_eq!(signed(new).validate(), vec![]);

    // a label is not material
    let mut new = old.clone();
    new.parties[0].label = "E.".into();
    assert!(!material_change(&old, &new));
}
