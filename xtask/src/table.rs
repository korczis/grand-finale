//! The one table of the site (rule project.tables-are-one-component): every grid of facts a page
//! shows is a model built here and drawn by `site/templates/gf/parts/table.html`, which the
//! component gfTable (`site/static/js/gf-table.js`) sorts, searches and filters. What the reader can
//! do is derived from the data, never chosen per page: a column whose values all agree sorts
//! nothing, a table short enough to see at once gets no search, and a column with a few values
//! repeated over its rows gets a filter.

use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// From this many rows on, a table offers its search box, its filters and its count.
pub const TOOLS_FROM: usize = 8;
/// A column offers a filter when it holds at least two and at most this many values.
pub const FACETS_UP_TO: usize = 6;

/// How a column's cells are drawn and compared.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Text,
    Number,
    Link,
    Badge,
    Code,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Number => "number",
            Kind::Link => "link",
            Kind::Badge => "badge",
            Kind::Code => "code",
        }
    }
}

/// One cell: what it says, where it leads and the key it sorts by.
#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub text: String,
    pub href: Option<String>,
    pub number: Option<f64>,
    /// A `data-*` attribute the page's tests and scripts find the cell by.
    pub data: Option<(String, String)>,
    /// The key under which a verification report fills this cell after the site is tested.
    pub fill: Option<String>,
}

