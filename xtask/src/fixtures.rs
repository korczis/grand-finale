//! Fixture plans: embed the Rhai sources, fill test public keys, derive the cautious, the
//! family-legacy, the maintainer-founder and the evening-walk variants and sign every plan with the principal's
//! published test key. Deterministic: Ed25519 signatures are deterministic (RFC 8032), so a
//! second run writes identical bytes.

use crate::util::{json_pretty, Out};
use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::plan::{Document, Effect, Recipient, Role, Verifier};
use gf_model::validate::{authorize, plan_digest, validate};
use gf_model::{NodeSpec, Plan};
use std::path::Path;

fn policy_file(id: &str) -> String {
    format!(
        "fixtures/policies/{}.rhai",
        id.trim_start_matches("policy.")
    )
}

fn finish(mut plan: Plan, root: &Path) -> Result<Plan, String> {
    for p in &mut plan.policies {
        p.source = std::fs::read_to_string(root.join(policy_file(&p.id)))
            .map_err(|e| format!("{}: {e}", policy_file(&p.id)))?;
    }
    for v in &mut plan.verifiers {
        v.public_key = test_public_key(&v.id);
    }
    let key = test_signing_key(&plan.principal.verifier);
    let plan = authorize(plan, &key);
    let report = validate(&plan);
    if !report.ok {
        return Err(format!("{}: {:?}", plan.id, report.errors));
    }
    Ok(plan)
}

/// The fixture plan `id` as written by hand, with its policies, keys and signature filled in.
fn authored(root: &Path, id: &str) -> Result<Plan, String> {
    let file = format!("fixtures/plans/{id}.plan.json");
    let text = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
    finish(
        serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?,
        root,
    )
}

/// The cautious variant: the same plan with every policy call switched to `policy.cautious`.
fn cautious(base: &Plan) -> Plan {
    let mut p = base.clone();
    p.id = "journalist-cautious".into();
    p.title = "Synthetic journalist, cautious policy: escalate after two missed cycles".into();
    for n in &mut p.nodes {
        let calls = match &mut n.spec {
            NodeSpec::Branch { call, .. } => vec![call],
            NodeSpec::Attestation { grace: Some(c), .. } => vec![c],
            NodeSpec::Quorum { raise: Some(c), .. } => vec![c],
            _ => vec![],
        };
        for c in calls {
            c.policy = "policy.cautious".into();
        }
    }
    p
}

/// The family-legacy variant: the same cycle, but its own people and content. A personal letter
/// for the daughter and a family archive for the brother are prepared; this plan's one action
/// releases the archive to the brother alone (the letter would be a second plan with its own
/// rule), so the digital-legacy story and its simulation name the same recipient.
fn family(base: &Plan) -> Plan {
    let mut p = base.clone();
    p.id = "family-legacy".into();
    p.title = "Synthetic family legacy: the family archive goes to the brother alone".into();
    p.recipients = vec![
        Recipient {
            id: "rcpt.daughter".into(),
            label: "Synthetic daughter".into(),
        },
        Recipient {
            id: "rcpt.brother".into(),
            label: "Synthetic brother".into(),
        },
    ];
    p.documents = vec![
        Document {
            id: "doc.letter".into(),
            label: "Synthetic personal letter (no real content)".into(),
            synthetic: true,
            manifest_digest: None,
        },
        Document {
            id: "doc.archive".into(),
            label: "Synthetic family archive (no real content)".into(),
            synthetic: true,
            manifest_digest: None,
        },
    ];
    for n in &mut p.nodes {
        if let NodeSpec::Action { effect, .. } = &mut n.spec {
            *effect = Effect::SimulatedRelease {
                document: "doc.archive".into(),
                recipients: vec!["rcpt.brother".into()],
            };
            n.label = "Release the synthetic family archive to the brother".into();
        }
    }
    p
}

