//! Code coverage of the instrumented test run, as cargo-llvm-cov exports it from one run:
//! Cobertura XML (lines, their hits, branches) and LLVM's JSON export (regions, functions, lines,
//! branches). Coverage says which code ran, never whether a test passed.

use super::Ratio;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The coverage of one source file. A metric the format did not measure is null.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct FileCoverage {
    /// Relative to the repository root.
    pub path: String,
    pub lines: Option<Ratio>,
    pub regions: Option<Ratio>,
    pub functions: Option<Ratio>,
    pub branches: Option<Ratio>,
    /// `[line, hits]` for every line the measurement counted, in line order.
    pub hits: Vec<[u64; 2]>,
}

/// A format coverage arrives in.
pub trait CoverageFormat {
    fn name(&self) -> &'static str;
    /// The files of the report, their paths made relative to `root`; a file outside it is left
    /// out (a dependency, the standard library).
    fn read(&self, text: &str, root: &Path) -> Result<Vec<FileCoverage>, String>;
}

/// `path` relative to `root`, or None when it lies outside. A relative path is taken as it is.
fn relative(path: &str, root: &Path) -> Option<String> {
    let p = Path::new(path);
    let rel = if p.is_absolute() {
        p.strip_prefix(root).ok()?
    } else {
        p
    };
    let s = rel.to_string_lossy().replace('\\', "/");
    let s = s.trim_start_matches("./").to_string();
    (!s.is_empty() && !s.starts_with("../")).then_some(s)
}

/// Cobertura XML: `<coverage>` with `<sources>` and `<class filename>` of `<line number hits>`.
pub struct Cobertura;

impl CoverageFormat for Cobertura {
    fn name(&self) -> &'static str {
        "cobertura"
    }

    fn read(&self, text: &str, root: &Path) -> Result<Vec<FileCoverage>, String> {
        // cargo-llvm-cov writes a DOCTYPE naming Cobertura's DTD; it is never fetched.
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let doc = roxmltree::Document::parse_with_options(text, options)
            .map_err(|e| format!("cobertura: {e}"))?;
        let top = doc.root_element();
        if !top.has_tag_name("coverage") {
            return Err(format!(
                "cobertura: the root element is <{}>, not <coverage>",
                top.tag_name().name()
            ));
        }
        let sources: Vec<&str> = top
            .descendants()
            .filter(|n| n.has_tag_name("source"))
            .filter_map(|n| n.text())
            .map(str::trim)
            .collect();
        let mut files: BTreeMap<String, FileCoverage> = BTreeMap::new();
        for class in top.descendants().filter(|n| n.has_tag_name("class")) {
            let name = class
                .attribute("filename")
                .ok_or("cobertura: a <class> without a filename")?;
            // A relative filename is relative to one of the sources.
            let absolute = if Path::new(name).is_absolute() {
                Some(name.to_string())
            } else {
                sources
                    .iter()
                    .map(|s| Path::new(s).join(name))
                    .find(|p| p.starts_with(root))
                    .map(|p| p.to_string_lossy().into_owned())
            };
            let Some(path) = relative(absolute.as_deref().unwrap_or(name), root) else {
                continue;
            };
            let entry = files.entry(path.clone()).or_insert_with(|| FileCoverage {
                path,
                ..Default::default()
            });
            let mut hits: BTreeMap<u64, u64> = entry.hits.iter().map(|[l, h]| (*l, *h)).collect();
            let (mut b_cov, mut b_all) = (0, 0);
            for line in class.descendants().filter(|n| n.has_tag_name("line")) {
                let num = |a: &str| line.attribute(a).and_then(|v| v.parse::<u64>().ok());
                let (Some(n), Some(h)) = (num("number"), num("hits")) else {
                    return Err(format!(
                        "cobertura: a <line> of {} without a number or hits",
                        entry.path
                    ));
                };
                // A line listed twice (two instantiations) ran when either ran.
                let h = hits.get(&n).map_or(h, |&old| old.max(h));
                hits.insert(n, h);
                // condition-coverage="50% (1/2)"
                if let Some((c, a)) = line
                    .attribute("condition-coverage")
                    .and_then(|c| c.split_once('(')?.1.strip_suffix(')')?.split_once('/'))
                {
                    b_cov += c.trim().parse::<u64>().unwrap_or(0);
                    b_all += a.trim().parse::<u64>().unwrap_or(0);
                }
            }
            entry.hits = hits.into_iter().map(|(l, h)| [l, h]).collect();
            let covered = entry.hits.iter().filter(|[_, h]| *h > 0).count() as u64;
            entry.lines = Ratio::of(covered, entry.hits.len() as u64);
            entry.branches = Ratio::add(entry.branches, Ratio::of(b_cov, b_all));
        }
        Ok(files.into_values().collect())
    }
}

