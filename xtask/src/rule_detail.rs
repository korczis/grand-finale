//! What every box of a rule opens to (I0451): the rule's card on the rules index, each row of its
//! table (trigger, conditions, authority, deadline, result, exceptions), each example, each engine
//! rule id, each piece of evidence and each use case it decided in.
//!
//! A box's detail is a list of facts. A fact has a label, its items and the file it was read from,
//! and the one partial `gf/parts/detail.html` shows any of them. Every item is derived from
//! the registry, the fixtures, the engine's traces of the fixture scenarios, the glossary, the
//! invariants, the ADRs and the source and test files. No item is typed for a box, and a fact the
//! data cannot support is left out rather than filled in.
//!
//! The generator refuses a detail that shows a missing interface word, and a box that would open
//! to nothing.

use super::{
    ended, glossary, route, rule_examples, speaker, status_label, steps, topics, who_label, Ctx,
    Kind, Rule, Texts as _,
};
use gf_model::time::{format_span, parse_instant};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Where the engine's own decisions come from: every fact read from a trace says so.
const TRACES: &str = "fixtures/scenarios/*.scenario.json → gf-engine";
const RULES: &str = "registry/rules.toml";

/// One line of a fact. `path` leads to a page of the site, `url` to a file of the repository;
/// `code` is the engine's own words (English, shown as code) and `note` explains the line.
#[derive(Default)]
struct Item {
    text: String,
    path: Option<String>,
    url: Option<String>,
    code: Option<String>,
    note: Option<String>,
    /// The language of `text` and `note` when it is not the page's (an ADR, a source line).
    lang: Option<&'static str>,
}

impl Item {
    fn new(text: impl Into<String>) -> Self {
        Item {
            text: text.into(),
            ..Item::default()
        }
    }
    fn path(mut self, p: impl Into<String>) -> Self {
        self.path = Some(p.into());
        self
    }
    fn url(mut self, u: impl Into<String>) -> Self {
        self.url = Some(u.into());
        self
    }
    fn code(mut self, c: impl Into<String>) -> Self {
        self.code = Some(c.into()).filter(|c: &String| !c.is_empty());
        self
    }
    fn note(mut self, n: impl Into<String>) -> Self {
        self.note = Some(n.into()).filter(|n: &String| !n.is_empty());
        self
    }
    fn english(mut self) -> Self {
        self.lang = Some("en");
        self
    }
    fn value(self) -> Value {
        let mut m = Map::new();
        m.insert("text".into(), json!(self.text));
        for (k, v) in [
            ("path", self.path),
            ("url", self.url),
            ("code", self.code),
            ("note", self.note),
            ("lang", self.lang.map(str::to_string)),
        ] {
            if let Some(v) = v {
                m.insert(k.into(), json!(v));
            }
        }
        Value::Object(m)
    }
}

/// The facts of one box, in the order a reader meets them.
#[derive(Default)]
struct Detail(Vec<Value>);

impl Detail {
    /// A fact with its items; a fact with none is left out.
    fn fact(&mut self, id: &str, label: String, source: impl Into<String>, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        let items: Vec<Value> = items.into_iter().map(Item::value).collect();
        self.0
            .push(json!({"id": id, "label": label, "source": source.into(), "items": items}));
    }
    fn value(self) -> Value {
        json!({"facts": self.0})
    }
}

/// One step of a use case's simulation where the engine applied one of the rule's engine rules.
struct Hit {
    case: Value,
    scenario: String,
    step: Value,
}

impl Hit {
    fn n(&self) -> u64 {
        self.step["n"].as_u64().unwrap_or_default()
    }
    fn href(&self) -> String {
        let n = self.n();
        format!(
            "{}?step={n}#s{n}",
            self.case["sim"].as_str().unwrap_or_default()
        )
    }
    fn s(&self, key: &str) -> &str {
        self.step[key].as_str().unwrap_or_default()
    }
}

/// Every step of every use case's simulation where one of `ids` decided, in the order of the use
/// cases and their steps.
fn hits(ctx: &mut Ctx, ids: &[String], lang: &str) -> Vec<Hit> {
    let reg = ctx.reg;
    let mut out = Vec::new();
    for u in &reg.use_cases {
        for s in steps(ctx, &u.scenario, lang) {
            if topics::covers(ids, s["engine_rule"].as_str().unwrap_or_default()) {
                out.push(Hit {
                    case: ctx.link_use_case(&u.id, lang),
                    scenario: u.scenario.clone(),
                    step: s,
                });
            }
        }
    }
    out
}