/// The maintainer-founder variant: the same cycle and the same invariants, with its own people
/// and content. A solo maintainer alone holds the forge, registry and deploy rights of a project
/// others depend on. A handover runbook and a source archive are prepared; this plan's one action
/// releases the runbook to the successor named in advance, after a longer hold than the base
/// plan's (the archive would be a second plan with its own rule). Every carrier stays simulated:
/// nothing is transferred, invited or sent.
fn maintainer(base: &Plan) -> Plan {
    let mut p = base.clone();
    p.id = "maintainer-founder".into();
    p.title = "Synthetic maintainer: the handover runbook goes to the named successor alone".into();
    p.principal.label = "Synthetic principal (solo maintainer)".into();
    let friends = [
        ("friend.eva", "Eva (synthetic co-maintainer)"),
        ("friend.filip", "Filip (synthetic contributor)"),
        ("friend.gita", "Gita (synthetic friend)"),
    ];
    let at = p
        .verifiers
        .iter()
        .position(|v| v.role == Role::Friend)
        .unwrap_or(p.verifiers.len());
    p.verifiers.retain(|v| v.role != Role::Friend);
    for (i, (id, label)) in friends.iter().enumerate() {
        p.verifiers.insert(
            at + i,
            Verifier {
                id: (*id).into(),
                label: (*label).into(),
                role: Role::Friend,
                algorithm: "ed25519".into(),
                public_key: String::new(),
                credential_id: None,
            },
        );
    }
    p.recipients = vec![Recipient {
        id: "rcpt.successor".into(),
        label: "Synthetic successor maintainer, named in advance".into(),
    }];
    p.documents = vec![
        Document {
            id: "doc.runbook".into(),
            label: "Synthetic handover runbook: forge, registry and deploy steps (no real content)"
                .into(),
            synthetic: true,
            manifest_digest: None,
        },
        Document {
            id: "doc.archive".into(),
            label: "Synthetic source archive (no real content)".into(),
            synthetic: true,
            manifest_digest: None,
        },
    ];
    for n in &mut p.nodes {
        match &mut n.spec {
            NodeSpec::Attestation { friends: f, .. } => {
                *f = friends.iter().map(|(id, _)| (*id).to_string()).collect();
                n.label = "Trusted contacts' attestation".into();
            }
            NodeSpec::Quorum { .. } => n.label = "2 of 3 trusted contacts".into(),
            NodeSpec::Action { effect, hold, .. } => {
                *effect = Effect::SimulatedRelease {
                    document: "doc.runbook".into(),
                    recipients: vec!["rcpt.successor".into()],
                };
                *hold = "72h".into();
                n.label = "Release the synthetic handover runbook to the successor".into();
            }
            _ => {}
        }
    }
    p
}

/// The evening-walk variant of the walk-home plan: the same cycle, but for an adult who signs
/// for themselves. Its only effects are class A safety notices to two people chosen in advance;
/// it holds no document and no friends' quorum, because it releases nothing.
fn evening(walk: &Plan) -> Plan {
    let mut p = walk.clone();
    p.id = "evening-walk".into();
    p.title =
        "Synthetic evening walk: a missed check-in or an SOS raises only a safety notice".into();
    for v in &mut p.verifiers {
        if v.id == p.principal.verifier {
            v.id = "key.principal".into();
            v.label = "Principal's signing key".into();
        }
    }
    p.principal.verifier = "key.principal".into();
    p.principal.label = "Synthetic principal (walking home at night)".into();
    let told = [
        ("rcpt.sister", "Synthetic sister"),
        ("rcpt.flatmate", "Synthetic flatmate"),
    ];
    p.recipients = told
        .iter()
        .map(|(id, label)| Recipient {
            id: (*id).into(),
            label: (*label).into(),
        })
        .collect();
    for n in &mut p.nodes {
        match &mut n.spec {
            NodeSpec::Schedule { first, .. } => {
                *first = "2027-03-05T22:30:00Z".into();
                n.label = "Every Friday at 22:30".into();
            }
            NodeSpec::Window { .. } => n.label = "90 minutes to check in".into(),
            NodeSpec::Action {
                effect: Effect::SafetyNotice { recipients, .. },
                ..
            } => *recipients = told.iter().map(|(id, _)| (*id).to_string()).collect(),
            _ => {}
        }
    }
    p
}

pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let path = root.join("fixtures/plans/journalist.plan.json");
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let base: Plan =
        serde_json::from_str(&text).map_err(|e| format!("journalist.plan.json: {e}"))?;
    let base = finish(base, root)?;
    let derived = finish(cautious(&base), root)?;
    let family = finish(family(&base), root)?;
    let maintainer = finish(maintainer(&base), root)?;
    // Written by hand, not derived: it has no rule, no quorum and no effect of its own.
    let away = authored(root, "away-for-a-while")?;
    out.write(
        root,
        "fixtures/plans/away-for-a-while.plan.json",
        &json_pretty(&away),
    )?;
    let evening = finish(evening(&authored(root, "walk-home")?), root)?;
    out.write(
        root,
        "fixtures/plans/evening-walk.plan.json",
        &json_pretty(&evening),
    )?;
    out.write(
        root,
        "fixtures/plans/maintainer-founder.plan.json",
        &json_pretty(&maintainer),
    )?;
    out.write(
        root,
        "fixtures/plans/journalist.plan.json",
        &json_pretty(&base),
    )?;
    out.write(
        root,
        "fixtures/plans/journalist-cautious.plan.json",
        &json_pretty(&derived),
    )?;
    out.write(
        root,
        "fixtures/plans/family-legacy.plan.json",
        &json_pretty(&family),
    )?;
    Ok(())
}