/// LLVM's coverage export (`llvm.coverage.json.export`, `cargo llvm-cov report --json`): the
/// summary of each file; the segments, when present, are not read.
pub struct LlvmJson;

impl CoverageFormat for LlvmJson {
    fn name(&self) -> &'static str {
        "llvm-json"
    }

    fn read(&self, text: &str, root: &Path) -> Result<Vec<FileCoverage>, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("llvm-json: {e}"))?;
        if v["type"] != "llvm.coverage.json.export" {
            return Err("llvm-json: not an llvm.coverage.json.export document".into());
        }
        let data = v["data"].as_array().ok_or("llvm-json: no data")?;
        let mut out = Vec::new();
        for file in data.iter().filter_map(|d| d["files"].as_array()).flatten() {
            let name = file["filename"]
                .as_str()
                .ok_or("llvm-json: a file without a filename")?;
            let Some(path) = relative(name, root) else {
                continue;
            };
            let metric = |m: &str| {
                let s = &file["summary"][m];
                Ratio::of(s["covered"].as_u64()?, s["count"].as_u64()?)
            };
            out.push(FileCoverage {
                path,
                lines: metric("lines"),
                regions: metric("regions"),
                functions: metric("functions"),
                branches: metric("branches"),
                hits: vec![],
            });
        }
        Ok(out)
    }
}

