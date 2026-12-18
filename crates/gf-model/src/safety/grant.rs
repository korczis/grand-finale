//! The guardian grant `grand-finale.guardian-grant/v1` and material changes (ADR 0015 decision 2).
//!
//! A guardian (a parent preparing a child's walk home) may organize a session only within a grant
//! an authorizing principal gave: scoped to named recipients, a maximum location precision and a
//! maximum duration, versioned and valid for a stated time. A guardian cannot widen recipients,
//! precision or duration beyond it.
//!
//! The grant is embedded in the session rather than kept as a separate document: it means nothing
//! outside the session it scopes, and embedding puts it under the session digest the principals
//! sign, so a grant cannot be swapped or reassigned without a new signature.

use super::session::{Precision, SafetySession};
use super::Problem;
use crate::time::parse_instant;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const GUARDIAN_GRANT_SCHEMA: &str = "grand-finale.guardian-grant/v1";

/// What a guardian may configure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GrantScope {
    pub recipients: Vec<String>,
    pub max_precision: Precision,
    pub max_duration_s: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GuardianGrant {
    pub schema: String,
    pub guardian: String,
    /// The authorizing principal who gave the grant.
    pub granted_by: String,
    /// Raised with every change to the grant.
    pub version: u32,
    pub not_before: String,
    pub not_after: String,
    pub scope: GrantScope,
}

/// Every problem of the session's guardian grants, and whether its organizer is a guardian acting
/// within the grant.
pub fn check_grants(s: &SafetySession, out: &mut Vec<Problem>) {
    let mut add = |code: &str, path: String, message: String| {
        out.push(Problem {
            code: code.into(),
            path,
            message,
        })
    };
    let (start, expiry) = (parse_instant(&s.start).ok(), parse_instant(&s.expiry).ok());
    for (i, g) in s.guardians.iter().enumerate() {
        let path = format!("guardians[{i}]");
        if g.schema != GUARDIAN_GRANT_SCHEMA {
            add(
                "grant_schema",
                path.clone(),
                format!("expected {GUARDIAN_GRANT_SCHEMA}, got '{}'", g.schema),
            );
        }
        if s.party(&g.guardian).is_none() {
            add(
                "party_unknown",
                format!("{path}.guardian"),
                format!("'{}' is not a declared party", g.guardian),
            );
        }
        if !s.authorizing.contains(&g.granted_by) {
            add(
                "grant_not_by_principal",
                format!("{path}.granted_by"),
                format!("'{}' is not an authorizing principal", g.granted_by),
            );
        }
        if g.version == 0 {
            add(
                "grant_version",
                format!("{path}.version"),
                "grant versions start at 1".into(),
            );
        }
        match (parse_instant(&g.not_before), parse_instant(&g.not_after)) {
            (Ok(from), Ok(to)) => {
                if let (Some(start), Some(expiry)) = (start, expiry) {
                    if start < from || expiry > to {
                        add(
                            "grant_expired",
                            path.clone(),
                            format!(
                                "the grant is valid from {} to {} and does not cover the session",
                                g.not_before, g.not_after
                            ),
                        );
                    }
                }
            }
            _ => add(
                "session_instant",
                path.clone(),
                "not_before and not_after are canonical instants".into(),
            ),
        }
        if s.organizer != g.guardian {
            continue;
        }
        let allowed: BTreeSet<&str> = g.scope.recipients.iter().map(String::as_str).collect();
        for r in &s.recipients {
            if !allowed.contains(r.party.as_str()) {
                add(
                    "grant_widens_recipients",
                    path.clone(),
                    format!("recipient '{}' is outside the guardian's grant", r.party),
                );
            }
            if r.precision > g.scope.max_precision {
                add(
                    "grant_widens_precision",
                    path.clone(),
                    format!(
                        "recipient '{}' would get {:?} precision; the grant allows at most {:?}",
                        r.party, r.precision, g.scope.max_precision
                    )
                    .to_lowercase(),
                );
            }
        }
        let span = start.zip(expiry).map(|(a, b)| b - a).unwrap_or(0);
        if s.max_duration_s > g.scope.max_duration_s || span > i64::from(g.scope.max_duration_s) {
            add(
                "grant_widens_duration",
                path.clone(),
                format!(
                    "the session may last {} s; the grant allows at most {} s",
                    s.max_duration_s.max(span as u32),
                    g.scope.max_duration_s
                ),
            );
        }
    }
}

/// Whether `id` is a guardian of the session.
pub fn is_guardian(s: &SafetySession, id: &str) -> bool {
    s.guardians.iter().any(|g| g.guardian == id)
}

/// The material fields that differ between two versions of a session: `recipients`, `precision`,
/// `geofences`, `observers`, `duration`, `guardians` and `authorizing`. Any of them needs a new
/// authorization (the signatures cover the digest, so they also go stale).
pub fn material_changes(old: &SafetySession, new: &SafetySession) -> Vec<&'static str> {
    let recipients = |s: &SafetySession| -> BTreeMap<String, Precision> {
        s.recipients
            .iter()
            .map(|r| (r.party.clone(), r.precision))
            .collect()
    };
    let set = |v: &[String]| -> BTreeSet<String> { v.iter().cloned().collect() };
    let (ro, rn) = (recipients(old), recipients(new));
    let mut out = Vec::new();
    if ro.keys().ne(rn.keys()) {
        out.push("recipients");
    }
    if ro.iter().any(|(k, p)| rn.get(k).is_some_and(|q| q != p)) {
        out.push("precision");
    }
    if old.geofences != new.geofences {
        out.push("geofences");
    }
    if set(&old.observers) != set(&new.observers) {
        out.push("observers");
    }
    if (&old.start, &old.expiry, old.max_duration_s)
        != (&new.start, &new.expiry, new.max_duration_s)
    {
        out.push("duration");
    }
    if old.guardians != new.guardians {
        out.push("guardians");
    }
    if set(&old.authorizing) != set(&new.authorizing) {
        out.push("authorizing");
    }
    out
}

/// True when [`material_changes`] finds any.
pub fn material_change(old: &SafetySession, new: &SafetySession) -> bool {
    !material_changes(old, new).is_empty()
}
