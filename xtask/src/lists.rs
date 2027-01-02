//! The one list of the site (rule project.lists-are-one-component): every index of pages is drawn
//! by `site/templates/gf/parts/collection.html` as cards or as the one table. This builds that
//! table from the items the page already carries, so a card and its row never disagree. A column
//! stands only where an item has something to say in it.

use super::{Ctx, Page};
use crate::table::{Cell, Kind, Table};
use serde_json::{json, Value};

/// The templates that draw a page's index with the one list.
pub const TEMPLATES: [&str; 6] = [
    "gf/academy-index.html",
    "gf/catalog.html",
    "gf/connector-facet.html",
    "gf/list.html",
    "gf/simulate.html",
    "gf/topic.html",
];

/// What an item may say about itself besides its name: the column's key, the item's field and how
/// the column is drawn.
const SAYS: [(&str, &str, Kind); 4] = [
    ("state", "state_label", Kind::Badge),
    ("status", "status_label", Kind::Badge),
    ("role", "role_label", Kind::Badge),
    ("minutes", "minutes", Kind::Number),
];

/// The table of `items`, or of `groups` of them in the order the page shows them.
pub fn table(
    caption: &str,
    items: &Value,
    groups: Option<&Value>,
    word: impl Fn(&str) -> String,
) -> Value {
    let none = Vec::new();
    let mut all: Vec<(String, &Value)> = Vec::new();
    match groups.and_then(Value::as_array) {
        Some(groups) => {
            for g in groups {
                let name = g["title"].as_str().unwrap_or_default();
                let of = g["items"].as_array().unwrap_or(&none);
                all.extend(of.iter().map(|i| (name.to_string(), i)));
            }
        }
        None => {
            let of = items.as_array().unwrap_or(&none);
            all.extend(of.iter().map(|i| (String::new(), i)));
        }
    }
    let said: Vec<_> = SAYS
        .iter()
        .filter(|(_, field, _)| all.iter().any(|(_, i)| !i[*field].is_null()))
        .collect();
    let mut t = Table::new("list", caption).column("name", word("list_col_name"), Kind::Link);
    if groups.is_some() {
        t = t.column("group", word("list_col_group"), Kind::Badge);
    }
    for (key, _, kind) in &said {
        t = t.column(key, word(&format!("list_col_{key}")), *kind);
    }
    t = t.column("about", word("list_col_about"), Kind::Prose);
    for (group, i) in all {
        let text = |field: &str| i[field].as_str().unwrap_or_default().to_string();
        let mut cells = vec![Cell::link(text("title"), text("path"))];
        if groups.is_some() {
            cells.push(Cell::text(group));
        }
        for (_, field, kind) in &said {
            cells.push(match kind {
                Kind::Number => Cell::number(i[*field].as_u64().unwrap_or(0) as usize, None),
                _ => Cell::text(text(field)),
            });
        }
        cells.push(Cell::text(text("description")));
        t.row(cells, Some(("item", text("path"))));
    }
    t.json()
}

/// Gives every page drawn with the one list its table, as one line of JSON: a table of its own in the
/// front matter would take a line a field of every cell.
pub fn place(ctx: &Ctx, pages: &mut [Page]) {
    for p in pages.iter_mut() {
        if !TEMPLATES.contains(&p.template) {
            continue;
        }
        let items = p.extra.get("items").cloned().unwrap_or(json!([]));
        let word = |k: &str| ctx.reg.ui(&p.lang, k);
        let t = table(&p.title, &items, p.extra.get("groups"), word);
        p.extra.insert("list_table".into(), json!(t.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn keys(t: &Value) -> Vec<&str> {
        let all = t["columns"].as_array().unwrap();
        all.iter().map(|c| c["key"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_column_stands_only_where_an_item_says_something() {
        let items = json!([
            {"title": "A", "path": "a/", "description": "First.", "minutes": 5},
            {"title": "B", "path": "b/", "description": "Second.", "status_label": "Simulated"},
        ]);
        let t = table("Things", &items, None, |k| k.to_string());
        assert_eq!(keys(&t), ["name", "status", "minutes", "about"]);
        assert_eq!(t["rows"][0]["cells"][0]["href"], "a/");
        assert_eq!(t["rows"][0]["cells"][1]["text"], "");
        assert_eq!(t["rows"][0]["cells"][2]["text"], "5");
        assert_eq!(t["rows"][1]["data"], json!({"item": "b/"}));
        assert_eq!(t["tools"], false, "two rows are seen at once");
    }

    #[test]
    fn the_rows_follow_the_groups_of_the_page() {
        let groups = json!([
            {"title": "One", "items": [{"title": "A", "path": "a/", "description": "x"}]},
            {"title": "Two", "items": [{"title": "B", "path": "b/", "description": "y"}]},
        ]);
        let t = table("Things", &json!([]), Some(&groups), |k| k.to_string());
        assert_eq!(keys(&t), ["name", "group", "about"]);
        assert_eq!(t["rows"][1]["cells"][1]["text"], "Two");
    }

    /// The templates named here are the ones that draw the list, no more and no less.
    #[test]
    fn every_template_with_the_list_gets_its_table() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../site/templates/gf");
        let drawn: BTreeSet<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_file())
            .filter(|e| {
                let text = std::fs::read_to_string(e.path()).unwrap();
                text.contains("include \"gf/parts/collection.html\"")
            })
            .map(|e| format!("gf/{}", e.file_name().to_string_lossy()))
            .collect();
        let named: BTreeSet<String> = TEMPLATES.iter().map(|t| t.to_string()).collect();
        assert_eq!(drawn, named);
    }
}
