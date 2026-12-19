//! The validator's rules for response keys (I0301, ADR 0020): a passkey, an Ethereum address or an
//! SSH key answers challenges on a channel that names it, registered in the one spelling its
//! algorithm has. The reference plan with all three passes every rule; each rule refuses one
//! mutation of it with its own code.

use gf_model::proofs::{self, eip191, git, webauthn};
use gf_model::validate::parse_and_validate;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Every code these rules write.
const CODES: [&str; 16] = [
    "bad_algorithm",
    "bad_public_key",
    "principal_key_not_ed25519",
    "no_credential_id",
    "credential_id_not_passkey",
    "bad_credential_id",
    "response_key_role",
    "bad_channel_verifier",
    "code_channel_names_verifier",
    "proof_kind_mismatch",
    "proof_key_mismatch",
    "no_relying_party",
    "relying_party_not_passkey",
    "bad_rp_id",
    "bad_origins",
    "bad_origin",
];

/// An RSA public key made by `ssh-keygen -t rsa` for these tests, its private half discarded.
const RSA: &str = "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQDuQokdSGZdVbiS/Nif8fB8C9YKZE3sBXYWty8NW0wproy203jiHlNzzm+e7/zOQ2MmMNcru9/MhQU5WJaXBoHK5zOuWG1fRrx8iWq+bC/XABslveH2gFsEg53EGYr01F0IHild57KyN42B1ZD3T0wjNoHsl0N+yB3ysZhC8bWd+9bf2sv/8UIZgwAy1xxW9cOHMWqGsW9uu4HiqAmCIdXN0glsJMV2mtCWXgOwv3USYQzl4oCeJ8RRqQXsYENuC4zJkIXOSNwS6fB1kNIDbjDqTYeWX0s2dJ3lJEy5dH5rra0rwsdr5ePKrg5I2uRDUqxU3sC4+qmW5F+BtgjjOW6h";

fn key(algorithm: &str, id: &str) -> String {
    proofs::test_public_key(algorithm, id).unwrap()
}

/// The reference plan with a passkey, a wallet and an SSH key, each answering on its own channel.
fn with_own_keys() -> Value {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/journalist.plan.json");
    let mut p: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let verifiers = p["verifiers"].as_array_mut().unwrap();
    verifiers.push(json!({
        "id": "key.passkey", "label": "Passkey (synthetic)", "role": "principal",
        "algorithm": webauthn::ES256, "public_key": key(webauthn::ES256, "key.passkey"),
        "credential_id": "AAECAwQFBgcICQoLDA0ODw",
    }));
    verifiers.push(json!({
        "id": "key.touch", "label": "Second passkey (synthetic)", "role": "principal",
        "algorithm": webauthn::ED25519, "public_key": key(webauthn::ED25519, "key.touch"),
        "credential_id": "EBESExQVFhcYGRobHB0eHw",
    }));
    verifiers.push(json!({
        "id": "key.wallet", "label": "Wallet (synthetic)", "role": "principal",
        "algorithm": eip191::ALGORITHM, "public_key": key(eip191::ALGORITHM, "key.wallet"),
    }));
    verifiers.push(json!({
        "id": "key.ssh", "label": "SSH key (synthetic)", "role": "principal",
        "algorithm": git::SSH_ED25519, "public_key": key(git::SSH_ED25519, "key.ssh"),
    }));
    let channels = p["channels"].as_array_mut().unwrap();
    channels.push(json!({
        "id": "ch.page", "label": "Passkey on the plan's page", "kind": "page",
        "proof": "webauthn", "carrier": "simulated", "verifier": "key.passkey",
        "relying_party": {
            "id": "example.org",
            "origins": ["https://example.org", "https://plans.example.org:8443"],
        },
    }));
    channels.push(json!({
        "id": "ch.wallet", "label": "Signed message from a wallet", "kind": "chain",
        "proof": "eip191", "carrier": "simulated", "verifier": "key.wallet",
    }));
    channels.push(json!({
        "id": "ch.commit", "label": "Signed commit", "kind": "git",
        "proof": "git_commit", "carrier": "simulated", "verifier": "key.ssh",
    }));
    p
}

fn find<'a>(p: &'a mut Value, list: &str, id: &str) -> &'a mut Value {
    p[list]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|x| x["id"] == id)
        .unwrap()
}

fn verifier<'a>(p: &'a mut Value, id: &str) -> &'a mut Value {
    find(p, "verifiers", id)
}

