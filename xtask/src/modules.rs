//! The connector modules: one folder per connector under `modules/connectors/<id>/`, found by
//! walking it and never listed by hand (ADR 0001, ADR 0026).
//!
//! `module.toml` says what the connector is, in both languages (read by `connectors.rs`).
//! `config.toml` holds its settings, what its rules may refuse and the cases they are tested with,
//! and `rules.rhai` the rules; the `shared` folder holds what several connectors use. From them
//! this writes `crates/gf-connect/src/generated.rs`, so the engine, the command line, the browser
//! and the form on a connector's page read one source.

use crate::site::Connector;
use crate::util::Out;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

pub const DIR: &str = "modules/connectors";
pub const SHARED: &str = "shared";
const GENERATED: &str = "crates/gf-connect/src/generated.rs";

/// A label and its help, in one language.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub label: String,
    pub help: String,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Given only as a reference to the host's secret store.
    Secret,
    Text,
    /// Several values, separated by commas.
    List,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Secret => "secret",
            Kind::Text => "text",
            Kind::List => "list",
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub kind: Kind,
    #[serde(default = "yes")]
    pub required: bool,
    /// The setting in one English sentence, for the command line and the contract.
    pub about: String,
    #[serde(default)]
    pub example: Option<String>,
    pub cs: Words,
    pub en: Words,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    pub about: String,
    pub cs: String,
    pub en: String,
}

/// A configuration the rules are tested with, and the refusals they must give for it.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    pub refused: Vec<String>,
    /// Read by the crate's own test, which runs the case.
    #[serde(default, rename = "channels")]
    pub _channels: Vec<String>,
    #[serde(default, rename = "recipients")]
    pub _recipients: BTreeMap<String, String>,
    pub settings: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    version: u32,
    /// Settings taken from the shared folder, in the order they are asked for.
    #[serde(default)]
    uses: Vec<String>,
    /// Shared settings this connector does not insist on.
    #[serde(default)]
    optional: Vec<String>,
    #[serde(default)]
    setting: toml::Table,
    #[serde(default)]
    refusal: BTreeMap<String, Refusal>,
    #[serde(default)]
    case: Vec<Case>,
}

/// One connector's configuration, its shared settings filled in.
#[derive(Clone, Debug)]
pub struct Config {
    pub version: u32,
    pub settings: Vec<(String, Setting)>,
    pub refusals: BTreeMap<String, Refusal>,
    pub cases: Vec<Case>,
    pub rules: String,
}

pub struct Modules {
    pub shared_settings: BTreeMap<String, Setting>,
    pub refusals: BTreeMap<String, Refusal>,
    /// The connectors that have a configuration, by id.
    pub configs: BTreeMap<String, Config>,
}

/// The folders under `modules/connectors/`, in name order, the shared one left out.
pub fn folders(root: &Path) -> Result<Vec<String>, String> {
    let mut ids: Vec<String> = std::fs::read_dir(root.join(DIR))
        .map_err(|e| format!("{DIR}: {e}"))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|id| id != SHARED)
        .collect();
    ids.sort();
    Ok(ids)
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn config_file(root: &Path, id: &str) -> Result<ConfigFile, String> {
    let rel = format!("{DIR}/{id}/config.toml");
    toml::from_str(&read(root, &rel)?).map_err(|e| format!("{rel}: {e}"))
}

fn settings(id: &str, table: toml::Table) -> Result<Vec<(String, Setting)>, String> {
    table
        .into_iter()
        .map(|(name, v)| {
            let s = v
                .try_into::<Setting>()
                .map_err(|e| format!("{DIR}/{id}/config.toml: setting {name}: {e}"))?;
            Ok((name, s))
        })
        .collect()
}

pub fn load(root: &Path) -> Result<Modules, String> {
    let shared = config_file(root, SHARED)?;
    let mut m = Modules {
        shared_settings: settings(SHARED, shared.setting)?.into_iter().collect(),
        refusals: shared.refusal,
        configs: BTreeMap::new(),
    };
    for id in folders(root)? {
        let has = |f: &str| root.join(format!("{DIR}/{id}/{f}")).is_file();
        if !has("module.toml") {
            return Err(format!("{DIR}/{id}: a module has a module.toml"));
        }
        if has("config.toml") != has("rules.rhai") {
            return Err(format!(
                "{DIR}/{id}: config.toml and rules.rhai come together"
            ));
        }
        if has("config.toml") {
            let c = config(root, &m, &id)?;
            m.configs.insert(id, c);
        }
    }
    Ok(m)
}