/// The hits grouped by use case: one item per use case, leading to its first step, with the step
/// numbers it decided at.
fn by_case(ctx: &Ctx, hits: &[&Hit], lang: &str) -> Vec<Item> {
    let mut order: Vec<&str> = Vec::new();
    let mut steps: BTreeMap<&str, Vec<&Hit>> = BTreeMap::new();
    for h in hits {
        let id = h.case["id"].as_str().unwrap_or_default();
        if !order.contains(&id) {
            order.push(id);
        }
        steps.entry(id).or_default().push(h);
    }
    order
        .iter()
        .map(|id| {
            let hs = &steps[id];
            let ns: Vec<String> = hs
                .iter()
                .map(|h| format!("{} ({})", h.n(), h.s("offset")))
                .collect();
            Item::new(hs[0].case["title"].as_str().unwrap_or_default())
                .path(hs[0].href())
                .note(format!(
                    "{}: {}",
                    ctx.reg.ui(lang, "detail_steps"),
                    ns.join(", ")
                ))
        })
        .collect()
}

/// The distinct values `key` takes over the hits, each leading to its first step, with how often.
fn distinct<'a>(
    hits: &'a [Hit],
    key: impl Fn(&'a Hit) -> Option<String>,
) -> Vec<(String, &'a Hit, usize)> {
    let mut out: Vec<(String, &Hit, usize)> = Vec::new();
    for h in hits {
        let Some(k) = key(h) else { continue };
        match out.iter_mut().find(|(x, _, _)| *x == k) {
            Some(e) => e.2 += 1,
            None => out.push((k, h, 1)),
        }
    }
    out
}

/// The 1-based lines of `file` that name one of `ids` as a string, the way the engine writes and
/// a test asserts an engine rule id; an id ending in `.` names its family.
fn naming_lines(ctx: &Ctx, file: &str, ids: &[String]) -> Vec<(usize, String, String)> {
    if !file.ends_with(".rs") {
        return Vec::new();
    }
    let text = std::fs::read_to_string(ctx.root.join(file)).unwrap_or_default();
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for id in ids {
            let quoted = if id.ends_with('.') {
                format!("\"{id}")
            } else {
                format!("\"{id}\"")
            };
            if line.contains(&quoted) {
                out.push((i + 1, id.clone(), line.trim().to_string()));
                break;
            }
        }
    }
    out
}

/// The doc comment above line `line` of `file` and the line itself: what a function says it does.
fn doc_of(ctx: &Ctx, file: &str, line: usize) -> (Vec<String>, String) {
    let text = std::fs::read_to_string(ctx.root.join(file)).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let Some(sig) = line.checked_sub(1).and_then(|i| lines.get(i)) else {
        return (Vec::new(), String::new());
    };
    let mut doc: Vec<String> = lines[..line - 1]
        .iter()
        .rev()
        .map(|l| l.trim())
        .take_while(|l| l.starts_with("///") || l.starts_with("#["))
        .filter_map(|l| l.strip_prefix("///").map(|d| d.trim().to_string()))
        .collect();
    doc.reverse();
    (doc, sig.trim().trim_end_matches('{').trim().to_string())
}

/// An ADR's title, status, date and the lead of each decision: its front matter and the bold
/// words that open each item of its `## Decision`.
fn adr_facts(ctx: &Ctx, path: &str) -> (String, Vec<String>, Vec<String>) {
    let text = std::fs::read_to_string(ctx.root.join(path)).unwrap_or_default();
    let field = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}: ")))
            .map(|v| v.trim().trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let meta = vec![field("status"), field("date")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let mut leads = Vec::new();
    let mut inside = false;
    for l in text.lines() {
        if l.starts_with("## ") {
            inside = l.trim() == "## Decision";
            continue;
        }
        if let Some(rest) = l.strip_prefix("- **").filter(|_| inside) {
            if let Some((lead, _)) = rest.split_once("**") {
                leads.push(lead.trim().trim_end_matches(['.', ':']).to_string());
            }
        }
    }
    (field("title"), meta, leads)
}

/// The fixture scenarios: id, summary and what each expects the engine to write and not to write.
fn fixtures(ctx: &Ctx) -> Vec<(String, Value)> {
    let dir = ctx.root.join("fixtures/scenarios");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|f| f.ends_with(".scenario.json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .filter_map(|f| {
            let path = format!("fixtures/scenarios/{f}");
            let text = std::fs::read_to_string(ctx.root.join(&path)).ok()?;
            Some((path, serde_json::from_str(&text).ok()?))
        })
        .collect()
}

/// The invariants of `formal/invariants.toml` that one of `scenarios` exercises.
fn invariants(ctx: &Ctx, scenarios: &[&str], lang: &str) -> Vec<Item> {
    const FILE: &str = "formal/invariants.toml";
    let text = std::fs::read_to_string(ctx.root.join(FILE)).unwrap_or_default();
    let table = toml::from_str::<toml::Table>(&text).unwrap_or_default();
    table
        .get("invariant")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let shared: Vec<&str> = i["scenarios"]
                .as_array()?
                .iter()
                .filter_map(|s| s.as_str())
                .filter(|s| scenarios.contains(s))
                .collect();
            if shared.is_empty() {
                return None;
            }
            let title = if lang == "cs" {
                i.get("cs").and_then(|c| c.get("title"))
            } else {
                i.get("title")
            }?;
            let status = status_label(ctx.reg, lang, i["status"].as_str().unwrap_or_default());
            Some(
                Item::new(format!("{} · {}", i["id"].as_str()?, title.as_str()?))
                    .path(super::proofs::path(
                        lang,
                        i["slug_cs"].as_str()?,
                        i["slug_en"].as_str()?,
                    ))
                    .code(shared.join(", "))
                    .note(status),
            )
        })
        .collect()
}

