//! `cargo xtask bench [--smoke] [--iterations <n>] [--out <path>]`: one benchmark per connector of
//! the contract's registry (`gf_connect::registry::ALL`), derived from it and never typed.
//!
//! A built inbound connector reads an event its host cannot take as an answer (a body that is not
//! one), through the gateway: the guard, the binding check, the challenges and the adapter. A built
//! outbound connector executes the effect an authorized fixture plan allows at its decisive moment,
//! through the gateway, against its provider's emulator: the plan is evaluated again, the intent is
//! journalled, and every part is prepared and sent. A pending connector has no figure: it is listed
//! with the issue that builds it, and nothing is measured or invented for it.
//!
//! The raw samples (nanoseconds, one per iteration) are written as JSON for CI to keep as an
//! artifact; the median and the 95th percentile are computed from them. A built connector whose
//! benchmark cannot run, or a registry connector without its benchmark, is refused: the command
//! fails, so a connector cannot be added without one.

use gf_connect::binding::{Binding, BINDING_SCHEMA};
use gf_connect::descriptor::{Capability, Descriptor, Direction, Runtime};
use gf_connect::emulator::Emulator;
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Journal, Memory};
use gf_connect::registry::{Connector, ALL};
use gf_connect::{RawEvent, Secrets};
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::test_signing_key;
use gf_model::plan::{Access, Effect, NodeSpec, Plan, StateChange};
use gf_model::time::parse_instant;
use gf_model::validate::{authorize, parse_and_validate};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant as Clock;

pub const SCHEMA: &str = "grand-finale.connector-bench/v1";

/// The id of a connector's benchmark.
pub fn id(d: &Descriptor) -> String {
    format!("connector/{}", d.id)
}

/// Every secret a benchmark binding names resolves to a synthetic value.
struct Synthetic;
impl Secrets for Synthetic {
    fn resolve(&self, reference: &str) -> Option<String> {
        Some(format!("synthetic value of {reference}"))
    }
}

/// The fixture plan whose action yields `kind`, and the resource its effect acts on.
fn plan_for(root: &Path, kind: &str) -> Result<(Plan, Option<String>), String> {
    let text = std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json"))
        .map_err(|e| format!("journalist plan: {e}"))?;
    let mut plan = parse_and_validate(&text)
        .0
        .expect("the fixture plan parses");
    let (release, recipients) = plan
        .nodes
        .iter()
        .find_map(|n| match &n.spec {
            NodeSpec::Action {
                effect:
                    Effect::SimulatedRelease {
                        document,
                        recipients,
                    },
                ..
            } => Some((document.clone(), recipients.clone())),
            _ => None,
        })
        .expect("the journalist plan releases a document");
    let resource = "repo.archive".to_string();
    let purpose = "benchmark of a synthetic plan".to_string();
    let effect = match kind {
        // The plan as it is: its release, and the friends' escalation on the way to it.
        "simulated_release" | "simulated_escalation_notice" => None,
        "simulated_notify" => Some(Effect::SimulatedNotify {
            recipients,
            message: "Synthetic notice: the plan acted.".into(),
        }),
        "simulated_publish" => Some(Effect::SimulatedPublish { document: release }),
        "simulated_grant_access" => Some(Effect::GrantAccess {
            resource: resource.clone(),
            recipients,
            // The one level every connector that grants access can give.
            access: Access::Read,
            purpose,
        }),
        "simulated_transfer_ownership" => Some(Effect::TransferOwnership {
            resource: resource.clone(),
            // An ownership passes to one successor.
            recipients: recipients.into_iter().take(1).collect(),
            purpose,
        }),
        "simulated_state_change" => Some(Effect::ChangeState {
            resource: resource.clone(),
            change: StateChange::MakePublic,
            purpose,
        }),
        other => return Err(format!("no fixture plan yields {other}")),
    };
    let resource = effect
        .as_ref()
        .and_then(|e| e.resource().map(str::to_string));
    if let Some(effect) = effect {
        for n in &mut plan.nodes {
            if let NodeSpec::Action { effect: e, .. } = &mut n.spec {
                *e = effect.clone();
            }
        }
        let key = test_signing_key(&plan.principal.verifier);
        plan = authorize(plan, &key);
    }
    Ok((plan, resource))
}

