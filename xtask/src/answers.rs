//! What the engine writes into a tool's answer, in words (I0540): `registry/answers.toml` joined
//! with the words the site already has. The engine's ids and English sentences stay in the answer;
//! the page of the API puts the words on them (`js/gf-answer.js`). An id of the engine without
//! words in both languages is refused, and so are words for an id that the engine does not have.

use super::Registry;
use crate::util::literals;
use gf_engine::adapters::REGISTRY;
use gf_model::plan::NoticeReason;
use gf_model::safety::{alert, evaluate, fence, session, signal, track};
use gf_model::NODE_KINDS;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FILE: &str = "registry/answers.toml";
/// The sources whose rules a run names.
const RULES: [&str; 2] = [
    "crates/gf-engine/src/eval.rs",
    "crates/gf-model/src/safety/evaluate.rs",
];
/// The sources whose refusals a tool about a journey names.
const CODES: [&str; 8] = [
    "crates/gf-model/src/safety/evaluate.rs",
    "crates/gf-model/src/safety/fence.rs",
    "crates/gf-model/src/safety/geojson.rs",
    "crates/gf-model/src/safety/observe.rs",
    "crates/gf-model/src/safety/scenario.rs",
    "crates/gf-model/src/safety/session.rs",
    "crates/gf-model/src/safety/signal.rs",
    "crates/gf-model/src/safety/track.rs",
];
/// The other sources an id or a sentence of an answer is from.
const OTHERS: [&str; 6] = [
    "crates/gf-model/src/plan.rs",
    "crates/gf-model/src/validate.rs",
    "crates/gf-engine/src/adapters.rs",
    "crates/gf-connect/src/error.rs",
    "crates/gf-connect/src/generated.rs",
    "crates/gf-connect/src/surface.rs",
];
/// Where a run says why it stands where it does.
const REASONS: [&str; 4] = [
    "reason: \"",
    "reason: format!(\"",
    "why: \"",
    "why: format!(\"",
];
/// Where it hands its reason on instead: what stands before the texts, what ends them, and whether
/// only the last of them is the reason.
const HANDED_ON: [(&str, &str, bool); 4] = [
    ("self.refuse(", ");", true),
    ("(\"invariant.", ")", true),
    (
        "let (state, reason, node, deadline, closed) = match end {",
        "};",
        false,
    ),
    ("let guarded = if duress {", "};", false),
];
/// What the engine tells in English beside an id that has words. A Czech reader gets the id's words,
/// and the sentence stands in the whole reply; an English reader gets both.
const ENGLISH_ONLY: [&str; 3] = ["detail", "message", "why"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// The vocabulary a field's ids are from.
    pub fields: BTreeMap<String, String>,
    /// The words of a rule by its beginning, where trace.toml has no label for it.
    #[serde(default)]
    pub families: BTreeMap<String, Word>,
    pub words: BTreeMap<String, BTreeMap<String, Word>>,
    pub sentence: Vec<Sentence>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Word {
    pub cs: String,
    pub en: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sentence {
    pub engine: String,
    pub cs: String,
    pub en: Option<String>,
}

type Words = BTreeMap<String, BTreeMap<String, String>>;

/// Every vocabulary in one language: the words of the site, then those of the file.
fn vocabularies(reg: &Registry, lang: &str) -> Words {
    let ui = reg.site.ui.get(lang);
    let of = |prefix: &str| {
        let all = ui.iter();
        let own = all.filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_string(), v.clone())));
        own.collect::<BTreeMap<_, _>>()
    };
    let word = |w: &Word| if lang == "cs" { &w.cs } else { &w.en }.clone();
    let mut out: Words = reg
        .answers
        .words
        .iter()
        .map(|(v, all)| {
            let all = all.iter().map(|(id, w)| (id.clone(), word(w)));
            (v.clone(), all.collect())
        })
        .collect();
    let mut join = |vocabulary: &str, more: BTreeMap<String, String>| {
        let held = out.entry(vocabulary.into()).or_default();
        for (id, w) in more {
            held.entry(id).or_insert(w);
        }
    };
    join("kind", of("nodename_"));
    join("kind", of("ev_"));
    join("kind", reg.tools.kinds(lang));
    join("outcome", of("outcome_"));
    join("code", of("issue_"));
    join("code", of("cproblem_"));
    let mut roles = of("crole_");
    roles.retain(|id, _| !id.ends_with("_text"));
    join("role", roles);
    let mut states = of("state_");
    states.retain(|id, _| !id.starts_with("short_"));
    join("state", states);
    let own = reg.modules.configs.values().map(|m| &m.refusals);
    for refusals in std::iter::once(&reg.modules.refusals).chain(own) {
        let said = refusals.iter().map(|(code, r)| {
            let said = if lang == "cs" { &r.cs } else { &r.en };
            (code.clone(), said.clone())
        });
        join("code", said.collect());
    }
    let exact = reg.labels.iter().filter(|l| l.matching.is_none());
    let labels = exact.filter_map(|l| Some((l.id.clone(), reg.label(&l.id, lang)?)));
    join("rule", labels.collect());
    out
}

