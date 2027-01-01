//! Adapters: typed boundaries for clocks, evidence, storage, coordination and actions, and the
//! registry every generated inventory (README table, wiki page, editor palette) derives from.
//!
//! Only synthetic adapters run in this release. Real carriers are registered as `inert`: they
//! declare what they would need and refuse to be constructed.

use crate::eval::Intent;
use gf_model::time::Instant;
use gf_model::LogEntry;
use serde::Serialize;
use std::collections::BTreeSet;

/// Where virtual time comes from. The evaluator takes `now` as an argument; this trait is how a
/// host obtains it.
pub trait Clock {
    fn now(&self) -> Instant;
}

/// A fixed virtual clock.
pub struct VirtualClock(pub Instant);

impl Clock for VirtualClock {
    fn now(&self) -> Instant {
        self.0
    }
}

/// Durable storage for the append-only evidence log and the effect ledger.
pub trait Store {
    fn log(&self) -> Vec<LogEntry>;
    /// Append entries; refuses anything that would rewrite an existing position.
    fn append(&mut self, entries: &[LogEntry]) -> Result<(), String>;
    fn executed(&self) -> BTreeSet<String>;
    fn mark_executed(&mut self, effect_id: &str) -> Result<(), String>;
}

/// In-memory store (tests, browser).
#[derive(Default, Clone)]
pub struct MemoryStore {
    pub entries: Vec<LogEntry>,
    pub done: BTreeSet<String>,
}

impl Store for MemoryStore {
    fn log(&self) -> Vec<LogEntry> {
        self.entries.clone()
    }
    fn append(&mut self, entries: &[LogEntry]) -> Result<(), String> {
        for e in entries {
            if e.seq != self.entries.len() as u64 {
                return Err(format!(
                    "position {} is not the next position {}",
                    e.seq,
                    self.entries.len()
                ));
            }
            self.entries.push(e.clone());
        }
        Ok(())
    }
    fn executed(&self) -> BTreeSet<String> {
        self.done.clone()
    }
    fn mark_executed(&mut self, effect_id: &str) -> Result<(), String> {
        self.done.insert(effect_id.into());
        Ok(())
    }
}

/// Bring a store's log up to a newer log; the stored prefix must be identical (append-only).
pub fn sync_log(store: &mut dyn Store, log: &[LogEntry]) -> Result<usize, String> {
    let have = store.log();
    if have.len() > log.len() || have[..] != log[..have.len()] {
        return Err(
            "the stored evidence log is not a prefix of the new log: refusing to rewrite history"
                .into(),
        );
    }
    store.append(&log[have.len()..])?;
    Ok(log.len() - have.len())
}

/// Executes intents. Implementations must be idempotent by effect id.
pub trait ActionSink {
    /// Returns true when executed now, false when the effect id was already executed.
    fn execute(&mut self, intent: &Intent, store: &mut dyn Store) -> Result<bool, String>;
}

/// The only sink in this release: appends synthetic effects to an in-memory outbox. Nothing
/// leaves the process.
#[derive(Default, Clone, Serialize)]
pub struct OutboxSink {
    pub outbox: Vec<Intent>,
}

impl ActionSink for OutboxSink {
    fn execute(&mut self, intent: &Intent, store: &mut dyn Store) -> Result<bool, String> {
        if store.executed().contains(&intent.effect_id) {
            return Ok(false);
        }
        self.outbox.push(intent.clone());
        store.mark_executed(&intent.effect_id)?;
        Ok(true)
    }
}

/// Execute every intent of a trace through a sink, once per effect id.
pub fn apply_intents(
    intents: &[Intent],
    sink: &mut dyn ActionSink,
    store: &mut dyn Store,
) -> Result<usize, String> {
    let mut n = 0;
    for i in intents {
        if sink.execute(i, store)? {
            n += 1;
        }
    }
    Ok(n)
}

#[derive(Debug, Clone, Serialize)]
pub struct AdapterInfo {
    pub id: &'static str,
    /// `clock`, `evidence`, `store`, `coordination`, `action`, `policy`, `crypto`.
    pub kind: &'static str,
    /// `synthetic` (runs, no external effect), `inert` (registered, refuses to run), `planned`.
    pub status: &'static str,
    /// Capabilities it provides (matched against a plan's inferred capabilities).
    pub provides: &'static [&'static str],
    pub summary: &'static str,
}

