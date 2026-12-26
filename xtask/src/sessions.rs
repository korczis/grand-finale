//! The safety sessions a page shows minute by minute (`registry/sessions.toml`, I0181). The
//! registry holds words only: what a recorded case is called and what its moments say. The times,
//! the phases, the positions and who is told what come from the fixtures in `fixtures/safety/`
//! through the engine (`gf_model::safety::moments`), the reading the browser and the command line
//! share. The generator refuses a case with no words, words for something no case shows, a fixture
//! case the page leaves out, an unknown audience and a person the session does not name. It writes
//! `site/static/sim/session-<id>.json` (`grand-finale.session-cases/v1`), which the browser replays.

use super::templates::Text;
use super::{Ctx, LANGS};
use gf_model::safety::moments::Moment;
use gf_model::safety::point::Point;
use gf_model::safety::scenario::{clock, simulate, Act, SafetyRun, SafetyScenario};
use gf_model::safety::session::SafetySession;
use gf_model::time::parse_instant;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The contract name of `site/static/sim/session-<id>.json`.
pub const SCHEMA: &str = "grand-finale.session-cases/v1";
const FILE: &str = "registry/sessions.toml";
/// The width of the drawn route and the margin around everything on it, in units of the drawing.
const WIDTH: f64 = 640.0;
const MARGIN: f64 = 30.0;

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub title: String,
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Intro {
    pub title: String,
    pub lead: String,
    /// What the page must not be taken for.
    pub limit: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// `fixtures/safety/<session>/<id>.scenario.json`.
    pub id: String,
    pub cs: Words,
    pub en: Words,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// `fixtures/safety/<id>.session.json`.
    pub id: String,
    /// The audience whose page shows it.
    pub audience: String,
    pub cs: Intro,
    pub en: Intro,
    /// What each person is called, by party id.
    pub people: BTreeMap<String, Text>,
    pub phase: BTreeMap<String, Text>,
    /// What a moment says, by the rule that made it.
    pub moment: BTreeMap<String, Text>,
    /// What a recipient is told, by the alert's event.
    pub told: BTreeMap<String, Text>,
    pub case: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    session: Vec<Entry>,
}

/// A registered session with its fixtures and their replays, in the registry's order.
pub struct Session {
    pub entry: Entry,
    pub session: SafetySession,
    pub runs: Vec<(SafetyScenario, SafetyRun)>,
}

fn read<T: for<'de> Deserialize<'de>>(root: &Path, rel: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))
}

/// The cases recorded for a session: the names of its scenario files.
fn recorded(root: &Path, id: &str) -> Result<BTreeSet<String>, String> {
    let dir = format!("fixtures/safety/{id}");
    let entries = std::fs::read_dir(root.join(&dir)).map_err(|e| format!("{dir}: {e}"))?;
    Ok(entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".scenario.json").map(str::to_string)
        })
        .collect())
}

pub fn load(root: &Path) -> Result<Vec<Session>, String> {
    super::load::<File>(root, FILE)?
        .session
        .into_iter()
        .map(|entry| {
            let at = format!("{FILE}: session '{}'", entry.id);
            let shown: BTreeSet<String> = entry.case.iter().map(|c| c.id.clone()).collect();
            let recorded = recorded(root, &entry.id)?;
            if shown != recorded || shown.len() != entry.case.len() {
                let odd: Vec<&String> = shown.symmetric_difference(&recorded).collect();
                return Err(format!(
                    "{at}: the cases are not the recorded ones: {odd:?}"
                ));
            }
            let session: SafetySession =
                read(root, &format!("fixtures/safety/{}.session.json", entry.id))?;
            let mut runs = Vec::new();
            for c in &entry.case {
                let sc: SafetyScenario = read(
                    root,
                    &format!("fixtures/safety/{}/{}.scenario.json", entry.id, c.id),
                )?;
                let run = simulate(&session, &sc)
                    .map_err(|p| format!("{at}: {}: {} {}", c.id, p.code, p.message))?;
                runs.push((sc, run));
            }
            Ok(Session {
                entry,
                session,
                runs,
            })
        })
        .collect()
}

/// The key a label is registered under: the name the contract gives the value.
fn key<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(Value::String(s)) => s,
        _ => unreachable!("the contract names its values by text"),
    }
}

impl Session {
    fn moments(&self) -> impl Iterator<Item = &Moment> {
        self.runs.iter().flat_map(|(_, r)| &r.moments)
    }