fn channel<'a>(p: &'a mut Value, id: &str) -> &'a mut Value {
    find(p, "channels", id)
}

/// The codes of these rules that the plan gets.
fn codes(p: &Value) -> Vec<String> {
    let (_, report) = parse_and_validate(&p.to_string());
    report
        .errors
        .into_iter()
        .map(|e| e.code)
        .filter(|c| CODES.contains(&c.as_str()))
        .collect()
}

#[test]
fn own_keys_on_their_own_channels_pass_every_rule() {
    let p = with_own_keys();
    assert_eq!(codes(&p), Vec::<String>::new());
    let (_, report) = parse_and_validate(&p.to_string());
    for cap in [
        "channel.page.simulated",
        "crypto.webauthn.verify",
        "crypto.eip191.verify",
        "crypto.sshsig.verify",
    ] {
        assert!(
            report.inferred.capabilities.iter().any(|c| c == cap),
            "{cap} in {:?}",
            report.inferred.capabilities
        );
    }
}

#[test]
fn each_rule_refuses_its_mutation() {
    type Mutation = fn(&mut Value);
    let cases: Vec<(&str, Mutation)> = vec![
        ("bad_algorithm", |p| {
            verifier(p, "key.wallet")["algorithm"] = "rsa".into()
        }),
        ("bad_public_key", |p| {
            let k = key(webauthn::ES256, "key.passkey");
            verifier(p, "key.passkey")["public_key"] = k[..128].into()
        }),
        ("bad_public_key", |p| {
            // 65 bytes that start like a point but are none: (0, 0) is not on P-256.
            verifier(p, "key.passkey")["public_key"] = format!("04{}", "00".repeat(64)).into()
        }),
        ("bad_public_key", |p| {
            let k = key(webauthn::ES256, "key.passkey").to_uppercase();
            verifier(p, "key.passkey")["public_key"] = k.into()
        }),
        ("bad_public_key", |p| {
            verifier(p, "key.touch")["public_key"] = "00".repeat(31).into()
        }),
        ("bad_public_key", |p| {
            let k = format!("0x{}", key(eip191::ALGORITHM, "key.wallet"));
            verifier(p, "key.wallet")["public_key"] = k.into()
        }),
        ("bad_public_key", |p| {
            // Upper case (or EIP-55's mixed case) is another spelling of the same account.
            let k = key(eip191::ALGORITHM, "key.wallet").to_uppercase();
            verifier(p, "key.wallet")["public_key"] = k.into()
        }),
        ("bad_public_key", |p| {
            // '+' parses as a hex sign in Rust; it is no hex digit.
            let k = key(eip191::ALGORITHM, "key.wallet");
            verifier(p, "key.wallet")["public_key"] = format!("+{}", &k[1..]).into()
        }),
        ("bad_public_key", |p| {
            let k = format!("{} me@laptop", key(git::SSH_ED25519, "key.ssh"));
            verifier(p, "key.ssh")["public_key"] = k.into()
        }),
        ("bad_public_key", |p| {
            let k = key(git::SSH_ED25519, "key.ssh").replace(' ', "  ");
            verifier(p, "key.ssh")["public_key"] = k.into()
        }),
        ("bad_public_key", |p| {
            verifier(p, "key.ssh")["public_key"] = RSA.into()
        }),
        ("bad_public_key", |p| {
            verifier(p, "key.ssh")["public_key"] = "ssh-ed25519".into()
        }),
        ("principal_key_not_ed25519", |p| {
            p["principal"]["verifier"] = "key.passkey".into()
        }),
        ("no_credential_id", |p| {
            verifier(p, "key.passkey")
                .as_object_mut()
                .unwrap()
                .remove("credential_id");
        }),
        ("credential_id_not_passkey", |p| {
            verifier(p, "key.wallet")["credential_id"] = "AAECAwQFBgcICQoLDA0ODw".into()
        }),
        ("bad_credential_id", |p| {
            verifier(p, "key.passkey")["credential_id"] = "AAECAw".into()
        }),
        ("bad_credential_id", |p| {
            verifier(p, "key.passkey")["credential_id"] = "AAECAwQFBgcICQoLDA0ODw==".into()
        }),
        ("bad_credential_id", |p| {
            verifier(p, "key.passkey")["credential_id"] = "AAECAwQFBgcICQoLDA0OD!".into()
        }),
        ("bad_credential_id", |p| {
            verifier(p, "key.passkey")["credential_id"] = "A".repeat(1366).into()
        }),
        ("response_key_role", |p| {
            verifier(p, "key.ssh")["role"] = "friend".into()
        }),
        ("bad_channel_verifier", |p| {
            channel(p, "ch.page")["verifier"] = "friend.ana".into()
        }),
        ("bad_channel_verifier", |p| {
            channel(p, "ch.page")["verifier"] = "key.nobody".into()
        }),
        ("code_channel_names_verifier", |p| {
            // The principal's own key, named on a code channel: still no key a code proves.
            channel(p, "ch.email")["verifier"] = "key.principal".into()
        }),
        ("code_channel_names_verifier", |p| {
            channel(p, "ch.email")["verifier"] = "key.passkey".into()
        }),
        ("proof_kind_mismatch", |p| {
            channel(p, "ch.commit")["kind"] = "email".into()
        }),
        ("proof_kind_mismatch", |p| {
            channel(p, "ch.wallet")["kind"] = "social".into()
        }),
        ("proof_kind_mismatch", |p| {
            channel(p, "ch.page")["kind"] = "sms".into()
        }),
        ("proof_key_mismatch", |p| {
            channel(p, "ch.wallet")["verifier"] = "key.passkey".into()
        }),
        ("proof_key_mismatch", |p| {
            // The principal's Ed25519 key makes no passkey assertion.
            channel(p, "ch.page")
                .as_object_mut()
                .unwrap()
                .remove("verifier");
        }),
        ("proof_key_mismatch", |p| {
            channel(p, "ch.git")["verifier"] = "key.ssh".into()
        }),
        ("no_relying_party", |p| {
            channel(p, "ch.page")
                .as_object_mut()
                .unwrap()
                .remove("relying_party");
        }),
        ("relying_party_not_passkey", |p| {
            channel(p, "ch.wallet")["relying_party"] =
                json!({"id": "example.org", "origins": ["https://example.org"]})
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = "Example.org".into()
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = "example..org".into()
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = "-example.org".into()
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = "example-.org".into()
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = format!("{}.org", "a".repeat(64)).into()
        }),
        ("bad_rp_id", |p| {
            channel(p, "ch.page")["relying_party"]["id"] = vec!["a".repeat(63); 5].join(".").into()
        }),
        ("bad_origins", |p| {
            channel(p, "ch.page")["relying_party"]["origins"] = json!([])
        }),
        ("bad_origins", |p| {
            channel(p, "ch.page")["relying_party"]["origins"] =
                json!(vec!["https://example.org"; 9])
        }),
    ];
    for (i, (code, mutate)) in cases.iter().enumerate() {
        let mut p = with_own_keys();
        mutate(&mut p);
        let got = codes(&p);
        assert!(
            got.iter().any(|c| c == code),
            "case {i}: {code} not in {got:?}"
        );
    }
}

