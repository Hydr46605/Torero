use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Optional content-free counters for one bot run. Clones share the same counters.
/// Use a new handle for each shard unless totals across shards are intentional.
#[derive(Clone, Default)]
pub struct RuntimeMetrics(pub(super) Arc<Counters>);

#[derive(Default)]
pub(super) struct Counters {
    pub accepted: AtomicU64,
    pub rejected: AtomicU64,
    pub expired: AtomicU64,
    pub handler_errors: AtomicU64,
    pub panics: AtomicU64,
    pub answered: AtomicU64,
    pub answer_errors: AtomicU64,
    pub unmatched: AtomicU64,
    pub observer_full: AtomicU64,
    pub observer_closed: AtomicU64,
}

/// Independent totals, not a transactional snapshot. A failed handler can
/// also count as answered if the private fallback reached Matador.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RuntimeSnapshot {
    /// Interactions admitted to the worker queue.
    pub accepted: u64,
    /// Interactions not admitted before the deadline or after closure.
    pub rejected: u64,
    /// Accepted jobs whose handler budget expired, including time in the queue.
    pub expired: u64,
    /// Handlers returning errors, before any private fallback.
    pub handler_errors: u64,
    /// Panics isolated by workers.
    pub panics: u64,
    /// Successful initial answers, including fallback replies.
    pub answered: u64,
    /// Failed or timed-out initial answers.
    pub answer_errors: u64,
    /// Interactions with no matching local handler.
    pub unmatched: u64,
    /// Observations refused because the receiver lagged behind.
    pub observer_full: u64,
    /// Observations refused because the receiver was closed.
    pub observer_closed: u64,
}

pub(super) fn count(metrics: Option<&RuntimeMetrics>, field: impl FnOnce(&Counters) -> &AtomicU64) {
    if let Some(metrics) = metrics {
        field(&metrics.0).fetch_add(1, Ordering::Relaxed);
    }
}

impl RuntimeMetrics {
    /// Read the current totals without locking or resetting them.
    pub fn snapshot(&self) -> RuntimeSnapshot {
        let c = &self.0;
        RuntimeSnapshot {
            accepted: c.accepted.load(Ordering::Relaxed),
            rejected: c.rejected.load(Ordering::Relaxed),
            expired: c.expired.load(Ordering::Relaxed),
            handler_errors: c.handler_errors.load(Ordering::Relaxed),
            panics: c.panics.load(Ordering::Relaxed),
            answered: c.answered.load(Ordering::Relaxed),
            answer_errors: c.answer_errors.load(Ordering::Relaxed),
            unmatched: c.unmatched.load(Ordering::Relaxed),
            observer_full: c.observer_full.load(Ordering::Relaxed),
            observer_closed: c.observer_closed.load(Ordering::Relaxed),
        }
    }
}