/// Safety fixtures (I0114): sign the fixture plan every `fixtures/safety/<name>.session.json`
/// names, bind the session to that plan's digest, sign it with its authorizing parties' test keys, then replay each scenario in `fixtures/safety/<name>/` and record its trace
/// beside it as `<id>.trace.json`. A session that does not validate, or a scenario that fails its
/// expectations or the rules no case may break, stops the generation.
pub fn safety(root: &Path, out: &mut Out) -> Result<(), String> {
    use gf_model::safety::scenario::{run_scenario, signed_fixture, SafetyScenario};
    use gf_model::safety::session::SafetySession;
    let dir = root.join("fixtures/safety");
    let mut sessions: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("fixtures/safety: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".session.json"))
        .collect();
    sessions.sort();
    for path in sessions {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".session.json"))
            .ok_or("a session file name")?
            .to_string();
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut session: SafetySession =
            serde_json::from_str(&text).map_err(|e| format!("{name}.session.json: {e}"))?;
        // the session authorizes exactly the fixture plan it names
        let plan = authored(root, &session.plan.id)?;
        out.write(
            root,
            &format!("fixtures/plans/{}.plan.json", plan.id),
            &json_pretty(&plan),
        )?;
        session.plan.revision = plan.revision;
        session.plan.digest = plan_digest(&plan);
        let session = signed_fixture(session);
        if let Some(p) = session.validate().into_iter().next() {
            return Err(format!(
                "{name}.session.json: {} at {}: {}",
                p.code, p.path, p.message
            ));
        }
        out.write(
            root,
            &format!("fixtures/safety/{name}.session.json"),
            &json_pretty(&session),
        )?;
        let mut scenarios: Vec<_> = std::fs::read_dir(dir.join(&name))
            .map_err(|e| format!("fixtures/safety/{name}: {e}"))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.to_string_lossy().ends_with(".scenario.json"))
            .collect();
        scenarios.sort();
        for sp in scenarios {
            let text = std::fs::read_to_string(&sp).map_err(|e| e.to_string())?;
            let sc: SafetyScenario =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", sp.display()))?;
            let (trace, failures) = run_scenario(&session, &sc)
                .map_err(|p| format!("{}: {} {}", sc.id, p.code, p.message))?;
            if !failures.is_empty() {
                return Err(format!("scenario {}:\n  {}", sc.id, failures.join("\n  ")));
            }
            out.write(
                root,
                &format!("fixtures/safety/{name}/{}.trace.json", sc.id),
                &json_pretty(&trace),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixture with one flaw stops the generation and is named.
    #[test]
    fn a_flawed_plan_session_or_scenario_is_refused_by_name() {
        let root = crate::util::broken("fixtures", "fixtures");
        let refused = |rel: &str, from: &str, to: &str| {
            let file = root.join("fixtures").join(rel);
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.contains(from), "{rel}: {from}");
            std::fs::write(&file, text.replacen(from, to, 1)).unwrap();
            let mut out = Out::new(true);
            let e = run(&root, &mut out).and_then(|_| safety(&root, &mut out));
            std::fs::write(&file, text).unwrap();
            e.unwrap_err()
        };
        let e = refused(
            "plans/journalist.plan.json",
            "\"threshold\": 2",
            "\"threshold\": 9",
        );
        assert!(e.contains("threshold"), "{e}");
        let ride = "safety/motorcycle-ride.session.json";
        let e = refused(ride, "\"subject\": \"rider\"", "\"subject\": \"nobody\"");
        assert!(
            e.starts_with("motorcycle-ride.session.json: ") && e.contains(" at "),
            "{e}"
        );
        let late = "safety/motorcycle-ride/late-return.scenario.json";
        let e = refused(late, "\"phase\": \"resolved\"", "\"phase\": \"active\"");
        assert!(e.starts_with("scenario late-return:"), "{e}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