    /// Everything wrong with the words: the labels must be exactly what the cases show.
    fn problems(&self, audiences: &BTreeSet<&str>) -> Vec<String> {
        let e = &self.entry;
        let at = format!("{FILE}: session '{}'", e.id);
        let mut probs = Vec::new();
        if !audiences.contains(e.audience.as_str()) {
            probs.push(format!("{at}: unknown audience '{}'", e.audience));
        }
        let told = || self.moments().flat_map(|m| &m.told);
        let shown: [(&str, BTreeSet<String>, &BTreeMap<String, Text>); 4] = [
            (
                "people",
                told().map(|t| t.recipient.clone()).collect(),
                &e.people,
            ),
            (
                "phase",
                self.moments().map(|m| key(&m.phase)).collect(),
                &e.phase,
            ),
            (
                "moment",
                self.moments().map(|m| m.rule.clone()).collect(),
                &e.moment,
            ),
            ("told", told().map(|t| key(&t.event)).collect(), &e.told),
        ];
        for (what, used, words) in shown {
            let named: BTreeSet<String> = words.keys().cloned().collect();
            for k in used.difference(&named) {
                probs.push(format!("{at}: {what} '{k}' has no words"));
            }
            for k in named.difference(&used) {
                probs.push(format!("{at}: {what} '{k}' is in no recorded case"));
            }
        }
        for lang in LANGS {
            let texts = [&e.people, &e.phase, &e.moment, &e.told]
                .into_iter()
                .flat_map(|m| m.iter().map(|(k, t)| (k.as_str(), t.get(lang))))
                .chain(e.case.iter().flat_map(|c| {
                    let w = if lang == "cs" { &c.cs } else { &c.en };
                    [
                        (c.id.as_str(), w.title.as_str()),
                        (c.id.as_str(), w.text.as_str()),
                    ]
                }));
            for (k, t) in texts {
                if t.trim().is_empty() {
                    probs.push(format!("{at}: '{k}' ({lang}) is empty"));
                }
            }
        }
        probs
    }

    /// Minutes after the session's start, to a tenth.
    fn minute(&self, at: &str) -> f64 {
        let t = |s: &str| parse_instant(s).expect("a recorded instant");
        (((t(at) - t(&self.session.start)) as f64) / 6.0).round() / 10.0
    }

    /// The positions a case's device reported.
    fn fixes(&self, sc: &SafetyScenario) -> Vec<(f64, Point)> {
        let start = parse_instant(&self.session.start).expect("a valid session");
        sc.steps
            .iter()
            .filter_map(|s| match s.act {
                Act::Fix { lat_e7, lon_e7, .. } => {
                    let at = clock(&self.session, &s.at).expect("replayed");
                    Some(((at - start) as f64 / 60.0, Point::new(lat_e7, lon_e7)))
                }
                _ => None,
            })
            .collect()
    }

    /// The page's data in one language.
    fn page(&self, lang: &str) -> Value {
        let e = &self.entry;
        let intro = if lang == "cs" { &e.cs } else { &e.en };
        let map = Map::around(
            &self.session,
            self.runs.iter().flat_map(|(sc, _)| self.fixes(sc)),
        );
        let cases: Vec<Value> = e
            .case
            .iter()
            .zip(&self.runs)
            .map(|(c, (sc, run))| {
                let w = if lang == "cs" { &c.cs } else { &c.en };
                let moments: Vec<Value> = run
                    .moments
                    .iter()
                    .map(|m| {
                        let told: Vec<Value> = m
                            .told
                            .iter()
                            .map(|t| {
                                json!({"who": e.people[&t.recipient].get(lang),
                                       "text": e.told[&key(&t.event)].get(lang),
                                       "located": t.position.is_some()})
                            })
                            .collect();
                        json!({"at": self.minute(&m.at), "time": &m.at[11..16], "rule": m.rule,
                               "text": e.moment[&m.rule].get(lang), "phase": key(&m.phase),
                               "state": e.phase[&key(&m.phase)].get(lang), "told": told})
                    })
                    .collect();
                let fixes: Vec<Value> = self
                    .fixes(sc)
                    .iter()
                    .map(|(at, p)| {
                        let (x, y) = map.place(p);
                        json!({"at": at, "x": x, "y": y})
                    })
                    .collect();
                json!({"id": c.id, "title": w.title, "text": w.text,
                       "until": self.minute(&run.trace.now),
                       "digest": run.trace_digest, "moments": moments, "fixes": fixes})
            })
            .collect();
        json!({"id": e.id, "title": intro.title, "lead": intro.lead, "limit": intro.limit,
               "start": &self.session.start[11..16], "data": format!("sim/session-{}.json", e.id),
               "map": map.drawn(), "cases": cases})
    }
}

