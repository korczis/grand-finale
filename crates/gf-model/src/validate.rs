//! Validation of a plan: the enforcement boundary for structure, references, bounds and the static
//! safety invariants. The editor shows this report; it never replaces it.
//!
//! Static safety invariant S1: every path from the schedule to an `action` node of class C or D
//! passes a `window` by its `elapsed` edge and a `quorum` by its `met` edge, takes no `unknown`
//! edge and no window's `sos` edge. The runtime re-checks the same invariant on the path a cycle
//! actually took (runtime invariant R1).
//!
//! A class A safety notice (ADR 0015 decision 4) has its own rule, S1a: every path to a notice
//! raised for an SOS passes a window's `sos` edge, every path to a notice for lost contact passes a
//! window's `elapsed` edge and no `sos` edge, and neither takes an `unknown` edge. A window's
//! `sos` outcome is optional: without an edge, the runtime records the SOS and routes nothing.
//!
//! Semantics 2 (ADR 0019) adds S1b: a path through a window's `duress` edge reaches only what
//! [`path_refusal`] lists by name, a duress notice, or a simulated release or notify behind a met
//! quorum, and no second challenge. What an action has to declare under semantics 2 is decided in
//! [`action_refusal`], which the runtime asks again on the path a cycle took. Every field
//! semantics 2 adds is refused under semantics 1 as `needs_semantics_2`.

use crate::canonical::{digest_value, plan_signing_view};
use crate::crypto::verify_statement;
use crate::evidence::plan_statement;
use crate::passes::{self, RouteQuestion, Routes};
use crate::plan::*;
use crate::routes::{corroboration_after, leads};
use crate::soonest::{soonest, waits, Soonest, Wait};
use crate::time::{parse_instant, parse_span, DAY, HEALTH_SETTLE, HOUR};
use algoglyph_kernels::workflow::planner::{topo_order, Binding, PortRef, INPUT_NODE};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_NODES: usize = 64;
pub const MAX_EDGES: usize = 128;
pub const MAX_VERIFIERS: usize = 32;
pub const MAX_POLICY_BYTES: usize = 16 * 1024;
pub const MAX_LABEL: usize = 200;
pub const MAX_PLAN_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub code: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImplicitEdge {
    pub from: String,
    pub on: String,
}

/// What the validator inferred from the declared plan; shown to the operator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Inferred {
    /// Capabilities the selected nodes require (see the adapter registry).
    pub capabilities: Vec<String>,
    /// Outcomes without an edge that the runtime routes to a safe pause.
    pub implicit_pauses: Vec<ImplicitEdge>,
    /// Evaluation order (AlgoGlyph's Kahn order, ready nodes in id order).
    pub order: Vec<String>,
    /// Distinct schedule-to-action paths.
    pub action_paths: u64,
    /// Nodes not reachable from the schedule.
    pub unreachable: Vec<String>,
    /// The least time from a due check-in to each action (a valid plan only).
    pub soonest: Vec<Soonest>,
    /// The plan's edges with the least time along each, the question `soonest` answers.
    pub waits: Vec<Wait>,
    /// The routes invariant S1 is decided on, as a question for another implementation. An unsafe
    /// plan has one too; a plan with a cycle, a dangling edge or no single schedule has none.
    pub routes: Option<RouteQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum AuthState {
    Valid,
    Missing,
    Invalid { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub ok: bool,
    pub digest: Option<String>,
    pub authorization: AuthState,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub inferred: Inferred,
}

fn issue(code: &str, path: impl Into<String>, message: impl Into<String>) -> Issue {
    Issue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
    }
}

/// A field ADR 0019 adds, refused under semantics 1.
fn needs_semantics_2(path: impl Into<String>, what: &str) -> Issue {
    let message = format!("{what} needs semantics: 2 (ADR 0019)");
    issue("needs_semantics_2", path, message)
}

/// `sha256:` and 64 lowercase hex digits.
fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

pub fn valid_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// Where a JSON value stopped being a plan. serde says what it met and not where, so every part is
/// read alone: the place is a part refused for the very reason the whole plan was. Empty when the
/// reason lies in no part, such as a field the plan lacks or does not know.
fn refused_at(plan: &Value, reason: &str) -> String {
    fn is<T: DeserializeOwned>(part: &Value, reason: &str) -> bool {
        T::deserialize(part).is_err_and(|e| e.to_string() == reason)
    }
    fn field<T: DeserializeOwned>(plan: &Value, name: &str, reason: &str) -> Option<String> {
        is::<T>(plan.get(name)?, reason).then(|| name.to_string())
    }
    fn list<T: DeserializeOwned>(plan: &Value, name: &str, reason: &str) -> Option<String> {
        match plan.get(name)?.as_array() {
            Some(all) => {
                let i = all.iter().position(|part| is::<T>(part, reason))?;
                Some(format!("{name}[{i}]"))
            }
            None => field::<Vec<T>>(plan, name, reason),
        }
    }
    let strings = ["schema", "id", "title", "parent_digest"];
    list::<Node>(plan, "nodes", reason)
        .or_else(|| list::<Edge>(plan, "edges", reason))
        .or_else(|| list::<Verifier>(plan, "verifiers", reason))
        .or_else(|| list::<Channel>(plan, "channels", reason))
        .or_else(|| list::<Recipient>(plan, "recipients", reason))
        .or_else(|| list::<Document>(plan, "documents", reason))
        .or_else(|| list::<Policy>(plan, "policies", reason))
        .or_else(|| field::<Principal>(plan, "principal", reason))
        .or_else(|| field::<Option<Authorization>>(plan, "authorization", reason))
        .or_else(|| field::<u32>(plan, "revision", reason))
        .or_else(|| field::<Option<u32>>(plan, "semantics", reason))
        .or_else(|| field::<Option<RevocationPolicy>>(plan, "revocation", reason))
        .or_else(|| {
            strings
                .iter()
                .find_map(|name| field::<String>(plan, name, reason))
        })
        .unwrap_or_default()
}

/// The algorithms a verifier may name, as `bad_algorithm` lists them.
const ALGORITHM_NAMES: &str = "ed25519, webauthn-es256, webauthn-ed25519, eip191 or ssh-ed25519";

