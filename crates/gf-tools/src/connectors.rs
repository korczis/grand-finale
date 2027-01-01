//! The connectors module's answers: the engine's own connector contract (ADR 0018) with the page of
//! each connector beside it. Nothing here connects anywhere.

use crate::{lang, list, picked, text, Answer, Context, End};
use serde_json::{json, Map, Value};

/// A connector with what a person calls it and where to set it up.
fn with_page(mut c: Value, pages: &[Value]) -> Value {
    let page = pages.iter().find(|p| p["id"] == c["id"]);
    if let (Some(about), Some(page)) = (c.as_object_mut(), page) {
        about.extend(picked(page, &[("title", "title"), ("url", "url")]));
    }
    c
}

fn index(lang: &str) -> String {
    format!("api/v1/{lang}/connectors/index.json")
}

pub fn list_connectors(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let [pages] = ctx.read([index(lang(args, ctx))])?;
    let pages = list(pages, "items")?;
    let mut all = (ctx.ask)("connectors", json!({}))?;
    let fits = |c: &&Value, name: &str| {
        let wanted = text(args, name);
        wanted.is_empty() || c[name] == wanted
    };
    let wanted = list(&all, "connectors")?.iter();
    let wanted = wanted.filter(|c| fits(c, "direction") && fits(c, "state"));
    let wanted: Vec<Value> = wanted.map(|c| with_page(c.clone(), pages)).collect();
    all["count"] = wanted.len().into();
    all["connectors"] = wanted.into();
    Ok(all)
}

pub fn describe_connector(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let name = text(args, "connector");
    let all = (ctx.ask)("connectors", json!({}))?;
    let named = |c: &&Value| {
        let mut aliases = c["aliases"].as_array().into_iter().flatten();
        c["id"] == name || aliases.any(|a| a == name)
    };
    let Some(known) = list(&all, "connectors")?.iter().find(named) else {
        let why = format!("there is no connector '{name}'; list_connectors names them all");
        return Err(End::Refused(why));
    };
    let index = index(lang(args, ctx));
    let (pages, example) = if known["state"] == "built" {
        let binding = format!(
            "gen/bindings/{}.json",
            text(known.as_object().unwrap(), "id")
        );
        let [pages, example] = ctx.read([index, binding])?;
        (pages, example.clone())
    } else {
        let [pages] = ctx.read([index])?;
        (pages, Value::Null)
    };
    let about = (ctx.ask)("connector", json!({"id": known["id"]}))?;
    let mut out = with_page(about, list(pages, "items")?);
    out["example"] = example;
    Ok(out)
}
