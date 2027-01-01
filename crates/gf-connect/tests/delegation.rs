//! The code and secrets connectors (I0327, I0328, I0329, I0333, I0360, I0361, I0364) through the
//! gateway, against their providers' emulators: each executes only its own effect of I0302, on the
//! resource its binding names, through the reference approved for each recipient; none runs on a
//! host until bindings are signed, and none is reported operational.
mod support;

use gf_connect::adapters::code::{
    COLLABORATOR_ACCESS_GRANTOR, DOMAIN_DNS_TRANSFER, REPOSITORY_SUCCESSION_TRANSFER,
    REPOSITORY_VISIBILITY_CHANGER,
};
use gf_connect::adapters::secrets::{API_TOKEN_GRANTOR, EMERGENCY_ACCESS_GRANTOR, SSH_KEY_GRANTOR};
use gf_connect::binding::Binding;
use gf_connect::descriptor::{Await, Runtime};
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::{Gateway, Outcome};
use gf_connect::journal::{Journal, Memory};
use gf_connect::registry::find;
use gf_connect::{ConnectorError, Delivery, NoSecrets, Order, Outbound};
use gf_engine::eval::{evaluate, Intent};
use gf_engine::sim::SimResult;
use gf_model::plan::{Access, Effect, NodeSpec, Plan, StateChange};
use serde_json::{json, Value};
use support::*;

const EDITOR: &str = "secret:editor-account";
const LAWYER: &str = "secret:lawyer-account";

fn grant(access: Access) -> Effect {
    Effect::GrantAccess {
        resource: "repo.archive".into(),
        recipients: vec!["rcpt.editor".into(), "rcpt.lawyer".into()],
        access,
        purpose: "keep the archive maintained".into(),
    }
}

fn transfer() -> Effect {
    Effect::TransferOwnership {
        resource: "repo.archive".into(),
        recipients: vec!["rcpt.lawyer".into()],
        purpose: "the archive passes to the estate".into(),
    }
}

fn make_public() -> Effect {
    Effect::ChangeState {
        resource: "repo.archive".into(),
        change: StateChange::MakePublic,
        purpose: "the work stays open to everyone".into(),
    }
}

/// The journalist plan with its release replaced by `effect`, signed again.
fn plan_with(effect: &Effect) -> Plan {
    let mut plan = journalist();
    for node in &mut plan.nodes {
        if let NodeSpec::Action { effect: e, .. } = &mut node.spec {
            *e = effect.clone();
        }
    }
    let key = gf_model::crypto::test_signing_key(&plan.principal.verifier);
    gf_model::validate::authorize(plan, &key)
}

struct Run {
    plan: Plan,
    run: SimResult,
    id: String,
}

fn authorized(effect: &Effect) -> Run {
    let plan = plan_with(effect);
    let run = scenario(&plan, "silent-release");
    let id = run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == effect.intent_kind())
        .unwrap()
        .effect_id
        .clone();
    Run { plan, run, id }
}

fn binding(r: &Run, connector: &str, resource: &str) -> Binding {
    let public = find(connector).unwrap().descriptor().public;
    let succession = ["repository-succession", "domain-dns-handover"].contains(&connector);
    let recipients: &[(&str, &str)] = if public {
        &[]
    } else if succession {
        &[("rcpt.lawyer", LAWYER)]
    } else {
        &[("rcpt.editor", EDITOR), ("rcpt.lawyer", LAWYER)]
    };
    let mut settings = vec![("resource", resource)];
    if public {
        settings.push(("target", "secret:archive-repository"));
    }
    sender(&r.plan, connector, recipients, &settings)
}

fn execute(
    r: &Run,
    b: &Binding,
    runtime: Runtime,
    e: &mut Emulator,
) -> Result<Outcome, ConnectorError> {
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, runtime, Journal::default(), &mut sink);
    g.execute(b, &r.run.log, now(&r.run), &r.id, "w1", 60, e)
}

fn body(e: &Emulator, i: usize) -> Value {
    serde_json::from_slice(&e.acted[i].body).unwrap()
}

