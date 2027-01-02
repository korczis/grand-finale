//! Fixture plans: embed the Rhai sources, fill test public keys, derive the cautious, the
//! family-legacy, the maintainer-founder and the evening-walk variants and sign every plan with the principal's
//! published test key. Deterministic: Ed25519 signatures are deterministic (RFC 8032), so a
//! second run writes identical bytes.

use crate::util::{json_pretty, Out};
use gf_model::canonical::sha256_tagged;
use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::plan::{
    Coordination, Document, Edge, Effect, Node, NoticeReason, Recipient, RevocationPolicy, Role,
    StandDown, Verifier,
};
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

// --- The defensive family (ADR 0019, M017) -------------------------------------------------------
//
// Nineteen plans under semantics 2, each derived from the journalist plan: the same cycle, keys,
// friends and coordinators, with its own people, content and routes. Every person and document is
// synthetic, every effect is simulated, and no plan carries a class D publication. A route left
// without a node is pruned with the nodes only it reached.

/// The pinned manifest of a synthetic document: the digest of its name, standing in for the
/// digest of content that does not exist.
fn manifest(plan: &str, doc: &str) -> String {
    sha256_tagged(format!("grand-finale/synthetic-manifest/v1:{plan}/{doc}").as_bytes())
}

fn coordination_of(base: &Plan) -> Coordination {
    base.nodes
        .iter()
        .find_map(|n| match &n.spec {
            NodeSpec::Action { coordination, .. } => Some(coordination.clone()),
            _ => None,
        })
        .expect("the journalist plan has an action")
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn release(document: &str, to: &[&str]) -> Effect {
    Effect::SimulatedRelease {
        document: document.into(),
        recipients: ids(to),
    }
}

fn notice(to: &[&str], reason: NoticeReason) -> Effect {
    Effect::SafetyNotice {
        recipients: ids(to),
        reason,
    }
}

fn corroborated(friends: &[&str], threshold: u32) -> Option<StandDown> {
    Some(StandDown::Corroborated {
        friends: ids(friends),
        threshold,
    })
}

/// One action of a defensive plan.
struct Act {
    id: &'static str,
    label: &'static str,
    effect: Effect,
    hold: &'static str,
    stand_down: Option<StandDown>,
}

impl Act {
    fn new(id: &'static str, label: &'static str, effect: Effect, hold: &'static str) -> Act {
        Act {
            id,
            label,
            effect,
            hold,
            stand_down: None,
        }
    }
    fn stand_down(mut self, s: Option<StandDown>) -> Act {
        self.stand_down = s;
        self
    }
}

/// A defensive plan in the making.
struct Draft {
    plan: Plan,
    coordination: Coordination,
}

impl Draft {
    fn new(
        base: &Plan,
        id: &str,
        title: &str,
        principal: &str,
        recipients: &[(&str, &str)],
        documents: &[(&str, &str)],
    ) -> Draft {
        let mut plan = base.clone();
        plan.semantics = Some(2);
        plan.id = id.into();
        plan.title = title.into();
        plan.principal.label = principal.into();
        plan.recipients = recipients
            .iter()
            .map(|(id, label)| Recipient {
                id: (*id).into(),
                label: (*label).into(),
            })
            .collect();
        plan.documents = documents
            .iter()
            .map(|(doc, label)| Document {
                id: (*doc).into(),
                label: (*label).into(),
                synthetic: true,
                manifest_digest: Some(manifest(id, doc)),
            })
            .collect();
        let coordination = coordination_of(base);
        // The friends' route ends in the release node, which each plan gives its own effect.
        plan.nodes.retain(|n| n.id != "release");
        Draft { plan, coordination }
    }

    /// The window: its length, the healthy channels silence needs and the confirmations a reply.
    fn window(mut self, duration: &str, min_healthy: u32, required: u32) -> Draft {
        for n in &mut self.plan.nodes {
            if let NodeSpec::Window {
                duration: d,
                min_healthy_channels,
                required_confirmations,
                ..
            } = &mut n.spec
            {
                *d = duration.into();
                *min_healthy_channels = min_healthy;
                *required_confirmations = required;
                n.label = format!("{duration} answer window");
            }
        }
        self
    }

    /// Route `outcome` of `from` to `to`, replacing the route it had.
    fn route(mut self, from: &str, outcome: &str, to: &str) -> Draft {
        self.plan
            .edges
            .retain(|e| !(e.from == from && e.on == outcome));
        self.plan.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            on: outcome.into(),
        });
        self
    }

    /// Route `outcome` of `from` to a new action.
    fn act(mut self, from: &str, outcome: &str, a: Act) -> Draft {
        if self.plan.node(a.id).is_none() {
            self.plan.nodes.push(Node {
                id: a.id.into(),
                label: a.label.into(),
                spec: NodeSpec::Action {
                    effect: a.effect,
                    coordination: self.coordination.clone(),
                    hold: a.hold.into(),
                    stand_down: a.stand_down,
                },
                ui: None,
            });
        }
        self.route(from, outcome, a.id)
    }

    /// A duress reply's own friends' route: window -duress-> friends-d -collected-> quorum-d, a
    /// copy of the friends and the quorum of the silence route, so that a duress reply reaches a
    /// class C effect only through a friends' quorum (review B2). `contacts` friends who reach the
    /// person end it, as many as the action's stand-down needs. Route `quorum-d`'s `met` next.
    fn guard(mut self, contacts: u32) -> Draft {
        let p = &mut self.plan;
        let mut fd = p.node("friends").expect("the journalist's friends").clone();
        fd.id = "friends-d".into();
        fd.label = format!("{} (after a duress reply)", fd.label);
        if let NodeSpec::Attestation {
            contact_threshold, ..
        } = &mut fd.spec
        {
            *contact_threshold = contacts;
        }
        let mut qd = p.node("quorum").expect("the journalist's quorum").clone();
        qd.id = "quorum-d".into();
        qd.label = format!("{} (after a duress reply)", qd.label);
        if let NodeSpec::Quorum { attestation, .. } = &mut qd.spec {
            *attestation = "friends-d".into();
        }
        p.nodes.extend([fd, qd]);
        self.route("window", "duress", "friends-d")
            .route("friends-d", "contact", "confirmed")
            .route("friends-d", "collected", "quorum-d")
            .route("friends-d", "unknown", "review")
            .route("quorum-d", "unmet", "review")
            .route("quorum-d", "unknown", "review")
    }

    fn revocation_required(mut self) -> Draft {
        self.plan.revocation = Some(RevocationPolicy::Required);
        self
    }

    /// The plan: a window with a duress route takes the duress reply, and every node, edge and
    /// policy no route reaches any more is dropped.
    fn done(mut self) -> Plan {
        let p = &mut self.plan;
        let duress = p.edges.iter().any(|e| e.on == "duress");
        for n in &mut p.nodes {
            if let NodeSpec::Window { duress: d, .. } = &mut n.spec {
                *d = duress;
            }
        }
        let mut reached = std::collections::BTreeSet::from(["schedule".to_string()]);
        loop {
            let more: Vec<String> = p
                .edges
                .iter()
                .filter(|e| reached.contains(&e.from) && !reached.contains(&e.to))
                .map(|e| e.to.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            reached.extend(more);
        }
        p.nodes.retain(|n| reached.contains(&n.id));
        p.edges.retain(|e| reached.contains(&e.from));
        let used: Vec<String> = p
            .nodes
            .iter()
            .flat_map(|n| match &n.spec {
                NodeSpec::Branch { call, .. } => vec![call.policy.clone()],
                NodeSpec::Attestation { grace: Some(c), .. } => vec![c.policy.clone()],
                NodeSpec::Quorum { raise: Some(c), .. } => vec![c.policy.clone()],
                _ => vec![],
            })
            .collect();
        p.policies.retain(|x| used.contains(&x.id));
        self.plan
    }
}

