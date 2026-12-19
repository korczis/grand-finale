//! The journal: every event received and every send, written before it happens, append-only.
//!
//! A send has a decisive moment: once its request may have left, it may have taken effect. So the
//! intent is written before the request leaves, and the outcome after the answer. A restart that
//! finds an intent without an outcome cannot know whether the provider acted: unless the provider
//! deduplicates, that part is unknown and held until a person resolves it.

use crate::error::ConnectorError;
use crate::Delivery;
use gf_model::time::Instant;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entry", rename_all = "snake_case")]
pub enum Entry {
    /// An event a connector read, by the provider's id and the digest of its body.
    Received {
        connector: String,
        event_id: String,
        digest: String,
        at: Instant,
    },
    /// A request is about to leave for one recipient of one effect.
    Intended {
        part: String,
        digest: String,
        worker: String,
        at: Instant,
    },
    /// What the send ended in.
    Settled {
        part: String,
        delivery: Delivery,
        at: Instant,
    },
    /// A person's answer to an unknown outcome: whether the provider acted.
    Resolved {
        part: String,
        acted: bool,
        by: String,
        note: String,
        at: Instant,
    },
}

/// Where a part stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    New,
    /// Sending, by `worker` since `at`, or interrupted there.
    InFlight {
        digest: String,
        worker: String,
        at: Instant,
    },
    Confirmed,
    /// Refused; `attempts` sends so far, and whether another may follow.
    Failed {
        error: ConnectorError,
        attempts: u32,
    },
    /// It may or may not have taken effect; held until resolved.
    Unknown {
        why: String,
    },
}

/// Something that keeps entries durably. A host appends to a file and flushes before it returns.
pub trait Sink {
    fn append(&mut self, entry: &Entry) -> Result<(), String>;
}

/// Entries in memory, for tests and the browser.
#[derive(Debug, Default, Clone)]
pub struct Memory(pub Vec<Entry>);

impl Sink for Memory {
    fn append(&mut self, entry: &Entry) -> Result<(), String> {
        self.0.push(entry.clone());
        Ok(())
    }
}

#[derive(Debug, Default, Clone)]
pub struct Journal {
    entries: Vec<Entry>,
}

impl Journal {
    /// The journal as a host stored it.
    pub fn load(entries: Vec<Entry>) -> Journal {
        Journal { entries }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn write(
        &mut self,
        sink: &mut dyn Sink,
        entry: Entry,
    ) -> Result<(), ConnectorError> {
        sink.append(&entry)
            .map_err(|e| ConnectorError::Unavailable {
                why: format!("the journal cannot be written: {e}"),
            })?;
        self.entries.push(entry);
        Ok(())
    }

    /// The digest an event id was first received with, if it was.
    pub fn received(&self, connector: &str, event_id: &str) -> Option<&str> {
        self.entries.iter().find_map(|e| match e {
            Entry::Received {
                connector: c,
                event_id: i,
                digest,
                ..
            } if c == connector && i == event_id => Some(digest.as_str()),
            _ => None,
        })
    }

    /// The digest a part was first intended with.
    pub fn first_digest(&self, part: &str) -> Option<&str> {
        self.entries.iter().find_map(|e| match e {
            Entry::Intended {
                part: p, digest, ..
            } if p == part => Some(digest.as_str()),
            _ => None,
        })
    }

    pub fn state(&self, part: &str) -> State {
        let mut state = State::New;
        let mut attempts = 0;
        for e in &self.entries {
            state = match e {
                Entry::Intended {
                    part: p,
                    digest,
                    worker,
                    at,
                } if p == part => {
                    attempts += 1;
                    State::InFlight {
                        digest: digest.clone(),
                        worker: worker.clone(),
                        at: *at,
                    }
                }
                Entry::Settled {
                    part: p, delivery, ..
                } if p == part => match delivery {
                    Delivery::Confirmed { .. } => State::Confirmed,
                    Delivery::Failed { error } => State::Failed {
                        error: error.clone(),
                        attempts,
                    },
                    Delivery::Unknown { why } => State::Unknown { why: why.clone() },
                },
                Entry::Resolved { part: p, acted, .. } if p == part => {
                    if *acted {
                        State::Confirmed
                    } else {
                        // The provider did not act: the next send is a new attempt of the same effect.
                        State::Failed {
                            error: ConnectorError::Transient {
                                why: "resolved: the provider did not act".into(),
                            },
                            attempts,
                        }
                    }
                }
                _ => continue,
            };
        }
        state
    }

    /// Every part whose outcome is unknown, for a person to resolve.
    pub fn held(&self) -> BTreeMap<String, String> {
        let parts: std::collections::BTreeSet<&str> = self
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Intended { part, .. } => Some(part.as_str()),
                _ => None,
            })
            .collect();
        parts
            .into_iter()
            .filter_map(|p| match self.state(p) {
                State::Unknown { why } => Some((p.to_string(), why)),
                _ => None,
            })
            .collect()
    }
}