#[test]
fn each_connector_executes_its_effect_in_the_simulator() {
    // connector, effect, method, what the provider is asked for, the targets reached
    let cases: [(&str, Effect, &str, Value, &[&str]); 7] = [
        (
            "repository-visibility",
            make_public(),
            "PATCH",
            json!({"visibility": "public"}),
            &["secret:archive-repository"],
        ),
        (
            "repository-succession",
            transfer(),
            "POST",
            json!({"transfer": "ownership"}),
            &[LAWYER],
        ),
        (
            "domain-dns-handover",
            transfer(),
            "POST",
            json!({"transfer": "ownership"}),
            &[LAWYER],
        ),
        (
            "collaborator-access",
            grant(Access::Write),
            "PUT",
            json!({"permission": "push"}),
            &[EDITOR, LAWYER],
        ),
        (
            "ssh-key-handover",
            grant(Access::Read),
            "PUT",
            json!({"access": "read"}),
            &[EDITOR, LAWYER],
        ),
        (
            "password-manager-emergency-access",
            grant(Access::Read),
            "PUT",
            json!({"type": "view"}),
            &[EDITOR, LAWYER],
        ),
        (
            "api-token-handover",
            grant(Access::Write),
            "POST",
            json!({"scopes": "read write"}),
            &[EDITOR, LAWYER],
        ),
    ];
    for (connector, effect, method, asked, targets) in cases {
        let r = authorized(&effect);
        let b = binding(&r, connector, "repo.archive");
        let mut e = Emulator::default();
        let o = execute(&r, &b, Runtime::Simulator, &mut e).unwrap();
        assert!(
            o.parts
                .iter()
                .all(|p| p.sent == Some(Delivery::Confirmed { reference: None })),
            "{connector}: {o:?}"
        );
        let reached: Vec<&str> = e.acted.iter().map(|q| q.target.as_str()).collect();
        assert_eq!(reached, targets, "{connector}");
        for (i, q) in e.acted.iter().enumerate() {
            assert_eq!(q.method, method, "{connector}");
            let b = body(&e, i);
            for (k, v) in asked.as_object().unwrap() {
                assert_eq!(&b[k], v, "{connector}: {k}");
            }
            assert_eq!(b["resource"], "repo.archive", "{connector}");
            assert_eq!(b["purpose"], effect.purpose().unwrap(), "{connector}");
            assert_eq!(b["effect_id"], r.id, "{connector}");
            assert_eq!(b["plan"], r.plan.id, "{connector}");
            // No address, account or key is in what the connector wrote.
            let text = String::from_utf8(q.body.clone()).unwrap();
            assert!(!text.contains("secret:"), "{connector}: {text}");
        }
    }
}

#[test]
fn every_access_level_is_asked_for_in_the_providers_words() {
    let expected = [
        (
            "collaborator-access",
            "permission",
            ["pull", "push", "admin"],
        ),
        ("ssh-key-handover", "access", ["read", "write", "admin"]),
        (
            "api-token-handover",
            "scopes",
            ["read", "read write", "admin"],
        ),
    ];
    for (connector, field, words) in expected {
        for (access, word) in [Access::Read, Access::Write, Access::Admin]
            .into_iter()
            .zip(words)
        {
            let r = authorized(&grant(access));
            let mut e = Emulator::default();
            execute(
                &r,
                &binding(&r, connector, "repo.archive"),
                Runtime::Simulator,
                &mut e,
            )
            .unwrap();
            assert_eq!(body(&e, 0)[field], word, "{connector} {access:?}");
        }
    }
}

#[test]
fn none_runs_on_a_host_or_claims_to_be_operational() {
    for (connector, effect) in [
        ("repository-visibility", make_public()),
        ("repository-succession", transfer()),
        ("collaborator-access", grant(Access::Read)),
        ("api-token-handover", grant(Access::Read)),
        ("domain-dns-handover", transfer()),
        ("ssh-key-handover", grant(Access::Read)),
        ("password-manager-emergency-access", grant(Access::Read)),
    ] {
        let r = authorized(&effect);
        let mut e = Emulator::default();
        let err = execute(
            &r,
            &binding(&r, connector, "repo.archive"),
            Runtime::Host,
            &mut e,
        )
        .unwrap_err();
        assert_eq!(err.code(), "denied", "{connector}: {err}");
        assert!(err.to_string().contains("Host runtime"), "{err}");
        assert!(e.received.is_empty(), "{connector}");
        let d = find(connector).unwrap().descriptor();
        assert_eq!(d.awaits, [Await::SignedBindings]);
        assert_eq!(find(connector).unwrap().status()["operational"], false);
        // A browser cannot try it, and its page says why (ADR 0027).
        assert!(gf_connect::notice::of(connector).is_none(), "{connector}");
    }
}

