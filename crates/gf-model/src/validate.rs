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
//! Semantics 2 (ADR 0019) adds S1b: a path through a window's `duress` edge reaches only a class
//! A notice raised for duress or a class C effect to recipients the action names, never class D,
//! and its action declares a stand-down rule. Every field semantics 2 adds is refused under
//! semantics 1 as `needs_semantics_2`.

use crate::canonical::{digest_value, plan_signing_view};
use crate::crypto::verify_statement;
use crate::evidence::{plan_statement, publish_statement};
use crate::plan::*;
use crate::soonest::{soonest, waits, Soonest, Wait};
use crate::time::{parse_instant, parse_span, DAY, HEALTH_SETTLE, HOUR, MINUTE};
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
fn needs_semantics_2(v2: bool, errors: &mut Vec<Issue>, path: String, what: &str) {
    if !v2 {
        errors.push(issue(
            "needs_semantics_2",
            path,
            format!("{what} needs semantics: 2 (ADR 0019)"),
        ));
    }
}

/// `sha256:` and 64 lowercase hex digits.
fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

/// Whether a route leads from `start` to `goal` that does not pass `skipped`.
fn reaches_without(plan: &Plan, start: &str, goal: &str, skipped: &str) -> bool {
    let mut seen = BTreeSet::from([skipped]);
    let mut open = vec![start];
    while let Some(id) = open.pop() {
        if !seen.insert(id) {
            continue;
        }
        if id == goal {
            return true;
        }
        open.extend(plan.edges.iter().filter(|e| e.from == id).map(|e| &*e.to));
    }
    false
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
        // Under semantics 2 a revision names the one it replaces: without it the chain that
        // `validate_revision` checks has no link (review B3).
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
    if let Some(v) = plan.semantics.filter(|v| !matches!(v, 1 | 2)) {
        errors.push(issue(
            "bad_semantics",
            "semantics",
            format!("semantics is 1 or 2, found {v}"),
        ));
    }
    if plan.revocation.is_some() {
        needs_semantics_2(v2, &mut errors, "revocation".into(), "a revocation policy");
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
            needs_semantics_2(v2, &mut errors, path.clone(), "a manifest digest");
            if !is_digest(m) {
                errors.push(issue(
                    "bad_manifest_digest",
                    path,
                    "sha256: and 64 hex digits",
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
                for c in channels {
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
                    needs_semantics_2(v2, &mut errors, p("duress"), "a duress reply");
                    // A code is derived from the statement, so whoever holds the plan computes
                    // the duress code as well: a duress reply counts only as a signature
                    // (review B1).
                    let signed = match plan.node(challenge).map(|c| &c.spec) {
                        Some(NodeSpec::Challenge { channels, .. }) => channels.iter().any(|c| {
                            plan.channel(c)
                                .is_some_and(|c| c.proof == ResponseProof::Signature)
                        }),
                        _ => true,
                    };
                    if !signed {
                        errors.push(issue(
                            "duress_needs_signature_channel",
                            p("duress"),
                            "a duress reply counts only as a signature: the challenge needs a signature channel",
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
                publication,
                fallback,
            } => {
                // A class A notice is time-bounded: its hold is at most an hour, and may be none.
                let (lo, hi) = if effect.class().guarded() {
                    (HOUR, 30 * DAY)
                } else {
                    (0, HOUR)
                };
                let held = span(hold, p("hold"), lo, hi, &mut errors);
                for (set, what, field) in [
                    (stand_down.is_some(), "a stand-down rule", "stand_down"),
                    (publication.is_some(), "a publication policy", "publication"),
                    (fallback.is_some(), "a fallback delivery", "fallback"),
                    (
                        matches!(
                            effect,
                            Effect::SafetyNotice {
                                reason: NoticeReason::Duress,
                                ..
                            }
                        ),
                        "a notice for duress",
                        "effect.reason",
                    ),
                ] {
                    if set {
                        needs_semantics_2(v2, &mut errors, p(field), what);
                    }
                }
                if v2 {
                    defensive_action(
                        plan,
                        &n.id,
                        effect,
                        held,
                        stand_down.as_ref(),
                        publication.as_ref(),
                        fallback.as_ref(),
                        &p,
                        &mut errors,
                    );
                }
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
                    Effect::SafetyNotice { recipients, .. } => {
                        (recipients, "effect.simulated_safety_notice")
                    }
                };
                caps.insert(kind.into());
                if recips.is_empty() && effect.class() != EffectClass::PublicDisclosure {
                    errors.push(issue(
                        "no_recipients",
                        p("effect.recipients"),
                        "an effect names its recipients",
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
                after(plan, &q.id, "unmet")
                    .contains(n.id.as_str())
                    .then_some((&q.id, first))
            });
            let releases = after(plan, &n.id, "met").iter().any(|id| {
                matches!(
                    plan.node(id).map(|n| &n.spec),
                    Some(NodeSpec::Action { .. })
                )
            });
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
        // Path flags: bit0 = passed window.elapsed, bit1 = passed quorum.met, bit2 = took unknown,
        // bit3 = passed window.sos, bit4 = passed window.duress.
        let mut flags: BTreeMap<&str, BTreeMap<u8, u64>> = BTreeMap::new();
        flags.entry(start).or_default().insert(0, 1);
        for id in &inferred.order {
            let Some(here) = flags.get(id.as_str()).cloned() else {
                continue;
            };
            for e in plan.edges.iter().filter(|e| &e.from == id) {
                let kind = plan.node(&e.from).map(|n| n.spec.kind()).unwrap_or("");
                let add = match (kind, e.on.as_str()) {
                    ("window", "elapsed") => 1,
                    ("quorum", "met") => 2,
                    (_, "unknown") => 4,
                    ("window", "sos") => 8,
                    ("window", "duress") => 16,
                    _ => 0,
                };
                let entry = flags.entry(e.to.as_str()).or_default();
                for (f, count) in &here {
                    *entry.entry(f | add).or_default() += count;
                }
            }
        }
        // A window waits for its challenge and a quorum counts its attestation. On a route that
        // does not pass the step they name, there is nothing to wait for or to count.
        for (i, n) in plan.nodes.iter().enumerate() {
            let (field, named) = match &n.spec {
                NodeSpec::Window { challenge, .. } => ("challenge", challenge),
                NodeSpec::Quorum { attestation, .. } => ("attestation", attestation),
                _ => continue,
            };
            if plan.node(named).is_some() && reaches_without(plan, start, &n.id, named) {
                warnings.push(issue(
                    "reference_not_passed",
                    format!("nodes[{i}].spec.{field}"),
                    format!("a route leads here without passing '{named}'"),
                ));
            }
        }
        for n in &plan.nodes {
            if !flags.contains_key(n.id.as_str()) {
                inferred.unreachable.push(n.id.clone());
                warnings.push(issue(
                    "unreachable",
                    format!("nodes.{}", n.id),
                    "not reachable from the schedule",
                ));
            }
            if let NodeSpec::Action {
                effect, stand_down, ..
            } = &n.spec
            {
                if let Some(fs) = flags.get(n.id.as_str()) {
                    // Each refusal once per action, so a class boundary is never hidden behind
                    // another refusal of the same node.
                    let mut refused = BTreeSet::new();
                    for (f, count) in fs {
                        inferred.action_paths += count;
                        if let Some((code, message)) = path_refusal(effect, *f) {
                            if refused.insert(code) {
                                errors.push(issue(code, format!("nodes.{}", n.id), message));
                            }
                        }
                        if v2
                            && f & 16 != 0
                            && stand_down.is_none()
                            && refused.insert("needs_stand_down")
                        {
                            errors.push(issue(
                                "needs_stand_down",
                                format!("nodes.{}", n.id),
                                "an action on a path through duress declares its stand-down rule, corroborated (ADR 0019 decision 6)",
                            ));
                        }
                        // M2: a signature the principal can be made to give never stops a duress
                        // action alone.
                        if v2
                            && f & 16 != 0
                            && stand_down == &Some(StandDown::Plain)
                            && refused.insert("needs_corroborated_stand_down")
                        {
                            errors.push(issue(
                                "needs_corroborated_stand_down",
                                format!("nodes.{}", n.id),
                                "an action on a path through duress takes only a corroborated stand-down (ADR 0019 decision 6)",
                            ));
                        }
                    }
                    let on_duress = fs.keys().any(|f| f & 16 != 0);
                    if v2
                        && !on_duress
                        && matches!(stand_down, Some(StandDown::Corroborated { .. }))
                    {
                        errors.push(issue(
                            "corroborated_off_duress",
                            format!("nodes.{}", n.id),
                            "a corroborated stand-down belongs to an action on a path through duress (ADR 0019 decision 6)",
                        ));
                    }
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
        // Under semantics 2 a signature that no longer covers the plan (its content or its
        // recipients changed) is named apart from a missing one.
        let stale = v2 && matches!(authorization, AuthState::Invalid { .. });
        warnings.push(issue(
            if stale {
                "bad_authorization"
            } else {
                "unauthorized"
            },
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

/// Every step a plan can reach once `node` ends with the outcome `on`.
fn after<'p>(plan: &'p Plan, node: &str, on: &str) -> BTreeSet<&'p str> {
    let mut reached = BTreeSet::new();
    let mut next: Vec<&str> = plan
        .edges
        .iter()
        .filter(|e| e.from == node && e.on == on)
        .map(|e| e.to.as_str())
        .collect();
    while let Some(id) = next.pop() {
        if reached.insert(id) {
            next.extend(
                plan.edges
                    .iter()
                    .filter(|e| e.from == id)
                    .map(|e| e.to.as_str()),
            );
        }
    }
    reached
}

const SEVEN_DAYS: i64 = 7 * DAY;
const TEN_MINUTES: i64 = 10 * MINUTE;

/// The checks semantics 2 adds to one action: pinned content, the publication policy of class
/// D, the stand-down rule and the fallback delivery.
#[allow(clippy::too_many_arguments)]
fn defensive_action(
    plan: &Plan,
    action: &str,
    effect: &Effect,
    hold: Option<i64>,
    stand_down: Option<&StandDown>,
    publication: Option<&Publication>,
    fallback: Option<&Fallback>,
    p: &dyn Fn(&str) -> String,
    errors: &mut Vec<Issue>,
) {
    let doc = |id: &str| plan.documents.iter().find(|d| d.id == id);
    let (document, recipients): (Option<&String>, &[String]) = match effect {
        Effect::SimulatedRelease {
            document,
            recipients,
        } => (Some(document), recipients),
        Effect::SimulatedPublish { document } => (Some(document), &[]),
        Effect::SimulatedNotify { recipients, .. } | Effect::SafetyNotice { recipients, .. } => {
            (None, recipients)
        }
    };
    // Every document an effect hands over is pinned by its manifest digest.
    if let Some(d) = document.and_then(|d| doc(d)) {
        if d.manifest_digest.is_none() {
            errors.push(issue(
                "needs_manifest_digest",
                p("effect.document"),
                format!(
                    "'{}' is released, so it carries its manifest_digest (ADR 0019 decision 4)",
                    d.id
                ),
            ));
        }
    }
    // M6: the words of a notice come from a declared purpose, never free text.
    if let Effect::SimulatedNotify { message, .. } = effect {
        if !NOTIFY_MESSAGES.iter().any(|(_, m)| m == message) {
            errors.push(issue(
                "undeclared_message",
                p("effect.message"),
                format!(
                    "a notice says one of the declared messages ({})",
                    NOTIFY_MESSAGES.map(|(id, _)| id).join(", ")
                ),
            ));
        }
    }
    let class_d = effect.class() == EffectClass::PublicDisclosure;
    match (class_d, publication) {
        (true, None) => errors.push(issue(
            "needs_publication",
            p("publication"),
            "a class D effect needs its own publication policy (ADR 0019 decision 5)",
        )),
        (false, Some(_)) => errors.push(issue(
            "publication_not_class_d",
            p("publication"),
            "only a class D effect takes a publication policy",
        )),
        (true, Some(pb)) => {
            let pinned = document.and_then(|d| doc(d)?.manifest_digest.as_ref());
            if pinned != Some(&pb.content_digest) {
                errors.push(issue(
                    "publication_content_mismatch",
                    p("publication.content_digest"),
                    "the approved text is the manifest digest of the published document",
                ));
            }
            let preview = doc(&pb.preview);
            match preview.map(|d| d.manifest_digest.as_ref()) {
                None => errors.push(issue(
                    "unknown_document",
                    p("publication.preview"),
                    format!("no document '{}'", pb.preview),
                )),
                Some(None) => errors.push(issue(
                    "preview_not_pinned",
                    p("publication.preview"),
                    "the preview the principal approved carries its manifest_digest",
                )),
                Some(Some(_)) => {}
            }
            // M4: the publication is approved by its own signature over the action, the text and
            // the preview, never by the plan's signature alone.
            let preview_digest = preview
                .and_then(|d| d.manifest_digest.clone())
                .unwrap_or_default();
            let st = publish_statement(&plan.id, action, &pb.content_digest, &preview_digest);
            let key = plan
                .verifier(&plan.principal.verifier)
                .map(|v| &v.public_key);
            match (&pb.approval, key) {
                (None, _) => errors.push(issue(
                    "needs_publication_approval",
                    p("publication.approval"),
                    "a publication carries the principal's own approval over gf.publish/v1",
                )),
                (Some(sig), Some(pk)) if verify_statement(pk, &st, sig).is_ok() => {}
                (Some(_), _) => errors.push(issue(
                    "bad_publication_approval",
                    p("publication.approval"),
                    "the approval does not verify for this action, text and preview",
                )),
            }
            match (parse_span(&pb.decisive_after), hold) {
                (Ok(d), Some(h)) if d >= h && d <= 30 * DAY => {}
                (Ok(_), _) => errors.push(issue(
                    "span_bounds",
                    p("publication.decisive_after"),
                    "at least the hold and at most 30d: a stand-down is read until then",
                )),
                (Err(e), _) => errors.push(issue("bad_span", p("publication.decisive_after"), e.0)),
            }
        }
        (false, None) => {}
    }
    if let Some(StandDown::Corroborated { friends, threshold }) = stand_down {
        let mut seen = BTreeSet::new();
        for f in friends {
            if plan.verifier(f).map(|v| v.role) != Some(Role::Friend) || !seen.insert(f) {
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
    if let Some(fb) = fallback {
        let mut seen = BTreeSet::new();
        let subset = !fb.recipients.is_empty()
            && fb
                .recipients
                .iter()
                .all(|r| recipients.contains(r) && seen.insert(r));
        if class_d || !subset || fb.document.as_ref() != document {
            errors.push(issue(
                "bad_fallback",
                p("fallback"),
                "a fallback hands over the same document to a subset of the action's recipients, and a publication has none",
            ));
        }
        match fb.within.as_deref().map(parse_span) {
            None | Some(Ok(TEN_MINUTES..=SEVEN_DAYS)) => {}
            Some(Ok(_)) => errors.push(issue(
                "span_bounds",
                p("fallback.within"),
                "a fallback's deadline is 10m to 7d",
            )),
            Some(Err(e)) => errors.push(issue("bad_span", p("fallback.within"), e.0)),
        }
    }
}

/// Why a schedule-to-action path with these flags may not reach `effect` (S1, S1a and S1b), if it
/// may not. Flags: 1 window→elapsed, 2 quorum→met, 4 an unknown edge, 8 window→sos,
/// 16 window→duress (semantics 2).
pub fn path_refusal(effect: &Effect, flags: u8) -> Option<(&'static str, &'static str)> {
    let (elapsed, met, unknown, sos, duress) = (
        flags & 1 != 0,
        flags & 2 != 0,
        flags & 4 != 0,
        flags & 8 != 0,
        flags & 16 != 0,
    );
    match effect {
        Effect::SafetyNotice {
            reason: NoticeReason::Duress,
            ..
        } => (!duress || sos || unknown).then_some((
            "unsafe_notice_path",
            "every path to a duress notice must pass window→duress and take no sos or unknown edge (invariant S1b)",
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
        Effect::SafetyNotice {
            reason: NoticeReason::Unverified,
            ..
        } => (!unknown || sos || duress).then_some((
            "unsafe_notice_path",
            "every path to a notice of an unverified state must take an unknown edge and no sos or duress edge (I0419)",
        )),
        _ if sos => Some((
            "class_boundary",
            "an SOS can raise only a class A notice, never a class C or D effect (ADR 0015 decision 4)",
        )),
        // S1b: a duress reply reaches a class A notice or a class C effect to recipients the
        // action names, and never publishes.
        _ if duress && effect.class() == EffectClass::PublicDisclosure => Some((
            "class_boundary",
            "a duress reply never reaches a class D publication (invariant S1b, ADR 0019 decision 3)",
        )),
        // B2: a duress reply alone reaches only a class A notice; a class C effect also needs
        // the friends' quorum on its path, as silence does.
        _ if duress && !unknown && (met || effect.class() == EffectClass::SafetyNotice) => None,
        _ if duress && !unknown => Some((
            "class_boundary",
            "a duress reply reaches a class C effect only through window→duress and quorum→met (invariant S1b, ADR 0019 decision 3)",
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

/// Whether `next` may replace `prev` (review B3). A plan's own authorization only proves that
/// the key it names signed it, so a revision alone proves nothing about who may change the plan:
/// the chain does. `next` names `prev`'s digest, comes right after it, never lowers the semantics,
/// and is signed by `prev`'s principal key, so a key that takes over a plan must be handed over
/// by the key it replaces. Revoking the principal's key, which would leave no key to sign the
/// next revision, needs a recovery key that does not exist yet (I0424).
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
    if next.revision != prev.revision + 1 {
        out.push(issue(
            "revision_not_next",
            "revision",
            format!("the next revision is {}", prev.revision + 1),
        ));
    }
    if next.semantics() < prev.semantics() {
        out.push(issue(
            "semantics_downgrade",
            "semantics",
            "a revision never lowers the semantics: it would drop the revocations and duress rules",
        ));
    }
    let key = prev
        .verifier(&prev.principal.verifier)
        .map(|v| &v.public_key);
    let digest = plan_digest(next);
    let signed = match (&next.authorization, key) {
        (Some(a), Some(pk)) => {
            a.digest == digest
                && verify_statement(
                    pk,
                    &plan_statement(&next.id, next.revision, &digest),
                    &a.signature,
                )
                .is_ok()
        }
        _ => false,
    };
    if !signed {
        out.push(issue(
            "revision_not_signed_by_parent",
            "authorization",
            "a revision is signed by the principal key of the revision it replaces",
        ));
    }
    out
}