fn scenario(root: &Path, plan: &Plan) -> Result<SimResult, String> {
    let text =
        std::fs::read_to_string(root.join("fixtures/scenarios/silent-release.scenario.json"))
            .map_err(|e| format!("silent-release scenario: {e}"))?;
    Ok(run(plan, &parse_scenario(&text)?))
}

/// A binding made from the descriptor alone: every required setting, a secret one as a reference.
fn binding(
    plan: &Plan,
    d: &Descriptor,
    recipients: &[String],
    resource: Option<&str>,
) -> Result<Binding, String> {
    let digest = gf_model::validate::plan_digest(plan);
    let mut settings = BTreeMap::new();
    for f in d.settings.iter().filter(|f| f.required) {
        let value = match (f.secret, f.name, resource) {
            (true, name, _) => format!("secret:bench-{name}"),
            (false, "resource", Some(r)) => r.to_string(),
            (false, "source", _) => "bench-source".to_string(),
            (false, "attesters", _) => plan
                .verifiers
                .iter()
                .find(|v| v.role == gf_model::plan::Role::Friend)
                .map(|v| v.id.clone())
                .expect("the fixture plan has friends"),
            (false, name, _) => return Err(format!("no benchmark value for settings.{name}")),
        };
        settings.insert(f.name.to_string(), value);
    }
    let channels = match (d.direction, d.channels) {
        (Direction::Inbound, true) => plan
            .channels
            .iter()
            .filter(|c| d.proof.is_none_or(|p| p == c.proof))
            .map(|c| c.id.clone())
            .take(1)
            .collect(),
        _ => vec![],
    };
    let recipients = match (d.direction, d.public) {
        (Direction::Outbound, false) => recipients
            .iter()
            .map(|r| (r.clone(), format!("secret:bench-{r}")))
            .collect(),
        _ => BTreeMap::new(),
    };
    Ok(Binding {
        schema: BINDING_SCHEMA.into(),
        connector: d.id.into(),
        config_version: d.config_version,
        plan_digest: digest,
        channels,
        recipients,
        settings,
    })
}

fn runtime(d: &Descriptor) -> Runtime {
    if d.runs_on(Runtime::Host) {
        Runtime::Host
    } else {
        Runtime::Simulator
    }
}

/// One measured call per iteration, each on a fresh gateway and journal: the samples and what the
/// gateway answered.
fn measure(
    iterations: usize,
    mut call: impl FnMut() -> Result<String, String>,
) -> Result<(Vec<u64>, String), String> {
    let mut samples = Vec::with_capacity(iterations);
    let mut outcome = String::new();
    for _ in 0..iterations {
        let started = Clock::now();
        outcome = call()?;
        samples.push(started.elapsed().as_nanos() as u64);
    }
    Ok((samples, outcome))
}

fn receive(root: &Path, d: &'static Descriptor, all: &'static [Connector], n: usize) -> Bench {
    let plan = plan_for(root, "simulated_release")?.0;
    let b = binding(&plan, d, &[], None)?;
    let at = parse_instant("2027-01-04T10:00:00Z").expect("an instant");
    let mut event = RawEvent {
        event_id: "bench-1".into(),
        received_at: at,
        headers: BTreeMap::new(),
        body: br#"["not an answer"]"#.to_vec(),
    };
    event
        .headers
        .insert("content-type".into(), "application/json".into());
    event
        .headers
        .insert("x-slack-request-timestamp".into(), at.to_string());
    let (samples, outcome) = measure(n, || {
        let mut sink = Memory::default();
        let mut g = Gateway::new(&plan, runtime(d), Journal::default(), &mut sink)
            .with_connectors(all)
            .with_secrets(&Synthetic);
        // A fresh journal has seen nothing, so a duplicate cannot be the answer.
        Ok(
            match g.receive(&b, b.channels.first().map(String::as_str), &event, &[]) {
                Ok(Received::Entry(e)) => e.evidence.kind().to_string(),
                other => other
                    .err()
                    .map_or("duplicate".into(), |e| e.code().to_string()),
            },
        )
    })?;
    Ok(("receive".into(), samples, outcome))
}