/// A password manager gives a contact a look at the vault or the whole of it. Taking it over shuts
/// its owner out, and no access a plan can grant means that, so writing and administering are refused
/// and never turned into it.
#[test]
fn a_password_manager_gives_reading_and_never_a_takeover() {
    let id = "password-manager-emergency-access";
    for access in [Access::Write, Access::Admin] {
        let r = authorized(&grant(access));
        let mut e = Emulator::default();
        let b = binding(&r, id, "repo.archive");
        let err = execute(&r, &b, Runtime::Simulator, &mut e).unwrap_err();
        assert_eq!(err.code(), "denied", "{access:?}");
        assert!(err.to_string().contains("grants reading only"), "{err}");
        assert!(e.received.is_empty(), "{access:?}");
    }
    let r = authorized(&grant(Access::Read));
    let mut e = Emulator::default();
    let b = binding(&r, id, "repo.archive");
    execute(&r, &b, Runtime::Simulator, &mut e).unwrap();
    assert_eq!(body(&e, 0)["type"], "view");
}

#[test]
fn an_effect_on_another_resource_is_refused_before_anything_is_sent() {
    let r = authorized(&grant(Access::Admin));
    let mut e = Emulator::default();
    let err = execute(
        &r,
        &binding(&r, "collaborator-access", "repo.other"),
        Runtime::Simulator,
        &mut e,
    )
    .unwrap_err();
    assert_eq!(err.code(), "denied");
    assert!(
        err.to_string()
            .contains("the binding acts on repo.other, not on repo.archive"),
        "{err}"
    );
    assert!(e.received.is_empty());
    // A binding without its resource is refused by the binding check itself.
    let mut b = binding(&r, "collaborator-access", "repo.archive");
    b.settings.clear();
    let err = execute(&r, &b, Runtime::Simulator, &mut e).unwrap_err();
    assert!(
        err.to_string().contains("settings.resource is required"),
        "{err}"
    );
    let codes = |b: &Binding| -> Vec<&'static str> {
        let d = find("collaborator-access").unwrap().descriptor();
        b.problems(d, &r.plan, &gf_model::validate::plan_digest(&r.plan))
            .iter()
            .map(|p| p.code)
            .collect()
    };
    assert_eq!(codes(&b), ["required"], "one gap is said once");
    // One given empty is refused too: it would match no effect.
    b.settings.insert("resource".into(), String::new());
    assert_eq!(codes(&b), ["resource_name"]);
    execute(&r, &b, Runtime::Simulator, &mut e).unwrap_err();
    assert!(e.received.is_empty());
}

#[test]
fn a_connector_executes_only_its_own_effect() {
    // An access connector cannot transfer, a transfer cannot publish, and neither releases.
    for (connector, effect) in [
        ("collaborator-access", transfer()),
        ("repository-succession", make_public()),
        ("repository-visibility", grant(Access::Read)),
    ] {
        let r = authorized(&effect);
        let mut b = binding(&r, connector, "repo.archive");
        // The binding check passes either way: give each the shape its connector expects.
        if find(connector).unwrap().descriptor().public {
            b.recipients.clear();
        }
        let mut e = Emulator::default();
        let err = execute(&r, &b, Runtime::Simulator, &mut e).unwrap_err();
        assert!(
            err.to_string().contains("does not execute"),
            "{connector}: {err}"
        );
        assert!(e.received.is_empty());
    }
    // And a messenger cannot grant an access.
    let r = authorized(&grant(Access::Read));
    let b = sender(
        &r.plan,
        "team-notification",
        &[("rcpt.editor", EDITOR), ("rcpt.lawyer", LAWYER)],
        &[],
    );
    let mut e = Emulator::default();
    let err = execute(&r, &b, Runtime::Host, &mut e).unwrap_err();
    assert!(
        err.to_string()
            .contains("does not execute simulated_grant_access"),
        "{err}"
    );
}

