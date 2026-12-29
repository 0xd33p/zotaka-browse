use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::Daemon;
use crate::session::Session;

impl Daemon {
    pub(crate) fn reap_idle(&self) {
        if self.config.idle_timeout.is_zero() {
            return;
        }
        let candidates: Vec<(String, Arc<Mutex<Session>>)> = {
            let map = self.lock_sessions();
            map.iter()
                .map(|(id, session)| (id.clone(), Arc::clone(session)))
                .collect()
        };
        for (id, session_arc) in candidates {
            let Ok(mut session) = session_arc.try_lock() else {
                continue;
            };
            if session.last_activity.elapsed() < self.config.idle_timeout {
                continue;
            }
            let still_registered = {
                let map = self.lock_sessions();
                map.get(&id)
                    .is_some_and(|current| Arc::ptr_eq(current, &session_arc))
            };
            if !still_registered {
                continue;
            }
            if let Some(state_dir) = &self.config.state_dir {
                let _ = session.state.save(state_dir, &id);
            }
            if let Some(mut worker) = session.worker.take() {
                worker.terminate();
            }
            self.metrics.sessions_reaped.fetch_add(1, Ordering::SeqCst);
            self.lock_sessions().remove(&id);
        }
    }
}