/// A verifier's key is encoded as its algorithm says (ADR 0020), and only a passkey names a
/// credential. A key other than Ed25519 answers challenges only, so its role is `principal`.
fn check_verifier(i: usize, v: &Verifier, errors: &mut Vec<Issue>) {
    use crate::canonical::unhex;
    use crate::proofs::{eip191, git, webauthn};
    // A new algorithm takes one spelling per key (lowercase hex digits, no comment), so that
    // `shared_key` compares keys, not spellings. Ed25519 keeps the rule it always had.
    let hex_of = |n: usize| {
        v.public_key.len() == 2 * n
            && v.public_key
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let (fits, wanted) = match v.algorithm.as_str() {
        "ed25519" => (
            unhex(&v.public_key).map(|b| b.len()) == Some(32),
            "32 bytes, lowercase hex",
        ),
        webauthn::ED25519 => (hex_of(32), "32 bytes, lowercase hex"),
        webauthn::ES256 => (
            hex_of(65)
                && unhex(&v.public_key)
                    .is_some_and(|b| p256::ecdsa::VerifyingKey::from_sec1_bytes(&b).is_ok()),
            "the SEC1 uncompressed P-256 point: 65 bytes, lowercase hex, starting 04",
        ),
        eip191::ALGORITHM => (hex_of(20), "the 20-byte address, lowercase hex, without 0x"),
        git::SSH_ED25519 => (
            ssh_key::PublicKey::from_openssh(&v.public_key).is_ok_and(|k| {
                k.algorithm() == ssh_key::Algorithm::Ed25519
                    && k.comment().is_empty()
                    && k.to_openssh().is_ok_and(|line| line == v.public_key)
            }),
            "the OpenSSH line 'ssh-ed25519 <base64>' as ssh-keygen writes it, without a comment",
        ),
        _ => {
            errors.push(issue(
                "bad_algorithm",
                format!("verifiers[{i}].algorithm"),
                format!("one of {ALGORITHM_NAMES}"),
            ));
            (
                unhex(&v.public_key).map(|b| b.len()) == Some(32),
                "32 bytes, lowercase hex",
            )
        }
    };
    if !fits {
        errors.push(issue(
            "bad_public_key",
            format!("verifiers[{i}].public_key"),
            wanted,
        ));
    }
    let passkey = v.algorithm.starts_with("webauthn-");
    let path = format!("verifiers[{i}].credential_id");
    match (&v.credential_id, passkey) {
        (None, true) => errors.push(issue(
            "no_credential_id",
            path,
            "a passkey names the credential a page asks the authenticator for",
        )),
        (Some(_), false) => errors.push(issue(
            "credential_id_not_passkey",
            path,
            "only a webauthn-* verifier has a credential id",
        )),
        (Some(id), true) => {
            use base64ct::{Base64UrlUnpadded, Encoding};
            let n = Base64UrlUnpadded::decode_vec(id).map_or(0, |b| b.len());
            if !(16..=1023).contains(&n) {
                errors.push(issue(
                    "bad_credential_id",
                    path,
                    "base64url without padding, 16 to 1023 bytes",
                ));
            }
        }
        (None, false) => {}
    }
    let response_key = v.algorithm != "ed25519"
        && crate::proofs::ALGORITHMS
            .iter()
            .any(|(a, _)| *a == v.algorithm);
    if response_key && v.role != Role::Principal {
        errors.push(issue(
            "response_key_role",
            format!("verifiers[{i}].role"),
            "a passkey, an address or an SSH key answers challenges only: its role is principal",
        ));
    }
}

/// A channel's proof fits its kind and the key that answers on it; a passkey channel names its
/// relying party, and no other channel does.
fn check_channel(i: usize, c: &Channel, plan: &Plan, errors: &mut Vec<Issue>) {
    let path = |f: &str| format!("channels[{i}].{f}");
    let answering = plan.verifier(c.answering(&plan.principal));
    if let Some(id) = &c.verifier {
        if answering.map(|v| v.role) != Some(Role::Principal) {
            errors.push(issue(
                "bad_channel_verifier",
                path("verifier"),
                format!("'{id}' must name a verifier with role principal"),
            ));
        }
        // A code proves no key: a reply on the channel would name a key that proved nothing,
        // and revoking that key would stop nothing.
        if c.proof == ResponseProof::Code {
            errors.push(issue(
                "code_channel_names_verifier",
                path("verifier"),
                format!("a code needs no key: leave '{id}' out of a code channel"),
            ));
        }
    }
    let proof = serde_json::to_value(c.proof).unwrap();
    let proof = proof.as_str().unwrap();
    let kind = match c.proof {
        ResponseProof::Code | ResponseProof::Signature => None,
        ResponseProof::Webauthn => Some(ChannelKind::Page),
        ResponseProof::Eip191 => Some(ChannelKind::Chain),
        ResponseProof::GitCommit => Some(ChannelKind::Git),
    };
    if let Some(k) = kind.filter(|k| *k != c.kind) {
        let k = serde_json::to_value(k).unwrap();
        errors.push(issue(
            "proof_kind_mismatch",
            path("kind"),
            format!(
                "a {proof} proof is answered on a {} channel",
                k.as_str().unwrap()
            ),
        ));
    }
    if let Some(v) = answering.filter(|v| !crate::proofs::answers_with(&v.algorithm, c.proof)) {
        errors.push(issue(
            "proof_key_mismatch",
            path("proof"),
            format!("'{}' ({}) makes no {proof} proof", v.id, v.algorithm),
        ));
    }
    match (&c.relying_party, c.proof == ResponseProof::Webauthn) {
        (None, true) => errors.push(issue(
            "no_relying_party",
            path("relying_party"),
            "a passkey channel names its RP ID and the origins its page may have",
        )),
        (Some(_), false) => errors.push(issue(
            "relying_party_not_passkey",
            path("relying_party"),
            "only a webauthn channel has a relying party",
        )),
        (Some(rp), true) => check_relying_party(rp, &path("relying_party"), errors),
        (None, false) => {}
    }
}

/// The most origins a passkey channel lists.
const MAX_ORIGINS: usize = 8;

/// An RP ID is a domain name; each origin is `https://<host>[:<port>]` (plain `http` only for
/// `localhost`) whose host is the RP ID or a name under it, as WebAuthn scopes a credential.
fn check_relying_party(rp: &RelyingParty, path: &str, errors: &mut Vec<Issue>) {
    if !valid_host(&rp.id) {
        errors.push(issue(
            "bad_rp_id",
            format!("{path}.id"),
            "a domain name in lowercase, such as example.org",
        ));
    }
    if rp.origins.is_empty() || rp.origins.len() > MAX_ORIGINS {
        errors.push(issue(
            "bad_origins",
            format!("{path}.origins"),
            format!("1 to {MAX_ORIGINS} origins"),
        ));
    }
    let under = format!(".{}", rp.id);
    for (j, o) in rp.origins.iter().enumerate() {
        if !origin_host(o).is_some_and(|h| h == rp.id || h.ends_with(&under)) {
            errors.push(issue(
                "bad_origin",
                format!("{path}.origins[{j}]"),
                format!(
                    "'{o}' is no https://<host>[:port] (http only for localhost) whose host is {} \
                     or under it",
                    rp.id
                ),
            ));
        }
    }
}

/// The host of an origin, or `None` when it is not `https://<host>[:<port>]` or
/// `http://localhost[:<port>]`.
fn origin_host(origin: &str) -> Option<&str> {
    let (secure, rest) = match origin.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, origin.strip_prefix("http://")?),
    };
    let host = match rest.split_once(':') {
        Some((h, port))
            if (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit()) =>
        {
            h
        }
        Some(_) => return None,
        None => rest,
    };
    (valid_host(host) && (secure || host == "localhost")).then_some(host)
}