/// The scenarios the hits come from, each once, in order.
fn scenarios_of(hits: &[Hit]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for h in hits {
        if !out.contains(&h.scenario.as_str()) {
            out.push(&h.scenario);
        }
    }
    out
}

/// The card of a rule on the rules index opens to what the rule is and where it decides.
pub fn card(ctx: &mut Ctx, r: &Rule, lang: &str, enforced: Option<&Value>) -> Value {
    let reg = ctx.reg;
    let ui = |k: &str| reg.ui(lang, k);
    let hits = hits(ctx, &r.engine_rules, lang);
    let mut d = Detail::default();
    d.fact(
        "status",
        ui("detail_status"),
        RULES,
        vec![Item::new(status_label(reg, lang, &r.status))
            .note(ui(&format!("status_{}_text", r.status)))],
    );
    d.fact(
        "engine",
        ui("detail_engine"),
        format!("{RULES} · registry/trace.toml"),
        r.engine_rules
            .iter()
            .map(|e| Item::new(reg.label(e, lang).unwrap_or_default()).code(e.clone()))
            .collect(),
    );
    d.fact(
        "enforced",
        ui("detail_enforced"),
        r.source.clone(),
        enforced_items(enforced),
    );
    d.fact("adr", ui("detail_adr"), RULES, adr_items(ctx, r));
    let all: Vec<&Hit> = hits.iter().collect();
    d.fact(
        "decides",
        ui("detail_decides"),
        TRACES,
        by_case(ctx, &all, lang),
    );
    d.fact(
        "invariants",
        ui("detail_invariants"),
        "formal/invariants.toml",
        invariants(ctx, &scenarios_of(&hits), lang),
    );
    let detail = d.value();
    for p in problems(&detail) {
        ctx.problem(format!("rule '{}' card ({lang}): {p}", r.id));
    }
    detail
}

fn enforced_items(enforced: Option<&Value>) -> Vec<Item> {
    ["function", "test"]
        .iter()
        .filter_map(|k| {
            let f = enforced?.get(*k)?;
            Some(
                Item::new(format!("{}:{}", f["path"].as_str()?, f["line"].as_u64()?))
                    .url(f["url"].as_str()?)
                    .code(f["name"].as_str()?),
            )
        })
        .collect()
}

fn adr_items(ctx: &Ctx, r: &Rule) -> Vec<Item> {
    let Some(path) = ctx.adr_file(&r.adr) else {
        return Vec::new();
    };
    let (title, meta, _) = adr_facts(ctx, &path);
    vec![Item::new(format!("ADR {} · {title}", r.adr))
        .url(ctx.gh(&path))
        .note(meta.join(" · "))
        .english()]
}