fn config(root: &Path, m: &Modules, id: &str) -> Result<Config, String> {
    let at = |what: String| format!("{DIR}/{id}/config.toml: {what}");
    let f = config_file(root, id)?;
    if f.version == 0 {
        return Err(at("a configuration has a version from 1".into()));
    }
    let mut all = settings(id, f.setting)?;
    for name in &f.uses {
        let mut s = m
            .shared_settings
            .get(name)
            .cloned()
            .ok_or_else(|| at(format!("uses {name}, which {SHARED} does not have")))?;
        s.required = !f.optional.contains(name) && s.required;
        if all.iter().any(|(n, _)| n == name) {
            return Err(at(format!("{name} is both its own and a shared setting")));
        }
        all.push((name.clone(), s));
    }
    if let Some(n) = f.optional.iter().find(|n| !f.uses.contains(n)) {
        return Err(at(format!("optional names {n}, which it does not use")));
    }
    for (name, s) in &all {
        let words = [&s.about, &s.cs.label, &s.cs.help, &s.en.label, &s.en.help];
        if words.iter().any(|w| w.trim().is_empty()) {
            return Err(at(format!("{name} is worded in both languages")));
        }
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err(at(format!(
                "{name}: a setting's name is lower-case letters"
            )));
        }
    }
    let known = |c: &String| f.refusal.contains_key(c) || m.refusals.contains_key(c);
    if !f.case.iter().any(|c| c.refused.is_empty()) {
        return Err(at("one case shows a configuration its rules accept".into()));
    }
    for c in &f.case {
        if let Some(code) = c.refused.iter().find(|c| !known(c)) {
            return Err(at(format!("case {:?}: no refusal {code}", c.name)));
        }
        if let Some(s) = c
            .settings
            .keys()
            .find(|k| !all.iter().any(|(n, _)| n == *k))
        {
            return Err(at(format!("case {:?}: no setting {s}", c.name)));
        }
    }
    if let Some(code) = f.refusal.keys().find(|c| m.refusals.contains_key(*c)) {
        return Err(at(format!("{code} is already a shared refusal")));
    }
    if let Some(code) = f
        .refusal
        .keys()
        .find(|k| !f.case.iter().any(|c| c.refused.contains(k)))
    {
        return Err(at(format!("no case shows the refusal {code}")));
    }
    Ok(Config {
        version: f.version,
        settings: all,
        refusals: f.refusal,
        cases: f.case,
        rules: read(root, &format!("{DIR}/{id}/rules.rhai"))?,
    })
}

/// The name of a connector's settings in Rust.
fn constant(id: &str) -> String {
    id.to_ascii_uppercase().replace('-', "_")
}

fn refusals(list: &BTreeMap<String, Refusal>) -> String {
    let mut s = String::from("&[");
    for (code, r) in list {
        let _ = write!(
            s,
            "\n    Refusal {{ code: {code:?}, about: {:?} }},",
            r.about
        );
    }
    s + if list.is_empty() { "]" } else { "\n]" }
}

/// `crates/gf-connect/src/generated.rs`.
pub fn rust(m: &Modules) -> String {
    let mut s = String::from(
        "//! The connectors' settings, rules and refusals. Generated by `cargo xtask gen` from\n\
         //! `modules/connectors/`: edit a module's `config.toml` or `rules.rhai`, not this file.\n\n\
         use crate::descriptor::Field;\nuse crate::modules::{Module, Refusal};\n",
    );
    for (id, c) in &m.configs {
        let _ = write!(s, "\npub const {}: &[Field] = &[", constant(id));
        for (name, f) in &c.settings {
            let _ = write!(
                s,
                "\n    Field {{ name: {name:?}, required: {}, secret: {}, list: {}, about: {:?} }},",
                f.required,
                f.kind == Kind::Secret,
                f.kind == Kind::List,
                f.about
            );
        }
        s += if c.settings.is_empty() {
            "];\n"
        } else {
            "\n];\n"
        };
    }
    let _ = write!(
        s,
        "\n/// The rules every connector may call.\npub const SHARED_RULES: &str = include_str!(\"../../../{DIR}/{SHARED}/rules.rhai\");\n\
         \n/// What any connector's rules may refuse.\npub const REFUSALS: &[Refusal] = {};\n\
         \npub static MODULES: &[Module] = &[\n",
        refusals(&m.refusals)
    );
    for (id, c) in &m.configs {
        let own = refusals(&c.refusals).replace('\n', "\n    ");
        let _ = writeln!(
            s,
            "    Module {{ id: {id:?}, rules: include_str!(\"../../../{DIR}/{id}/rules.rhai\"), refusals: {own} }},"
        );
    }
    s + "];\n"
}

