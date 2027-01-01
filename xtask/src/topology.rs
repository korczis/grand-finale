//! What a thing consists of and how its parts connect (rule project.composition-is-one-component,
//! I0237). Every page model whose page shows parts and their connections implements
//! [`Topology`]: an architecture page ([`super::Arch`]), a plan ([`super::Sim`]), a feature's,
//! rule's, connector's or moment's diagram (`nav::Diagram`) and a run's flowchart
//! ([`super::runs::Flowchart`]). [`write`] is the only way a projection reaches
//! `site/static/gen/graph/`: it adds the `figure` that the composition component
//! (`site/templates/gf/parts/composition.html`) reads, so no template counts parts, words a
//! status or chooses a view by hand, and a test below refuses a projection written past it.

use super::{status_label, Arch, Ctx, Sim, LANGS};
use crate::table::{Cell, Kind, Table, Tie};
use crate::util::Out;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The views of every figure, in the order its switch offers them: the drawing, every part with
/// its connections nested under it, and one row a part with its source and connections inline.
pub const VIEWS: [&str; 3] = ["graph", "tree", "table"];

/// How a page uses its figure: a played figure's tree and table mark the part the current step is
/// on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// A player, the plan editor or the walk with one's own keys moves along the drawing: the
    /// current step and every edit are shown there.
    Played,
    /// The figure says what a mechanism is made of.
    Explains,
}

/// A page model with parts and connections.
pub trait Topology {
    /// The projection's file stem under `gen/graph/`: `arch-<id>`, `feature-<id>`, `rule-<id>`,
    /// `connector-<id>`, `guide-<kind>-<id>`, `run-<scenario>` or a plan's fixture stem.
    fn stem(&self) -> String;
    /// Its parts and connections in one language, as the graph component reads them
    /// (grand-finale.graph/v1).
    fn project(&self, ctx: &Ctx, lang: &str) -> Value;
    /// How its page uses the figure.
    fn role(&self) -> Use;
    /// The words of a part's status.
    fn status_word(&self, ctx: &Ctx, lang: &str, status: &str) -> String {
        status_label(ctx.reg, lang, status)
    }
}

/// Where the projection `stem` in `lang` is served, under `site/static/`.
pub fn src(stem: &str, lang: &str) -> String {
    format!("gen/graph/{stem}.{lang}.json")
}

/// Writes `t`'s projection in every language, and says which stem it wrote.
pub fn write(t: &impl Topology, ctx: &Ctx, root: &Path, out: &mut Out) -> Result<String, String> {
    for lang in LANGS {
        write_in(t, ctx, lang, root, out)?;
    }
    Ok(t.stem())
}

/// Writes `t`'s projection in one language with the figure the composition component reads: a
/// diagram derived for one page has its words in that page's language only.
pub fn write_in(
    t: &impl Topology,
    ctx: &Ctx,
    lang: &str,
    root: &Path,
    out: &mut Out,
) -> Result<(), String> {
    let stem = t.stem();
    let mut g = t.project(ctx, lang);
    let mut f = figure(&g, t.role(), |s| t.status_word(ctx, lang, s), |p| ctx.gh(p));
    f["table"] = parts_table(&g, &f, |k| ctx.reg.ui(lang, k));
    g.as_object_mut()
        .ok_or_else(|| format!("{stem}: a projection is an object"))?
        .insert("figure".into(), f);
    // One line keeps the files small; they are data, not reading matter.
    out.write(
        root,
        &format!("site/static/{}", src(&stem, lang)),
        &format!("{g}\n"),
    )
}

