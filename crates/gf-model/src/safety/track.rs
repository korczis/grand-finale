//! Geofence events from a session's observation log (ADR 0015 decision 3): `geo_evaluate(session,
//! entries, now)` replays the log from the start and returns a trace of what the geography shows.
//!
//! The evaluation is pure and replayed from the start every time, like the plan engine: the same
//! session, log and `now` give the same trace. Entries are taken in log order (`seq`); an entry
//! whose host time is after `now` is not yet visible.
//!
//! Each entry is admitted only if it is a valid observation of this session
//! ([`super::observe::check_observation`]), its host time lies within the session and does not go
//! back, its nonce is fresh and its observer's sequence rises. Otherwise it becomes a `refused`
//! event with the reason and changes nothing else.
//!
//! A fix is smoothed per observer ([`super::smooth`]) and classified against every geofence with
//! its accuracy and the fence's hysteresis ([`super::contain`]). For each fence the trace keeps the
//! last *known* side, which only an inside or outside classification changes:
//!
//! - outside or never known, then inside: `enter`. A `destination` with `min_dwell_s` of 0 also
//!   `arrival` at that moment.
//! - inside for `min_dwell_s` (above 0) on a fix classified inside: `dwell`, once per stay, and at
//!   a `destination` also `arrival`.
//! - inside, then outside: `exit`, or `deviation` for a `route` corridor.
//! - inside, then a fix within the uncertainty band: `ambiguous`, once per stay. It is never an
//!   exit: the side stays inside until a fix clears the band outside.
//!
//! What the geography cannot show becomes its own event and is never an exit (I0130):
//!
//! - `stale`: no fix for longer than `location.max_fix_age_s`, at the moment the last fix (or
//!   the start) became too old, at the latest at `now` or the expiry;
//! - `unavailable` and `permission_revoked`: the observer said so. Once the permission is
//!   withdrawn, every later observation of the session is refused: a deviation or an arrival
//!   would tell where the subject is as surely as a position;
//! - `implausible_jump`: a fix whose implied speed from the last accepted fix, net of both
//!   accuracies, exceeds `location.max_speed_mps`. The fix is rejected.
//!
//! Each of them resets the smoothing (an observer's own, or every observer's for `stale`) and
//! sets every fence's latest classification to `unknown`; the last known side stays as it was,
//! because nothing showed it changed.
//!
//! The trace records decisions and whole-metre margins, never a position.

use super::alert::LastFix;
use super::contain::{decide, whole_m, Side};
use super::fence::FenceRole;
use super::observe::{check_observation, GeoEntry, ObservationKind};
use super::point::{distance_m, Point};
use super::session::SafetySession;
use super::smooth::Smoother;
use super::Problem;
use crate::time::{format_instant, parse_instant, Instant};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const GEO_TRACE_SCHEMA: &str = "grand-finale.geo-trace/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GeoEventKind {
    Enter,
    Exit,
    Dwell,
    Arrival,
    Deviation,
    Ambiguous,
    /// An entry that was not admitted, with the reason in `code`.
    Refused,
    /// The session reached its expiry; nothing after it is evaluated.
    Expired,
    /// No fix for longer than the session's `max_fix_age_s`.
    Stale,
    Unavailable,
    PermissionRevoked,
    /// A fix that would mean moving faster than the session's `max_speed_mps`; it is rejected.
    ImplausibleJump,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeoEvent {
    /// The log entry that produced the event; absent for an event of the clock alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    /// Host time of the event, a canonical instant.
    pub at: String,
    pub kind: GeoEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fence: Option<String>,
    /// Signed distance to the fence boundary in whole metres, positive inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_m: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observer: Option<String>,
    /// The implied speed of an `implausible_jump`, whole metres per second net of accuracy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mps: Option<i64>,
    /// The refusal reason of a `refused` event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Where the subject stands with one fence at `now`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FenceState {
    pub fence: String,
    /// The last known side, `unknown` until a fix clears the band.
    pub known: Side,
    /// The latest classification, which may be `unknown` while `known` is not.
    pub latest: Side,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_m: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeoTrace {
    pub schema: String,
    pub session: String,
    pub now: String,
    pub events: Vec<GeoEvent>,
    pub fences: Vec<FenceState>,
    /// Entries admitted into the evaluation.
    pub admitted: u64,
}

#[derive(Default)]
struct Track {
    known: Option<Side>,
    latest: Option<Side>,
    since: Instant,
    dwelt: bool,
    ambiguous: bool,
    margin: Option<i64>,
}

/// The evaluation state, built by replaying the log.
struct Run<'a> {
    session: &'a SafetySession,
    start: Instant,
    expiry: Instant,
    events: Vec<GeoEvent>,
    tracks: Vec<Track>,
    smoothers: BTreeMap<String, Smoother>,
    nonces: BTreeSet<String>,
    observer_seq: BTreeMap<String, u64>,
    entry_seqs: BTreeSet<u64>,
    last_at: Option<Instant>,
    admitted: u64,
    /// The last accepted fix: host time, raw position and accuracy.
    last_fix: Option<(Instant, Point, u32)>,
    /// Every accepted fix, with the number of its entry.
    fixes: Vec<(u64, LastFix)>,
    /// The location permission was withdrawn: nothing later is admitted.
    revoked: bool,
    /// Whether `stale` was already reported for the current gap.
    stale: bool,
}

