use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

use tokio::time::{Duration, Instant};

use crate::ids::MatadorId;

const CHANNEL_WINDOW: Duration = Duration::from_secs(8);
const MAX_CHANNEL_MESSAGES: usize = 10;

#[derive(Default)]
pub(crate) struct ChannelMessageLimiter {
    windows: Mutex<ChannelWindows>,
}

#[derive(Default)]
struct ChannelWindows {
    sends: HashMap<MatadorId, VecDeque<Instant>>,
    last_cleanup: Option<Instant>,
}

impl ChannelWindows {
    fn expire_idle_channels(&mut self, now: Instant) {
        if self
            .last_cleanup
            .is_some_and(|last| now.duration_since(last) < CHANNEL_WINDOW)
        {
            return;
        }
        self.sends.retain(|_, sends| {
            sends
                .back()
                .is_some_and(|last| now.duration_since(*last) < CHANNEL_WINDOW)
        });
        self.last_cleanup = Some(now);
    }
}

impl ChannelMessageLimiter {
    pub(crate) async fn wait_for_slot(&self, channel_id: &MatadorId) {
        while let Some(delay) = self.delay_before_slot(channel_id) {
            wait_for_delay(delay).await;
        }
    }

    fn delay_before_slot(&self, channel_id: &MatadorId) -> Option<Duration> {
        let mut windows = self.lock_windows();
        let now = Instant::now();
        windows.expire_idle_channels(now);
        let sends = windows.sends.entry(channel_id.clone()).or_default();
        discard_expired_sends(sends, now);
        if sends.len() < MAX_CHANNEL_MESSAGES {
            sends.push_back(now);
            return None;
        }
        Some(remaining_window_delay(sends, now))
    }

    fn lock_windows(&self) -> MutexGuard<'_, ChannelWindows> {
        self.windows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn remaining_window_delay(sends: &VecDeque<Instant>, now: Instant) -> Duration {
    sends
        .front()
        .map(|oldest| CHANNEL_WINDOW.saturating_sub(now.saturating_duration_since(*oldest)))
        .unwrap_or_default()
}

async fn wait_for_delay(delay: Duration) {
    if delay.is_zero() {
        tokio::task::yield_now().await;
    } else {
        tokio::time::sleep(delay).await;
    }
}

fn discard_expired_sends(sends: &mut VecDeque<Instant>, now: Instant) {
    while sends
        .front()
        .is_some_and(|oldest| now.saturating_duration_since(*oldest) >= CHANNEL_WINDOW)
    {
        sends.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn expiring_idle_channels_keeps_unexpired_slots() {
        let limiter = ChannelMessageLimiter::default();
        let idle = MatadorId::parse("123").unwrap();
        let active = MatadorId::parse("456").unwrap();
        limiter.wait_for_slot(&idle).await;
        tokio::time::advance(CHANNEL_WINDOW / 2).await;
        for _ in 0..MAX_CHANNEL_MESSAGES {
            limiter.wait_for_slot(&active).await;
        }
        tokio::time::advance(CHANNEL_WINDOW / 2).await;
        assert_eq!(limiter.delay_before_slot(&active), Some(CHANNEL_WINDOW / 2));
        assert!(!limiter.lock_windows().sends.contains_key(&idle));
    }

    #[tokio::test(start_paused = true)]
    async fn the_eleventh_send_waits_for_the_documented_channel_window() {
        let limiter = ChannelMessageLimiter::default();
        let channel = MatadorId::parse("123").expect("valid id");
        for _ in 0..MAX_CHANNEL_MESSAGES {
            limiter.wait_for_slot(&channel).await;
        }

        let waiting = tokio::spawn({
            let channel = channel.clone();
            async move {
                limiter.wait_for_slot(&channel).await;
            }
        });
        tokio::task::yield_now().await;
        assert!(!waiting.is_finished());

        tokio::time::advance(CHANNEL_WINDOW).await;
        waiting.await.expect("limited send completes");
    }

    #[tokio::test(start_paused = true)]
    async fn channel_windows_are_independent() {
        let limiter = ChannelMessageLimiter::default();
        let first = MatadorId::parse("123").expect("valid id");
        let second = MatadorId::parse("456").expect("valid id");
        for _ in 0..MAX_CHANNEL_MESSAGES {
            limiter.wait_for_slot(&first).await;
        }

        limiter.wait_for_slot(&second).await;
    }
}
