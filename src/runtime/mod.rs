//! Optional interaction runtime. Use [`Bot::with_events`] to observe activity
//! or [`crate::Gateway::listen`] for your own scheduling and reply policy.

mod bot;
mod context;
mod metrics;
mod router;
mod workers;

pub use bot::Bot;
pub use context::Context;
pub use metrics::{RuntimeMetrics, RuntimeSnapshot};
pub use router::Router;