impl<'a> Run<'a> {
    fn event(&mut self, seq: Option<u64>, at: Instant, kind: GeoEventKind) -> &mut GeoEvent {
        self.events.push(GeoEvent {
            seq,
            at: format_instant(at),
            kind,
            fence: None,
            margin_m: None,
            observer: None,
            speed_mps: None,
            code: None,
        });
        self.events.last_mut().expect("just pushed")
    }

    fn refuse(&mut self, e: &GeoEntry, at: Instant, code: &str) {
        let observer = e.observation.observer.clone();
        let ev = self.event(Some(e.seq), at, GeoEventKind::Refused);
        ev.observer = Some(observer);
        ev.code = Some(code.into());
    }

    /// The reason an entry is not admitted, if any.
    fn admission(&self, e: &GeoEntry, at: Instant) -> Option<String> {
        if self.entry_seqs.contains(&e.seq) {
            return Some("geo_duplicate_entry".into());
        }
        if at < self.start || at > self.expiry {
            return Some("geo_outside_session".into());
        }
        if self.revoked {
            return Some("geo_permission_revoked".into());
        }
        if self.last_at.is_some_and(|last| at < last) {
            return Some("geo_out_of_order".into());
        }
        if let Err(p) = check_observation(self.session, &e.observation) {
            return Some(p.code);
        }
        if self.nonces.contains(&e.observation.nonce) {
            return Some("geo_duplicate_nonce".into());
        }
        if self
            .observer_seq
            .get(&e.observation.observer)
            .is_some_and(|&last| e.observation.seq <= last)
        {
            return Some("geo_replayed_seq".into());
        }
        None
    }

    fn admit(&mut self, e: &GeoEntry, at: Instant) {
        self.entry_seqs.insert(e.seq);
        self.nonces.insert(e.observation.nonce.clone());
        self.observer_seq
            .insert(e.observation.observer.clone(), e.observation.seq);
        self.last_at = Some(at);
        self.admitted += 1;
    }

    fn smoother(&mut self, observer: &str) -> &mut Smoother {
        let params = self.session.location.smoothing;
        self.smoothers
            .entry(observer.to_string())
            .or_insert_with(|| Smoother::new(params))
    }

    /// Nothing is known now: every fence's latest classification becomes unknown.
    fn unknown(&mut self) {
        for track in &mut self.tracks {
            track.latest = Some(Side::Unknown);
        }
    }

    /// Report `stale` once per gap when the last fix (or the start) is older than the session's
    /// bound at `t`, dated when it became too old.
    fn stale_until(&mut self, t: Instant) {
        let since = self.last_fix.map_or(self.start, |f| f.0);
        let from = since + i64::from(self.session.location.max_fix_age_s);
        if self.stale || t <= from || from > self.expiry {
            return;
        }
        self.stale = true;
        self.event(None, from, GeoEventKind::Stale);
        for smoother in self.smoothers.values_mut() {
            smoother.reset();
        }
        self.unknown();
    }

    fn fix(&mut self, e: &GeoEntry, at: Instant) {
        let obs = &e.observation;
        let (Some(p), Some(accuracy)) = (obs.position, obs.accuracy_m) else {
            unreachable!("a fix without its position was refused")
        };
        if let Some((prev_at, prev, prev_accuracy)) = self.last_fix {
            let net = distance_m(&prev, &p) - f64::from(prev_accuracy) - f64::from(accuracy);
            let limit = f64::from(self.session.location.max_speed_mps);
            // host times are whole seconds, so two fixes in the same second are 1 s apart
            let dt = (at - prev_at).max(1) as f64;
            if net / dt > limit {
                let speed = net / dt;
                self.smoother(&obs.observer).reset();
                self.unknown();
                let ev = self.event(Some(e.seq), at, GeoEventKind::ImplausibleJump);
                ev.observer = Some(obs.observer.clone());
                ev.speed_mps = Some(whole_m(speed));
                return;
            }
        }
        self.last_fix = Some((at, p, accuracy));
        let accepted = LastFix {
            point: p,
            accuracy_m: accuracy,
            at,
        };
        self.fixes.push((e.seq, accepted));
        self.stale = false;
        let (session, start) = (self.session, self.start);
        let p = self.smoother(&obs.observer).smooth(at - start, p);
        for (i, fence) in session.geofences.iter().enumerate() {
            let (side, margin) = decide(fence, &p, accuracy);
            let (id, role, min_dwell) = (fence.id.clone(), fence.role, fence.min_dwell_s);
            let track = &mut self.tracks[i];
            track.latest = Some(side);
            track.margin = Some(margin);
            let mut out: Vec<GeoEventKind> = Vec::new();
            match side {
                Side::Inside => {
                    if track.known != Some(Side::Inside) {
                        *track = Track {
                            known: Some(Side::Inside),
                            latest: Some(side),
                            since: at,
                            dwelt: false,
                            ambiguous: false,
                            margin: Some(margin),
                        };
                        out.push(GeoEventKind::Enter);
                        if role == FenceRole::Destination && min_dwell == 0 {
                            track.dwelt = true;
                            out.push(GeoEventKind::Arrival);
                        }
                    } else if !track.dwelt
                        && min_dwell > 0
                        && at - track.since >= i64::from(min_dwell)
                    {
                        track.dwelt = true;
                        out.push(GeoEventKind::Dwell);
                        if role == FenceRole::Destination {
                            out.push(GeoEventKind::Arrival);
                        }
                    }
                }
                Side::Outside => {
                    if track.known == Some(Side::Inside) {
                        out.push(if role == FenceRole::Route {
                            GeoEventKind::Deviation
                        } else {
                            GeoEventKind::Exit
                        });
                    }
                    if track.known != Some(Side::Outside) {
                        track.known = Some(Side::Outside);
                        track.since = at;
                        track.dwelt = false;
                        track.ambiguous = false;
                    }
                }
                Side::Unknown => {
                    if track.known == Some(Side::Inside) && !track.ambiguous {
                        track.ambiguous = true;
                        out.push(GeoEventKind::Ambiguous);
                    }
                }
            }
            for kind in out {
                let ev = self.event(Some(e.seq), at, kind);
                ev.fence = Some(id.clone());
                ev.margin_m = Some(margin);
                ev.observer = Some(obs.observer.clone());
            }
        }
    }