/// The route drawn from above, both axes at one scale. North is to the right: the route runs
/// north, and a screen is wider than it is high.
struct Map {
    low: (f64, f64),
    per_unit: f64,
    height: f64,
    path: Vec<Point>,
    half_width_m: f64,
}

/// Metres north and east of the origin. The fixtures lie at the equator, where both axes agree.
fn metres(p: &Point) -> (f64, f64) {
    const PER_E7: f64 = 111_195.0 / 1e7;
    (p.lat_e7 as f64 * PER_E7, p.lon_e7 as f64 * PER_E7)
}

fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Map {
    fn around(session: &SafetySession, fixes: impl Iterator<Item = (f64, Point)>) -> Self {
        let route = session.geofences.iter().find_map(|f| f.path.clone());
        let path = route.unwrap_or_default();
        let wide = session.geofences.iter().find_map(|f| f.half_width_m);
        let half_width_m = f64::from(wide.unwrap_or_default());
        let seen: Vec<(f64, f64)> = path
            .iter()
            .map(metres)
            .chain(fixes.map(|(_, p)| metres(&p)))
            .collect();
        let edge = |pick: fn(&(f64, f64)) -> f64, up: bool| {
            let v = seen.iter().map(pick);
            if up {
                v.fold(f64::MIN, f64::max)
            } else {
                v.fold(f64::MAX, f64::min)
            }
        };
        let (n0, n1) = (edge(|m| m.0, false), edge(|m| m.0, true));
        let (e0, e1) = (edge(|m| m.1, false), edge(|m| m.1, true));
        let per_unit = (n1 - n0).max(1.0) / (WIDTH - 2.0 * MARGIN);
        Map {
            low: (n0, e0),
            per_unit,
            height: ((e1 - e0) / per_unit + 2.0 * MARGIN).ceil(),
            path,
            half_width_m,
        }
    }

    fn place(&self, p: &Point) -> (f64, f64) {
        let (n, e) = metres(p);
        (
            tenth(MARGIN + (n - self.low.0) / self.per_unit),
            tenth(MARGIN + (e - self.low.1) / self.per_unit),
        )
    }

    fn drawn(&self) -> Value {
        let line: Vec<String> = self
            .path
            .iter()
            .map(|p| {
                let (x, y) = self.place(p);
                format!("{x} {y}")
            })
            .collect();
        json!({"width": WIDTH, "height": self.height, "route": format!("M{}", line.join(" L")),
               "band": tenth(2.0 * self.half_width_m / self.per_unit)})
    }
}