/// The registry. Every generated inventory reads this list.
pub const REGISTRY: &[AdapterInfo] = &[
    AdapterInfo {
        id: "clock.virtual",
        kind: "clock",
        status: "synthetic",
        provides: &["clock.virtual"],
        summary: "Virtual time passed in by the caller; no wall clock.",
    },
    AdapterInfo {
        id: "evidence.simulator",
        kind: "evidence",
        status: "synthetic",
        provides: &[
            "channel.email.simulated",
            "channel.sms.simulated",
            "channel.git.simulated",
            "channel.social.simulated",
            "channel.chain.simulated",
            "channel.page.simulated",
            "attestation.friends",
        ],
        summary:
            "Plays principal, friends and monitors from a scenario; signs with published test keys.",
    },
    AdapterInfo {
        id: "crypto.ed25519",
        kind: "crypto",
        status: "synthetic",
        provides: &["crypto.ed25519.verify"],
        summary: "Ed25519 strict verification (ed25519-dalek) over GF-CJ1 statements.",
    },
    AdapterInfo {
        id: "crypto.webauthn",
        kind: "crypto",
        status: "synthetic",
        provides: &["crypto.webauthn.verify"],
        summary: "Passkey assertions (W3C WebAuthn, ES256 with p256 or EdDSA): challenge, origin, \
                  RP ID, user presence and verification, over the statement's digest.",
    },
    AdapterInfo {
        id: "crypto.eip191",
        kind: "crypto",
        status: "synthetic",
        provides: &["crypto.eip191.verify"],
        summary: "Ethereum personal_sign (EIP-191): the address recovered with k256 and \
                  Keccak-256, a low s only (EIP-2); no chain is read.",
    },
    AdapterInfo {
        id: "crypto.sshsig",
        kind: "crypto",
        status: "synthetic",
        provides: &["crypto.sshsig.verify"],
        summary: "SSH-signed git commits: SSHSIG in the git namespace (ssh-key) over the payload \
                  git signs, the statement's digest in a trailer.",
    },
    AdapterInfo {
        id: "policy.rhai",
        kind: "policy",
        status: "synthetic",
        provides: &["rhai.policy"],
        summary: "Sandboxed Rhai: no imports, eval, clock, I/O; bounded operations and sizes.",
    },
    AdapterInfo {
        id: "coordination.simulated",
        kind: "coordination",
        status: "synthetic",
        provides: &["coordination.simulated"],
        summary: "Simulated independent nodes: delays, partitions, stale views, hold votes.",
    },
    AdapterInfo {
        id: "store.memory",
        kind: "store",
        status: "synthetic",
        provides: &["store.effect_ledger"],
        summary: "Append-only log and effect ledger in memory (browser, tests).",
    },
    AdapterInfo {
        id: "store.files",
        kind: "store",
        status: "synthetic",
        provides: &["store.effect_ledger"],
        summary: "Append-only JSONL log, trace and effect ledger in a local directory (CLI).",
    },
    AdapterInfo {
        id: "action.outbox",
        kind: "action",
        status: "synthetic",
        provides: &[
            "effect.simulated_release",
            "effect.simulated_notify",
            "effect.simulated_publish",
            "effect.simulated_safety_notice",
            "effect.simulated_grant_access",
            "effect.simulated_transfer_ownership",
            "effect.simulated_state_change",
        ],
        summary: "Writes simulated effects to a local outbox, once per effect id.",
    },
    AdapterInfo {
        id: "channel.email.smtp",
        kind: "evidence",
        status: "inert",
        provides: &[],
        summary:
            "Real e-mail challenges and replies. Inert: needs carrier health attestation design.",
    },
    AdapterInfo {
        id: "channel.sms.gateway",
        kind: "evidence",
        status: "inert",
        provides: &[],
        summary: "Real SMS. Inert: delivery receipts are not yet a verified observation.",
    },
    AdapterInfo {
        id: "channel.git.signed",
        kind: "evidence",
        status: "inert",
        provides: &[],
        summary: "Signed responses on a Git host. Inert: key custody and host attestation pending.",
    },
    AdapterInfo {
        id: "channel.social",
        kind: "evidence",
        status: "inert",
        provides: &[],
        summary: "Social carriers may carry a signed response; activity never counts.",
    },
    AdapterInfo {
        id: "channel.chain",
        kind: "evidence",
        status: "inert",
        provides: &[],
        summary: "A chain may carry a signed response; public metadata leaks timing.",
    },
    AdapterInfo {
        id: "action.encrypted_bundle",
        kind: "action",
        status: "planned",
        provides: &[],
        summary: "Recipient-scoped encrypted bundles with threshold key release (ADR 0009).",
    },
];

/// Refuse to construct anything that is not synthetic.
pub fn construct(id: &str) -> Result<&'static AdapterInfo, String> {
    let a = REGISTRY
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("no adapter '{id}'"))?;
    if a.status != "synthetic" {
        return Err(format!(
            "adapter '{id}' is {}: it cannot run in this release",
            a.status
        ));
    }
    Ok(a)
}

/// Capabilities a plan requires that no runnable adapter provides.
pub fn missing_capabilities(required: &[String]) -> Vec<String> {
    let have: BTreeSet<&str> = REGISTRY
        .iter()
        .filter(|a| a.status == "synthetic")
        .flat_map(|a| a.provides.iter().copied())
        .collect();
    required
        .iter()
        .filter(|c| !have.contains(c.as_str()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inert_adapters_refuse() {
        assert!(construct("action.outbox").is_ok());
        assert!(construct("channel.email.smtp")
            .unwrap_err()
            .contains("inert"));
        assert!(construct("action.encrypted_bundle")
            .unwrap_err()
            .contains("planned"));
        assert!(construct("nope").is_err());
    }

    #[test]
    fn store_is_append_only() {
        let mut s = MemoryStore::default();
        let e = |seq| LogEntry {
            seq,
            at: "2027-01-01T00:00:00Z".into(),
            source: "simulator".into(),
            evidence: gf_model::Evidence::Activity { source: "x".into() },
        };
        assert!(s.append(&[e(1)]).is_err());
        s.append(&[e(0)]).unwrap();
        assert_eq!(sync_log(&mut s, &[e(0), e(1)]).unwrap(), 1);
        let mut other = e(0);
        other.at = "2027-02-01T00:00:00Z".into();
        assert!(sync_log(&mut s, &[other]).is_err());
    }

    #[test]
    fn missing_capability_is_reported() {
        assert_eq!(
            missing_capabilities(&["rhai.policy".into(), "channel.fax".into()]),
            vec!["channel.fax".to_string()]
        );
    }
}
