//! Fixture plans: embed the Rhai sources, fill test public keys, derive the cautious and the
//! family-legacy variants and sign every plan with the principal's published test key.
//! Deterministic: Ed25519 signatures are deterministic (RFC 8032), so a second run writes
//! identical bytes.

use crate::util::{json_pretty, Out};
use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::plan::{Document, Effect, Recipient};
use gf_model::validate::{authorize, validate};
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
        },
        Document {
            id: "doc.archive".into(),
            label: "Synthetic family archive (no real content)".into(),
            synthetic: true,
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

pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let path = root.join("fixtures/plans/journalist.plan.json");
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let base: Plan =
        serde_json::from_str(&text).map_err(|e| format!("journalist.plan.json: {e}"))?;
    let base = finish(base, root)?;
    let derived = finish(cautious(&base), root)?;
    let family = finish(family(&base), root)?;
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