/// A host name in lowercase: dot-separated labels of letters, digits and inner hyphens.
fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').all(|l| {
            (1..=63).contains(&l.len())
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Parse a plan from JSON text, refusing unknown fields, then validate it.
pub fn parse_and_validate(text: &str) -> (Option<Plan>, Report) {
    let empty = |e: Issue| Report {
        ok: false,
        digest: None,
        authorization: AuthState::Missing,
        errors: vec![e],
        warnings: vec![],
        inferred: Inferred::default(),
    };
    if text.len() > MAX_PLAN_BYTES {
        return (
            None,
            empty(issue(
                "too_large",
                "",
                format!("a plan is at most {MAX_PLAN_BYTES} bytes"),
            )),
        );
    }
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return (
                None,
                empty(issue(
                    "malformed_json",
                    format!("line {}", e.line()),
                    e.to_string(),
                )),
            )
        }
    };
    let plan: Plan = match serde_json::from_value(value.clone()) {
        Ok(p) => p,
        Err(e) => {
            let reason = e.to_string();
            return (
                None,
                empty(issue("schema", refused_at(&value, &reason), reason)),
            );
        }
    };
    let report = validate(&plan);
    (Some(plan), report)
}

/// The digest of a plan (GF-CJ1 without `authorization` and node `ui`).
pub fn plan_digest(plan: &Plan) -> String {
    let v = serde_json::to_value(plan).expect("plans serialize");
    digest_value(&plan_signing_view(&v)).expect("plans hold integers only")
}