#[test]
fn a_lost_answer_is_held_until_a_person_resolves_it() {
    // An access, an ownership or a token whose answer was lost may have been given: it is never
    // asked for again on its own, whether or not its provider drops a repeat.
    for connector in ["collaborator-access", "api-token-handover"] {
        let r = authorized(&grant(Access::Write));
        let b = binding(&r, connector, "repo.archive");
        let mut sink = Memory::default();
        let mut g = Gateway::new(&r.plan, Runtime::Simulator, Journal::default(), &mut sink);
        let mut e = Emulator::new([Fault::LoseAnswer]);
        let first = g
            .execute(&b, &r.run.log, now(&r.run), &r.id, "w1", 60, &mut e)
            .unwrap();
        assert!(
            matches!(first.parts[0].sent, Some(Delivery::Unknown { .. })),
            "{connector}"
        );
        let again = g
            .execute(&b, &r.run.log, now(&r.run), &r.id, "w1", 60, &mut e)
            .unwrap();
        assert_eq!(
            again.parts[0].refused.as_ref().map(|x| x.code()),
            Some("unknown_outcome"),
            "{connector}"
        );
        assert_eq!(
            e.received.len(),
            2,
            "{connector}: one request per recipient, none repeated"
        );
    }
}

/// `prepare` refuses what the gateway never hands it, so a caller that skips the guard is refused
/// too: an intent whose node carries another effect, and a request over the connector's bound.
#[test]
fn prepare_refuses_an_intent_its_node_does_not_carry_and_an_oversized_request() {
    let plan = plan_with(&grant(Access::Read));
    let run = scenario(&plan, "silent-release");
    let granted = evaluate(&plan, &run.log, now(&run));
    let trace = &granted;
    let mut intent = trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_grant_access")
        .unwrap()
        .clone();
    let b = sender(
        &plan,
        "collaborator-access",
        &[("rcpt.editor", EDITOR), ("rcpt.lawyer", LAWYER)],
        &[("resource", "repo.archive")],
    );
    let prepare = |intent: &Intent| {
        COLLABORATOR_ACCESS_GRANTOR.prepare(&Order {
            binding: &b,
            plan: &plan,
            trace,
            intent,
            secrets: &NoSecrets,
        })
    };
    assert!(prepare(&intent).is_ok());
    intent.kind = "simulated_transfer_ownership".into();
    let err = prepare(&intent).unwrap_err();
    assert!(
        err.to_string()
            .contains("carries no simulated_transfer_ownership"),
        "{err}"
    );
    intent.node = "missing".into();
    assert!(prepare(&intent).is_err());
    // Called without the gateway, an access connector refuses a transfer: it asks for no access.
    let r = authorized(&transfer());
    let trace = evaluate(&r.plan, &r.run.log, now(&r.run));
    let kind = "simulated_transfer_ownership";
    let err = COLLABORATOR_ACCESS_GRANTOR
        .prepare(&Order {
            binding: &b,
            plan: &r.plan,
            trace: &trace,
            intent: trace.intents.iter().find(|i| i.kind == kind).unwrap(),
            secrets: &NoSecrets,
        })
        .unwrap_err();
    assert!(
        err.to_string()
            .contains(&format!("does not execute {kind}")),
        "{err}"
    );
    // A purpose no valid plan has makes the request too large; it is refused, never cut.
    let mut big = plan_with(&Effect::GrantAccess {
        resource: "repo.archive".into(),
        recipients: vec!["rcpt.editor".into()],
        access: Access::Read,
        purpose: "x".repeat(20 * 1024),
    });
    big.authorization = None;
    let trace = &granted;
    let intent = trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_grant_access")
        .unwrap();
    let order = Order {
        binding: &b,
        plan: &big,
        trace,
        intent,
        secrets: &NoSecrets,
    };
    let err = SSH_KEY_GRANTOR.prepare(&order).unwrap_err();
    assert!(err.to_string().contains("larger than 16384 bytes"), "{err}");
    // Every delegation adapter waits for signed bindings.
    for d in [
        &REPOSITORY_VISIBILITY_CHANGER,
        &REPOSITORY_SUCCESSION_TRANSFER,
        &DOMAIN_DNS_TRANSFER,
        &API_TOKEN_GRANTOR,
        &EMERGENCY_ACCESS_GRANTOR,
    ] {
        assert!(d.descriptor.awaits == [Await::SignedBindings]);
    }
}