const LAWYER: (&str, &str) = ("rcpt.lawyer", "Synthetic lawyer");
const EDITOR: (&str, &str) = ("rcpt.editor", "Synthetic editor");
const SISTER: (&str, &str) = ("rcpt.sister", "Synthetic sister");
const FLATMATE: (&str, &str) = ("rcpt.flatmate", "Synthetic flatmate");
const BROTHER: (&str, &str) = ("rcpt.brother", "Synthetic brother");
const SUCCESSOR: (&str, &str) = ("rcpt.successor", "Synthetic trusted colleague");

/// The defensive plans, D01 to D20 without D18 (I0542), in the order of the catalogue.
fn defensive(base: &Plan) -> Vec<Plan> {
    let d = |id: &str, title: &str, principal: &str, to: &[(&str, &str)], docs: &[(&str, &str)]| {
        Draft::new(base, id, title, principal, to, docs)
    };
    let ana_ben = || corroborated(&["friend.ana", "friend.ben"], 2);
    let bundle = (
        "doc.bundle",
        "Synthetic limited evidence bundle (no real content)",
    );
    vec![
        // D01: a duress reply, then the friends' quorum, hands a limited bundle to the lawyer; no
        // other route does (I0403 names the duress signal as the only trigger).
        d(
            "defense-blackmail",
            "Synthetic blackmail: a duress reply hands a limited bundle to the lawyer",
            "Synthetic principal (under blackmail)",
            &[LAWYER],
            &[bundle],
        )
        .route("quorum", "met", "review")
        .guard(2)
        .act("quorum-d", "met", Act::new("help", "Hand the bundle to the lawyer after a duress reply and the friends' quorum", release("doc.bundle", &["rcpt.lawyer"]), "24h").stand_down(ana_ben()))
        .done(),
        // D02: a signed request for help tells the specialist counsel; nothing is handed over.
        d(
            "defense-intimate-image-blackmail",
            "Synthetic image blackmail: a signed request for help tells the counsel, nothing is published",
            "Synthetic principal (threatened with intimate images)",
            &[("rcpt.lawyer", "Synthetic specialist counsel")],
            &[],
        )
        .window("3d", 2, 1)
        .act("window", "sos", Act::new("notice-sos", "Tell the counsel about the request for help", notice(&["rcpt.lawyer"], NoticeReason::Sos), "0m"))
        .route("window", "elapsed", "review")
        .done(),
        // D03: a duress reply raises one private notice, and an ordinary check-in does not erase it.
        d(
            "defense-duress-reply",
            "Synthetic duress reply: one private notice, not erased by an ordinary check-in",
            "Synthetic principal (answering under duress)",
            &[SISTER, FLATMATE],
            &[],
        )
        .window("1d", 2, 1)
        .act("window", "duress", Act::new("notice-duress", "Tell the sister and the flatmate about the duress reply", notice(&["rcpt.sister", "rcpt.flatmate"], NoticeReason::Duress), "1h").stand_down(ana_ben()))
        .route("window", "elapsed", "review")
        .done(),
        // D04: a duress reply asks for independent verification; a coerced stand-down needs friends.
        d(
            "defense-forced-disable",
            "Synthetic forced disable: a duress reply asks a trusted colleague to verify the change",
            "Synthetic principal (pressed to switch protection off)",
            &[SUCCESSOR],
            &[],
        )
        .guard(2)
        .act("quorum-d", "met", Act::new("verify", "Ask the colleague to verify the change independently", Effect::SimulatedNotify { recipients: ids(&["rcpt.successor"]), message: "SIMULATED: verify independently the change asked of this protection plan before it is applied.".into() }, "6h").stand_down(corroborated(&["friend.ana", "friend.ben", "friend.cyril"], 2)))
        .route("window", "elapsed", "review")
        .done(),
        // D05: a time-bounded meeting: an SOS or a verified missed return tells the companion.
        d(
            "defense-risky-meeting",
            "Synthetic risky meeting: an SOS or a missed return tells the companion",
            "Synthetic principal (going to a risky meeting)",
            &[("rcpt.sister", "Synthetic companion")],
            &[],
        )
        .window("3h", 1, 1)
        .act("window", "sos", Act::new("notice-sos", "Tell the companion about the SOS", notice(&["rcpt.sister"], NoticeReason::Sos), "0m"))
        .act("window", "elapsed", Act::new("notice-contact", "Tell the companion that contact is lost", notice(&["rcpt.sister"], NoticeReason::ContactLost), "0m"))
        .done(),
        // D06: detention: the friends' verified silence or a duress reply hands instructions to the lawyer.
        d(
            "defense-detention",
            "Synthetic detention: limited instructions go to the lawyer",
            "Synthetic principal (at risk of detention)",
            &[LAWYER],
            &[("doc.instructions", "Synthetic instructions for the lawyer (no real content)")],
        )
        .act("quorum", "met", Act::new("release", "Release the instructions to the lawyer", release("doc.instructions", &["rcpt.lawyer"]), "24h"))
        .guard(2)
        .act("quorum-d", "met", Act::new("help", "Hand the instructions to the lawyer after a duress reply and the friends' quorum", release("doc.instructions", &["rcpt.lawyer"]), "24h").stand_down(ana_ben()))
        .done(),
        // D07: stalking: only the person's signed escalation acts, and it tells the safe contact.
        // Silence releases nothing here: the trigger of D07 is an explicit escalation, and an SOS
        // reaches only a class A notice (S1a), so the chronology stays with the person.
        d(
            "defense-stalking",
            "Synthetic stalking: a signed escalation tells the safe contact",
            "Synthetic principal (being followed)",
            &[("rcpt.sister", "Synthetic safe contact")],
            &[],
        )
        .act("window", "sos", Act::new("notice-sos", "Tell the safe contact about the escalation", notice(&["rcpt.sister"], NoticeReason::Sos), "0m"))
        .route("quorum", "met", "review")
        .done(),
        // D08: a safe departure: checkpoints within 12 hours, helpers told on an SOS or a missed one.
        d(
            "defense-safe-departure",
            "Synthetic safe departure: missed checkpoints tell the two helpers",
            "Synthetic principal (leaving a dangerous home)",
            &[SISTER, BROTHER],
            &[],
        )
        .window("12h", 1, 1)
        .act("window", "sos", Act::new("notice-sos", "Tell the helpers about the SOS", notice(&["rcpt.sister", "rcpt.brother"], NoticeReason::Sos), "0m"))
        .act("window", "elapsed", Act::new("notice-contact", "Tell the helpers that a checkpoint was missed", notice(&["rcpt.sister", "rcpt.brother"], NoticeReason::ContactLost), "0m"))
        .done(),
        // D09: a journalist: the publishable text to the editor and the lawyer.
        d(
            "defense-journalist-under-pressure",
            "Synthetic journalist under pressure: the publishable text goes to the editor",
            "Synthetic principal (journalist under pressure)",
            &[EDITOR, LAWYER],
            &[("doc.story", "Synthetic publishable text (no real content)")],
        )
        .act("quorum", "met", Act::new("release", "Release the text to the editor and the lawyer", release("doc.story", &["rcpt.editor", "rcpt.lawyer"]), "24h"))
        .guard(2)
        .act("quorum-d", "met", Act::new("help", "Hand the text to the editor after a duress reply and the friends' quorum", release("doc.story", &["rcpt.editor"]), "24h").stand_down(ana_ben()))
        .done(),
        // D10: a whistleblower: one bundle to independent counsel, only on revocation-checked evidence.
        d(
            "defense-whistleblower",
            "Synthetic whistleblower: one bundle to independent counsel, on revocation-checked evidence",
            "Synthetic principal (whistleblower)",
            &[("rcpt.lawyer", "Synthetic independent counsel")],
            &[bundle],
        )
        .act("quorum", "met", Act::new("release", "Release the bundle to the counsel", release("doc.bundle", &["rcpt.lawyer"]), "48h"))
        .revocation_required()
        .done(),
        // D11: evidence under pressure: a pinned, versioned archive to the custodian after a long hold.
        d(
            "defense-evidence-destruction",
            "Synthetic pressure to destroy evidence: the pinned archive goes to the custodian",
            "Synthetic principal (pressed to destroy evidence)",
            &[("rcpt.lawyer", "Synthetic custodian")],
            &[("doc.archive", "Synthetic versioned evidence archive (no real content)")],
        )
        .act("quorum", "met", Act::new("release", "Release the archive to the custodian", release("doc.archive", &["rcpt.lawyer"]), "72h").stand_down(Some(StandDown::Plain)))
        .done(),
        // D12: a threatened witness: their own duress reply hands the signed statement to the lawyer.
        d(
            "defense-threatened-witness",
            "Synthetic threatened witness: the signed statement goes to the lawyer",
            "Synthetic principal (threatened witness)",
            &[LAWYER],
            &[("doc.statement", "Synthetic signed statement (no real content)")],
        )
        .guard(1)
        .act("quorum-d", "met", Act::new("help", "Hand the statement to the lawyer after a signed duress reply and the friends' quorum", release("doc.statement", &["rcpt.lawyer"]), "12h").stand_down(corroborated(&["friend.cyril"], 1)))
        .route("window", "elapsed", "review")
        .done(),
        // D13: a seized phone: the revoked key reassures nobody, and verified silence tells the sister.
        d(
            "defense-seized-phone",
            "Synthetic seized phone: a revoked key cannot reassure, silence tells the sister",
            "Synthetic principal (phone seized)",
            &[SISTER],
            &[],
        )
        .act("window", "elapsed", Act::new("notice-contact", "Tell the sister that contact is lost", notice(&["rcpt.sister"], NoticeReason::ContactLost), "0m"))
        .done(),
        // D14: a taken-over account: a reply needs two channels, so one account never suffices.
        d(
            "defense-account-takeover",
            "Synthetic account takeover: a reply needs two channels",
            "Synthetic principal (account taken over)",
            &[LAWYER],
            &[bundle],
        )
        .window("7d", 2, 2)
        .act("quorum", "met", Act::new("release", "Release the bundle to the lawyer", release("doc.bundle", &["rcpt.lawyer"]), "24h"))
        .done(),
        // D15: a compromised friend is revoked; the quorum keeps its threshold.
        d(
            "defense-compromised-contact",
            "Synthetic compromised contact: a revoked friend never lowers the quorum",
            "Synthetic principal (a trusted contact at risk)",
            &[EDITOR],
            &[("doc.dossier", "Synthetic dossier (no real content)")],
        )
        .act("quorum", "met", Act::new("release", "Release the dossier to the editor", release("doc.dossier", &["rcpt.editor"]), "24h"))
        .done(),
        // D16: forged reassurance is refused; verified silence still tells the flatmate.
        d(
            "defense-forged-reassurance",
            "Synthetic forged reassurance: a forged reply never stands for the principal",
            "Synthetic principal (someone answers in their name)",
            &[FLATMATE],
            &[],
        )
        .act("window", "elapsed", Act::new("notice-contact", "Tell the flatmate that contact is lost", notice(&["rcpt.flatmate"], NoticeReason::ContactLost), "0m"))
        .done(),
        // D17: cut off: an outage is unknown, never silence. The plan pauses and tells nobody (I0541).
        d(
            "defense-cut-off",
            "Synthetic cut-off: an outage is unknown, never silence",
            "Synthetic principal (out of reach)",
            &[BROTHER],
            &[],
        )
        .window("2d", 2, 1)
        .act("window", "elapsed", Act::new("notice-contact", "Tell the brother that contact is lost", notice(&["rcpt.brother"], NoticeReason::ContactLost), "0m"))
        .done(),
        // D18 (a blocked provider whose delivery falls back to the lawyer) needs delivery states and a
        // fallback, which are not built: I0542.
        // D19: a pressed custodian is revoked; the two others keep the threshold.
        d(
            "defense-custodian-pressure",
            "Synthetic custodian pressure: a revoked custodian never lowers the threshold",
            "Synthetic principal (a custodian under pressure)",
            &[SUCCESSOR],
            &[("doc.archive", "Synthetic archive (no real content)")],
        )
        .act("quorum", "met", Act::new("release", "Release the archive to the trusted colleague", release("doc.archive", &["rcpt.successor"]), "24h"))
        .revocation_required()
        .done(),
        // D20: temporary delegation: bounded instructions with an explicit expiry.
        d(
            "defense-temporary-delegation",
            "Synthetic temporary delegation: bounded instructions with an expiry",
            "Synthetic principal (away, delegating for a while)",
            &[SUCCESSOR],
            &[],
        )
        .act("quorum", "met", Act::new("release", "Tell the colleague the bounded instructions", Effect::SimulatedNotify { recipients: ids(&["rcpt.successor"]), message: "SIMULATED: bounded instructions for 14 days; they expire then and control returns to the principal.".into() }, "24h").stand_down(Some(StandDown::Plain)))
        .done(),
    ]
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
    for plan in defensive(&base) {
        let plan = finish(plan, root)?;
        out.write(
            root,
            &format!("fixtures/plans/{}.plan.json", plan.id),
            &json_pretty(&plan),
        )?;
    }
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