#[test]
fn an_origin_is_https_under_the_rp_id_or_http_on_localhost() {
    let judge = |rp: &str, origin: &str| {
        let mut p = with_own_keys();
        channel(&mut p, "ch.page")["relying_party"] = json!({"id": rp, "origins": [origin]});
        !codes(&p).iter().any(|c| c == "bad_origin")
    };
    for (rp, origin) in [
        ("example.org", "https://example.org"),
        ("example.org", "https://a.b.example.org"),
        ("example.org", "https://example.org:8443"),
        ("example.org", "https://example.org:1"),
        ("localhost", "http://localhost"),
        ("localhost", "http://localhost:8080"),
        ("localhost", "https://localhost"),
    ] {
        assert!(judge(rp, origin), "{origin} for {rp} is refused");
    }
    for (rp, origin) in [
        ("example.org", "http://example.org"),
        ("example.org", "https://evil.test"),
        ("example.org", "https://example.org.evil.test"),
        ("example.org", "https://notexample.org"),
        ("example.org", "https://example.org/"),
        ("example.org", "https://example.org/path"),
        ("example.org", "https://example.org:"),
        ("example.org", "https://example.org:123456"),
        ("example.org", "https://example.org:80a"),
        ("example.org", "https://EXAMPLE.org"),
        ("example.org", "ftp://example.org"),
        ("example.org", "example.org"),
        ("example.org", "https://user@example.org"),
        ("localhost", "http://localhost.evil.test"),
    ] {
        assert!(!judge(rp, origin), "{origin} for {rp} is accepted");
    }
}