pub fn write(root: &Path, out: &mut Out) -> Result<(), String> {
    out.write(root, GENERATED, &rust(&load(root)?))
}

/// The README of a connector's folder: what it is, its settings, what its rules refuse and the
/// cases that prove it, all from the folder's own files. The signpost `readme-index.mjs` keeps at
/// the end is carried over.
pub fn readme(m: &Modules, c: &Connector, old: &str) -> String {
    let id = &c.id;
    let t = &c.en;
    let mut s = format!(
        "---\ntitle: {:?}\ndescription: {:?}\n---\n\n# {}\n\n{}\n\n\
         On the site: [English](https://ifever.dev/{}), [Czech](https://ifever.dev/{}).\n\n\
         Generated by `cargo xtask gen` from this folder's files; edit those, not this page.\n\n",
        id,
        t.description,
        t.name,
        t.what,
        c.path("en"),
        c.path("cs")
    );
    if let Some(f) = m.configs.get(id) {
        let _ = write!(s, "## Settings\n\nConfiguration version {}. ", f.version);
        if f.settings.is_empty() {
            s += "This connector has no settings of its own.\n";
        } else {
            s += "A secret is given only by its name in the host's store.\n\n\
                  | Setting | Kind | Required | What it is |\n|---|---|---|---|\n";
            for (name, v) in &f.settings {
                let need = if v.required { "yes" } else { "no" };
                let _ = writeln!(
                    s,
                    "| `{name}` | {} | {need} | {} |",
                    v.kind.name(),
                    v.en.help
                );
            }
        }
        s += "\n## Rules\n\n`rules.rhai` may only refuse, on top of what the contract refuses for every \
              connector.\n\n| Case | Verdict |\n|---|---|\n";
        for k in &f.cases {
            let why: Vec<&str> = k
                .refused
                .iter()
                .filter_map(|r| f.refusals.get(r).or_else(|| m.refusals.get(r)))
                .map(|r| r.en.as_str())
                .collect();
            let said = if why.is_empty() {
                "accepted".to_string()
            } else {
                format!("refused: {}", why.join(" "))
            };
            let _ = writeln!(s, "| {} | {said} |", k.name);
        }
        s += "\nEach case runs in `cargo test -p gf-connect --test modules`.\n\n";
    } else {
        s += "It is not built, so it has no settings or rules yet; they come with its adapter.\n\n";
    }
    s + old
        .find("<!-- readme-index:begin")
        .map_or("", |i| &old[i..])
}