/// What the composition component reads beside the parts: the views and the one a reader sees
/// first, the figure's use, how many parts and connections there are, the status most parts have (`shared` when
/// all do) with the words of every status that occurs, and the one file all parts come from when
/// they do (a plan's fixture), linked by `gh`.
pub fn figure(
    g: &Value,
    role: Use,
    word: impl Fn(&str) -> String,
    gh: impl Fn(&str) -> String,
) -> Value {
    let none = Vec::new();
    let nodes = g["nodes"].as_array().unwrap_or(&none);
    let edges = g["edges"].as_array().unwrap_or(&none);
    let text = |n: &Value, k: &str| n[k].as_str().unwrap_or_default().to_string();
    // The status most parts have; a tie goes to the one met first.
    let mut count: Vec<(String, usize)> = Vec::new();
    for n in nodes {
        let s = text(n, "status");
        match count.iter_mut().find(|(k, _)| *k == s) {
            Some((_, c)) => *c += 1,
            None => count.push((s, 1)),
        }
    }
    let most = count.iter().map(|(_, c)| *c).max().unwrap_or(0);
    let status = count
        .iter()
        .find(|(_, c)| *c == most)
        .map(|(s, _)| s.clone())
        .unwrap_or_default();
    let labels: Map<String, Value> = count
        .iter()
        .map(|(s, _)| (s.clone(), json!(word(s))))
        .collect();
    // The files the parts come from, without the place inside one.
    let files: BTreeMap<String, usize> = nodes
        .iter()
        .map(|n| text(n, "source"))
        .filter(|s| !s.is_empty())
        .map(|s| s.split('#').next().unwrap_or_default().to_string())
        .fold(BTreeMap::new(), |mut m, f| {
            *m.entry(f).or_default() += 1;
            m
        });
    let every = files.values().sum::<usize>() == nodes.len() && files.len() == 1;
    let file = if every {
        files.keys().next().cloned().unwrap_or_default()
    } else {
        String::new()
    };
    // The drawing says how the parts connect in the least height (the plan model at 1280 px: the
    // drawing 393 px, its table 564 px), and graphs are drawn everywhere; the tree and the table are
    // a choice away. Parts with no connection at all are a list, which the table says better.
    let view = if edges.is_empty() && !nodes.is_empty() {
        "table"
    } else {
        "graph"
    };
    json!({
        "views": VIEWS,
        "view": view,
        // A played figure's tree and table mark the part the current step is on.
        "role": match role {
            Use::Played => "played",
            Use::Explains => "explains",
        },
        "parts": nodes.len(),
        "links": edges.len(),
        "status": status,
        "shared": count.len() == 1,
        "labels": labels,
        "file": file,
        "file_url": if file.is_empty() { String::new() } else { gh(&file) },
    })
}

/// The figure's table, a model of the one table of the site (rule project.tables-are-one-component):
/// a row a part, which shows itself in the drawing, and its connections. Its status, its source and
/// the algorithm it uses are columns only where the parts differ or have one. `word` names a column.
fn parts_table(g: &Value, f: &Value, word: impl Fn(&str) -> String) -> Value {
    let none = Vec::new();
    let nodes = g["nodes"].as_array().unwrap_or(&none);
    let edges = g["edges"].as_array().unwrap_or(&none);
    let text = |n: &Value, k: &str| n[k].as_str().unwrap_or_default().to_string();
    let any = |k: &str| nodes.iter().any(|n| !text(n, k).is_empty());
    let differ = f["shared"] == false;
    let sources = f["file"] == "" && any("source_url");
    let algorithms = any("algorithm_url");
    let mut t = Table::new("parts", word("parts_table"))
        .anchored()
        .column("part", word("parts_part"), Kind::Text)
        .column("to", word("parts_to"), Kind::Ties);
    if differ {
        t = t.column("status", word("status"), Kind::Badge);
    }
    if sources {
        t = t.column("source", word("parts_source"), Kind::Code);
    }
    if algorithms {
        t = t.column("algorithm", word("parts_algorithm"), Kind::Link);
    }
    for n in nodes {
        let id = text(n, "id");
        let ties = edges.iter().filter(|e| e["from"] == n["id"]).map(|e| Tie {
            id: text(e, "id"),
            says: e["outcome_name"]
                .as_str()
                .map_or_else(|| text(e, "outcome"), String::from),
            text: text(e, "to_label"),
            row: text(e, "to"),
        });
        let mut cells = vec![
            Cell::act(text(n, "sub"), "locate"),
            Cell::ties(ties.collect()),
        ];
        if differ {
            cells.push(Cell::text(
                f["labels"][text(n, "status")].as_str().unwrap_or_default(),
            ));
        }
        if sources {
            let file = text(n, "source");
            let name = file.rsplit('/').next().unwrap_or_default().to_string();
            cells.push(match text(n, "source_url") {
                url if url.is_empty() => Cell::text(word("arch_nosource")),
                url => Cell::link(name, url),
            });
        }
        if algorithms {
            let id = text(n, "algorithm");
            cells.push(match text(n, "algorithm_url") {
                url if url.is_empty() => Cell::text(""),
                url => Cell::link(id.clone(), url).data("algorithm", id),
            });
        }
        t.row(cells, Some(("node", id)));
    }
    t.json()
}

