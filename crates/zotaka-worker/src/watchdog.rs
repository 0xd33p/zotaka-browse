use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use zotaka_js::{SIGNAL_NONE, SIGNAL_TIMEOUT, Watchdog, WatchdogToken};

enum Command {
    Arm {
        token: WatchdogToken,
        timeout_ms: u64,
        signal: Arc<AtomicU8>,
    },
    Disarm,
    Stop,
}

pub struct WatchdogHandle {
    sender: Mutex<Sender<Command>>,
}

impl WatchdogHandle {
    pub fn start() -> Result<(Arc<Self>, JoinHandle<()>), String> {
        let (sender, receiver) = channel();
        let handle = thread::Builder::new()
            .name("zotaka-watchdog".to_owned())
            .spawn(move || {
                crate::sandbox::confine_thread();
                run(receiver);
            })
            .map_err(|error| format!("failed to spawn watchdog thread: {error}"))?;
        Ok((
            Arc::new(Self {
                sender: Mutex::new(sender),
            }),
            handle,
        ))
    }

    fn send(&self, command: Command) {
        let guard = self
            .sender
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = guard.send(command);
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }
}

impl Watchdog for WatchdogHandle {
    fn arm(&self, token: WatchdogToken, timeout_ms: u64, signal: Arc<AtomicU8>) {
        self.send(Command::Arm {
            token,
            timeout_ms,
            signal,
        });
    }

    fn disarm(&self) {
        self.send(Command::Disarm);
    }
}

struct Armed {
    token: WatchdogToken,
    signal: Arc<AtomicU8>,
    deadline: Instant,
}

fn run(receiver: Receiver<Command>) {
    let mut armed: Option<Armed> = None;
    loop {
        if let Some(current) = &armed {
            let now = Instant::now();
            if now >= current.deadline {
                let expired = armed.take().expect("armed watchdog");
                let _ = expired.signal.compare_exchange(
                    SIGNAL_NONE,
                    SIGNAL_TIMEOUT,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                );
                expired.token.terminate();
                continue;
            }
            match receiver.recv_timeout(current.deadline.saturating_duration_since(now)) {
                Ok(Command::Arm {
                    token,
                    timeout_ms,
                    signal,
                }) => {
                    armed = Some(Armed {
                        token,
                        signal,
                        deadline: Instant::now() + Duration::from_millis(timeout_ms),
                    });
                }
                Ok(Command::Disarm) => armed = None,
                Ok(Command::Stop) => return,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match receiver.recv() {
                Ok(Command::Arm {
                    token,
                    timeout_ms,
                    signal,
                }) => {
                    armed = Some(Armed {
                        token,
                        signal,
                        deadline: Instant::now() + Duration::from_millis(timeout_ms),
                    });
                }
                Ok(Command::Disarm) => {}
                Ok(Command::Stop) => return,
                Err(_) => return,
            }
        }
    }
}