/// Adds `from` to `into`: a metric already read from an earlier format is kept, a missing one is
/// taken from this one, and so are the hits when none were read yet.
pub fn merge(into: &mut BTreeMap<String, FileCoverage>, from: Vec<FileCoverage>) {
    for f in from {
        match into.get_mut(&f.path) {
            None => {
                into.insert(f.path.clone(), f);
            }
            Some(old) => {
                old.lines = old.lines.or(f.lines);
                old.regions = old.regions.or(f.regions);
                old.functions = old.functions.or(f.functions);
                old.branches = old.branches.or(f.branches);
                if old.hits.is_empty() {
                    old.hits = f.hits;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/w/gf";

    fn root() -> &'static Path {
        Path::new(ROOT)
    }

    const COBERTURA: &str = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "http://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage lines-valid="5" lines-covered="3" line-rate="0.6" branches-valid="0" branches-covered="0" branch-rate="0" version="1.9" timestamp="1">
  <sources><source>/w/gf</source></sources>
  <packages>
    <package name="crates/gf-engine/src">
      <classes>
        <class name="eval.rs" filename="crates/gf-engine/src/eval.rs">
          <methods/>
          <lines>
            <line number="1" hits="3"/>
            <line number="2" hits="0"/>
            <line number="2" hits="4"/>
            <line number="5" hits="0" branch="true" condition-coverage="50% (1/2)"/>
          </lines>
        </class>
        <class name="abs.rs" filename="/w/gf/crates/gf-model/src/time.rs">
          <lines><line number="9" hits="1"/></lines>
        </class>
        <class name="dep.rs" filename="/home/u/.cargo/registry/src/dep.rs">
          <lines><line number="1" hits="1"/></lines>
        </class>
        <class name="empty.rs" filename="crates/gf-cli/src/main.rs"><lines/></class>
      </classes>
    </package>
  </packages>
</coverage>"#;

    #[test]
    fn cobertura_gives_lines_hits_and_branches_inside_the_root() {
        let files = Cobertura.read(COBERTURA, root()).unwrap();
        assert_eq!(Cobertura.name(), "cobertura");
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "crates/gf-cli/src/main.rs",
                "crates/gf-engine/src/eval.rs",
                "crates/gf-model/src/time.rs"
            ]
        );
        let eval = &files[1];
        assert_eq!(eval.hits, vec![[1, 3], [2, 4], [5, 0]]);
        assert_eq!(
            eval.lines,
            Some(Ratio {
                covered: 2,
                measured: 3
            })
        );
        assert_eq!(
            eval.branches,
            Some(Ratio {
                covered: 1,
                measured: 2
            })
        );
        assert_eq!(eval.regions, None);
        // A file without lines measured nothing: null, never 100 %.
        assert_eq!(files[0].lines, None);
        assert_eq!(files[0].branches, None);
        assert_eq!(
            files[2].lines,
            Some(Ratio {
                covered: 1,
                measured: 1
            })
        );
    }

    #[test]
    fn cobertura_with_no_matching_source_takes_the_name_as_relative() {
        let text = r#"<coverage><sources><source>/elsewhere</source></sources><packages><package><classes>
            <class filename="./xtask/src/main.rs"><lines><line number="3" hits="0"/></lines></class>
            <class filename="../outside.rs"><lines><line number="3" hits="0"/></lines></class>
        </classes></package></packages></coverage>"#;
        let files = Cobertura.read(text, root()).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "xtask/src/main.rs");
        assert_eq!(
            files[0].lines,
            Some(Ratio {
                covered: 0,
                measured: 1
            })
        );
    }

    #[test]
    fn a_broken_cobertura_is_refused() {
        assert!(Cobertura
            .read("<", root())
            .unwrap_err()
            .starts_with("cobertura: "));
        assert_eq!(
            Cobertura.read("<testsuites/>", root()).unwrap_err(),
            "cobertura: the root element is <testsuites>, not <coverage>"
        );
        assert_eq!(
            Cobertura
                .read("<coverage><class/></coverage>", root())
                .unwrap_err(),
            "cobertura: a <class> without a filename"
        );
        assert_eq!(
            Cobertura
                .read(r#"<coverage><class filename="a.rs"><line number="x" hits="1"/></class></coverage>"#, root())
                .unwrap_err(),
            "cobertura: a <line> of a.rs without a number or hits"
        );
    }

    const LLVM: &str = r#"{"type":"llvm.coverage.json.export","version":"2.0.1","data":[{"files":[
      {"filename":"/w/gf/crates/gf-engine/src/eval.rs","summary":{
        "lines":{"count":3,"covered":2},"regions":{"count":10,"covered":7},
        "functions":{"count":2,"covered":2},"branches":{"count":0,"covered":0}}},
      {"filename":"/rustc/abc/library/core/src/lib.rs","summary":{"lines":{"count":1,"covered":1}}},
      {"filename":"/w/gf/xtask/src/new.rs","summary":{"lines":{"count":4,"covered":1}}}
    ]}]}"#;

    #[test]
    fn llvm_json_gives_regions_and_functions_and_no_branches_on_stable() {
        let files = LlvmJson.read(LLVM, root()).unwrap();
        assert_eq!(LlvmJson.name(), "llvm-json");
        assert_eq!(files.len(), 2);
        let eval = &files[0];
        assert_eq!(
            eval.regions,
            Some(Ratio {
                covered: 7,
                measured: 10
            })
        );
        assert_eq!(
            eval.functions,
            Some(Ratio {
                covered: 2,
                measured: 2
            })
        );
        assert_eq!(eval.branches, None, "0 of 0 branches is not measured");
        assert_eq!(files[1].regions, None);
    }

    #[test]
    fn a_broken_llvm_json_is_refused() {
        assert!(LlvmJson
            .read("{", root())
            .unwrap_err()
            .starts_with("llvm-json: "));
        assert_eq!(
            LlvmJson.read("{}", root()).unwrap_err(),
            "llvm-json: not an llvm.coverage.json.export document"
        );
        assert_eq!(
            LlvmJson
                .read(r#"{"type":"llvm.coverage.json.export"}"#, root())
                .unwrap_err(),
            "llvm-json: no data"
        );
        assert_eq!(
            LlvmJson
                .read(
                    r#"{"type":"llvm.coverage.json.export","data":[{"files":[{}]}]}"#,
                    root()
                )
                .unwrap_err(),
            "llvm-json: a file without a filename"
        );
    }

    #[test]
    fn merging_keeps_the_first_measurement_and_fills_the_gaps() {
        let mut all = BTreeMap::new();
        merge(&mut all, Cobertura.read(COBERTURA, root()).unwrap());
        merge(&mut all, LlvmJson.read(LLVM, root()).unwrap());
        let eval = &all["crates/gf-engine/src/eval.rs"];
        assert_eq!(
            eval.lines,
            Some(Ratio {
                covered: 2,
                measured: 3
            })
        );
        assert_eq!(
            eval.regions,
            Some(Ratio {
                covered: 7,
                measured: 10
            })
        );
        assert_eq!(
            eval.branches,
            Some(Ratio {
                covered: 1,
                measured: 2
            })
        );
        assert_eq!(eval.hits.len(), 3);
        let new = &all["xtask/src/new.rs"];
        assert_eq!(
            new.lines,
            Some(Ratio {
                covered: 1,
                measured: 4
            })
        );
        assert!(new.hits.is_empty());
        // Hits arrive from a later format when the first had none.
        let mut later = BTreeMap::new();
        merge(&mut later, LlvmJson.read(LLVM, root()).unwrap());
        merge(&mut later, Cobertura.read(COBERTURA, root()).unwrap());
        assert_eq!(later["crates/gf-engine/src/eval.rs"].hits.len(), 3);
    }

    #[test]
    fn a_path_is_made_relative_or_left_out() {
        assert_eq!(relative("/w/gf/a/b.rs", root()).as_deref(), Some("a/b.rs"));
        assert_eq!(relative("/x/a.rs", root()), None);
        assert_eq!(relative("./a.rs", root()).as_deref(), Some("a.rs"));
        assert_eq!(relative("../a.rs", root()), None);
        assert_eq!(relative("/w/gf", root()), None);
    }
}