    fn entry(&mut self, e: &GeoEntry) {
        let Ok(at) = parse_instant(&e.at) else {
            let at = self.last_at.unwrap_or(self.start);
            self.refuse(e, at, "geo_entry_instant");
            return;
        };
        if at >= self.start {
            self.stale_until(at.min(self.expiry));
        }
        if let Some(code) = self.admission(e, at) {
            self.refuse(e, at, &code);
            return;
        }
        self.admit(e, at);
        let kind = match e.observation.kind {
            ObservationKind::Fix => return self.fix(e, at),
            ObservationKind::Unavailable => GeoEventKind::Unavailable,
            ObservationKind::PermissionRevoked => {
                self.revoked = true;
                GeoEventKind::PermissionRevoked
            }
        };
        let observer = e.observation.observer.clone();
        self.smoother(&observer).reset();
        self.unknown();
        let ev = self.event(Some(e.seq), at, kind);
        ev.observer = Some(observer);
    }
}

/// Replay `entries` against `session` up to `now`. Refused when the session itself is not valid
/// and authorized (its first problem), or when `now` is not a canonical instant.
pub fn geo_evaluate(
    session: &SafetySession,
    entries: &[GeoEntry],
    now: &str,
) -> Result<GeoTrace, Problem> {
    replay(session, entries, now).map(|(trace, _)| trace)
}

/// The trace of [`geo_evaluate`] and the fixes it accepted, each with its entry's number. Two
/// entries can claim one number, so a reader of the trace alone could not tell which was refused.
pub(super) fn replay(
    session: &SafetySession,
    entries: &[GeoEntry],
    now: &str,
) -> Result<(GeoTrace, Vec<(u64, LastFix)>), Problem> {
    if let Some(p) = session.validate().into_iter().next() {
        return Err(p);
    }
    let now_t = parse_instant(now).map_err(|_| Problem {
        code: "geo_now".into(),
        path: "now".into(),
        message: "now is a canonical instant".into(),
    })?;
    let instant = |s: &str| parse_instant(s).expect("a valid session has canonical instants");
    let mut run = Run {
        session,
        start: instant(&session.start),
        expiry: instant(&session.expiry),
        events: Vec::new(),
        tracks: session.geofences.iter().map(|_| Track::default()).collect(),
        smoothers: BTreeMap::new(),
        nonces: BTreeSet::new(),
        observer_seq: BTreeMap::new(),
        entry_seqs: BTreeSet::new(),
        last_at: None,
        admitted: 0,
        last_fix: None,
        fixes: Vec::new(),
        revoked: false,
        stale: false,
    };
    let mut ordered: Vec<&GeoEntry> = entries.iter().collect();
    ordered.sort_by_key(|e| e.seq);
    for e in ordered {
        if parse_instant(&e.at).is_ok_and(|at| at > now_t) {
            continue;
        }
        run.entry(e);
    }
    let end = now_t.min(run.expiry);
    run.stale_until(end);
    if now_t >= run.expiry {
        let expiry = run.expiry;
        run.event(None, expiry, GeoEventKind::Expired);
    }
    let fences = session
        .geofences
        .iter()
        .zip(&run.tracks)
        .map(|(f, t)| FenceState {
            fence: f.id.clone(),
            known: t.known.unwrap_or(Side::Unknown),
            latest: t.latest.unwrap_or(Side::Unknown),
            since: t.known.map(|_| format_instant(t.since)),
            margin_m: t.margin,
        })
        .collect();
    let trace = GeoTrace {
        schema: GEO_TRACE_SCHEMA.into(),
        session: session.id.clone(),
        now: format_instant(now_t),
        events: run.events,
        fences,
        admitted: run.admitted,
    };
    Ok((trace, run.fixes))
}