impl Cell {
    /// A text that stands until `cargo xtask verify publish` puts the result of `key` there.
    pub fn filled(text: impl Into<String>, key: impl Into<String>) -> Self {
        Cell {
            fill: Some(key.into()),
            ..Cell::text(text)
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Cell {
            text: text.into(),
            ..Cell::default()
        }
    }

    /// A link; `href` is relative to the site, absolute, or a fragment of this page.
    pub fn link(text: impl Into<String>, href: impl Into<String>) -> Self {
        Cell {
            href: Some(href.into()),
            ..Cell::text(text)
        }
    }

    /// A count; it leads to `href` unless it is zero, which has nothing to lead to.
    pub fn number(n: usize, href: Option<String>) -> Self {
        Cell {
            text: n.to_string(),
            href: href.filter(|_| n > 0),
            number: Some(n as f64),
            ..Cell::default()
        }
    }

    pub fn data(mut self, name: &str, value: impl Into<String>) -> Self {
        self.data = Some((name.into(), value.into()));
        self
    }
}

/// A row's cells, the `data-*` attribute that names it to a script, if any, and the id a link leads to.
type Row = (Vec<Cell>, Option<(String, String)>, Option<String>);

/// A table under construction: its columns in order, then its rows.
pub struct Table {
    id: String,
    caption: String,
    columns: Vec<(String, String, Kind)>,
    rows: Vec<Row>,
}

impl Table {
    /// `id` names the table in the page's address (`?<id>-q=`), so it is unique on its page.
    pub fn new(id: &str, caption: impl Into<String>) -> Self {
        assert!(
            !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "a table id is a plain word: '{id}'"
        );
        Table {
            id: id.into(),
            caption: caption.into(),
            columns: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// A column; the first one names its row (`<th scope="row">`) and stays in view on a phone.
    pub fn column(mut self, key: &str, label: impl Into<String>, kind: Kind) -> Self {
        assert!(
            self.columns.iter().all(|(k, _, _)| k != key),
            "table '{}': the column '{key}' twice",
            self.id
        );
        self.columns.push((key.into(), label.into(), kind));
        self
    }

    /// A row of cells in the order of the columns, with an optional `data-*` attribute.
    pub fn row(&mut self, cells: Vec<Cell>, data: Option<(&str, String)>) {
        assert_eq!(
            cells.len(),
            self.columns.len(),
            "table '{}': a row of {} cells under {} columns",
            self.id,
            cells.len(),
            self.columns.len()
        );
        self.rows
            .push((cells, data.map(|(k, v)| (k.to_string(), v)), None));
    }

    /// A row with an id of its own, so that another page can link to it.
    pub fn row_at(&mut self, id: String, cells: Vec<Cell>, data: Option<(&str, String)>) {
        self.row(cells, data);
        self.rows.last_mut().expect("just added").2 = Some(id);
    }

    /// What the template reads.
    pub fn json(&self) -> Value {
        let tools = self.rows.len() >= TOOLS_FROM;
        let columns: Vec<Value> = self
            .columns
            .iter()
            .enumerate()
            .map(|(i, (key, label, kind))| {
                let values: BTreeSet<&str> = self
                    .rows
                    .iter()
                    .map(|(cells, _, _)| cells[i].text.as_str())
                    .collect();
                let facets = tools
                    && matches!(kind, Kind::Text | Kind::Badge)
                    && (2..=FACETS_UP_TO).contains(&values.len())
                    && values.len() < self.rows.len();
                json!({
                    "key": key,
                    "label": label,
                    "kind": kind.name(),
                    "align": if *kind == Kind::Number { "end" } else { "start" },
                    // A cell filled later may differ by then.
                    "sortable": values.len() > 1 || self.rows.iter().any(|(c, _, _)| c[i].fill.is_some()),
                    "facets": if facets { values.iter().collect::<Vec<_>>() } else { vec![] },
                })
            })
            .collect();
        let rows: Vec<Value> = self
            .rows
            .iter()
            .map(|(cells, data, id)| {
                let cells: Vec<Value> = cells
                    .iter()
                    .zip(&self.columns)
                    .map(|(c, (key, _, kind))| {
                        let mut v = Map::new();
                        v.insert("key".into(), json!(key));
                        v.insert("kind".into(), json!(kind.name()));
                        v.insert("text".into(), json!(c.text));
                        v.insert(
                            "sort".into(),
                            json!(match c.number {
                                Some(n) => n.to_string(),
                                None => c.text.to_lowercase(),
                            }),
                        );
                        v.insert("zero".into(), json!(c.number == Some(0.0)));
                        if let Some(h) = &c.href {
                            v.insert("href".into(), json!(h));
                            // A fragment or another site is linked as it is; the rest under the base.
                            let away = h.starts_with('#') || h.starts_with("https://");
                            v.insert("away".into(), json!(away));
                        }
                        if let Some((k, d)) = &c.data {
                            v.insert("data".into(), json!({ k: d }));
                        }
                        if let Some(key) = &c.fill {
                            v.insert("fill".into(), json!(key));
                        }
                        Value::Object(v)
                    })
                    .collect();
                let mut row = json!({ "cells": cells });
                if let Some((k, d)) = data {
                    row["data"] = json!({ k: d });
                }
                if let Some(id) = id {
                    row["id"] = json!(id);
                }
                row
            })
            .collect();
        json!({"id": self.id, "caption": self.caption, "tools": tools,
               "columns": columns, "rows": rows})
    }
}

/// Whether a page's value is a table this module built.
pub fn is_table(v: &Value) -> bool {
    v.get("columns").is_some_and(Value::is_array) && v.get("rows").is_some_and(Value::is_array)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: usize) -> Value {
        let mut t = Table::new("t", "Caption")
            .column("name", "Name", Kind::Link)
            .column("kind", "Kind", Kind::Badge)
            .column("n", "Count", Kind::Number)
            .column("same", "Same", Kind::Text);
        for i in 0..rows {
            t.row(
                vec![
                    Cell::link(format!("Row {i}"), format!("r/{i}/")),
                    Cell::text(if i % 2 == 0 { "even" } else { "odd" }),
                    Cell::number(i, Some(format!("r/{i}/#n"))).data("surface", "n"),
                    Cell::text("one"),
                ],
                Some(("row", format!("r{i}"))),
            );
        }
        t.json()
    }

    #[test]
    fn what_the_reader_can_do_is_derived_from_the_data() {
        let small = table(3);
        assert_eq!(small["tools"], false, "three rows are seen at once");
        assert_eq!(
            small["columns"][1]["facets"],
            json!([]),
            "no tools, no filter"
        );
        let big = table(TOOLS_FROM);
        assert_eq!(big["tools"], true);
        assert_eq!(big["columns"][1]["facets"], json!(["even", "odd"]));
        assert_eq!(big["columns"][0]["facets"], json!([]), "every name differs");
        assert_eq!(
            big["columns"][2]["facets"],
            json!([]),
            "a count is sorted, not filtered"
        );
        assert_eq!(
            big["columns"][3]["sortable"], false,
            "one value sorts nothing"
        );
        assert_eq!(big["columns"][2]["align"], "end");
        assert!(is_table(&big));
        assert!(!is_table(&json!({"rows": []})));
        assert_eq!(big["columns"][0]["align"], "start");
    }

    #[test]
    fn a_zero_leads_nowhere_and_numbers_sort_as_numbers() {
        let t = table(3);
        let zero = &t["rows"][0]["cells"][2];
        assert_eq!(zero["zero"], true);
        assert!(zero.get("href").is_none(), "{zero}");
        let two = &t["rows"][2]["cells"][2];
        assert_eq!(two["href"], "r/2/#n");
        assert_eq!(two["sort"], "2");
        assert_eq!(two["data"], json!({"surface": "n"}));
        assert_eq!(
            two["away"], false,
            "a page of the site is linked under the base"
        );
        assert_eq!(t["rows"][1]["cells"][0]["sort"], "row 1");
        assert_eq!(t["rows"][1]["data"], json!({"row": "r1"}));
    }

    #[test]
    #[should_panic(expected = "a row of 1 cells under 2 columns")]
    fn a_row_fills_every_column() {
        let mut t = Table::new("t", "c")
            .column("a", "A", Kind::Text)
            .column("b", "B", Kind::Text);
        t.row(vec![Cell::text("x")], None);
    }

    #[test]
    #[should_panic(expected = "the column 'a' twice")]
    fn a_column_is_named_once() {
        let _ = Table::new("t", "c")
            .column("a", "A", Kind::Text)
            .column("a", "B", Kind::Text);
    }

    #[test]
    #[should_panic(expected = "a table id is a plain word")]
    fn an_id_is_a_plain_word() {
        let _ = Table::new("a b", "c");
    }
}