/// The engine's sentences with their words: those of the file, then the kinds of steps, which the
/// site describes already.
fn sentences(reg: &Registry, lang: &str) -> Vec<[String; 2]> {
    let of_file = reg.answers.sentence.iter().map(|s| {
        let en = s.en.as_ref().unwrap_or(&s.engine);
        let said = if lang == "cs" { &s.cs } else { en };
        [s.engine.clone(), said.clone()]
    });
    let steps = NODE_KINDS.iter().map(|k| {
        let said = reg.ui(lang, &format!("node_{}", k.kind));
        [k.summary.to_string(), said]
    });
    of_file.chain(steps).collect()
}

/// What the page of the API reads.
pub fn page(reg: &Registry, lang: &str) -> Value {
    let word = |w: &Word| if lang == "cs" { &w.cs } else { &w.en }.clone();
    let own = reg.answers.families.iter();
    let own = own.map(|(start, w)| json!(["prefix", start, word(w)]));
    let families: Vec<Value> = reg
        .labels
        .iter()
        .filter_map(|l| Some(json!([l.matching.as_ref()?, l.id, reg.label(&l.id, lang)?])))
        .chain(own)
        .collect();
    let untold: &[&str] = if lang == "cs" { &ENGLISH_ONLY } else { &[] };
    json!({
        "fields": reg.answers.fields, "words": vocabularies(reg, lang), "families": families,
        "sentences": sentences(reg, lang), "untold": untold,
    })
}

/// A sentence with what the engine fills in left empty.
fn shape(sentence: &str) -> String {
    let parts = sentence.split('{').enumerate();
    let kept = parts.map(|(i, p)| {
        if i == 0 {
            p
        } else {
            p.split_once('}').map_or(p, |x| x.1)
        }
    });
    kept.collect::<Vec<_>>().join("{}")
}

/// The reasons the engine's source, its white space joined, hands on. A form it no longer has is an
/// error, or its sentences would go unread without a word.
fn handed_on(flat: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for (before, end, last) in HANDED_ON {
        let pieces: Vec<&str> = flat
            .split(before)
            .skip(1)
            .filter_map(|s| Some(s.split_once(end)?.0))
            .collect();
        if pieces.is_empty() {
            return Err(format!(
                "{}: no `{before}` to read the reasons of a run from",
                RULES[0]
            ));
        }
        for piece in pieces {
            // A piece that begins inside a text gets the quote that opens it.
            let open = if before.contains('"') { "\"" } else { "" };
            let mut texts = literals(&format!("{open}{piece}"));
            texts.retain(|t| t.contains(' '));
            out.extend(texts.split_off(if last {
                texts.len().saturating_sub(1)
            } else {
                0
            }));
        }
    }
    Ok(out)
}

/// Whether the engine's `written` sentence can come out as `said`.
fn comes_out(written: &str, said: &str) -> bool {
    let parts: Vec<&str> = written.split("{}").collect();
    let fixed: usize = parts.iter().map(|p| p.len()).sum();
    let mut rest = said;
    written == said
        || fixed > 8
            && parts.iter().all(|p| {
                let after = rest.find(p).map(|at| &rest[at + p.len()..]);
                rest = after.unwrap_or(rest);
                after.is_some()
            })
}

/// The values of a schema that stand one by one: a variant with a description of its own does.
fn constants(schema: &Value, out: &mut BTreeSet<String>) {
    let inner: Vec<&Value> = match schema {
        Value::Array(a) => a.iter().collect(),
        Value::Object(m) => m.values().collect(),
        _ => return,
    };
    out.extend(schema["const"].as_str().map(str::to_string));
    inner.iter().for_each(|v| constants(v, out));
}