fn execute(root: &Path, d: &'static Descriptor, all: &'static [Connector], n: usize) -> Bench {
    let kind = d
        .capabilities
        .iter()
        .find_map(|c| match c {
            Capability::Execute(k) => Some(*k),
            Capability::Read(_) => None,
        })
        .ok_or("it executes nothing")?;
    let (plan, resource) = plan_for(root, kind)?;
    let r = scenario(root, &plan)?;
    let intent = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == kind)
        .ok_or_else(|| format!("the fixture run authorizes no {kind}"))?;
    let b = binding(&plan, d, &intent.recipients, resource.as_deref())?;
    let now = parse_instant(&r.trace.now).map_err(|e| e.0)?;
    let (samples, outcome) = measure(n, || {
        let mut sink = Memory::default();
        let mut g = Gateway::new(&plan, runtime(d), Journal::default(), &mut sink)
            .with_connectors(all)
            .with_secrets(&Synthetic);
        let mut provider = Emulator::default();
        provider.echo_digest = true;
        let o = g
            .execute(
                &b,
                &r.log,
                now,
                &intent.effect_id,
                "bench",
                60,
                &mut provider,
            )
            .map_err(|e| e.to_string())?;
        // What each part ended in: the delivery's state, or the refusal's kind.
        let states: BTreeSet<String> = o
            .parts
            .iter()
            .map(|p| {
                let v = serde_json::to_value(p).expect("serializes");
                let said = v["sent"]["state"]
                    .as_str()
                    .or(v["refused"]["kind"].as_str());
                said.unwrap_or("nothing").to_string()
            })
            .collect();
        Ok(states.into_iter().collect::<Vec<_>>().join("+"))
    })?;
    Ok((format!("execute {kind}"), samples, outcome))
}

type Bench = Result<(String, Vec<u64>, String), String>;

/// The `p`-th percentile of sorted samples, by the nearest rank.
pub fn percentile(sorted: &[u64], p: usize) -> u64 {
    let rank = (p * sorted.len()).div_ceil(100).max(1);
    sorted[rank - 1]
}

/// Run every benchmark of `all` `iterations` times. A refusal names every connector without a
/// benchmark that runs; the report is returned either way, so the raw results are kept.
pub fn run_all(root: &Path, all: &'static [Connector], iterations: usize) -> (Value, Vec<String>) {
    let mut rows = Vec::new();
    let mut refused = Vec::new();
    for c in all {
        let d = c.descriptor();
        let mut row = json!({"id": id(d), "connector": d.id, "direction": d.direction});
        match c {
            Connector::Pending { issue, .. } => {
                row["state"] = json!("pending");
                row["issue"] = json!(issue);
                row["samples_ns"] = json!([]);
            }
            Connector::Built { .. } => {
                row["state"] = json!("built");
                row["runtime"] = json!(runtime(d));
                let ran = match d.direction {
                    Direction::Inbound => receive(root, d, all, iterations),
                    Direction::Outbound => execute(root, d, all, iterations),
                };
                match ran {
                    Ok((workload, mut samples, outcome)) => {
                        row["workload"] = json!(workload);
                        row["outcome"] = json!(outcome);
                        row["samples_ns"] = json!(samples);
                        samples.sort_unstable();
                        row["median_ns"] = json!(percentile(&samples, 50));
                        row["p95_ns"] = json!(percentile(&samples, 95));
                    }
                    Err(why) => {
                        refused.push(format!("{}: {why}", id(d)));
                        row["refused"] = json!(why);
                        row["samples_ns"] = json!([]);
                    }
                }
            }
        }
        rows.push(row);
    }
    let report = json!({
        "schema": SCHEMA,
        "iterations": iterations,
        "benchmarks": rows,
    });
    (report, refused)
}