/// Validate a parsed plan.
pub fn validate(plan: &Plan) -> Report {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut inferred = Inferred::default();
    let mut caps: BTreeSet<String> = BTreeSet::new();

    if plan.schema != PLAN_SCHEMA {
        errors.push(issue(
            "schema_version",
            "schema",
            format!(
                "expected {PLAN_SCHEMA}, found '{}'; see docs/wiki/Plan-Schema.md, 'Another version of the format'",
                plan.schema
            ),
        ));
    }
    if !valid_id(&plan.id) {
        errors.push(issue("bad_id", "id", "ids match ^[a-z][a-z0-9._-]{0,63}$"));
    }
    if plan.revision == 0 {
        errors.push(issue("bad_revision", "revision", "revisions start at 1"));
    }
    let v2 = plan.semantics() == 2;
    if plan.revision > 1 && plan.parent_digest.is_none() {
        // Without it the chain `validate_revision` checks has no link.
        if v2 {
            errors.push(issue(
                "needs_parent_digest",
                "parent_digest",
                "a semantics 2 revision after 1 names the digest it replaces",
            ));
        } else {
            warnings.push(issue(
                "no_parent",
                "parent_digest",
                "a revision after 1 should name the digest it replaces",
            ));
        }
    }
    if !matches!(plan.semantics(), 1 | 2) {
        errors.push(issue("bad_semantics", "semantics", "semantics is 1 or 2"));
    }
    if plan.revocation.is_some() && !v2 {
        errors.push(needs_semantics_2("revocation", "a revocation policy"));
    }
    if plan.title.is_empty() || plan.title.len() > MAX_LABEL {
        errors.push(issue(
            "bad_label",
            "title",
            format!("1..={MAX_LABEL} bytes"),
        ));
    }

    // Unique ids across every declared collection.
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut check_id = |id: &str, path: String, errors: &mut Vec<Issue>| {
        if !valid_id(id) {
            errors.push(issue(
                "bad_id",
                path.clone(),
                format!("'{id}' does not match ^[a-z][a-z0-9._-]{{0,63}}$"),
            ));
        }
        if id == INPUT_NODE {
            errors.push(issue(
                "reserved_id",
                path.clone(),
                format!("'{INPUT_NODE}' is reserved"),
            ));
        }
        if let Some(prev) = seen.insert(id.to_string(), path.clone()) {
            errors.push(issue(
                "duplicate_id",
                path,
                format!("'{id}' is already used at {prev}"),
            ));
        }
    };
    for (i, v) in plan.verifiers.iter().enumerate() {
        check_id(&v.id, format!("verifiers[{i}].id"), &mut errors);
    }
    for (i, c) in plan.channels.iter().enumerate() {
        check_id(&c.id, format!("channels[{i}].id"), &mut errors);
    }
    for (i, r) in plan.recipients.iter().enumerate() {
        check_id(&r.id, format!("recipients[{i}].id"), &mut errors);
    }
    for (i, d) in plan.documents.iter().enumerate() {
        check_id(&d.id, format!("documents[{i}].id"), &mut errors);
    }
    for (i, p) in plan.policies.iter().enumerate() {
        check_id(&p.id, format!("policies[{i}].id"), &mut errors);
    }
    for (i, n) in plan.nodes.iter().enumerate() {
        check_id(&n.id, format!("nodes[{i}].id"), &mut errors);
    }

    // Bounds.
    if plan.nodes.len() > MAX_NODES {
        errors.push(issue(
            "too_many_nodes",
            "nodes",
            format!("at most {MAX_NODES}"),
        ));
    }
    if plan.edges.len() > MAX_EDGES {
        errors.push(issue(
            "too_many_edges",
            "edges",
            format!("at most {MAX_EDGES}"),
        ));
    }
    if plan.verifiers.len() > MAX_VERIFIERS {
        errors.push(issue(
            "too_many_verifiers",
            "verifiers",
            format!("at most {MAX_VERIFIERS}"),
        ));
    }

    // Declared collections.
    let role_of = |id: &str| plan.verifier(id).map(|v| v.role);
    match role_of(&plan.principal.verifier) {
        Some(Role::Principal) => {}
        _ => errors.push(issue(
            "bad_principal",
            "principal.verifier",
            "must name a verifier with role principal",
        )),
    }
    for (i, v) in plan.verifiers.iter().enumerate() {
        check_verifier(i, v, &mut errors);
    }
    if plan
        .verifier(&plan.principal.verifier)
        .is_some_and(|v| v.algorithm != "ed25519")
    {
        errors.push(issue(
            "principal_key_not_ed25519",
            "principal.verifier",
            "the principal's own key signs cancellations and revisions with Ed25519; a passkey, \
             an address or an SSH key answers challenges on a channel that names it",
        ));
    }
    let mut keys: BTreeMap<&str, &str> = BTreeMap::new();
    for v in &plan.verifiers {
        if let Some(other) = keys.insert(v.public_key.as_str(), v.id.as_str()) {
            errors.push(issue(
                "shared_key",
                format!("verifiers.{}", v.id),
                format!("shares its key with '{other}'; independent identities need distinct keys"),
            ));
        }
    }
    for (i, c) in plan.channels.iter().enumerate() {
        if c.carrier != "simulated" {
            errors.push(issue(
                "live_carrier",
                format!("channels[{i}].carrier"),
                "this release runs simulated carriers only; real carriers are inert",
            ));
        }
        caps.insert(format!(
            "channel.{}.simulated",
            serde_json::to_value(c.kind).unwrap().as_str().unwrap()
        ));
        let verify = match c.proof {
            ResponseProof::Code => None,
            ResponseProof::Signature => Some("crypto.ed25519.verify"),
            ResponseProof::Webauthn => Some("crypto.webauthn.verify"),
            ResponseProof::Eip191 => Some("crypto.eip191.verify"),
            ResponseProof::GitCommit => Some("crypto.sshsig.verify"),
        };
        caps.extend(verify.map(String::from));
        check_channel(i, c, plan, &mut errors);
    }
    for (i, d) in plan.documents.iter().enumerate() {
        if !d.synthetic {
            errors.push(issue(
                "real_document",
                format!("documents[{i}].synthetic"),
                "only synthetic documents may be named",
            ));
        }
        if let Some(m) = &d.manifest_digest {
            let path = format!("documents[{i}].manifest_digest");
            if !v2 {
                errors.push(needs_semantics_2(path.clone(), "a manifest digest"));
            }
            if !is_digest(m) {
                errors.push(issue(
                    "bad_manifest_digest",
                    path,
                    "sha256: and 64 lowercase hex digits",
                ));
            }
        }
    }
    for (i, p) in plan.policies.iter().enumerate() {
        if p.language != "rhai" {
            errors.push(issue(
                "bad_language",
                format!("policies[{i}].language"),
                "policies are Rhai",
            ));
        }
        if p.source.len() > MAX_POLICY_BYTES {
            errors.push(issue(
                "policy_too_large",
                format!("policies[{i}].source"),
                format!("at most {MAX_POLICY_BYTES} bytes"),
            ));
        }
    }

    // Nodes.
    let schedules: Vec<&Node> = plan
        .nodes
        .iter()
        .filter(|n| matches!(n.spec, NodeSpec::Schedule { .. }))
        .collect();
    if schedules.len() != 1 {
        errors.push(issue(
            "schedule_count",
            "nodes",
            format!(
                "exactly one schedule node is required, found {}",
                schedules.len()
            ),
        ));
    }
    let node_ids: BTreeSet<&str> = plan.nodes.iter().map(|n| n.id.as_str()).collect();
    let span = |s: &str, path: String, lo: i64, hi: i64, errors: &mut Vec<Issue>| -> Option<i64> {
        match parse_span(s) {
            Ok(v) if v >= lo && v <= hi => Some(v),
            Ok(_) => {
                errors.push(issue(
                    "span_bounds",
                    path,
                    format!(
                        "'{s}' is outside {}..={}",
                        crate::time::format_span(lo),
                        crate::time::format_span(hi)
                    ),
                ));
                None
            }
            Err(e) => {
                errors.push(issue("bad_span", path, e.0));
                None
            }
        }
    };
    let check_call =
        |call: &PolicyCall, path: String, errors: &mut Vec<Issue>, caps: &mut BTreeSet<String>| {
            caps.insert("rhai.policy".into());
            if plan.policy(&call.policy).is_none() {
                errors.push(issue(
                    "unknown_policy",
                    path,
                    format!("no policy '{}'", call.policy),
                ));
            }
        };
    for (i, n) in plan.nodes.iter().enumerate() {
        let p = |f: &str| format!("nodes[{i}].spec.{f}");
        if n.label.is_empty() || n.label.len() > MAX_LABEL {
            errors.push(issue(
                "bad_label",
                format!("nodes[{i}].label"),
                format!("1..={MAX_LABEL} bytes"),
            ));
        }
        match &n.spec {
            NodeSpec::Schedule { every, first } => {
                span(every, p("every"), DAY, 365 * DAY, &mut errors);
                if let Err(e) = parse_instant(first) {
                    errors.push(issue("bad_instant", p("first"), e.0));
                }
                caps.insert("clock.virtual".into());
            }
            NodeSpec::Challenge { channels, purpose } => {
                if channels.is_empty() {
                    errors.push(issue(
                        "no_channels",
                        p("channels"),
                        "a challenge needs at least one channel",
                    ));
                }
                let mut named = BTreeSet::new();
                for c in channels {
                    // A window counts healthy channels, and one named twice would count as two.
                    if !named.insert(c) {
                        errors.push(issue(
                            "duplicate_channel",
                            p("channels"),
                            format!("'{c}' is named more than once"),
                        ));
                    }
                    if plan.channel(c).is_none() {
                        errors.push(issue(
                            "unknown_channel",
                            p("channels"),
                            format!("no channel '{c}'"),
                        ));
                    }
                }
                if !valid_id(purpose) {
                    errors.push(issue(
                        "bad_purpose",
                        p("purpose"),
                        "a purpose is an id such as liveness",
                    ));
                }
            }
            NodeSpec::Window {
                challenge,
                duration,
                required_confirmations,
                min_healthy_channels,
                duress,
            } => {
                if *duress {
                    if !v2 {
                        errors.push(needs_semantics_2(p("duress"), "a duress reply"));
                    }
                    // Whoever holds the plan computes the code of any statement, so only a
                    // signature says duress.
                    if !plan.asks_on(challenge, |c| c.proof != ResponseProof::Code) {
                        errors.push(issue(
                            "duress_needs_signature_channel",
                            p("duress"),
                            "a duress reply counts only as a signature: the challenge needs a channel that signs",
                        ));
                    }
                }
                span(duration, p("duration"), HOUR, 90 * DAY, &mut errors);
                // The runtime waits up to an hour after the window for the channels' reports. A
                // window that fills the period then runs past the next cycle's slot.
                let every = match plan.schedule().map(|s| &s.spec) {
                    Some(NodeSpec::Schedule { every, .. }) => parse_span(every).ok(),
                    _ => None,
                };
                if let (Some(every), Ok(window)) = (every, parse_span(duration)) {
                    if window + HEALTH_SETTLE > every {
                        warnings.push(issue(
                            "window_fills_the_period",
                            p("duration"),
                            "the window and the hour its channel reports may take leave no time before the next cycle: that cycle is skipped",
                        ));
                    }
                }
                // Confirmations are counted per channel, so more than the challenge uses could
                // never be given and every cycle would end in silence.
                let mut most = 3;
                match plan.node(challenge).map(|c| &c.spec) {
                    Some(NodeSpec::Challenge { channels, .. }) => {
                        let distinct: BTreeSet<&String> = channels.iter().collect();
                        most = distinct.len().clamp(1, 3);
                        if *min_healthy_channels == 0
                            || *min_healthy_channels as usize > channels.len()
                        {
                            errors.push(issue(
                                "bad_health_threshold",
                                p("min_healthy_channels"),
                                format!("1..={} (the challenge's channels)", channels.len()),
                            ));
                        }
                    }
                    Some(_) => errors.push(issue(
                        "bad_reference",
                        p("challenge"),
                        format!("'{challenge}' is not a challenge node"),
                    )),
                    None => errors.push(issue(
                        "missing_reference",
                        p("challenge"),
                        format!("there is no node '{challenge}'"),
                    )),
                }
                // A challenge carries one expiry, the end of its window: with a second window the
                // person would be told a time that is not the one that counts.
                let first = plan.window_of(challenge).map(|(w, _)| w);
                if plan.led_to(&n.id) && first.is_some_and(|w| w.id != n.id) {
                    errors.push(issue(
                        "shared_challenge",
                        p("challenge"),
                        format!("another window already waits for the answer to '{challenge}'"),
                    ));
                }
                if *required_confirmations == 0 || *required_confirmations as usize > most {
                    errors.push(issue(
                        "bad_confirmations",
                        p("required_confirmations"),
                        format!("1..={most}"),
                    ));
                }
            }
            NodeSpec::Branch { call, routes } => {
                check_call(call, p("call"), &mut errors, &mut caps);
                if routes.is_empty() || routes.len() > 8 {
                    errors.push(issue("bad_routes", p("routes"), "1..=8 routes"));
                }
                let mut rs = BTreeSet::new();
                for r in routes {
                    if !valid_id(r) || r == "unknown" || !rs.insert(r) {
                        errors.push(issue(
                            "bad_route",
                            p("routes"),
                            format!("'{r}' must be a unique id other than unknown"),
                        ));
                    }
                }
            }
            NodeSpec::Attestation {
                friends,
                duration,
                grace,
                min_grace,
                max_grace,
                contact_threshold,
            } => {
                caps.insert("attestation.friends".into());
                caps.insert("crypto.ed25519.verify".into());
                caps.insert("effect.simulated_notify".into());
                let d = span(duration, p("duration"), HOUR, 30 * DAY, &mut errors);
                let lo = span(min_grace, p("min_grace"), HOUR, 30 * DAY, &mut errors);
                let hi = span(max_grace, p("max_grace"), HOUR, 30 * DAY, &mut errors);
                if let (Some(d), Some(lo), Some(hi)) = (d, lo, hi) {
                    if !(lo <= d && d <= hi) {
                        errors.push(issue(
                            "grace_bounds",
                            p("duration"),
                            "min_grace <= duration <= max_grace",
                        ));
                    }
                }
                if let Some(c) = grace {
                    check_call(c, p("grace"), &mut errors, &mut caps);
                }
                if friends.is_empty() {
                    errors.push(issue(
                        "no_friends",
                        p("friends"),
                        "an attestation needs registered friends",
                    ));
                }
                for f in friends {
                    if role_of(f) != Some(Role::Friend) {
                        errors.push(issue(
                            "not_a_friend",
                            p("friends"),
                            format!("'{f}' is not a verifier with role friend"),
                        ));
                    }
                }
                if *contact_threshold == 0 || *contact_threshold as usize > friends.len().max(1) {
                    errors.push(issue(
                        "bad_contact_threshold",
                        p("contact_threshold"),
                        format!("1..={}", friends.len()),
                    ));
                }
            }
            NodeSpec::Quorum {
                attestation,
                threshold,
                raise,
            } => {
                match plan.node(attestation).map(|a| &a.spec) {
                    Some(NodeSpec::Attestation { friends, .. }) => {
                        if *threshold == 0 || *threshold as usize > friends.len() {
                            errors.push(issue(
                                "bad_threshold",
                                p("threshold"),
                                format!("1..={} (the attestation's friends)", friends.len()),
                            ));
                        }
                    }
                    Some(_) => errors.push(issue(
                        "bad_reference",
                        p("attestation"),
                        format!("'{attestation}' is not an attestation node"),
                    )),
                    None => errors.push(issue(
                        "missing_reference",
                        p("attestation"),
                        format!("there is no node '{attestation}'"),
                    )),
                }
                if let Some(c) = raise {
                    check_call(c, p("raise"), &mut errors, &mut caps);
                }
            }
            NodeSpec::Action {
                effect,
                coordination,
                hold,
                stand_down,
            } => {
                let duress_notice = matches!(
                    effect,
                    Effect::SafetyNotice {
                        reason: NoticeReason::Duress,
                        ..
                    }
                );
                if duress_notice && !v2 {
                    errors.push(needs_semantics_2(p("effect.reason"), "a notice for duress"));
                }
                if stand_down.is_some() && !v2 {
                    errors.push(needs_semantics_2(p("stand_down"), "a stand-down rule"));
                }
                if let Some(StandDown::Corroborated { friends, threshold }) = stand_down {
                    let mut listed = BTreeSet::new();
                    for f in friends {
                        if role_of(f) != Some(Role::Friend) || !listed.insert(f) {
                            errors.push(issue(
                                "bad_stand_down",
                                p("stand_down.friends"),
                                format!("'{f}' is not a distinct verifier with role friend"),
                            ));
                        }
                    }
                    if *threshold == 0 || *threshold as usize > friends.len() {
                        errors.push(issue(
                            "bad_stand_down",
                            p("stand_down.threshold"),
                            format!("1..={} (the listed friends)", friends.len()),
                        ));
                    }
                }
                // A class A notice is time-bounded: its hold is at most an hour, and may be none.
                let (lo, hi) = if effect.class().guarded() {
                    (HOUR, 30 * DAY)
                } else {
                    (0, HOUR)
                };
                span(hold, p("hold"), lo, hi, &mut errors);
                span(
                    &coordination.ack_window,
                    p("coordination.ack_window"),
                    HOUR,
                    7 * DAY,
                    &mut errors,
                );
                caps.insert("coordination.simulated".into());
                caps.insert("store.effect_ledger".into());
                let mut document_known = |document: &str| {
                    if plan.documents.iter().all(|d| d.id != document) {
                        errors.push(issue(
                            "unknown_document",
                            p("effect.document"),
                            format!("no document '{document}'"),
                        ));
                    }
                };
                // A delegation or state change names the resource by the plan's own id (the host's
                // binding says which one it is) and states its purpose.
                let delegated = |resource: &str, purpose: &str, errors: &mut Vec<Issue>| {
                    if !valid_id(resource) {
                        errors.push(issue(
                            "bad_resource",
                            p("effect.resource"),
                            "a resource is named by an id: ^[a-z][a-z0-9._-]{0,63}$",
                        ));
                    }
                    if purpose.is_empty() || purpose.len() > MAX_LABEL {
                        errors.push(issue(
                            "bad_effect_purpose",
                            p("effect.purpose"),
                            format!("1..={MAX_LABEL} bytes"),
                        ));
                    }
                };
                let none = Vec::new();
                let (recips, kind) = match effect {
                    Effect::SimulatedRelease {
                        document,
                        recipients,
                    } => {
                        document_known(document);
                        (recipients, "effect.simulated_release")
                    }
                    Effect::SimulatedPublish { document } => {
                        document_known(document);
                        (&none, "effect.simulated_publish")
                    }
                    Effect::SimulatedNotify {
                        recipients,
                        message,
                    } => {
                        if message.is_empty() || message.len() > MAX_LABEL {
                            errors.push(issue(
                                "bad_message",
                                p("effect.message"),
                                format!("1..={MAX_LABEL} bytes"),
                            ));
                        }
                        (recipients, "effect.simulated_notify")
                    }
                    Effect::GrantAccess {
                        resource,
                        recipients,
                        purpose,
                        ..
                    }
                    | Effect::TransferOwnership {
                        resource,
                        recipients,
                        purpose,
                    } => {
                        delegated(resource, purpose, &mut errors);
                        (recipients, "")
                    }
                    Effect::ChangeState {
                        resource, purpose, ..
                    } => {
                        delegated(resource, purpose, &mut errors);
                        (&none, "")
                    }
                    Effect::SafetyNotice { recipients, .. } => {
                        (recipients, "effect.simulated_safety_notice")
                    }
                };
                let kind = if kind.is_empty() {
                    format!("effect.{}", effect.intent_kind())
                } else {
                    kind.to_string()
                };
                caps.insert(kind);
                if recips.is_empty() && effect.class() != EffectClass::PublicDisclosure {
                    errors.push(issue(
                        "no_recipients",
                        p("effect.recipients"),
                        "an effect names its recipients",
                    ));
                }
                // Two owners are no owner: every ownership connector refuses them, so a plan that named
                // two could be signed and never carried out.
                if matches!(effect, Effect::TransferOwnership { .. }) && recips.len() > 1 {
                    errors.push(issue(
                        "many_successors",
                        p("effect.recipients"),
                        "ownership passes to exactly one successor",
                    ));
                }
                for r in recips {
                    if plan.recipients.iter().all(|x| &x.id != r) {
                        errors.push(issue(
                            "unknown_recipient",
                            p("effect.recipients"),
                            format!("no recipient '{r}'"),
                        ));
                    }
                }
                let mut cs = BTreeSet::new();
                for c in &coordination.coordinators {
                    if role_of(c) != Some(Role::Coordinator) || !cs.insert(c) {
                        errors.push(issue(
                            "bad_coordinator",
                            p("coordination.coordinators"),
                            format!("'{c}' is not a distinct coordinator verifier"),
                        ));
                    }
                }
                let n = coordination.coordinators.len();
                if coordination.threshold == 0 || coordination.threshold as usize > n {
                    errors.push(issue(
                        "bad_threshold",
                        p("coordination.threshold"),
                        format!("1..={n}"),
                    ));
                } else if (coordination.threshold as usize) * 2 <= n {
                    warnings.push(issue(
                        "minority_threshold",
                        p("coordination.threshold"),
                        "a threshold of half or less lets two disjoint groups both proceed",
                    ));
                }
                if coordination.rounds == 0 || coordination.rounds > 5 {
                    errors.push(issue("bad_rounds", p("coordination.rounds"), "1..=5"));
                }
            }
            NodeSpec::Pause { reason } => {
                if reason.is_empty() || reason.len() > MAX_LABEL {
                    errors.push(issue(
                        "bad_reason",
                        p("reason"),
                        format!("1..={MAX_LABEL} bytes"),
                    ));
                }
            }
            NodeSpec::Complete { .. } => {}
        }
    }

    // Edges.
    let mut taken: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (i, e) in plan.edges.iter().enumerate() {
        let path = format!("edges[{i}]");
        let (Some(from), Some(_)) = (plan.node(&e.from), plan.node(&e.to)) else {
            errors.push(issue(
                "dangling_edge",
                path,
                format!("{} -> {} names a missing node", e.from, e.to),
            ));
            continue;
        };
        if !from.spec.outcomes().contains(&e.on) {
            errors.push(issue(
                "bad_outcome",
                path.clone(),
                format!("a {} node has no outcome '{}'", from.spec.kind(), e.on),
            ));
        }
        if !taken.insert((e.from.as_str(), e.on.as_str())) {
            errors.push(issue(
                "duplicate_outcome",
                path.clone(),
                format!("{} already has an edge on '{}'", e.from, e.on),
            ));
        }
        if matches!(
            plan.node(&e.to).map(|n| &n.spec),
            Some(NodeSpec::Schedule { .. })
        ) {
            errors.push(issue(
                "edge_into_schedule",
                path,
                "recurrence lives in the schedule, never in an edge",
            ));
        }
    }
    for n in &plan.nodes {
        if n.spec.info().terminal {
            continue;
        }
        for o in n.spec.outcomes() {
            if plan.edge(&n.id, &o).is_some() {
                continue;
            }
            if o == "sos" {
                // optional: an SOS this plan does not route is recorded and changes nothing
                continue;
            }
            if o == "unknown" {
                inferred.implicit_pauses.push(ImplicitEdge {
                    from: n.id.clone(),
                    on: o,
                });
            } else {
                errors.push(issue(
                    "unhandled_outcome",
                    format!("nodes.{}", n.id),
                    format!("outcome '{o}' has no edge"),
                ));
            }
        }
    }

    // Acyclicity through AlgoGlyph's Kahn order.
    let ids: Vec<String> = plan.nodes.iter().map(|n| n.id.clone()).collect();
    let bindings: Vec<Binding> = plan
        .edges
        .iter()
        .filter(|e| node_ids.contains(e.from.as_str()) && node_ids.contains(e.to.as_str()))
        .map(|e| Binding {
            from: PortRef {
                node: e.from.clone(),
                port: e.on.clone(),
            },
            to: PortRef {
                node: e.to.clone(),
                port: "in".into(),
            },
            type_id: "gf.flow".into(),
        })
        .collect();
    match topo_order(&ids, &bindings) {
        Ok(order) => inferred.order = order,
        Err(rest) => errors.push(issue(
            "cycle",
            "edges",
            format!(
                "the graph of one cycle must be acyclic; involved: {}",
                rest.join(", ")
            ),
        )),
    }

    // A quorum that failed and is then asked again for fewer friends: allowed, but the first
    // threshold no longer protects the action, so the author is told.
    if errors.iter().all(|e| e.code != "cycle") {
        let threshold = |id: &str| match plan.node(id).map(|n| &n.spec) {
            Some(NodeSpec::Quorum { threshold, .. }) => Some(*threshold),
            _ => None,
        };
        for (i, n) in plan.nodes.iter().enumerate() {
            let Some(asked) = threshold(&n.id) else {
                continue;
            };
            let stricter = plan.nodes.iter().find_map(|q| {
                let first = threshold(&q.id).filter(|t| *t > asked)?;
                leads(plan, &q.id, "unmet", &n.id).then_some((&q.id, first))
            });
            let releases = plan
                .nodes
                .iter()
                .filter(|a| matches!(a.spec, NodeSpec::Action { .. }))
                .any(|a| leads(plan, &n.id, "met", &a.id));
            if let (Some((q, first)), true) = (stricter, releases) {
                warnings.push(issue(
                    "weaker_quorum",
                    format!("nodes[{i}].spec.threshold"),
                    format!("when '{q}' is not met with {first}, this quorum settles for {asked}"),
                ));
            }
        }
    }

    // Reachability and the static safety invariant S1 (only on an acyclic graph).
    if errors.iter().all(|e| e.code != "cycle") && schedules.len() == 1 {
        let start = schedules[0].id.as_str();
        // Every route from the schedule, counted by the outcomes it takes, and the steps no route
        // goes around.
        let routes = Routes::from(plan, start).expect("the schedule is a step of the plan");
        inferred.routes = passes::question(plan);
        // A window waits for its challenge and a quorum counts its attestation. On a route that
        // does not pass the step they name, there is nothing to wait for or to count.
        for (i, n) in plan.nodes.iter().enumerate() {
            let (field, named) = match &n.spec {
                NodeSpec::Window { challenge, .. } => ("challenge", challenge),
                NodeSpec::Quorum { attestation, .. } => ("attestation", attestation),
                _ => continue,
            };
            let reached = !routes.outcomes(&n.id).is_empty();
            if plan.node(named).is_some() && reached && !routes.all_pass(named, &n.id) {
                warnings.push(issue(
                    "reference_not_passed",
                    format!("nodes[{i}].spec.{field}"),
                    format!("a route leads here without passing '{named}'"),
                ));
            }
        }
        // The person is told the end of the window when the challenge goes out, so the window opens
        // then: a step between them would move the end and not the time that was told.
        for (i, n) in plan.nodes.iter().enumerate() {
            let NodeSpec::Window { challenge, .. } = &n.spec else {
                continue;
            };
            let between = |e: &&Edge| {
                e.to == n.id
                    && e.from != *challenge
                    && !routes.outcomes(&e.from).is_empty()
                    && plan.issued_reaches(challenge, &e.from)
            };
            if let Some(e) = plan.edges.iter().find(between) {
                errors.push(issue(
                    "window_delayed",
                    format!("nodes[{i}].spec.challenge"),
                    format!("'{}' stands between '{challenge}' and its window", e.from),
                ));
            }
        }
        // Silence hands nothing over while no channel the person can stop it on is known to work. With
        // one such channel a single outage pauses the plan, and the runtime tells nobody.
        for (i, n) in plan.nodes.iter().enumerate() {
            let NodeSpec::Challenge { channels, .. } = &n.spec else {
                continue;
            };
            let guarded = |a: &&Node| matches!(&a.spec, NodeSpec::Action { effect, .. } if effect.class().guarded());
            let hands_over = |w: &Node| {
                (plan.nodes.iter().filter(guarded)).any(|a| leads(plan, &w.id, "elapsed", &a.id))
            };
            let asked = v2
                && !routes.outcomes(&n.id).is_empty()
                && plan.window_of(&n.id).is_some_and(|(w, _)| hands_over(w));
            let signs = |c: &&String| plan.channel(c).is_some_and(|c| plan.signs(c));
            let mut stops: Vec<&String> = channels.iter().filter(signs).collect();
            stops.sort();
            stops.dedup();
            if let (true, [only]) = (asked, stops.as_slice()) {
                warnings.push(issue(
                    "single_stop_channel",
                    format!("nodes[{i}].spec.channels"),
                    format!("only '{only}' takes the signature that stops this plan: while it is down, silence is unknown and the plan pauses"),
                ));
            }
        }
        let duress = |id: &str| {
            let of = |(flags, _): &(u8, u64)| flags & passes::DURESS != 0;
            routes.outcomes(id).iter().any(of)
        };
        for (i, n) in plan.nodes.iter().enumerate() {
            match &n.spec {
                // The person who sent a duress reply has answered: asking again on the same track
                // would show whoever watches them that the reply was no confirmation.
                NodeSpec::Challenge { .. } | NodeSpec::Window { .. } if duress(&n.id) => {
                    errors.push(issue(
                        "challenge_after_duress",
                        format!("nodes.{}", n.id),
                        "nobody is asked again on a path through duress (invariant S1b)",
                    ));
                }
                // Both ask the same friends at the same step: who watches them, or the plan, learns
                // which of the two the reply was.
                NodeSpec::Window { challenge, .. } if plan.edge(&n.id, "duress").is_some() => {
                    let friends = |f: &&Node| {
                        let asked = |on| leads(plan, &n.id, on, &f.id);
                        matches!(f.spec, NodeSpec::Attestation { .. })
                            && asked("confirmed")
                            && asked("duress")
                    };
                    if let Some(f) = plan.nodes.iter().find(friends) {
                        errors.push(issue(
                            "duress_shares_friends",
                            format!("nodes.{}", n.id),
                            format!("a reply to '{challenge}' and a duress reply both lead to '{}': what it asks would tell them apart", f.id),
                        ));
                    }
                }
                // Fewer friends than the stand-down needs must not end the track another way.
                NodeSpec::Attestation {
                    contact_threshold, ..
                } if duress(&n.id) => {
                    let need = corroboration_after(plan, &n.id);
                    if *contact_threshold < need {
                        errors.push(issue(
                            "contact_below_corroboration",
                            format!("nodes[{i}].spec.contact_threshold"),
                            format!("a stand-down on this path needs {need} friends, so a contact does too"),
                        ));
                    }
                }
                // What friends said before the reply tells nothing of the danger it tells of, and the
                // runtime counts none of it: such a quorum is never met, and no help ever comes.
                NodeSpec::Quorum { attestation, .. } if duress(&n.id) => {
                    let stale = |e: &&Edge| {
                        let after = Routes::from(plan, &e.to);
                        e.on == "duress"
                            && after.is_some_and(|r| {
                                !r.outcomes(&n.id).is_empty() && !r.all_pass(attestation, &n.id)
                            })
                    };
                    if let Some(e) = plan.edges.iter().find(stale) {
                        errors.push(issue(
                            "duress_needs_fresh_attestation",
                            format!("nodes[{i}].spec.attestation"),
                            format!("a duress reply to '{}' reaches this quorum without asking '{attestation}' after it, so it is never met", e.from),
                        ));
                    }
                }
                _ => {}
            }
        }
        for n in &plan.nodes {
            let here = routes.outcomes(&n.id);
            if here.is_empty() {
                inferred.unreachable.push(n.id.clone());
                warnings.push(issue(
                    "unreachable",
                    format!("nodes.{}", n.id),
                    "not reachable from the schedule",
                ));
            }
            if let NodeSpec::Action { effect, .. } = &n.spec {
                // Each refusal once per action, so a class boundary is never hidden behind
                // another refusal of the same node.
                let mut refused = BTreeSet::new();
                for (flags, count) in here {
                    inferred.action_paths += count;
                    if let Some((code, message)) = path_refusal(effect, *flags) {
                        if refused.insert(code) {
                            errors.push(issue(code, format!("nodes.{}", n.id), message));
                        }
                    }
                    if let Some((code, message)) = action_refusal(plan, n, *flags) {
                        if refused.insert(code) {
                            errors.push(issue(code, format!("nodes.{}", n.id), message));
                        }
                    }
                }
                let on_duress = here.iter().filter(|(f, _)| f & passes::DURESS != 0).count();
                if on_duress > 0 && on_duress < here.len() {
                    errors.push(issue(
                        "mixed_duress_path",
                        format!("nodes.{}", n.id),
                        "an action is reached only through duress or never through it: its stand-down rule cannot be both",
                    ));
                }
                let signed = |c: &Node| plan.stands_down(&c.id) && routes.all_pass(&c.id, &n.id);
                if v2
                    && effect.class().guarded()
                    && !here.is_empty()
                    && !plan.nodes.iter().any(signed)
                {
                    errors.push(issue(
                        NO_SIGNED_STAND_DOWN.0,
                        format!("nodes.{}", n.id),
                        NO_SIGNED_STAND_DOWN.1,
                    ));
                }
            }
        }
    }

    if errors.is_empty() {
        inferred.soonest = soonest(plan);
        inferred.waits = waits(plan).unwrap_or_default();
    }
    inferred.capabilities = caps.into_iter().collect();
    let digest = plan_digest(plan);
    let authorization = match &plan.authorization {
        None => AuthState::Missing,
        Some(a) => {
            if a.digest != digest {
                AuthState::Invalid {
                    reason: "stale: the plan changed after it was signed".into(),
                }
            } else if a.verifier != plan.principal.verifier {
                AuthState::Invalid {
                    reason: "signed by a verifier other than the principal".into(),
                }
            } else {
                match plan.verifier(&a.verifier) {
                    None => AuthState::Invalid {
                        reason: "unknown verifier".into(),
                    },
                    Some(v) => match verify_statement(
                        &v.public_key,
                        &plan_statement(&plan.id, plan.revision, &digest),
                        &a.signature,
                    ) {
                        Ok(()) => AuthState::Valid,
                        Err(e) => AuthState::Invalid {
                            reason: e.code().into(),
                        },
                    },
                }
            }
        }
    };
    if authorization != AuthState::Valid {
        warnings.push(issue(
            "unauthorized",
            "authorization",
            "the runtime pauses an unauthorized revision; reauthorize it with the principal key",
        ));
    }
    Report {
        ok: errors.is_empty(),
        digest: Some(digest),
        authorization,
        errors,
        warnings,
        inferred,
    }
}

