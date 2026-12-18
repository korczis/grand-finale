//! The glossary: one definition per term, a link at the term's first use on a technical page, and
//! the pages that use it. A term no page uses, a word form that could mean two terms and a
//! repeated definition are refused.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlossaryFile {
    pub term: Vec<Term>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub id: String,
    pub group: String,
    pub cs: TermText,
    pub en: TermText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TermText {
    pub name: String,
    pub definition: String,
    /// The word forms that stand for the term in running text, in lower case.
    pub forms: Vec<String>,
}

impl Term {
    pub fn get(&self, lang: &str) -> &TermText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

/// One page's text, linked as it is read: each term links once, at its first use.
pub struct Linker<'a> {
    /// The glossary's address on the site, ending in a slash.
    address: String,
    forms: Vec<(Vec<char>, &'a str)>,
    pub used: BTreeSet<&'a str>,
}

impl<'a> Linker<'a> {
    /// `base_url` and `path` give the glossary's address; links keep to the serving host.
    pub fn new(terms: &'a [Term], lang: &str, base_url: &str, path: &str) -> Self {
        let mut forms: Vec<(Vec<char>, &str)> = terms
            .iter()
            .flat_map(|t| {
                let id = t.id.as_str();
                t.get(lang)
                    .forms
                    .iter()
                    .map(move |f| (f.chars().collect(), id))
            })
            .collect();
        // The longest form wins, so "plan digest" is never read as "plan".
        forms.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        Linker {
            address: format!(
                "/{}{path}",
                base_url.splitn(4, '/').nth(3).unwrap_or_default()
            ),
            forms,
            used: BTreeSet::new(),
        }
    }

