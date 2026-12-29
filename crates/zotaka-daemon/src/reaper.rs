use std::sync::Weak;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::daemon::Daemon;

const REAPER_TICK: Duration = Duration::from_millis(20);

pub fn spawn(daemon: Weak<Daemon>) -> JoinHandle<()> {
    thread::spawn(move || {
        loop {
            let Some(strong) = daemon.upgrade() else {
                break;
            };
            if strong.shutdown_requested() {
                break;
            }
            strong.reap_idle();
            drop(strong);
            thread::sleep(REAPER_TICK);
        }
    })
}