/// A guarded effect under semantics 2 whose path asked the person on no channel where a late
/// reply of theirs stands it down.
pub const NO_SIGNED_STAND_DOWN: (&str, &str) = (
    "no_signed_stand_down",
    "under semantics 2 a late code stands nothing down: every path to this effect needs a challenge on a signature channel the principal's own key answers",
);

/// What semantics 2 asks of an action on a path with these flags (ADR 0019 decisions 4 to 6), if
/// it is not there. The validator asks it for every route and the runtime for the path taken, so
/// neither is stricter than the other. Nothing under semantics 1.
pub fn action_refusal(
    plan: &Plan,
    action: &Node,
    flags: u8,
) -> Option<(&'static str, &'static str)> {
    let (
        NodeSpec::Action {
            effect, stand_down, ..
        },
        2,
    ) = (&action.spec, plan.semantics())
    else {
        return None;
    };
    if effect.class() == EffectClass::PublicDisclosure {
        return Some((
            "needs_publication",
            "under semantics 2 a class D effect needs a publication policy of its own, which is not built yet (ADR 0019 decision 5)",
        ));
    }
    if let Effect::SimulatedRelease { document, .. } = effect {
        let pinned = |d: &Document| d.id == *document && d.manifest_digest.is_some();
        if !plan.documents.iter().any(pinned) {
            return Some((
                "needs_manifest_digest",
                "under semantics 2 a released document carries its manifest_digest (ADR 0019 decision 4)",
            ));
        }
    }
    let corroborated = matches!(stand_down, Some(StandDown::Corroborated { .. }));
    match flags & passes::DURESS != 0 {
        true if !corroborated => Some((
            "needs_corroborated_stand_down",
            "an action on a path through duress declares a corroborated stand-down (ADR 0019 decision 6)",
        )),
        false if corroborated => Some((
            "corroborated_off_duress",
            "a corroborated stand-down belongs only to a path through duress: on any other the principal's own stand-down wins (ADR 0019 decision 6)",
        )),
        _ => None,
    }
}