impl Topology for Arch {
    fn stem(&self) -> String {
        format!("arch-{}", self.id)
    }

    fn project(&self, ctx: &Ctx, lang: &str) -> Value {
        self.graph(
            lang,
            |k| ctx.reg.ui(lang, k),
            |p| ctx.gh(p),
            |s| status_label(ctx.reg, lang, s),
        )
    }

    fn role(&self) -> Use {
        Use::Explains
    }
}

/// A plan, drawn as the editor, the player of situations and the walk with one's own keys draw it.
impl Topology for Sim {
    fn stem(&self) -> String {
        super::graph_stem(self)
    }

    fn project(&self, ctx: &Ctx, lang: &str) -> Value {
        let source = format!("fixtures/plans/{}.plan.json", self.stem());
        let digest = gf_model::validate::plan_digest(&self.plan);
        gf_model::graph::project(&self.plan, &digest, &source, |k| ctx.reg.ui(lang, k))
    }

    fn role(&self) -> Use {
        Use::Played
    }

    /// A step of a plan is evaluated by the engine or has a simulated effect.
    fn status_word(&self, ctx: &Ctx, lang: &str, status: &str) -> String {
        ctx.reg.ui(lang, &format!("graph_status_{status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: &str, status: &str, source: &str) -> Value {
        json!({"id": id, "status": status, "source": source})
    }

    fn drawn(nodes: Vec<Value>, edges: usize) -> Value {
        let edges: Vec<Value> = (0..edges).map(|i| json!({"id": i})).collect();
        json!({"nodes": nodes, "edges": edges})
    }

    fn fig(g: &Value, role: Use) -> Value {
        figure(g, role, |s| format!("<{s}>"), |p| format!("https://x/{p}"))
    }

    #[test]
    fn a_status_every_part_shares_is_said_once() {
        let f = fig(
            &drawn(
                vec![
                    part("a", "implemented", "a.rs"),
                    part("b", "implemented", ""),
                ],
                1,
            ),
            Use::Explains,
        );
        assert_eq!(f["status"], "implemented");
        assert_eq!(f["shared"], true);
        assert_eq!(f["labels"], json!({"implemented": "<implemented>"}));
        assert_eq!(
            (f["parts"].clone(), f["links"].clone()),
            (json!(2), json!(1))
        );
    }

    #[test]
    fn most_parts_set_the_status_and_the_rest_say_their_own() {
        let nodes = vec![
            part("a", "proposed", ""),
            part("b", "implemented", ""),
            part("c", "implemented", ""),
        ];
        let f = fig(&drawn(nodes, 0), Use::Explains);
        assert_eq!(f["status"], "implemented");
        assert_eq!(f["shared"], false);
        assert_eq!(f["labels"].as_object().unwrap().len(), 2);
        // A tie goes to the status met first.
        let tie = fig(
            &drawn(
                vec![part("a", "proposed", ""), part("b", "implemented", "")],
                0,
            ),
            Use::Played,
        );
        assert_eq!(tie["status"], "proposed");
    }

    #[test]
    fn connected_parts_open_on_the_drawing_and_a_list_on_the_table() {
        let own = drawn(vec![part("a", "s", "a.rs"), part("b", "s", "b.rs")], 1);
        assert_eq!(fig(&own, Use::Explains)["view"], "graph");
        assert_eq!(fig(&own, Use::Explains)["file"], "");
        assert_eq!(fig(&own, Use::Played)["view"], "graph");
        assert_eq!(fig(&own, Use::Played)["role"], "played");
        assert_eq!(fig(&own, Use::Explains)["role"], "explains");
        let bare = drawn(vec![part("a", "s", ""), part("b", "s", "")], 1);
        assert_eq!(fig(&bare, Use::Explains)["view"], "graph");
        // Parts with nothing between them are a list.
        let list = drawn(vec![part("a", "s", "a.rs"), part("b", "s", "b.rs")], 0);
        assert_eq!(fig(&list, Use::Explains)["view"], "table");
        assert_eq!(fig(&list, Use::Played)["view"], "table");
    }

    #[test]
    fn one_file_for_every_part_is_named_once() {
        let plan = drawn(
            vec![
                part("a", "s", "p.plan.json#/nodes/0"),
                part("b", "s", "p.plan.json#/nodes/1"),
            ],
            1,
        );
        let f = fig(&plan, Use::Explains);
        assert_eq!(f["file"], "p.plan.json");
        assert_eq!(f["file_url"], "https://x/p.plan.json");
        // A part without a file of its own keeps the file from being the figure's.
        let some = drawn(vec![part("a", "s", "a.rs"), part("b", "s", "")], 1);
        assert_eq!(fig(&some, Use::Explains)["file"], "");
    }

    #[test]
    fn every_figure_offers_every_view() {
        let f = fig(&drawn(vec![], 0), Use::Explains);
        assert_eq!(f["views"], json!(VIEWS));
        assert_eq!(f["status"], "");
        assert_eq!(src("arch-x", "en"), "gen/graph/arch-x.en.json");
    }

    #[test]
    fn the_table_has_a_row_a_part_and_only_the_columns_that_say_something() {
        let mut one = json!({"id": "a", "sub": "A", "status": "proposed", "source": "src/a.rs",
            "source_url": "https://x/src/a.rs", "algorithm": "kahn",
            "algorithm_url": "https://y/kahn"});
        let two = json!({"id": "b", "sub": "B", "status": "implemented", "source": "",
            "source_url": ""});
        let wire = |name: Option<&str>| {
            let mut e = json!({"id": "a->b", "from": "a", "to": "b", "outcome": "met",
                "to_label": "B"});
            if let Some(n) = name {
                e["outcome_name"] = json!(n);
            }
            e
        };
        let of = |g: &Value| parts_table(g, &fig(g, Use::Explains), |k| k.to_string());
        let t = of(&json!({"nodes": [one, two], "edges": [wire(None)]}));
        let keys = |t: &Value| -> Vec<String> {
            let all = t["columns"].as_array().unwrap();
            all.iter()
                .map(|c| c["key"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(keys(&t), ["part", "to", "status", "source", "algorithm"]);
        let cells = &t["rows"][0]["cells"];
        assert_eq!(cells[0]["act"], "locate");
        assert_eq!(cells[1]["ties"][0]["says"], "met");
        assert_eq!(cells[2]["text"], "<proposed>");
        assert_eq!(cells[3]["text"], "a.rs");
        assert_eq!(cells[4]["data"], json!({"algorithm": "kahn"}));
        assert!(t["rows"][1]["cells"][3].get("href").is_none());
        assert!(t["rows"][1]["cells"][4].get("data").is_none());
        // One part with one file: the figure's head says both, and the table only the connections.
        one["algorithm_url"] = json!("");
        let bare = of(&json!({"nodes": [one], "edges": [wire(Some("Met"))]}));
        assert_eq!(keys(&bare), ["part", "to"]);
        assert_eq!(bare["rows"][0]["cells"][1]["ties"][0]["says"], "Met");
    }

    /// The lines of `text` that name or project a graph past the trait, comments aside.
    fn past(name: &str, text: &str) -> Vec<String> {
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim_start().starts_with("//"))
            .filter(|(_, l)| l.contains("gen/graph/") || l.contains("graph::project("))
            .map(|(i, l)| format!("xtask/src/{name}:{}: {}", i + 1, l.trim()))
            .collect()
    }

    /// Rule project.composition-is-one-component: a page model that writes or names a projection
    /// past the trait would give the component a figure without its views, counts and status.
    #[test]
    fn no_projection_is_named_past_the_trait() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            if name.ends_with(".rs") && name != "topology.rs" {
                let text = std::fs::read_to_string(dir.join(&name)).unwrap();
                found.extend(past(&name, &text));
            }
        }
        assert!(
            found.is_empty(),
            "named past topology::Topology:\n  {}",
            found.join("\n  ")
        );
    }

    /// The check above, proven against the lines it must refuse and the comment it must not.
    #[test]
    fn the_check_refuses_a_projection_written_by_hand() {
        let text = concat!(
            "    // a comment may say site/static/gen/graph/x.json\n",
            "    out.write(root, &format!(\"site/static/gen/graph/x.{lang}.json\"), &v)?;\n",
            "    let g = gf_model::graph::project(&plan, &d, &s, |k| k.into());\n",
        );
        let found = past("x.rs", text);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("xtask/src/x.rs:2: out.write"));
        assert!(found[1].starts_with("xtask/src/x.rs:3: let g"));
    }
}