/// Writes each folder's README, keeping its signpost.
pub fn readmes(
    root: &Path,
    m: &Modules,
    connectors: &[Connector],
    out: &mut Out,
) -> Result<(), String> {
    for c in connectors {
        let rel = format!("{DIR}/{}/README.md", c.id);
        let old = std::fs::read_to_string(root.join(&rel)).unwrap_or_default();
        out.write(root, &rel, &readme(m, c, &old))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    const MODULE: &str = "one/module.toml";
    const CONFIG: &str = "one/config.toml";
    const GOOD: &str = r#"
version = 1
uses = ["account"]
optional = ["account"]
[setting.room]
kind = "text"
about = "The room."
[setting.room.cs]
label = "Místnost"
help = "Která místnost."
[setting.room.en]
label = "Room"
help = "Which room."
[refusal.room_closed]
about = "the room is closed"
cs = "Zavřeno."
en = "Closed."
[[case]]
name = "open"
refused = []
settings = { room = "a" }
[[case]]
name = "closed"
refused = ["room_closed"]
settings = { room = "b" }
"#;

    /// The folder of one invented connector beside the real shared one, changed by `change`.
    fn planted(tag: &str, config: &str, change: impl FnOnce(&Path)) -> Result<Modules, String> {
        let root = std::env::temp_dir().join(format!("gf-modules-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join(DIR);
        std::fs::create_dir_all(dir.join("one")).unwrap();
        std::fs::create_dir_all(dir.join(SHARED)).unwrap();
        let shared = format!("{DIR}/{SHARED}/config.toml");
        std::fs::copy(Path::new(REPO).join(&shared), root.join(&shared)).unwrap();
        std::fs::write(dir.join(MODULE), "").unwrap();
        std::fs::write(dir.join(CONFIG), config).unwrap();
        std::fs::write(dir.join("one/rules.rhai"), "fn check(c) { [] }").unwrap();
        change(&dir);
        let loaded = load(&root);
        std::fs::remove_dir_all(&root).unwrap();
        loaded
    }

    #[test]
    fn a_folder_is_a_connector_and_its_settings_reach_the_code() {
        let m = planted("good", GOOD, |_| {}).unwrap();
        let c = &m.configs["one"];
        let names: Vec<_> = c
            .settings
            .iter()
            .map(|(n, s)| (n.as_str(), s.required))
            .collect();
        assert_eq!(names, [("room", true), ("account", false)]);
        let code = rust(&m);
        for said in [
            "pub const ONE:",
            "name: \"room\", required: true",
            "code: \"room_closed\"",
        ] {
            assert!(code.contains(said), "{said}");
        }
        let bare = planted("bare", GOOD, |d| {
            std::fs::remove_file(d.join(CONFIG)).unwrap();
            std::fs::remove_file(d.join("one/rules.rhai")).unwrap();
        });
        assert!(
            bare.unwrap().configs.is_empty(),
            "a pending connector has none"
        );
    }

    #[test]
    fn a_folder_that_does_not_hold_together_is_refused_with_its_reason() {
        let with = |a: &str, b: &str| {
            assert!(GOOD.contains(a), "{a}");
            GOOD.replacen(a, b, 1)
        };
        let own = "[setting.account]\nkind = \"text\"\nabout = \"x\"\ncs = { label = \"x\", help = \"x\" }\nen = { label = \"x\", help = \"x\" }\n[refusal.room_closed]";
        for (i, (config, why)) in [
            (with("version = 1", ""), "version from 1"),
            (
                with("uses = [\"account\"]", "uses = [\"nothing\"]"),
                "uses nothing",
            ),
            (
                with("[refusal.room_closed]", own),
                "both its own and a shared",
            ),
            (with("uses = [\"account\"]", ""), "optional names account"),
            (with("\"Which room.\"", "\" \""), "worded in both languages"),
            (with("kind = \"text\"", "kind = \"colour\""), "setting room"),
            (
                with("refused = []", "refused = [\"room_closed\"]"),
                "its rules accept",
            ),
            (
                with("refused = [\"room_closed\"]", "refused = [\"odd\"]"),
                "no refusal odd",
            ),
            (
                with("{ room = \"b\" }", "{ hall = \"b\" }"),
                "no setting hall",
            ),
            (
                with("refused = [\"room_closed\"]", "refused = []"),
                "no case shows",
            ),
            (
                GOOD.replace("room_closed", "prefix_long"),
                "already a shared refusal",
            ),
            (
                GOOD.replace("setting.room", "setting.Room")
                    .replace("room =", "Room ="),
                "lower-case",
            ),
            (with("version = 1", "version = \"one\""), "config.toml"),
        ]
        .into_iter()
        .enumerate()
        {
            let err = planted(&format!("bad{i}"), &config, |_| {})
                .err()
                .unwrap_or_default();
            assert!(err.contains(why), "{why}: {err:?}");
        }
        let gone = |f: &'static str| {
            let tag = f.replace(['/', '.'], "-");
            planted(&tag, GOOD, |d| std::fs::remove_file(d.join(f)).unwrap())
                .err()
                .unwrap()
        };
        assert!(gone(MODULE).contains("has a module.toml"));
        assert!(gone(CONFIG).contains("come together"));
        assert!(gone("shared/config.toml").contains("shared/config.toml"));
        assert!(folders(Path::new("/nowhere")).is_err());
    }

    #[test]
    fn a_readme_says_what_the_folder_holds_and_keeps_its_signpost() {
        let root = Path::new(REPO);
        let m = load(root).unwrap();
        let all = crate::site::load_connectors(root).unwrap();
        let of = |id: &str, old: &str| readme(&m, all.iter().find(|c| c.id == id).unwrap(), old);
        let built = of(
            "team-notification",
            "old words\n<!-- readme-index:begin x -->\nrows\n",
        );
        assert!(
            built.ends_with("<!-- readme-index:begin x -->\nrows\n")
                && !built.contains("old words")
        );
        assert!(built.contains("| `") && built.contains("refused: "));
        assert!(of("signed-webhook", "").contains("no settings of its own"));
        let pending = all.iter().find(|c| !m.configs.contains_key(&c.id)).unwrap();
        assert!(of(&pending.id, "").contains("It is not built"));
    }
}
