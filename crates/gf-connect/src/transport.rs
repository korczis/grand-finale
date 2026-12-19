//! How a connector reaches a provider: through a transport the host gives. A request names its
//! target by a secret reference (`secret:<name>`), so an address or a token never passes through
//! connector code, a trace or a log; the host resolves it when it sends.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    /// A secret reference the host resolves to the provider's address.
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Lowercase header names.
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

/// What can go wrong on the way. `sent` says whether the request may have left this host: when it
/// may have, the outcome is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// The connection was refused; nothing was sent.
    Refused,
    /// No answer in time.
    TimedOut { sent: bool },
    /// The connection broke.
    Broken { sent: bool },
}

pub trait Transport {
    fn send(&mut self, request: &Request) -> Result<Response, TransportError>;
}

/// What an HTTP answer means for an effect, for providers that answer like most do. A status that
/// leaves open whether the provider acted is `Unknown`, never a failure that invites a retry.
pub fn http_delivery(result: Result<Response, TransportError>) -> crate::Delivery {
    use crate::error::ConnectorError as E;
    use crate::Delivery::{Confirmed, Failed, Unknown};
    let failed = |error| Failed { error };
    match result {
        Ok(r) => match r.status {
            202 => crate::Delivery::Accepted {
                reference: r.headers.get("x-provider-reference").cloned(),
            },
            200..=299 => Confirmed {
                reference: r.headers.get("x-provider-reference").cloned(),
            },
            401 | 403 => failed(E::Denied {
                why: format!("the provider refused the credentials ({})", r.status),
            }),
            408 => failed(E::TimedOut {
                why: "the provider gave up waiting for the request".into(),
            }),
            429 => failed(E::RateLimited {
                retry_after: r.headers.get("retry-after").and_then(|v| v.parse().ok()),
            }),
            503 => failed(E::Unavailable {
                why: "the provider is unavailable".into(),
            }),
            500..=599 => Unknown {
                why: format!("the provider answered {} after it may have acted", r.status),
            },
            s => failed(E::Permanent {
                why: format!("the provider refused the request ({s})"),
            }),
        },
        Err(TransportError::Refused) => failed(E::Unavailable {
            why: "the connection was refused".into(),
        }),
        Err(TransportError::TimedOut { sent: false }) => failed(E::TimedOut {
            why: "no answer before the request left".into(),
        }),
        Err(TransportError::Broken { sent: false }) => failed(E::Transient {
            why: "the connection broke before the request left".into(),
        }),
        Err(TransportError::TimedOut { sent: true }) => Unknown {
            why: "no answer after the request left".into(),
        },
        Err(TransportError::Broken { sent: true }) => Unknown {
            why: "the connection broke after the request left".into(),
        },
    }
}