/// Why a schedule-to-action path with these flags may not reach `effect` (S1, S1a and S1b), if it
/// may not. The flags are those of [`passes`]. What may follow a duress reply is a list of names:
/// an effect added later is refused there until somebody decides otherwise.
pub fn path_refusal(effect: &Effect, flags: u8) -> Option<(&'static str, &'static str)> {
    let (elapsed, met, unknown, sos, duress, after) = (
        flags & passes::ELAPSED != 0,
        flags & passes::MET != 0,
        flags & passes::UNKNOWN != 0,
        flags & passes::SOS != 0,
        flags & passes::DURESS != 0,
        flags & passes::MET_AFTER_DURESS != 0,
    );
    match effect {
        Effect::SafetyNotice {
            reason: NoticeReason::Duress,
            ..
        } => (!duress || sos || unknown).then_some((
            "unsafe_notice_path",
            "every path to a duress notice must pass window→duress and take no sos or unknown edge (invariant S1b)",
        )),
        Effect::SafetyNotice { .. } if duress => Some((
            "unsafe_notice_path",
            "a path through duress reaches no notice for another reason (invariant S1b)",
        )),
        Effect::SafetyNotice {
            reason: NoticeReason::Sos,
            ..
        } => (!sos || unknown).then_some((
            "unsafe_notice_path",
            "every path to an SOS notice must pass window→sos and take no unknown edge (invariant S1a)",
        )),
        Effect::SafetyNotice {
            reason: NoticeReason::ContactLost,
            ..
        } => (!elapsed || sos || unknown).then_some((
            "unsafe_notice_path",
            "every path to a lost-contact notice must pass window→elapsed and take no sos or unknown edge (invariant S1a)",
        )),
        _ if sos => Some((
            "class_boundary",
            "an SOS can raise only a class A notice, never a class C or D effect (ADR 0015 decision 4)",
        )),
        Effect::SimulatedRelease { .. } | Effect::SimulatedNotify { .. } if duress => {
            (!after || unknown).then_some((
                "class_boundary",
                "a duress reply reaches a release or a notify only through a quorum→met that comes after it, and no unknown edge (invariant S1b)",
            ))
        }
        _ if duress => Some((
            "class_boundary",
            "a duress reply reaches only a duress notice, a simulated release or a simulated notify (invariant S1b)",
        )),
        _ => (!elapsed || !met || unknown).then_some((
            "unsafe_path",
            "every path to an action must pass window→elapsed and quorum→met and take no unknown edge (invariant S1)",
        )),
    }
}

