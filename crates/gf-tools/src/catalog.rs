//! The catalog module's answers: the site's published entries, in either language.

use crate::{lang, list, text, Answer, Context, End};
use serde_json::{json, Map, Value};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// A text without letter case and accents, which do not matter when searching.
fn plain(s: &str) -> String {
    let bare: String = s.nfd().filter(|c| !is_combining_mark(*c)).collect();
    bare.to_lowercase()
}

pub fn list_entities(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let (kind, lang) = (text(args, "kind"), lang(args, ctx));
    let [index] = ctx.read([format!("api/v1/{lang}/{kind}/index.json")])?;
    let items = list(index, "items")?;
    Ok(json!({"kind": kind, "lang": lang, "count": index["count"], "items": items}))
}

pub fn get_entity(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let (kind, id, lang) = (text(args, "kind"), text(args, "id"), lang(args, ctx));
    let [index] = ctx.read([format!("api/v1/{lang}/{kind}/index.json")])?;
    if !list(index, "items")?.iter().any(|i| i["id"] == id) {
        let why = format!("there is no '{id}' among {kind}; list_entities gives their ids");
        return Err(End::Refused(why));
    }
    let [entry] = ctx.read([format!("api/v1/{lang}/{kind}/{id}.json")])?;
    Ok(entry.clone())
}

/// Every entry that has each word of the query; those with all of them in the title come first.
pub fn search_site(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let (query, kind, lang) = (text(args, "query"), text(args, "kind"), lang(args, ctx));
    let [index] = ctx.read([format!("api/v1/{lang}/index.json")])?;
    let sought = plain(query);
    // A byte order mark at the start of a pasted text is a space, as a browser reads it.
    let space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let words: Vec<&str> = sought.split(space).filter(|w| !w.is_empty()).collect();
    let all_in = |s: &str| words.iter().all(|w| s.contains(w));
    let (mut first, mut rest) = (Vec::new(), Vec::new());
    for i in list(index, "items")? {
        let of = |name: &str| i[name].as_str().unwrap_or_default();
        let whole = format!("{} {} {}", of("title"), of("description"), of("id"));
        if (kind.is_empty() || of("kind") == kind) && all_in(&plain(&whole)) {
            let titled = all_in(&plain(of("title")));
            if titled { &mut first } else { &mut rest }.push(i);
        }
    }
    let count = first.len() + rest.len();
    let limit = args.get("limit").and_then(Value::as_u64);
    let limit = limit.map_or(count, |n| usize::try_from(n).unwrap_or(count));
    let items: Vec<&Value> = first.into_iter().chain(rest).take(limit).collect();
    Ok(json!({"query": query, "lang": lang, "count": count, "items": items}))
}

/// The API's own description, the very file the site publishes.
pub fn describe_api(_: &Map<String, Value>, ctx: &Context) -> Answer {
    let [doc] = ctx.read(["api/v1/openapi.json".into()])?;
    Ok(doc.clone())
}