/// The command: parse its arguments, run, write the raw results, refuse a missing benchmark.
pub fn command(root: &Path, all: &'static [Connector], args: &[String]) -> Result<String, String> {
    let mut iterations = 100;
    let mut out = root.join("target/bench/connectors.json");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--smoke" => iterations = 1,
            "--iterations" => {
                iterations = it
                    .next()
                    .and_then(|n| n.parse().ok())
                    .filter(|n| *n > 0)
                    .ok_or("--iterations takes a positive number")?
            }
            "--out" => out = root.join(it.next().ok_or("--out takes a path")?),
            other => return Err(format!("bench: unknown argument {other}")),
        }
    }
    let (report, refused) = run_all(root, all, iterations);
    out.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&out, crate::util::json_pretty(&report)))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    if !refused.is_empty() {
        return Err(format!(
            "a connector without a benchmark that runs (raw results in {}):\n  {}",
            out.display(),
            refused.join("\n  ")
        ));
    }
    let rows = report["benchmarks"].as_array().expect("rows");
    let measured = rows.iter().filter(|r| r["state"] == "built").count();
    Ok(format!(
        "bench: {} benchmark(s), {measured} measured x {iterations}, {} pending without a figure; raw results in {}",
        rows.len(),
        rows.len() - measured,
        out.display()
    ))
}