/// Sign a plan with a key and return it with `authorization` set.
pub fn authorize(mut plan: Plan, key: &ed25519_dalek::SigningKey) -> Plan {
    plan.authorization = None;
    let digest = plan_digest(&plan);
    let signature =
        crate::crypto::sign_statement(key, &plan_statement(&plan.id, plan.revision, &digest));
    plan.authorization = Some(Authorization {
        verifier: plan.principal.verifier.clone(),
        digest,
        signature,
    });
    plan
}

/// Whether `next` may replace `prev` (ADR 0019 decision 7). A plan's own authorization only proves
/// that the key it names signed it; the chain proves who may change the plan. The host asks this
/// before it accepts a revision; the engine evaluates one revision.
pub fn validate_revision(prev: &Plan, next: &Plan) -> Vec<Issue> {
    let mut out = Vec::new();
    if next.id != prev.id {
        out.push(issue(
            "revision_other_plan",
            "id",
            "a revision keeps the plan id",
        ));
    }
    if next.parent_digest.as_deref() != Some(plan_digest(prev).as_str()) {
        out.push(issue(
            "revision_parent_mismatch",
            "parent_digest",
            "a revision names the digest of the revision it replaces",
        ));
    }
    if prev.revision.checked_add(1) != Some(next.revision) {
        out.push(issue(
            "revision_not_next",
            "revision",
            "a revision is numbered right after the one it replaces",
        ));
    }
    if next.semantics() < prev.semantics() {
        out.push(issue(
            "semantics_downgrade",
            "semantics",
            "a revision never lowers the semantics: it would drop the revocations and the duress rules",
        ));
    }
    let digest = plan_digest(next);
    let signed = next.authorization.as_ref().is_some_and(|a| {
        let st = plan_statement(&next.id, next.revision, &digest);
        let key = prev.verifier(&prev.principal.verifier);
        a.digest == digest
            && key.is_some_and(|v| verify_statement(&v.public_key, &st, &a.signature).is_ok())
    });
    if !signed {
        out.push(issue(
            "revision_not_signed_by_parent",
            "authorization",
            "a revision is signed by the principal key of the revision it replaces",
        ));
    }
    out
}