/// The generator's check: every registered session's words against what its cases show.
pub(super) fn check(ctx: &mut Ctx) {
    let audiences: BTreeSet<&str> = ctx.reg.audiences.iter().map(|a| a.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    let mut probs = Vec::new();
    for s in &ctx.reg.sessions {
        if !seen.insert(s.entry.audience.as_str()) {
            probs.push(format!(
                "{FILE}: audience '{}' has two sessions",
                s.entry.audience
            ));
        }
        probs.extend(s.problems(&audiences));
    }
    for p in probs {
        ctx.problem(p);
    }
}

/// The session an audience page shows.
pub(super) fn for_audience(ctx: &Ctx, audience: &str, lang: &str) -> Option<Value> {
    let found = ctx
        .reg
        .sessions
        .iter()
        .find(|s| s.entry.audience == audience);
    found.map(|s| s.page(lang))
}

/// Every `site/static/sim/session-<id>.json`: the signed session and, for each case, the scenario
/// and the digest of its recorded trace.
pub(super) fn emitted(ctx: &Ctx) -> Vec<(String, Value)> {
    ctx.reg
        .sessions
        .iter()
        .map(|s| {
            let cases: Vec<Value> = s
                .runs
                .iter()
                .map(|(sc, run)| json!({"scenario": sc, "trace_digest": run.trace_digest}))
                .collect();
            (
                format!("site/static/sim/session-{}.json", s.entry.id),
                json!({"schema": SCHEMA, "session": s.session, "cases": cases}),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn ride() -> Session {
        load(&root()).unwrap().remove(0)
    }

    fn case<'a>(page: &'a Value, id: &str) -> &'a Value {
        let cases = page["cases"].as_array().unwrap();
        cases.iter().find(|c| c["id"] == id).unwrap()
    }

    #[test]
    fn the_words_are_exactly_what_the_cases_show() {
        let known = BTreeSet::from(["motorcycle-riders"]);
        let mut s = ride();
        assert_eq!(s.problems(&known), Vec::<String>::new());
        s.entry.moment.remove("geo.deviation");
        s.entry.told.insert(
            "danger".into(),
            Text {
                cs: " ".into(),
                en: "x".into(),
            },
        );
        let all = s.problems(&BTreeSet::new()).join("\n");
        for said in [
            "unknown audience 'motorcycle-riders'",
            "moment 'geo.deviation' has no words",
            "told 'danger' is in no recorded case",
            "'danger' (cs) is empty",
        ] {
            assert!(all.contains(said), "{said}: {all}");
        }
    }

    /// The three questions of the brief: off the route, no position, no check-in.
    #[test]
    fn the_page_tells_what_the_engine_decided() {
        let page = ride().page("en");
        let told = |id: &str| -> Vec<(String, String, bool)> {
            case(&page, id)["moments"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| {
                    let time = m["time"].as_str().unwrap().to_string();
                    m["told"].as_array().unwrap().iter().map(move |t| {
                        let who = t["who"].as_str().unwrap().to_string();
                        (time.clone(), who, t["located"] == true)
                    })
                })
                .collect()
        };
        let t = |at: &str, who: &str, located| (at.to_string(), who.to_string(), located);
        assert_eq!(
            told("route-deviation"),
            [
                t("11:10", "His partner", true),
                t("11:10", "A friend", false)
            ]
        );
        assert_eq!(told("position-unavailable"), []);
        assert_eq!(
            told("missed-check-in"),
            [
                t("12:05", "Jonas", false),
                t("12:10", "His partner", true),
                t("12:10", "A friend", false)
            ]
        );
        let states = |id: &str| -> Vec<String> {
            let m = case(&page, id)["moments"].as_array().unwrap();
            m.iter()
                .map(|m| m["phase"].as_str().unwrap().into())
                .collect()
        };
        assert!(states("position-unavailable").contains(&"paused_unknown".to_string()));
        assert!(!states("route-deviation").contains(&"paused_unknown".to_string()));
    }

    /// Every recorded position is inside the drawing, and the one off the route is outside the band.
    #[test]
    fn the_drawing_holds_every_position() {
        let s = ride();
        let page = s.page("cs");
        let (w, h) = (&page["map"]["width"], &page["map"]["height"]);
        let band = page["map"]["band"].as_f64().unwrap();
        assert!(h.as_f64().unwrap() < w.as_f64().unwrap() / 2.0, "{h}");
        for c in page["cases"].as_array().unwrap() {
            for f in c["fixes"].as_array().unwrap() {
                for (axis, max) in [("x", w), ("y", h)] {
                    let v = f[axis].as_f64().unwrap();
                    assert!(v > 0.0 && v < max.as_f64().unwrap(), "{}: {f}", c["id"]);
                }
            }
        }
        let y = |id: &str, at: f64| {
            let fixes = case(&page, id)["fixes"].as_array().unwrap();
            fixes.iter().find(|f| f["at"] == at).unwrap()["y"]
                .as_f64()
                .unwrap()
        };
        let off = (y("route-deviation", 70.0) - y("normal-completion", 70.0)).abs();
        assert!(off > band, "{off} is inside the band of {band}");
    }

    #[test]
    fn the_browser_gets_every_case_with_its_digest() {
        let s = ride();
        assert_eq!(s.runs.len(), s.entry.case.len());
        for (sc, run) in &s.runs {
            assert!(run.failures.is_empty(), "{}", sc.id);
            assert!(run.trace_digest.starts_with("sha256:"), "{}", sc.id);
        }
    }

    #[test]
    fn a_recorded_case_the_page_does_not_tell_is_refused() {
        let root = crate::util::broken("sessions", "fixtures");
        let case = "fixtures/safety/motorcycle-ride/another.scenario.json";
        std::fs::write(root.join(case), "{}").unwrap();
        let e = load(&root).map(|_| ()).unwrap_err();
        assert!(e.contains("not the recorded ones: [\"another\"]"), "{e}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
