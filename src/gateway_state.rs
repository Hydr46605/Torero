use std::time::Duration;

use crate::error::{Error, Result};
use crate::events::ServerCache;

const INITIAL_RECONNECT_DELAY: Duration = Duration::from_secs(1);
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);
pub(crate) const READY_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_CONSECUTIVE_FAILURES: u32 = 10;

pub(crate) struct GatewayReadState {
    pub(crate) snapshots: bool,
    pub(crate) cache: Option<ServerCache>,
    pub(crate) activity_filter: Option<fn(&str) -> bool>,
    ready: bool,
    waiting_for_pong: bool,
    ready_deadline: tokio::time::Instant,
}

impl GatewayReadState {
    pub(crate) fn new() -> Self {
        Self {
            snapshots: false,
            cache: None,
            activity_filter: None,
            ready: false,
            waiting_for_pong: false,
            ready_deadline: tokio::time::Instant::now() + READY_TIMEOUT,
        }
    }

    pub(crate) fn read_timeout(&self) -> Duration {
        if self.ready {
            return READ_TIMEOUT;
        }
        self.ready_deadline
            .saturating_duration_since(tokio::time::Instant::now())
    }

    pub(crate) fn message_arrived(&mut self) {
        self.waiting_for_pong = false;
    }

    pub(crate) fn mark_ready(&mut self) {
        self.ready = true;
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.ready
    }

    pub(crate) fn is_waiting_for_pong(&self) -> bool {
        self.waiting_for_pong
    }

    pub(crate) fn expect_pong(&mut self) {
        self.waiting_for_pong = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GatewaySessionReadiness {
    Ready,
    NotReady,
}

pub(crate) struct ReconnectState {
    delay: Duration,
    consecutive_failures: u32,
}

impl ReconnectState {
    pub(crate) fn new() -> Self {
        Self {
            delay: INITIAL_RECONNECT_DELAY,
            consecutive_failures: 0,
        }
    }

    pub(crate) fn record_connection_end(
        &mut self,
        readiness: GatewaySessionReadiness,
    ) -> Result<()> {
        if matches!(readiness, GatewaySessionReadiness::Ready) {
            self.delay = INITIAL_RECONNECT_DELAY;
            self.consecutive_failures = 0;
        }
        self.consecutive_failures += 1;
        if self.consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
            return Err(Error::GatewayReconnectsExhausted {
                attempts: self.consecutive_failures,
            });
        }
        Ok(())
    }

    pub(crate) async fn wait(&mut self) {
        tokio::time::sleep(self.delay).await;
        self.delay = std::cmp::min(self.delay.mul_f64(2.0), MAX_RECONNECT_DELAY);
    }

    pub(crate) fn delay(&self) -> Duration {
        self.delay
    }

    pub(crate) fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnecting_stops_at_the_consecutive_failure_ceiling() {
        let mut state = ReconnectState::new();
        for _ in 1..MAX_CONSECUTIVE_FAILURES {
            state
                .record_connection_end(GatewaySessionReadiness::NotReady)
                .expect("reconnection remains allowed");
        }

        let error = state
            .record_connection_end(GatewaySessionReadiness::NotReady)
            .expect_err("reconnection stops at the ceiling");

        assert!(matches!(
            error,
            Error::GatewayReconnectsExhausted {
                attempts: MAX_CONSECUTIVE_FAILURES
            }
        ));
    }

    #[test]
    fn reaching_ready_resets_the_failure_count_before_the_next_end() {
        let mut state = ReconnectState::new();
        state
            .record_connection_end(GatewaySessionReadiness::NotReady)
            .expect("first end");
        state
            .record_connection_end(GatewaySessionReadiness::NotReady)
            .expect("second end");
        state
            .record_connection_end(GatewaySessionReadiness::Ready)
            .expect("ready session");

        assert_eq!(state.consecutive_failures(), 1);
    }
}