/// The allowed values and the names of the fields of the engine's own documents.
fn declared() -> (BTreeMap<&'static str, BTreeSet<String>>, BTreeSet<String>) {
    let mut names = BTreeSet::new();
    let mut of = |schema: schemars::Schema| {
        let mut values = BTreeSet::new();
        super::api::declared(schema.as_value(), &mut names, &mut values);
        constants(schema.as_value(), &mut values);
        values
    };
    let mut ids = BTreeMap::from([
        (
            "phase",
            of(schemars::schema_for!(gf_model::safety::lifecycle::Phase)),
        ),
        ("event", of(schemars::schema_for!(alert::AlertEvent))),
        ("certainty", of(schemars::schema_for!(alert::Certainty))),
        ("precision", of(schemars::schema_for!(session::Precision))),
        (
            "side",
            of(schemars::schema_for!(gf_model::safety::contain::Side)),
        ),
        ("role", of(schemars::schema_for!(fence::FenceRole))),
        ("kind", of(schemars::schema_for!(track::GeoEventKind))),
    ]);
    let kinds = ids.entry("kind").or_default();
    kinds.extend(of(schemars::schema_for!(fence::FenceKind)));
    // Of an entry of the log only its kind: its other values belong to fields of their own.
    let entries = schemars::schema_for!(gf_model::evidence::Evidence).to_value();
    let entries = entries["oneOf"].as_array().into_iter().flatten();
    let tags = entries.filter_map(|e| e["properties"]["type"]["const"].as_str());
    kinds.extend(tags.map(str::to_string));
    kinds.extend(NODE_KINDS.iter().map(|k| k.kind.to_string()));
    kinds.extend(REGISTRY.iter().map(|a| a.kind.to_string()));
    of(schemars::schema_for!(session::SafetySession));
    of(schemars::schema_for!(signal::SafetySignal));
    of(schemars::schema_for!(evaluate::StopRequest));
    let outcomes = NODE_KINDS.iter().flat_map(|k| k.outcomes);
    ids.insert("outcome", outcomes.map(|o| o.to_string()).collect());
    let provides = REGISTRY.iter().flat_map(|a| a.provides);
    ids.insert("provides", provides.map(|p| p.to_string()).collect());
    for c in gf_connect::registry::ALL {
        let d = serde_json::to_value(c.descriptor()).expect("a descriptor is data");
        let texts = |v: &Value| v.as_str().map(str::to_string);
        ids.entry("role").or_default().extend(texts(&d["role"]));
        let waits = d["awaits"].as_array().into_iter().flatten();
        ids.entry("awaits")
            .or_default()
            .extend(waits.filter_map(texts));
        let can = d["capabilities"].as_array().into_iter().flatten();
        let can = can.filter_map(|c| texts(&c["kind"]));
        ids.entry("kind").or_default().extend(can);
    }
    (ids, names)
}

/// What the steps of the sample plans say under `key`.
fn said_by_plans(root: &Path, key: &str) -> Result<BTreeSet<String>, String> {
    let dir = root.join("fixtures/plans");
    let files = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let plans = files
        .flatten()
        .filter_map(|f| std::fs::read_to_string(f.path()).ok());
    let nodes = plans.filter_map(|p| {
        serde_json::from_str::<Value>(&p)
            .ok()?
            .get("nodes")
            .cloned()
    });
    let nodes = nodes.flat_map(|n| n.as_array().cloned().unwrap_or_default());
    let said = nodes.filter_map(|n| Some(n["spec"][key].as_str()?.to_string()));
    Ok(said.collect())
}