    /// Markdown with the first use of each term linked. Code, links and headings stay as written.
    pub fn link(&mut self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let lower: Vec<char> = chars
            .iter()
            .map(|c| c.to_lowercase().next().unwrap_or(*c))
            .collect();
        let word = |i: usize| chars[i].is_alphanumeric() || matches!(chars[i], '_' | '-');
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            let line_start = i == 0 || chars[i - 1] == '\n';
            let skip_to = match chars[i] {
                '`' => until(&chars, i + 1, '`'),
                '[' => link_end(&chars, i),
                '#' if line_start => until(&chars, i, '\n'),
                _ => None,
            };
            if let Some(end) = skip_to {
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
            if word(i) && (i == 0 || !word(i - 1)) {
                let hit = self.forms.iter().find(|(f, _)| {
                    let end = i + f.len();
                    lower[i..].starts_with(f) && (end == chars.len() || !word(end))
                });
                if let Some((f, id)) = hit {
                    let found: String = chars[i..i + f.len()].iter().collect();
                    if self.used.insert(id) {
                        out.push_str(&format!("[{found}]({}#{id})", self.address));
                    } else {
                        out.push_str(&found);
                    }
                    i += f.len();
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }
}

impl Linker<'_> {
    /// Links the strings `path` leads to inside `value`; `*` is every item of a list.
    pub fn link_value(&mut self, value: &mut serde_json::Value, path: &[&str]) {
        match (path.split_first(), value) {
            (None, serde_json::Value::String(text)) => *text = self.link(text),
            (Some((&"*", rest)), serde_json::Value::Array(items)) => {
                for item in items {
                    self.link_value(item, rest);
                }
            }
            (Some((key, rest)), value) => {
                if let Some(v) = value.get_mut(*key) {
                    self.link_value(v, rest);
                }
            }
            _ => {}
        }
    }
}

/// The index after the next `end` from `from`, if there is one.
fn until(chars: &[char], from: usize, end: char) -> Option<usize> {
    chars[from..]
        .iter()
        .position(|c| *c == end)
        .map(|n| from + n + 1)
}

/// The index after a Markdown link that starts at `from`, if one does.
fn link_end(chars: &[char], from: usize) -> Option<usize> {
    let close = until(chars, from, ']')?;
    (chars.get(close) == Some(&'(')).then(|| until(chars, close, ')'))?
}

/// What is wrong with the terms themselves.
pub fn problems(terms: &[Term]) -> Vec<String> {
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    for t in terms {
        if !ids.insert(&t.id) {
            out.push(format!("glossary: the term '{}' is defined twice", t.id));
        }
    }
    for lang in ["cs", "en"] {
        let mut forms: BTreeMap<&str, &str> = BTreeMap::new();
        let mut definitions: BTreeMap<String, &str> = BTreeMap::new();
        for t in terms {
            let x = t.get(lang);
            if x.name.trim().is_empty() || x.definition.trim().is_empty() || x.forms.is_empty() {
                out.push(format!(
                    "glossary '{}' ({lang}) needs a name, a definition and a word form",
                    t.id
                ));
            }
            if let Some(prev) = definitions.insert(x.definition.trim().to_lowercase(), &t.id) {
                out.push(format!(
                    "glossary '{}' and '{prev}' ({lang}) have the same definition",
                    t.id
                ));
            }
            for f in &x.forms {
                if f.is_empty() || *f != f.to_lowercase() {
                    out.push(format!(
                        "glossary '{}' ({lang}): the form '{f}' must be lower case",
                        t.id
                    ));
                }
                if let Some(prev) = forms.insert(f, &t.id) {
                    out.push(format!(
                        "glossary '{}' and '{prev}' ({lang}) share the form '{f}'",
                        t.id
                    ));
                }
            }
        }
    }
    out
}

/// The terms of one language that no page links, given the ids that some page does.
pub fn unused(terms: &[Term], lang: &str, used: &BTreeSet<String>) -> Vec<String> {
    terms
        .iter()
        .filter(|t| !used.contains(&t.id))
        .map(|t| format!("glossary '{}' ({lang}): no page uses the term", t.id))
        .collect()
}

/// The tables of docs/cs/slovnik.md, between its markers, from the same definitions.
pub fn document(current: &str, terms: &[Term]) -> Result<String, String> {
    let mut out = current.to_string();
    let groups: BTreeSet<&str> = terms.iter().map(|t| t.group.as_str()).collect();
    for group in groups {
        let (open, close) = (
            format!("<!-- glossary:begin {group} (generated from registry/glossary.toml) -->"),
            format!("<!-- glossary:end {group} -->"),
        );
        let start = out
            .find(&open)
            .ok_or_else(|| format!("docs/cs/slovnik.md: no region for the group '{group}'"))?
            + open.len();
        let end = out[start..]
            .find(&close)
            .ok_or_else(|| format!("docs/cs/slovnik.md: the region '{group}' does not end"))?
            + start;
        let mut table = String::from("\n| Česky | Anglicky | Definice |\n|---|---|---|\n");
        for t in terms.iter().filter(|t| t.group == group) {
            table.push_str(&format!(
                "| {} | {} | {} |\n",
                t.cs.name, t.en.name, t.cs.definition
            ));
        }
        out.replace_range(start..end, &table);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(id: &str, definition: &str, forms: &[&str]) -> Term {
        let text = || TermText {
            name: id.into(),
            definition: definition.into(),
            forms: forms.iter().map(|f| f.to_string()).collect(),
        };
        Term {
            id: id.into(),
            group: "plan".into(),
            cs: text(),
            en: text(),
        }
    }

    fn terms() -> Vec<Term> {
        vec![
            term("plan", "a graph", &["plan", "plán", "plánu"]),
            term("plan-digest", "a hash", &["plan digest"]),
        ]
    }

    fn linker<'a>(terms: &'a [Term], lang: &str) -> Linker<'a> {
        let path = if lang == "cs" {
            "slovnik/"
        } else {
            "en/glossary/"
        };
        Linker::new(terms, lang, "https://example.org/gf/", path)
    }

    #[test]
    fn only_the_named_strings_of_a_page_are_linked() {
        let t = terms();
        let mut l = linker(&t, "en");
        let mut v = serde_json::json!([{"a": "a plan", "q": "a plan?"}, {"a": 1}]);
        l.link_value(&mut v, &["*", "a"]);
        assert_eq!(v[0]["a"], "a [plan](/gf/en/glossary/#plan)");
        assert_eq!(v[0]["q"], "a plan?");
        assert_eq!(v[1]["a"], 1);
        l.link_value(&mut v, &["missing"]);
    }

    #[test]
    fn a_term_links_once_and_the_longest_form_wins() {
        let t = terms();
        let mut l = linker(&t, "en");
        assert_eq!(
            l.link("The plan digest covers the Plan; a plan may change."),
            "The [plan digest](/gf/en/glossary/#plan-digest) covers the \
             [Plan](/gf/en/glossary/#plan); a plan may change."
        );
        assert_eq!(l.link("The plan again."), "The plan again.");
        assert!(l.used.contains("plan") && l.used.contains("plan-digest"));
    }

    #[test]
    fn code_links_headings_and_parts_of_words_stay_as_written() {
        let t = terms();
        let mut l = linker(&t, "cs");
        let kept = "# plan\n`plan` [plan](x) plány re-plan plan_id";
        assert_eq!(l.link(kept), kept);
        assert!(l.used.is_empty());
        assert_eq!(l.link("Podle plánu."), "Podle [plánu](/gf/slovnik/#plan).");
        let mut open = linker(&t, "cs");
        assert_eq!(open.link("[plan] `x"), "[[plan](/gf/slovnik/#plan)] `x");
    }

    #[test]
    fn a_doubtful_glossary_is_refused() {
        assert!(problems(&terms()).is_empty());
        let mut bad = terms();
        bad.push(term("plan", "A graph", &["plan", "Big"]));
        bad.push(term("empty", " ", &[]));
        let found = problems(&bad).join("; ");
        for want in [
            "the term 'plan' is defined twice",
            "(cs) have the same definition",
            "share the form 'plan'",
            "the form 'Big' must be lower case",
            "glossary 'empty' (en) needs a name, a definition and a word form",
        ] {
            assert!(found.contains(want), "{want}: {found}");
        }
        let used = BTreeSet::from(["plan".to_string()]);
        assert_eq!(
            unused(&terms(), "cs", &used),
            ["glossary 'plan-digest' (cs): no page uses the term"]
        );
    }

    #[test]
    fn the_czech_document_carries_the_same_definitions() {
        let region = "<!-- glossary:begin plan (generated from registry/glossary.toml) -->\
                      old<!-- glossary:end plan -->";
        let doc = document(&format!("# S\n{region}\nkept"), &terms()).expect("document");
        assert!(doc.contains("| plan | plan | a graph |\n| plan-digest |"));
        assert!(!doc.contains("old") && doc.ends_with("kept"));
        assert!(document("# S", &terms()).unwrap_err().contains("no region"));
        let open = region.split("old").next().expect("open");
        assert!(document(open, &terms())
            .unwrap_err()
            .contains("does not end"));
    }
}
