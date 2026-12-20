//! One taxonomy of failure for every connector and every entry point.

use serde::{Deserialize, Serialize};

/// Why a connector call did not succeed. Each kind says what may follow: only
/// [`retryable`](ConnectorError::retryable) kinds may be tried again unchanged, and an
/// [`UnknownOutcome`](ConnectorError::UnknownOutcome) is never retried without a person or a
/// provider that deduplicates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConnectorError {
    /// The input, the configuration or the binding is wrong; trying again changes nothing.
    Validation { why: String },
    /// The plan, the binding or a recipient does not allow it.
    Denied { why: String },
    /// A passing failure; the same call may succeed later.
    Transient { why: String },
    /// The provider refused for good.
    Permanent { why: String },
    /// The provider could not be reached, and nothing was sent.
    Unavailable { why: String },
    /// A limit of the provider or of this host; `retry_after` in seconds when it was said.
    RateLimited { retry_after: Option<i64> },
    /// No answer in time, and the request did not leave.
    TimedOut { why: String },
    /// The request may have taken effect and the answer was lost.
    UnknownOutcome { why: String },
}

impl ConnectorError {
    pub fn code(&self) -> &'static str {
        match self {
            ConnectorError::Validation { .. } => "validation",
            ConnectorError::Denied { .. } => "denied",
            ConnectorError::Transient { .. } => "transient",
            ConnectorError::Permanent { .. } => "permanent",
            ConnectorError::Unavailable { .. } => "unavailable",
            ConnectorError::RateLimited { .. } => "rate_limited",
            ConnectorError::TimedOut { .. } => "timed_out",
            ConnectorError::UnknownOutcome { .. } => "unknown_outcome",
        }
    }

    /// Whether the same call may be made again unchanged.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            ConnectorError::Transient { .. }
                | ConnectorError::Unavailable { .. }
                | ConnectorError::RateLimited { .. }
                | ConnectorError::TimedOut { .. }
        )
    }

    pub fn validation(why: impl Into<String>) -> Self {
        ConnectorError::Validation { why: why.into() }
    }

    pub fn denied(why: impl Into<String>) -> Self {
        ConnectorError::Denied { why: why.into() }
    }
}

impl std::fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectorError::RateLimited {
                retry_after: Some(s),
            } => write!(f, "rate_limited: retry after {s} s"),
            ConnectorError::RateLimited { retry_after: None } => write!(f, "rate_limited"),
            ConnectorError::Validation { why }
            | ConnectorError::Denied { why }
            | ConnectorError::Transient { why }
            | ConnectorError::Permanent { why }
            | ConnectorError::Unavailable { why }
            | ConnectorError::TimedOut { why }
            | ConnectorError::UnknownOutcome { why } => write!(f, "{}: {why}", self.code()),
        }
    }
}