/// What `main` runs.
pub fn main(root: &Path, args: &[String]) -> Result<String, String> {
    command(root, ALL, args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gf_connect::descriptor::{Field, DEFAULT_LIMITS};
    use gf_connect::{Command, ConnectorError, Order, Outbound, CONTRACT_VERSION};

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// The smoke run measures every built connector once and lists every pending one without a
    /// figure; the benchmark ids are the registry's, once each.
    #[test]
    fn every_connector_of_the_registry_has_its_benchmark() {
        let (report, refused) = run_all(&root(), ALL, 1);
        assert_eq!(refused, Vec::<String>::new());
        let rows = report["benchmarks"].as_array().unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
        let registry: Vec<String> = ALL.iter().map(|c| id(c.descriptor())).collect();
        assert_eq!(ids, registry);
        for r in rows {
            let samples = r["samples_ns"].as_array().unwrap();
            if r["state"] == "built" {
                assert_eq!(samples.len(), 1, "{r}");
                assert!(r["median_ns"].as_u64().is_some(), "{r}");
                // An outbound connector reached its emulator; an inbound one refused or recorded
                // the event that is not an answer.
                let outcome = r["outcome"].as_str().unwrap();
                let fine: &[&str] = if r["direction"] == "outbound" {
                    &["confirmed"]
                } else {
                    &["malformed", "denied", "validation"]
                };
                assert!(fine.contains(&outcome), "{r}");
            } else {
                assert!(samples.is_empty(), "a pending connector has no figure: {r}");
                assert!(r.get("median_ns").is_none(), "{r}");
                assert!(r["issue"].as_str().unwrap().starts_with('I'), "{r}");
            }
        }
        assert_eq!(report["schema"], SCHEMA);
    }

    #[test]
    fn the_percentile_is_the_nearest_rank() {
        assert_eq!(percentile(&[7], 50), 7);
        assert_eq!(percentile(&[1, 2, 3, 4], 50), 2);
        assert_eq!(percentile(&(1..=100).collect::<Vec<_>>(), 95), 95);
        assert_eq!(percentile(&[1, 2], 0), 1);
    }

    struct Nothing;
    impl Outbound for Nothing {
        fn notice(&self) -> Option<gf_connect::notice::Notice> {
            None
        }
        fn prepare(&self, _: &Order) -> Result<Command, ConnectorError> {
            Err(ConnectorError::validation("never prepared"))
        }
    }

    const fn probe(
        id: &'static str,
        capabilities: &'static [Capability],
        settings: &'static [Field],
    ) -> Descriptor {
        Descriptor {
            id,
            contract: CONTRACT_VERSION,
            config_version: 1,
            direction: Direction::Outbound,
            role: "notification",
            capabilities,
            runtimes: &[Runtime::Host],
            aliases: &[],
            limits: DEFAULT_LIMITS,
            settings,
            proof: None,
            channels: false,
            idempotency_window: None,
            public: false,
            awaits: &[],
            verified_live: None,
        }
    }

    const REGION: Field = Field {
        name: "region",
        required: true,
        secret: false,
        list: false,
        about: "a setting no benchmark can fill",
    };

    /// Connectors whose benchmark cannot run: an effect no fixture plan yields, a connector that
    /// executes nothing, a setting the benchmark has no value for, and an adapter that refuses.
    static BROKEN: &[Connector] = &[
        Connector::Built {
            descriptor: probe("unknown-kind", &[Capability::Execute("simulated_x")], &[]),
            adapter: gf_connect::registry::Adapter::Out(&Nothing),
        },
        Connector::Built {
            descriptor: probe("reads-only", &[Capability::Read("response")], &[]),
            adapter: gf_connect::registry::Adapter::Out(&Nothing),
        },
        Connector::Built {
            descriptor: probe(
                "unfillable",
                &[Capability::Execute("simulated_notify")],
                &[REGION],
            ),
            adapter: gf_connect::registry::Adapter::Out(&Nothing),
        },
        Connector::Built {
            descriptor: probe("refusing", &[Capability::Execute("simulated_notify")], &[]),
            adapter: gf_connect::registry::Adapter::Out(&Nothing),
        },
        Connector::Built {
            descriptor: probe(
                "escalating",
                &[Capability::Execute("simulated_escalation_notice")],
                &[],
            ),
            adapter: gf_connect::registry::Adapter::Out(&Nothing),
        },
    ];

    #[test]
    fn a_connector_whose_benchmark_cannot_run_is_refused() {
        // `probe` builds the statics at compile time; once more here, so it is seen to run.
        assert_eq!(probe("x", &[], &[REGION]).settings, [REGION]);
        assert!(Nothing.notice().is_none());
        let dir = root().join("target/bench-test");
        let args = |s: &[&str]| s.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let err = command(
            &root(),
            BROKEN,
            &args(&["--smoke", "--out", "target/bench-test/broken.json"]),
        )
        .unwrap_err();
        for why in [
            "connector/unknown-kind: no fixture plan yields simulated_x",
            "connector/reads-only: it executes nothing",
            "connector/unfillable: no benchmark value for settings.region",
            "connector/refusing: validation: never prepared",
            "connector/escalating: validation: never prepared",
        ] {
            assert!(err.contains(why), "{why}: {err}");
        }
        // The raw results are kept even when the run is refused.
        let kept: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("broken.json")).unwrap())
                .unwrap();
        assert_eq!(kept["benchmarks"].as_array().unwrap().len(), BROKEN.len());
        assert!(kept["benchmarks"][0]["refused"].is_string());
    }

    #[test]
    fn the_command_reads_its_arguments_and_writes_the_raw_results() {
        let args = |s: &[&str]| s.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let said = command(
            &root(),
            ALL,
            &args(&["--iterations", "2", "--out", "target/bench-test/all.json"]),
        )
        .unwrap();
        assert!(said.contains("x 2"), "{said}");
        let kept: Value = serde_json::from_str(
            &std::fs::read_to_string(root().join("target/bench-test/all.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(kept["iterations"], 2);
        for bad in [
            &["--iterations", "0"][..],
            &["--iterations"],
            &["--out"],
            &["--fast"],
        ] {
            assert!(command(&root(), ALL, &args(bad)).is_err(), "{bad:?}");
        }
        // An output that cannot be written is said, not ignored.
        let err = command(
            &root(),
            ALL,
            &args(&["--smoke", "--out", "Cargo.toml/x.json"]),
        )
        .unwrap_err();
        assert!(err.contains("Cargo.toml"), "{err}");
        let err = command(&root(), ALL, &args(&["--smoke", "--out", "target"])).unwrap_err();
        assert!(err.contains("target"), "{err}");
        // A plan or scenario that is missing is said.
        assert!(plan_for(Path::new("/nonexistent"), "simulated_release").is_err());
        let plan = plan_for(&root(), "simulated_release").unwrap().0;
        assert!(scenario(Path::new("/nonexistent"), &plan).is_err());
        assert!(main(&root(), &args(&["--unknown"])).is_err());
    }
}