/// The rule page's part: `extra.detail`, the detail of each of its boxes.
pub fn extend(ctx: &mut Ctx, r: &Rule, lang: &str, extra: &mut Map<String, Value>) {
    let reg = ctx.reg;
    let ui = |k: &str| reg.ui(lang, k);
    let hits = hits(ctx, &r.engine_rules, lang);
    let t = r.get(lang);
    let field = |k: &str| format!("{RULES} · {lang}.{k}");
    // A row's own label, as the table shows it.
    let label_of = |k: &str| ui(if k == "result" { "rule_result" } else { k });

    // The rows of the table: the glossary terms each uses, and what the traces show of it.
    let glossary_home = route(Kind::Glossary, lang, None);
    let terms = |text: &str| -> Vec<Item> {
        let mut l = glossary::Linker::new(&reg.terms, lang, &reg.site.base_url, &glossary_home);
        l.link(text);
        reg.terms
            .iter()
            .filter(|x| l.used.contains(x.id.as_str()))
            .map(|x| {
                // The text links a term once, at its first use on the page; the detail names
                // it with its definition and does not link it again.
                Item::new(x.get(lang).name.clone()).note(x.get(lang).definition.clone())
            })
            .collect()
    };
    let at = |h: &Hit| {
        Item::new(format!(
            "{} · {} {}",
            h.case["title"].as_str().unwrap_or_default(),
            ui("detail_step"),
            h.n()
        ))
        .path(h.href())
    };
    let mut rows = Map::new();
    let texts = [
        ("trigger", &t.trigger),
        ("conditions", &t.conditions),
        ("authority", &t.authority),
        ("deadline", &t.deadline),
        ("result", &t.result),
        ("exceptions", &t.exceptions),
    ];
    for (key, text) in texts {
        let mut d = Detail::default();
        match key {
            "trigger" => d.fact(
                "nodes",
                ui("detail_nodes"),
                TRACES,
                distinct(&hits, |h| Some(h.s("node_kind").to_string()))
                    .into_iter()
                    .map(|(k, h, n)| {
                        Item::new(format!("{} ({n}×)", ui(&format!("nodename_{k}"))))
                            .path(h.href())
                            .code(h.s("node"))
                            .note(ui(&format!("node_{k}")))
                    })
                    .collect(),
            ),
            "conditions" => d.fact(
                "said",
                ui("detail_said"),
                TRACES,
                distinct(&hits, |h| Some(h.s("detail").to_string()))
                    .into_iter()
                    .map(|(k, h, n)| {
                        at(h)
                            .code(format!("{} · {k}", h.s("engine_rule")))
                            .note(format!("{n}×"))
                    })
                    .collect(),
            ),
            "authority" => {
                d.fact(
                    "speakers",
                    ui("detail_speakers"),
                    TRACES,
                    distinct(&hits, |h| speaker(h.s("detail")).map(str::to_string))
                        .into_iter()
                        .map(|(k, h, n)| {
                            Item::new(format!("{} ({n}×)", who_label(reg, lang, &k)))
                                .path(h.href())
                                .code(k)
                        })
                        .collect(),
                );
                d.fact(
                    "intervene",
                    ui("detail_intervene"),
                    TRACES,
                    distinct(&hits, |h| Some(h.s("intervene").to_string()))
                        .into_iter()
                        .map(|(k, h, n)| Item::new(format!("{k} ({n}×)")).path(h.href()))
                        .collect(),
                );
            }
            "deadline" => d.fact(
                "when",
                ui("detail_when"),
                TRACES,
                hits.iter()
                    .map(|h| {
                        at(h).note(format!(
                            "{} {} · {} · {} {}",
                            ui("detail_cycle"),
                            h.step["cycle"],
                            h.s("offset"),
                            ui("detail_step"),
                            h.n()
                        ))
                    })
                    .collect(),
            ),
            "result" => {
                d.fact(
                    "kinds",
                    ui("detail_kinds"),
                    TRACES,
                    distinct(&hits, |h| {
                        Some(format!("{} · {}", h.s("kind"), h.s("engine_rule")))
                    })
                    .into_iter()
                    .map(|(k, h, n)| {
                        Item::new(format!("{} ({n}×)", h.s("label")))
                            .path(h.href())
                            .code(k)
                            .note(h.s("kind_label"))
                    })
                    .collect(),
                );
                d.fact("ends", ui("detail_ends"), TRACES, ends(ctx, &hits, lang));
            }
            _ => {
                d.fact(
                    "changes",
                    ui("detail_changes"),
                    format!("{RULES} · registry/exceptions.toml"),
                    example_changes(extra),
                );
                d.fact(
                    "neighbours",
                    ui("detail_neighbours"),
                    TRACES,
                    neighbours(ctx, r, &hits, lang),
                );
            }
        }
        d.fact(
            "terms",
            ui("detail_terms"),
            "registry/glossary.toml",
            terms(text),
        );
        d.fact(
            "source",
            ui("detail_registry"),
            field(key),
            vec![Item::new(label_of(key))
                .url(ctx.gh(RULES))
                .code(format!("{} · {lang}.{key}", r.id))],
        );
        rows.insert(key.into(), d.value());
    }

    // The engine's rule ids: where each decided, where the code names it, which fixtures expect it.
    let fx = fixtures(ctx);
    let mut files = vec![r.source.clone()];
    files.extend(r.tests.iter().cloned());
    let engine: Vec<Value> = r
        .engine_rules
        .iter()
        .map(|e| {
            let one = std::slice::from_ref(e);
            let mine: Vec<&Hit> = hits
                .iter()
                .filter(|h| topics::covers(one, h.s("engine_rule")))
                .collect();
            let mut d = Detail::default();
            d.fact(
                "label",
                ui("detail_label"),
                "registry/trace.toml",
                reg.label(e, lang).map(Item::new).into_iter().collect(),
            );
            d.fact(
                "decides",
                ui("detail_decides"),
                TRACES,
                by_case(ctx, &mine, lang),
            );
            for f in &files {
                d.fact(
                    "code",
                    ui("detail_code"),
                    f.clone(),
                    naming_lines(ctx, f, one)
                        .into_iter()
                        .map(|(n, _, line)| {
                            Item::new(format!("{f}:{n}"))
                                .url(format!("{}#L{n}", ctx.gh(f)))
                                .code(line)
                        })
                        .collect(),
                );
            }
            let expects = |key: &str| -> Vec<Item> {
                fx.iter()
                    .filter(|(_, v)| {
                        v["expect"][key].as_array().is_some_and(|a| {
                            a.iter()
                                .any(|x| topics::covers(one, x.as_str().unwrap_or_default()))
                        })
                    })
                    .map(|(p, v)| {
                        Item::new(v["id"].as_str().unwrap_or_default().to_string())
                            .url(ctx.gh(p))
                            .note(v["summary"].as_str().unwrap_or_default().to_string())
                            .english()
                    })
                    .collect()
            };
            d.fact(
                "expected",
                ui("detail_expected"),
                "fixtures/scenarios/*.scenario.json",
                expects("rules"),
            );
            d.fact(
                "absent",
                ui("detail_absent"),
                "fixtures/scenarios/*.scenario.json",
                expects("absent_rules"),
            );
            json!({"id": e, "detail": d.value()})
        })
        .collect();

    // The evidence: what the function and the test say of themselves, where the source names the
    // rule, what each test file holds, and what the ADR decided.
    let mut evidence = Map::new();
    let enforced = extra.get("enforced").cloned();
    let shown = |k| Some((k, enforced.as_ref()?.get(k)?));
    for (k, f) in ["function", "test"].into_iter().filter_map(shown) {
        let (path, line) = (
            f["path"].as_str().unwrap_or_default(),
            f["line"].as_u64().unwrap_or_default() as usize,
        );
        let (doc, sig) = doc_of(ctx, path, line);
        let mut d = Detail::default();
        d.fact(
            "signature",
            ui("detail_signature"),
            path.to_string(),
            vec![Item::new(format!("{path}:{line}"))
                .url(format!("{}#L{line}", ctx.gh(path)))
                .code(sig)],
        );
        d.fact(
            "doc",
            ui("detail_doc"),
            path.to_string(),
            doc.into_iter().map(|l| Item::new(l).english()).collect(),
        );
        evidence.insert(k.into(), d.value());
    }
    let mut d = Detail::default();
    d.fact(
        "code",
        ui("detail_code"),
        r.source.clone(),
        naming_lines(ctx, &r.source, &r.engine_rules)
            .into_iter()
            .map(|(n, id, _)| {
                Item::new(format!("{}:{n}", r.source))
                    .url(format!("{}#L{n}", ctx.gh(&r.source)))
                    .code(id)
            })
            .collect(),
    );
    let text = std::fs::read_to_string(ctx.root.join(&r.source)).unwrap_or_default();
    let fns = text
        .lines()
        .filter(|l| super::rule_examples::is_fn(l))
        .count();
    d.fact(
        "file",
        ui("detail_file"),
        r.source.clone(),
        vec![Item::new(format!(
            "{} {} · {} {fns}",
            ui("detail_lines"),
            text.lines().count(),
            ui("detail_fns")
        ))
        .url(ctx.gh(&r.source))],
    );
    evidence.insert("source".into(), d.value());
    let mut d = Detail::default();
    for f in &r.tests {
        let items = if f.ends_with(".rs") {
            let text = std::fs::read_to_string(ctx.root.join(f)).unwrap_or_default();
            let tests = text.lines().filter(|l| l.trim() == "#[test]").count();
            let mut v = vec![Item::new(format!("{} {tests}", ui("detail_tests_n"))).url(ctx.gh(f))];
            v.extend(
                naming_lines(ctx, f, &r.engine_rules)
                    .into_iter()
                    .map(|(n, id, _)| {
                        Item::new(format!("{f}:{n}"))
                            .url(format!("{}#L{n}", ctx.gh(f)))
                            .code(id)
                    }),
            );
            v
        } else {
            fx.iter()
                .filter(|(p, _)| p == f)
                .map(|(p, v)| {
                    let rules: Vec<&str> = v["expect"]["rules"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    Item::new(format!(
                        "{}: {}",
                        ui("detail_expects"),
                        v["expect"]["state"].as_str().unwrap_or_default()
                    ))
                    .url(ctx.gh(p))
                    .code(rules.join(", "))
                    .note(v["summary"].as_str().unwrap_or_default().to_string())
                    .english()
                })
                .collect()
        };
        d.fact("file", f.clone(), f.clone(), items);
    }
    evidence.insert("tests".into(), d.value());
    if let Some(path) = ctx.adr_file(&r.adr) {
        let (title, meta, leads) = adr_facts(ctx, &path);
        let mut d = Detail::default();
        d.fact(
            "adr",
            ui("detail_adr"),
            path.clone(),
            vec![Item::new(format!("ADR {} · {title}", r.adr))
                .url(ctx.gh(&path))
                .note(meta.join(" · "))
                .english()],
        );
        d.fact(
            "decision",
            ui("detail_decision"),
            path.clone(),
            leads.into_iter().map(|l| Item::new(l).english()).collect(),
        );
        evidence.insert("adr".into(), d.value());
    }

    // Each use case it decided in: every step with the engine's words, who could still act and what
    // came next, and how the run ended.
    let mut applied = Map::new();
    for id in scenarios_cases(&hits) {
        let mine: Vec<&Hit> = hits.iter().filter(|h| h.case["id"] == json!(id)).collect();
        let mut d = Detail::default();
        d.fact(
            "steps",
            ui("detail_steps_h"),
            TRACES,
            mine.iter()
                .map(|h| {
                    Item::new(format!("{} · {} · {}", h.n(), h.s("offset"), h.s("label")))
                        .path(h.href())
                        .code(format!(
                            "{} · {} · {}",
                            h.s("kind"),
                            h.s("engine_rule"),
                            h.s("detail")
                        ))
                        .note(format!(
                            "{}: {} · {}: {}",
                            ui("detail_intervene"),
                            h.s("intervene"),
                            ui("detail_then"),
                            h.s("then")
                        ))
                })
                .collect(),
        );
        d.fact(
            "ends",
            ui("detail_ends"),
            TRACES,
            ends(ctx, &hits_of(&hits, &id), lang),
        );
        applied.insert(id, d.value());
    }

    let mut detail = Map::new();
    detail.insert("rows".into(), Value::Object(rows));
    detail.insert("examples".into(), json!(examples(ctx, r, lang, extra)));
    detail.insert("engine".into(), json!(engine));
    detail.insert("evidence".into(), Value::Object(evidence));
    detail.insert("applied".into(), Value::Object(applied));
    let detail = Value::Object(detail);
    for p in problems(&detail) {
        ctx.problem(format!("rule '{}' ({lang}): {p}", r.id));
    }
    extra.insert("detail".into(), detail);
}

/// What the generator refuses in a box's detail: a missing interface word, and a box that opens
/// to nothing (an object whose `facts` are empty).
fn problems(detail: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if detail.to_string().contains("[[missing ui.") {
        out.push("a box's detail shows a missing interface word".to_string());
    }
    fn empty(v: &Value, at: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if m.get("facts")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
                {
                    out.push(format!("the box at {at} opens to nothing"));
                }
                for (k, v) in m {
                    empty(v, &format!("{at}/{k}"), out);
                }
            }
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    empty(v, &format!("{at}/{i}"), out);
                }
            }
            _ => {}
        }
    }
    empty(detail, "", &mut out);
    out
}

