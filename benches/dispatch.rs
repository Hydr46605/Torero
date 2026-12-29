use std::hint::black_box;
use std::time::Instant;

use torero::events::{parse_gateway_event, parse_with_activity_filter};
use torero::prelude::*;

const COMMAND: &str = r#"{"t":"INTERACTION","d":{"id":"1","token":"fixture","kind":"chat","name":"ping","server_id":"9","options":{"repeat":2}}}"#;
const MESSAGE: &str = r#"{"t":"MESSAGE_CREATE","d":{"channel_id":"1","id":"2","content":"Hello","author":{"id":"3"}}}"#;
const ITERATIONS: u32 = 50_000;

fn measure(name: &str, mut run: impl FnMut()) {
    let mut samples = [0; 11];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..ITERATIONS {
            run();
        }
        *sample = start.elapsed().as_nanos() / u128::from(ITERATIONS);
    }
    samples.sort_unstable();
    println!(
        "{name}: {} ns/op (median of {} batches)",
        samples[5],
        samples.len()
    );
}

fn main() -> Result<()> {
    let mut router = Router::new();
    router.command(Command::chat("ping", "Check"), |_| async {
        Ok(Reply::private_message("Pong"))
    })?;
    for (label, frame) in [("command", COMMAND), ("message", MESSAGE)] {
        measure(label, || {
            black_box(parse_gateway_event(black_box(frame)).unwrap());
        });
    }
    measure("ignored message (commands only)", || {
        black_box(parse_with_activity_filter(black_box(MESSAGE), |_| false).unwrap());
    });
    measure("parse and dispatch", || {
        use futures_util::FutureExt;
        let GatewayEvent::Interaction(event) = parse_gateway_event(black_box(COMMAND)).unwrap()
        else {
            panic!("expected a command")
        };
        black_box(
            router
                .route(&event)
                .now_or_never()
                .unwrap()
                .unwrap()
                .unwrap()
                .content(),
        );
    });
    Ok(())
}