/// What is missing and what is too much. An id is read from the engine's types where it has one
/// and from its source otherwise, so nobody lists them by hand.
pub fn problems(root: &Path, reg: &Registry) -> Result<Vec<String>, String> {
    let read = |files: &[&str]| -> Result<Vec<String>, String> {
        let of = files
            .iter()
            .map(|f| std::fs::read_to_string(root.join(f)).map_err(|e| format!("{f}: {e}")));
        of.collect()
    };
    let written = |sources: &[String]| sources.iter().flat_map(|s| literals(s)).collect::<Vec<_>>();
    let rule_sources = read(&RULES)?;
    let (rules, codes, others) = (
        written(&rule_sources),
        written(&read(&CODES)?),
        written(&read(&OTHERS)?),
    );
    let (mut ids, names) = declared();
    let is = |id: &str, mark: char| {
        id.contains(mark)
            && !id.starts_with(mark)
            && !id.ends_with(mark)
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._".contains(c))
    };
    let named = rules.iter().filter(|id| is(id, '.'));
    ids.insert("rule", named.cloned().collect());
    let refused = codes
        .iter()
        .filter(|id| is(id, '_') && !id.contains('.') && !names.contains(*id));
    ids.insert("code", refused.cloned().collect());
    // Why a plan pauses is its author's to say, and the sample plans say it in English.
    let authors = said_by_plans(root, "reason")?;
    ids.insert("purpose", said_by_plans(root, "purpose")?);
    let all: BTreeSet<&String> = rules
        .iter()
        .chain(&codes)
        .chain(&others)
        .chain(&authors)
        .collect();

    let held = vocabularies(reg, "cs");
    let mut out = Vec::new();
    for (vocabulary, needed) in &ids {
        let known = |id: &str| {
            held[*vocabulary].contains_key(id)
                || *vocabulary == "rule" && reg.label(id, "cs").is_some()
        };
        let missing = needed.iter().filter(|id| !known(id));
        out.extend(missing.map(|id| format!("[words.{vocabulary}] has no words for '{id}'")));
    }
    // A rule whose end is filled in at run time needs the words of its family.
    let own = reg.answers.families.keys().map(String::as_str);
    let families = reg.labels.iter().filter(|l| l.matching.is_some());
    let families: Vec<&str> = families.map(|l| l.id.as_str()).chain(own).collect();
    let begun = rules.iter().filter_map(|r| r.split_once('{'));
    let begun: BTreeSet<&str> = begun
        .map(|(start, _)| start)
        .filter(|s| s.contains('.') && !s.contains(' '))
        .collect();
    let bare = begun.iter().filter(|s| {
        !families
            .iter()
            .any(|f| f.starts_with(**s) || s.starts_with(f))
    });
    out.extend(bare.map(|s| format!("[families] has no words for '{s}'")));
    let has = |start: &&String| rules.iter().any(|r| r.starts_with(start.as_str()));
    let spare = reg.answers.families.keys().filter(|start| !has(start));
    out.extend(spare.map(|s| format!("[families] {s}: the engine has no such rule")));
    for (vocabulary, words) in &reg.answers.words {
        let has = |id: &String| {
            all.contains(id) || ids.get(vocabulary.as_str()).is_some_and(|n| n.contains(id))
        };
        let spare = words.keys().filter(|id| !has(id));
        out.extend(spare.map(|id| format!("[words.{vocabulary}] {id}: the engine has no such id")));
    }
    for (field, vocabulary) in &reg.answers.fields {
        if vocabulary != "sentence" && !held.contains_key(vocabulary) {
            out.push(format!("[fields] {field}: no vocabulary '{vocabulary}'"));
        }
    }

    let told: Vec<String> = sentences(reg, "cs").iter().map(|[e, _]| shape(e)).collect();
    let mut said: Vec<String> = REGISTRY.iter().map(|a| a.summary.to_string()).collect();
    said.extend(NODE_KINDS.iter().map(|k| k.summary.to_string()));
    let connectors = gf_connect::registry::ALL.iter();
    said.extend(
        connectors
            .flat_map(|c| c.descriptor().settings)
            .map(|s| s.about.to_string()),
    );
    let (own, _) = rule_sources[0]
        .split_once("#[cfg(test)]")
        .unwrap_or((rule_sources[0].as_str(), ""));
    let flat = own
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(");
    said.extend(handed_on(&flat)?);
    let notices = [
        NoticeReason::Sos,
        NoticeReason::ContactLost,
        NoticeReason::Duress,
    ];
    said.extend(notices.map(|n| n.message().to_string()));
    for before in REASONS {
        let after = flat
            .split(before)
            .skip(1)
            .filter_map(|s| s.split('"').next());
        said.extend(after.map(shape));
    }
    said.extend(authors.iter().cloned());
    let untold: BTreeSet<&String> = said.iter().filter(|s| !told.contains(s)).collect();
    out.extend(
        untold
            .iter()
            .map(|s| format!("[[sentence]] has no words for '{s}'")),
    );
    let shapes: Vec<String> = all.iter().map(|s| shape(s)).collect();
    for s in &reg.answers.sentence {
        if !shapes.iter().any(|w| comes_out(w, &shape(&s.engine))) {
            out.push(format!(
                "[[sentence]] '{}': the engine does not say it",
                s.engine
            ));
        }
        for words in [Some(&s.cs), s.en.as_ref()].into_iter().flatten() {
            let holes = |t: &str| {
                let parts = t
                    .split('{')
                    .skip(1)
                    .filter_map(|p| Some(p.split_once('}')?.0.to_string()));
                parts.collect::<BTreeSet<_>>()
            };
            let (own, given) = (holes(words), holes(&s.engine));
            let extra = own.difference(&given);
            out.extend(extra.map(|h| format!("[[sentence]] '{}': no '{h}' to fill in", s.engine)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
    }

    /// What is refused once `change` is made to the file.
    fn refusal(change: impl FnOnce(&mut File)) -> Vec<String> {
        let mut reg = Registry::load(root()).unwrap();
        change(&mut reg.answers);
        problems(root(), &reg).unwrap()
    }

    #[test]
    fn every_id_and_sentence_of_the_engine_has_words_and_no_word_is_spare() {
        assert_eq!(refusal(|_| ()), Vec::<String>::new());
    }

    #[test]
    fn an_id_or_a_sentence_without_words_is_refused() {
        for (vocabulary, id) in [
            ("rule", "geo.arrival"),
            ("code", "geo_forged"),
            ("kind", "circle"),
            ("kind", "link_fetch"),
            ("kind", "revocation"),
            ("phase", "resolved"),
            ("provides", "rhai.policy"),
            ("awaits", "signed-bindings"),
        ] {
            let said = refusal(|f| _ = f.words.get_mut(vocabulary).unwrap().remove(id));
            assert_eq!(
                said,
                [format!("[words.{vocabulary}] has no words for '{id}'")]
            );
        }
        for (sentence, shape) in [
            ("next cycle {cycle} opens", "next cycle {} opens"),
            ("The plan's room.", "The plan's room."),
            // One of each form in which a reason is handed on.
            (
                "the principal's key is revoked",
                "the principal's key is revoked",
            ),
            (
                "semantics 2 refused the action",
                "semantics 2 refused the action",
            ),
            (
                "the simulated effect of the duress reply was produced",
                "the simulated effect of the duress reply was produced",
            ),
        ] {
            let said = refusal(|f| f.sentence.retain(|s| s.engine != sentence));
            assert_eq!(said, [format!("[[sentence]] has no words for '{shape}'")]);
        }
    }

    #[test]
    fn a_form_of_a_reason_the_engine_no_longer_has_and_a_family_without_words_are_refused() {
        let whole =
            HANDED_ON.map(|(before, end, _)| format!("{before} x\", \"a b\", \"c d\" {end}"));
        let said = handed_on(&whole.join(" ")).unwrap();
        assert!(said.contains(&"c d".to_string()), "{said:?}");
        for (gone, (before, ..)) in HANDED_ON.iter().enumerate() {
            let mut rest = whole.to_vec();
            rest.remove(gone);
            let e = handed_on(&rest.join(" ")).unwrap_err();
            assert!(e.contains(before), "{e}");
        }
        let mut reg = Registry::load(root()).unwrap();
        reg.labels.retain(|l| l.id != "duress.track_");
        let said = problems(root(), &reg).unwrap();
        assert_eq!(said, ["[families] has no words for 'duress.track_'"]);
        let said = refusal(|f| {
            let (cs, en) = ("Nikdo".into(), "Nobody".into());
            f.families.insert("nobody.".into(), Word { cs, en });
        });
        assert_eq!(said, ["[families] nobody.: the engine has no such rule"]);
    }

    #[test]
    fn a_spare_word_a_vocabulary_nobody_has_and_a_hole_nobody_fills_are_refused() {
        let word = || Word {
            cs: "x".into(),
            en: "x".into(),
        };
        let said = refusal(|f| {
            f.words
                .get_mut("rule")
                .unwrap()
                .insert("geo.nothing".into(), word());
            f.fields.insert("rule".into(), "nothing".into());
            f.sentence.push(Sentence {
                engine: "nobody says {this}".into(),
                cs: "{that}".into(),
                en: None,
            });
        });
        assert_eq!(
            said,
            [
                "[words.rule] geo.nothing: the engine has no such id",
                "[fields] rule: no vocabulary 'nothing'",
                "[[sentence]] 'nobody says {this}': the engine does not say it",
                "[[sentence]] 'nobody says {this}': no 'that' to fill in",
            ]
        );
    }

    #[test]
    fn the_page_gets_the_words_of_its_language() {
        let reg = Registry::load(root()).unwrap();
        let (cs, en) = (page(&reg, "cs"), page(&reg, "en"));
        assert_eq!(
            cs["words"]["outcome"]["elapsed"],
            json!(reg.ui("cs", "outcome_elapsed"))
        );
        assert_eq!(en["words"]["phase"]["active"], "the watch is on");
        assert_eq!(
            cs["words"]["rule"]["schedule.due"],
            json!(reg.label("schedule.due", "cs"))
        );
        assert_eq!(cs["words"]["role"].get("transport_text"), None);
        assert_eq!(
            (cs["untold"].as_array().unwrap().len(), &en["untold"]),
            (3, &json!([]))
        );
        let families = cs["families"].as_array().unwrap();
        assert!(families
            .iter()
            .any(|f| f[0] == "prefix" && f[1] == "evidence.rejected."));
        let keys = |v: &Value| {
            v["words"]["code"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&cs), keys(&en));
    }
}