/// The use cases the hits come from, each once, in order.
fn scenarios_cases(hits: &[Hit]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in hits {
        let id = h.case["id"].as_str().unwrap_or_default().to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

fn hits_of(hits: &[Hit], case: &str) -> Vec<Hit> {
    hits.iter()
        .filter(|h| h.case["id"] == json!(case))
        .map(|h| Hit {
            case: h.case.clone(),
            scenario: h.scenario.clone(),
            step: h.step.clone(),
        })
        .collect()
}

/// How each run the rule decided in ended: its end state and its cycles' results.
fn ends(ctx: &Ctx, hits: &[Hit], lang: &str) -> Vec<Item> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for h in hits {
        let id = h.case["id"].as_str().unwrap_or_default();
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let sim = &ctx.sims[&h.scenario];
        let cycles: Vec<&str> = sim.trace.cycles.iter().map(|c| c.result.as_str()).collect();
        out.push(
            Item::new(format!(
                "{}: {}",
                h.case["title"].as_str().unwrap_or_default(),
                ctx.reg.ui(lang, &format!("state_{}", ended(sim)))
            ))
            .path(h.case["sim"].as_str().unwrap_or_default())
            .code(cycles.join(" → ")),
        );
    }
    out
}

/// What the rule's examples change against their scenario, each leading to its use case.
fn example_changes(extra: &Map<String, Value>) -> Vec<Item> {
    extra
        .get("examples")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|e| {
            let label = format!(
                "{}: {}",
                e["verdict_label"].as_str().unwrap_or_default(),
                e["label"].as_str().unwrap_or_default()
            );
            let path = e["use_case"]["path"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            e["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |c| Item::new(label.clone()).path(path.clone()).note(c))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Each example's card opens to its whole run: every decision of this rule in it with its cycle
/// and time, each cycle's result, every event of the scenario, the change made to it and the
/// digests a reader can recompute.
fn examples(ctx: &Ctx, r: &Rule, lang: &str, extra: &Map<String, Value>) -> Vec<Value> {
    let reg = ctx.reg;
    let ui = |k: &str| reg.ui(lang, k);
    let shown = extra.get("examples").and_then(Value::as_array);
    rule_examples::traces(ctx, r)
        .into_iter()
        .zip(shown.into_iter().flatten())
        .map(|(t, e)| {
            let scenario = e["scenario"].as_str().unwrap_or_default();
            let file = format!("fixtures/scenarios/{scenario}.scenario.json");
            let since = |cycle: Option<u32>, at: &str| -> Option<String> {
                let c = t.cycles.iter().find(|c| Some(c.cycle) == cycle)?;
                let span = parse_instant(at).ok()? - parse_instant(&c.opened_at).ok()?;
                Some(format!(
                    "{} {} · +{}",
                    ui("detail_cycle"),
                    c.cycle,
                    format_span(span)
                ))
            };
            let mut d = Detail::default();
            d.fact(
                "decided",
                ui("detail_run_decided"),
                "gf-engine",
                t.events
                    .iter()
                    .filter(|x| {
                        topics::covers(&r.engine_rules, &x.rule)
                            || e["event"]["rule"] == json!(x.rule)
                    })
                    .map(|x| {
                        Item::new(reg.label(&x.rule, lang).unwrap_or_else(|| x.rule.clone()))
                            .code(format!("{} · {} · {}", x.kind, x.rule, x.detail))
                            .note(since(x.cycle, &x.at).unwrap_or_default())
                    })
                    .collect(),
            );
            d.fact(
                "cycles",
                ui("detail_cycles"),
                "gf-engine",
                t.cycles
                    .iter()
                    .map(|c| {
                        Item::new(format!("{} {}", ui("detail_cycle"), c.cycle)).code(&c.result)
                    })
                    .collect(),
            );
            let sim = e["use_case"]["sim"].as_str().unwrap_or_default();
            let changes: Vec<Item> = match e["changes"].as_array() {
                Some(c) if !c.is_empty() => c
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|c| Item::new(c).path(e["use_case"]["path"].as_str().unwrap_or_default()))
                    .collect(),
                _ => {
                    // An unchanged scenario is played on the site, so the step has a place there.
                    let step = &e["step"];
                    let at = format!("{sim}?step={step}#s{step}");
                    vec![Item::new(ui("detail_unchanged")).path(at)]
                }
            };
            d.fact(
                "change",
                ui("detail_change"),
                "registry/rules.toml",
                changes,
            );
            d.fact(
                "events",
                ui("detail_events"),
                file.clone(),
                e["events"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|v| Item::new(v["text"].as_str().unwrap_or_default()))
                    .collect(),
            );
            d.fact(
                "digest",
                ui("detail_digest"),
                "gf-engine",
                vec![
                    Item::new(ui("detail_trace_digest")).code(&t.trace_digest),
                    Item::new(ui("detail_plan_digest")).code(&t.plan_digest),
                ],
            );
            d.value()
        })
        .collect()
}

/// The other rules that decided in the runs this rule decided in: where this one does not apply,
/// one of them takes the evidence, so they are where its exceptions lead.
fn neighbours(ctx: &mut Ctx, r: &Rule, hits: &[Hit], lang: &str) -> Vec<Item> {
    let reg = ctx.reg;
    let mut out = Vec::new();
    for other in reg.rules.iter().filter(|o| o.id != r.id) {
        let theirs = self::hits(ctx, &other.engine_rules, lang);
        let shared: Vec<&Hit> = theirs
            .iter()
            .filter(|h| hits.iter().any(|m| m.scenario == h.scenario))
            .collect();
        if shared.is_empty() {
            continue;
        }
        let t = other.get(lang);
        out.push(
            Item::new(t.title.clone())
                .path(route(
                    Kind::Rule,
                    lang,
                    Some(super::slug(lang, &other.slug_cs, &other.slug_en)),
                ))
                .note(format!(
                    "{} {}",
                    reg.ui(lang, "detail_shared_steps"),
                    shared.len()
                )),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    #[test]
    fn a_fact_without_items_is_left_out_and_an_item_keeps_only_what_it_has() {
        let mut d = Detail::default();
        d.fact("none", "Nothing".into(), "x", Vec::new());
        d.fact(
            "one",
            "One".into(),
            "registry/rules.toml",
            vec![Item::new("a")
                .path("p/")
                .url("https://u")
                .code("")
                .note("")
                .english()],
        );
        assert_eq!(
            d.value(),
            json!({"facts": [{"id": "one", "label": "One", "source": "registry/rules.toml",
                              "items": [{"text": "a", "path": "p/", "url": "https://u", "lang": "en"}]}]})
        );
    }

    #[test]
    fn a_box_that_opens_to_nothing_or_shows_a_missing_word_is_refused() {
        let good = json!({"rows": {"trigger": {"facts": [{"items": [{"text": "a"}]}]}}});
        assert!(problems(&good).is_empty());
        let empty = json!({"engine": [{"id": "x", "detail": {"facts": []}}]});
        assert_eq!(
            problems(&empty),
            ["the box at /engine/0/detail opens to nothing"]
        );
        let missing = json!({"facts": [{"label": "[[missing ui.detail_x]]", "items": [1]}]});
        assert_eq!(
            problems(&missing),
            ["a box's detail shows a missing interface word"]
        );
    }

    #[test]
    fn an_adr_gives_its_title_status_date_and_the_lead_of_each_decision() {
        let reg = super::super::Registry::load(root()).unwrap();
        let ctx = Ctx {
            reg: &reg,
            root: root(),
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let path = ctx.adr_file("0007").unwrap();
        let (title, meta, leads) = adr_facts(&ctx, &path);
        assert_eq!(
            title,
            "Evidence binding, deliberate confirmation and the stand-down"
        );
        assert_eq!(meta[0], "accepted");
        assert!(leads.contains(&"Deliberate confirmation only".to_string()));
        assert!(leads.contains(&"Stand-down".to_string()));
        // A file that is no ADR gives nothing, rather than a typed stand-in.
        assert_eq!(
            adr_facts(&ctx, "no/such.md"),
            (String::new(), Vec::new(), Vec::new())
        );
        // A function's own line and its doc comment; a line out of the file gives nothing.
        let (doc, sig) = doc_of(&ctx, "xtask/src/rule_detail.rs", {
            let text = std::fs::read_to_string(root().join("xtask/src/rule_detail.rs")).unwrap();
            text.lines()
                .position(|l| l.starts_with("fn naming_lines("))
                .unwrap()
                + 1
        });
        assert!(sig.starts_with("fn naming_lines("), "{sig}");
        assert!(doc[0].starts_with("The 1-based lines of `file`"), "{doc:?}");
        assert_eq!(doc_of(&ctx, "no/such.rs", 3), (Vec::new(), String::new()));
        // The lines that name an engine rule id, and its family by a prefix; JSON is not read.
        let ids = ["window.confirmed".to_string()];
        let lines = naming_lines(&ctx, "crates/gf-engine/src/eval.rs", &ids);
        assert!(lines
            .iter()
            .all(|(_, id, l)| id == "window.confirmed" && l.contains("\"window.confirmed\"")));
        assert!(!lines.is_empty());
        let family = naming_lines(
            &ctx,
            "crates/gf-engine/src/eval.rs",
            &["window.".to_string()],
        );
        assert!(family.len() > lines.len());
        assert!(naming_lines(
            &ctx,
            "fixtures/scenarios/automated-activity.scenario.json",
            &ids
        )
        .is_empty());
    }

    #[test]
    fn every_box_of_every_rule_opens_to_facts_derived_from_its_sources() {
        let reg = super::super::Registry::load(root()).unwrap();
        let (ctx, pages) = super::super::assemble(root(), &reg).unwrap();
        assert!(ctx.problems.is_empty(), "{:?}", ctx.problems);
        let rules: Vec<_> = pages.iter().filter(|p| p.extra["kind"] == "rule").collect();
        assert_eq!(rules.len(), reg.rules.len() * 2);
        for p in rules {
            let d = &p.extra["detail"];
            assert!(problems(d).is_empty(), "{}", p.path);
            for key in [
                "trigger",
                "conditions",
                "authority",
                "deadline",
                "result",
                "exceptions",
            ] {
                let facts = d["rows"][key]["facts"].as_array().unwrap();
                // Every row names where its text stands in the registry.
                let source = facts.iter().find(|f| f["id"] == "source").unwrap();
                assert_eq!(
                    source["source"],
                    json!(format!("registry/rules.toml · {}.{key}", p.lang))
                );
            }
            let examples = p.extra.get("examples").and_then(Value::as_array);
            assert_eq!(
                d["examples"].as_array().unwrap().len(),
                examples.map_or(0, Vec::len),
                "{}",
                p.path
            );
            assert_eq!(
                d["engine"].as_array().unwrap().len(),
                p.extra["engine_rules"].as_array().unwrap().len()
            );
            for u in p.extra["applied"].as_array().unwrap() {
                let steps = &d["applied"][u["id"].as_str().unwrap()]["facts"][0]["items"];
                assert_eq!(
                    steps.as_array().unwrap().len(),
                    u["steps"].as_array().unwrap().len()
                );
            }
        }
        // The index: every card opens, and a rule that decided in a simulation says where.
        for lang in ["cs", "en"] {
            let list = pages
                .iter()
                .find(|p| p.lang == lang && p.extra["kind"] == "list-rules")
                .unwrap();
            let items = list.extra["items"].as_array().unwrap();
            assert_eq!(items.len(), reg.rules.len());
            for it in items {
                assert!(problems(&it["detail"]).is_empty());
                let ids: Vec<&str> = it["detail"]["facts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|f| f["id"].as_str())
                    .collect();
                assert_eq!(ids[0], "status", "{ids:?}");
            }
        }
    }

    #[test]
    fn a_root_without_the_proofs_or_the_decision_gives_no_facts() {
        let mut reg = super::super::Registry::load(root()).unwrap();
        reg.rules[0].adr = "9999".into();
        let ctx = Ctx {
            reg: &reg,
            root: Path::new("/nowhere"),
            sims: BTreeMap::new(),
            problems: vec![],
            paths: BTreeMap::new(),
        };
        assert!(adr_items(&ctx, &reg.rules[0]).is_empty());
        assert!(fixtures(&ctx).is_empty());
        assert!(invariants(&ctx, &["silent-release"], "en").is_empty());
    }
}
