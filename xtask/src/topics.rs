//! Topics: the site's tags (`registry/topics.toml`). A topic names its rules and features; every
//! other page inherits topics from the pages it links to, so no page is tagged by hand and a page
//! that inherits none is refused. Each topic has a page pair with its pages and the moments of a
//! run in which its rules decided.

use super::{
    catalog, crumb_home, list_page, other, route, slug, social, Ctx, Kind, Page, Registry, LANGS,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The most topics one page shows; more would say nothing about it.
pub const MAX_TOPICS: usize = 4;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicFile {
    pub topic: Vec<Topic>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub id: String,
    pub slug_cs: String,
    pub slug_en: String,
    pub rules: Vec<String>,
    pub features: Vec<String>,
    cs: TopicText,
    en: TopicText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicText {
    pub name: String,
    pub description: String,
    pub lead: String,
}

impl Topic {
    pub fn get(&self, lang: &str) -> &TopicText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }

    pub fn path(&self, lang: &str) -> String {
        route(
            Kind::Topic,
            lang,
            Some(slug(lang, &self.slug_cs, &self.slug_en)),
        )
    }
}

/// What is wrong with the topics: an unknown, repeated or missing rule or feature.
pub fn problems(
    topics: &[Topic],
    rules: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    for t in topics {
        if !ids.insert(&t.id) {
            out.push(format!("topic '{}' is registered twice", t.id));
        }
        if t.rules.is_empty() && t.features.is_empty() {
            out.push(format!("topic '{}' names no rule and no feature", t.id));
        }
    }
    type Named = fn(&Topic) -> &Vec<String>;
    let named: [(&str, &BTreeSet<&str>, Named); 2] = [
        ("rule", rules, |t| &t.rules),
        ("feature", features, |t| &t.features),
    ];
    for (kind, known, of) in named {
        for t in topics {
            for id in of(t).iter().filter(|id| !known.contains(id.as_str())) {
                out.push(format!("topic '{}': unknown {kind} '{id}'", t.id));
            }
        }
        for id in known
            .iter()
            .filter(|id| !topics.iter().any(|t| of(t).iter().any(|x| x == *id)))
        {
            out.push(format!("{kind} '{id}' belongs to no topic"));
        }
    }
    out
}

/// Every page a record links to: the `path` of each object, the breadcrumbs and links out of the
/// site left aside, and without the moment a link may name.
fn targets(extra: &Map<String, Value>) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(m) => {
                if let (Some(Value::String(p)), None) = (m.get("path"), m.get("url")) {
                    let page = p.split(['?', '#']).next().unwrap_or_default();
                    out.push(page.to_string());
                }
                m.values().for_each(|x| walk(x, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (k, v) in extra {
        if k != "crumbs" {
            walk(v, &mut out);
        }
    }
    out
}

/// The topics of every page, by path, as indexes into the registry: `own` holds the pages a topic
/// names itself, and every other page takes the topics its links mention most, nearest pages
/// first. A page whose links lead to no topic takes those of the pages that link to it; one that
/// nothing relates to a topic is absent.
fn inherit(
    own: &BTreeMap<String, Vec<usize>>,
    links: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, Vec<usize>> {
    let known = spread(own.clone(), links);
    let mut back: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, to) in links {
        for t in to.iter().filter(|t| !known.contains_key(*t)) {
            back.entry(t.clone()).or_default().push(path.clone());
        }
    }
    spread(known, &back)
}

/// One direction of `inherit`: each page without topics takes them from its links, until no page
/// finds any more.
fn spread(
    mut known: BTreeMap<String, Vec<usize>>,
    links: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, Vec<usize>> {
    loop {
        let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (path, to) in links.iter().filter(|(p, _)| !known.contains_key(*p)) {
            let mut count: BTreeMap<usize, usize> = BTreeMap::new();
            for t in to.iter().filter_map(|p| known.get(p)).flatten() {
                *count.entry(*t).or_default() += 1;
            }
            let mut ranked: Vec<(usize, usize)> = count.into_iter().collect();
            ranked.sort_by_key(|(topic, n)| (std::cmp::Reverse(*n), *topic));
            if let Some(&(_, most)) = ranked.first() {
                // A topic mentioned far less than the first one is not what the page is about.
                let first = ranked.into_iter().filter(|(_, n)| n * 2 >= most);
                let first = first.take(MAX_TOPICS);
                found.insert(path.clone(), first.map(|(t, _)| t).collect());
            }
        }
        if found.is_empty() {
            return known;
        }
        known.extend(found);
    }
}

/// The engine rules a topic is about: those of its rules and of its features' rules.
fn engine_rules(reg: &Registry, t: &Topic) -> Vec<String> {
    let of_features = reg
        .features
        .iter()
        .filter(|f| t.features.contains(&f.id))
        .flat_map(|f| &f.rules);
    let ids: BTreeSet<&String> = if t.rules.is_empty() {
        of_features.collect()
    } else {
        t.rules.iter().collect()
    };
    reg.rules
        .iter()
        .filter(|r| ids.contains(&r.id))
        .flat_map(|r| r.engine_rules.clone())
        .collect()
}

/// Tags every page and adds the topics' own pages: the hub and one page per topic and language.
pub fn pages(ctx: &mut Ctx, pages: &mut Vec<Page>) {
    let reg: &Registry = ctx.reg;
    // Decided on the Czech pages and carried over, so both languages always name the same topics.
    let mut own: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut links: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in pages.iter().filter(|p| p.lang == "cs") {
        let id = p.extra.get("id").and_then(Value::as_str);
        let names = |t: &Topic| match p.kind {
            Kind::Rule => t.rules.iter().any(|x| Some(x.as_str()) == id),
            Kind::Feature => t.features.iter().any(|x| Some(x.as_str()) == id),
            _ => false,
        };
        let mine: Vec<usize> = (0..reg.topics.len())
            .filter(|i| names(&reg.topics[*i]))
            .collect();
        if !mine.is_empty() {
            own.insert(p.path.clone(), mine);
        }
        links.insert(p.path.clone(), targets(&p.extra));
    }
    let topics = inherit(&own, &links);
    let tag = |i: &usize, lang: &str| {
        let t = &reg.topics[*i];
        json!({"id": t.id, "title": t.get(lang).name, "path": t.path(lang)})
    };
    let mut carried: BTreeMap<(String, usize), Vec<Value>> = BTreeMap::new();
    for p in pages.iter_mut() {
        let cs = if p.lang == "cs" { &p.path } else { &p.alt };
        let Some(mine) = topics.get(cs) else {
            ctx.problem(format!(
                "{}: no topic; link the page to a rule or a feature",
                p.path
            ));
            continue;
        };
        let tags: Vec<Value> = mine.iter().map(|i| tag(i, &p.lang)).collect();
        p.extra.insert("tags".into(), json!(tags));
        // A page belongs to its section: the crumb after home, or itself when it is one.
        let (section, at) = p
            .crumbs
            .get(1)
            .cloned()
            .unwrap_or_else(|| (p.title.clone(), p.path.clone()));
        for i in mine {
            carried.entry((p.lang.clone(), *i)).or_default().push(
                json!({"title": p.title, "description": p.description, "path": p.path,
                       "section": section, "at": at}),
            );
        }
    }
    for lang in LANGS {
        let home = crumb_home(reg, lang);
        let hub = (
            reg.site
                .sections
                .get(lang)
                .get("topics")
                .cloned()
                .unwrap_or_default(),
            route(Kind::Topics, lang, None),
        );
        let mut items = Vec::new();
        for (i, t) in reg.topics.iter().enumerate() {
            let text = t.get(lang);
            let on = carried.remove(&(lang.to_string(), i)).unwrap_or_default();
            let engine = engine_rules(reg, t);
            let all: Vec<String> = reg.use_cases.iter().map(|u| u.id.clone()).collect();
            let cases = catalog::playing(ctx, &all, lang, |rule| covers(&engine, rule));
            if cases.is_empty() {
                ctx.problem(format!("topic '{}': no situation shows it", t.id));
            }
            let mut groups: Vec<Value> = Vec::new();
            for p in &on {
                let item = json!({"title": p["title"], "description": p["description"], "path": p["path"]});
                match groups.iter_mut().find(|g| g["at"] == p["at"]) {
                    Some(g) => g["items"].as_array_mut().expect("a list").push(item),
                    None => {
                        groups.push(json!({"title": p["section"], "at": p["at"], "items": [item]}))
                    }
                }
            }
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("topic"));
            extra.insert("id".into(), json!(t.id));
            extra.insert("lead".into(), json!(text.lead));
            extra.insert("tags".into(), json!([tag(&i, lang)]));
            extra.insert("count".into(), json!(on.len()));
            extra.insert("groups".into(), json!(groups));
            extra.insert("graphs".into(), json!(super::cases::graphs(&cases)));
            extra.insert("cases".into(), json!(cases));
            let near: Vec<Value> = (0..reg.topics.len())
                .filter(|j| *j != i)
                .map(|j| {
                    let x = &reg.topics[j];
                    json!({"title": x.get(lang).name, "description": x.get(lang).description,
                           "path": x.path(lang)})
                })
                .collect();
            extra.insert("others".into(), json!(near));
            items.push(json!({"title": text.name, "description": text.description,
                              "path": t.path(lang)}));
            pages.push(Page {
                kind: Kind::Topic,
                lang: lang.into(),
                path: t.path(lang),
                alt: t.path(other(lang)),
                title: text.name.clone(),
                description: text.description.clone(),
                template: "gf/topic.html",
                weight: Some(i as i64 + 1),
                crumbs: vec![home.clone(), hub.clone()],
                social: social("topic", &t.id, lang, text.name.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
        let mut page = list_page(reg, lang, Kind::Topics, "topics", items, home);
        let first: Vec<Value> = (0..reg.topics.len().min(MAX_TOPICS))
            .map(|i| tag(&i, lang))
            .collect();
        page.extra.insert("tags".into(), json!(first));
        pages.push(page);
    }
}

/// Whether one of these engine rule ids names `rule`: exactly, or as a family ending in a dot.
pub fn covers(ids: &[String], rule: &str) -> bool {
    ids.iter()
        .any(|x| x == rule || (x.ends_with('.') && rule.starts_with(x.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn topic(id: &str, rules: &[&str], features: &[&str]) -> Topic {
        let t = || TopicText {
            name: id.into(),
            description: "d".into(),
            lead: "l".into(),
        };
        let own = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
        Topic {
            id: id.into(),
            slug_cs: id.into(),
            slug_en: id.into(),
            rules: own(rules),
            features: own(features),
            cs: t(),
            en: t(),
        }
    }

    #[test]
    fn a_topic_is_refused_when_it_repeats_names_nothing_or_leaves_something_out() {
        let rules = BTreeSet::from(["a", "b"]);
        let features = BTreeSet::from(["f"]);
        assert!(problems(&[topic("t", &["a", "b"], &["f"])], &rules, &features).is_empty());
        assert_eq!(
            problems(
                &[
                    topic("t", &["a", "gone"], &[]),
                    topic("t", &[], &[]),
                    topic("u", &[], &["lost"])
                ],
                &rules,
                &features
            ),
            [
                "topic 't' is registered twice",
                "topic 't' names no rule and no feature",
                "topic 't': unknown rule 'gone'",
                "rule 'b' belongs to no topic",
                "topic 'u': unknown feature 'lost'",
                "feature 'f' belongs to no topic",
            ]
        );
    }

    #[test]
    fn links_are_read_at_any_depth_without_crumbs_moments_and_links_out() {
        let extra = json!({
            "crumbs": [{"path": "crumb/"}],
            "rules": [{"path": "rule/"}],
            "proof": {"deep": [{"path": "sim/?step=4#s4"}]},
            "source": {"path": "crates/x.rs", "url": "https://example.test/"},
            "n": 3,
        });
        assert_eq!(targets(extra.as_object().unwrap()), ["sim/", "rule/"]);
    }

    #[test]
    fn topics_come_from_the_nearest_pages_most_linked_first() {
        let own = BTreeMap::from([
            ("r1".to_string(), vec![1]),
            ("r2".to_string(), vec![0, 2]),
            ("many".to_string(), vec![0, 1, 2, 3, 4, 5]),
        ]);
        let to = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let links = BTreeMap::from([
            ("story".to_string(), to(&["r1", "r1", "r2"])),
            // Two steps away: it inherits what the story inherited.
            ("far".to_string(), to(&["story"])),
            ("mostly".to_string(), to(&["r1", "r1", "r1", "r2"])),
            ("all".to_string(), to(&["many"])),
            ("alone".to_string(), to(&["nowhere"])),
            ("r1".to_string(), to(&["r2"])),
            // It links to no topic itself; the hub links to it.
            ("hub".to_string(), to(&["r2", "paper"])),
            ("paper".to_string(), to(&["nowhere"])),
        ]);
        let got = inherit(&own, &links);
        assert_eq!(got["story"], [1, 0, 2]);
        assert_eq!(got["far"], [0, 1, 2]);
        assert_eq!(got["mostly"], [1], "a passing mention is no topic");
        assert_eq!(got["all"].len(), MAX_TOPICS);
        assert_eq!(got["r1"], [1], "a page a topic names keeps its own");
        assert_eq!(got["paper"], got["hub"]);
        assert!(!got.contains_key("alone"));
    }

    #[test]
    fn a_family_of_engine_rules_covers_each_of_them() {
        let ids = ["quorum.met".to_string(), "rhai.".to_string()];
        assert!(covers(&ids, "quorum.met"));
        assert!(covers(&ids, "rhai.route"));
        assert!(!covers(&ids, "quorum.met.twice"));
    }
}
