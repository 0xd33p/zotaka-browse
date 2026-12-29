#[path = "../support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use serde_json::Value;
use zotaka_app::frame::{FrameSlot, FrameUpdate};
use zotaka_protocol::{ActResult, ProtocolError, Request, verbs};

fn act(
    client: &zotaka_app::client::Client,
    session: Option<&str>,
    ops: Value,
) -> Result<ActResult, ProtocolError> {
    client.result(Request::new(
        verbs::ACT,
        session.map(str::to_owned),
        serde_json::json!({ "ops": ops }),
    ))
}

fn act_ok(client: &zotaka_app::client::Client, session: Option<&str>, ops: Value) -> ActResult {
    act(client, session, ops).expect("act result")
}

fn wait_frame(
    frames: &FrameSlot,
    timeout: Duration,
    mut accept: impl FnMut(&FrameUpdate) -> bool,
) -> FrameUpdate {
    let deadline = Instant::now() + timeout;
    loop {
        while let Some(frame) = frames.take() {
            if accept(&frame) {
                return frame;
            }
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for a matching frame"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

mod no_watcher;
mod selection;
mod session_flow;
