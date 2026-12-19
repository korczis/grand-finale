//! Emulated providers: a [`Transport`] that answers from a script and records what reached it, so
//! every outcome a provider can give, and every fault on the way, can be replayed without a
//! network. A test or the simulator says what the provider does; nothing leaves the process.

use crate::transport::{Request, Response, Transport, TransportError};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// What the emulated provider does with the next request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// It answers with this status and these headers, after acting on a 2xx.
    Answer(u16, Vec<(&'static str, &'static str)>),
    /// The connection is refused; nothing arrives.
    Refuse,
    /// The request arrives and the provider acts, and the answer is lost.
    LoseAnswer,
    /// The request never leaves; the caller waits in vain.
    Stall,
}

#[derive(Debug, Default)]
pub struct Emulator {
    script: VecDeque<Fault>,
    /// Every request that reached the provider, in order.
    pub received: Vec<Request>,
    /// Requests the provider acted on.
    pub acted: Vec<Request>,
    /// Whether it drops a second request with an idempotency key it saw.
    pub deduplicates: bool,
    /// The body every answer carries, such as a provider's error document.
    pub answer_body: Vec<u8>,
    /// Whether it stores content by its digest and says so in `x-content-sha256` on a 2xx
    /// answer, as a content-addressed store does; a header the script gives wins.
    pub echo_digest: bool,
    keys: BTreeSet<String>,
}

impl Emulator {
    pub fn new(script: impl IntoIterator<Item = Fault>) -> Emulator {
        Emulator {
            script: script.into_iter().collect(),
            ..Emulator::default()
        }
    }

    fn act(&mut self, request: &Request) {
        let key = request
            .headers
            .iter()
            .find(|(k, _)| k == "idempotency-key")
            .map(|(_, v)| v.clone());
        let again = key.is_some_and(|k| !self.keys.insert(format!("{}|{k}", request.target)));
        if !(self.deduplicates && again) {
            self.acted.push(request.clone());
        }
    }
}

impl Transport for Emulator {
    /// With an empty script the provider answers 200.
    fn send(&mut self, request: &Request) -> Result<Response, TransportError> {
        match self
            .script
            .pop_front()
            .unwrap_or(Fault::Answer(200, vec![]))
        {
            Fault::Refuse => Err(TransportError::Refused),
            Fault::Stall => Err(TransportError::TimedOut { sent: false }),
            Fault::LoseAnswer => {
                self.received.push(request.clone());
                self.act(request);
                Err(TransportError::TimedOut { sent: true })
            }
            Fault::Answer(status, headers) => {
                self.received.push(request.clone());
                if (200..300).contains(&status) {
                    self.act(request);
                }
                let mut headers: BTreeMap<String, String> = headers
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();
                if self.echo_digest && (200..300).contains(&status) {
                    headers
                        .entry("x-content-sha256".into())
                        .or_insert_with(|| crate::sha256_hex(&request.body));
                }
                Ok(Response {
                    status,
                    headers,
                    body: self.answer_body.clone(),
                })
            }
        }
    }
}
