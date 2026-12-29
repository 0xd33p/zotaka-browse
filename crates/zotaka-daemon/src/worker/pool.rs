use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use serde::Serialize;

use crate::cgroup::CgroupRoot;
use crate::config::DaemonConfig;
use crate::metrics::Metrics;
use crate::worker::handle::WorkerHandle;

#[derive(Clone, Serialize)]
pub struct PoolSnapshot {
    pub target: usize,
    pub warm_spares: usize,
    pub pids: Vec<i32>,
}

pub struct WorkerPool {
    inner: Arc<PoolInner>,
}

struct PoolInner {
    config: DaemonConfig,
    cgroup_root: Option<CgroupRoot>,
    namespaces: bool,
    metrics: Arc<Metrics>,
    workers: Mutex<Vec<WorkerHandle>>,
    pending: Mutex<usize>,
    handles: Mutex<Vec<JoinHandle<()>>>,
    shutdown: AtomicBool,
}

impl WorkerPool {
    pub fn new(
        config: DaemonConfig,
        cgroup_root: Option<CgroupRoot>,
        namespaces: bool,
        metrics: Arc<Metrics>,
    ) -> Self {
        Self {
            inner: Arc::new(PoolInner {
                config,
                cgroup_root,
                namespaces,
                metrics,
                workers: Mutex::new(Vec::new()),
                pending: Mutex::new(0),
                handles: Mutex::new(Vec::new()),
                shutdown: AtomicBool::new(false),
            }),
        }
    }

    pub fn prewarm(&self) {
        let target = self.inner.config.warm_spares;
        for _ in 0..target {
            match self.spawn_one() {
                Ok(worker) => lock(&self.inner.workers).push(worker),
                Err(error) => self.inner.metrics.record_spawn_error(error),
            }
        }
    }

    pub fn claim(&self) -> Option<WorkerHandle> {
        loop {
            let candidate = lock(&self.inner.workers).pop();
            match candidate {
                Some(mut worker) => {
                    if worker.is_alive() {
                        self.schedule_replenish();
                        return Some(worker);
                    }
                }
                None => {
                    self.schedule_replenish();
                    return None;
                }
            }
        }
    }

    pub fn snapshot(&self) -> PoolSnapshot {
        let workers = lock(&self.inner.workers);
        PoolSnapshot {
            target: self.inner.config.warm_spares,
            warm_spares: workers.len(),
            pids: workers.iter().map(WorkerHandle::pid).collect(),
        }
    }

    pub fn shutdown(&self) {
        self.inner.shutdown.store(true, Ordering::SeqCst);
        let handles: Vec<JoinHandle<()>> = {
            let mut handles = lock(&self.inner.handles);
            handles.drain(..).collect()
        };
        for handle in handles {
            let _ = handle.join();
        }
        let workers: Vec<WorkerHandle> = {
            let mut workers = lock(&self.inner.workers);
            workers.drain(..).collect()
        };
        for mut worker in workers {
            worker.terminate();
        }
    }

    fn spawn_one(&self) -> Result<WorkerHandle, String> {
        match WorkerHandle::spawn(
            &self.inner.config,
            self.inner.cgroup_root.as_ref(),
            self.inner.namespaces,
        ) {
            Ok(worker) => {
                self.inner.metrics.record_spawn();
                Ok(worker)
            }
            Err(error) => Err(error),
        }
    }

    fn schedule_replenish(&self) {
        if self.inner.shutdown.load(Ordering::SeqCst) {
            return;
        }
        let target = self.inner.config.warm_spares;
        let mut pending = lock(&self.inner.pending);
        let current = lock(&self.inner.workers).len();
        let missing = target.saturating_sub(current + *pending);
        if missing == 0 {
            return;
        }
        *pending += missing;
        drop(pending);
        let mut handles = lock(&self.inner.handles);
        handles.retain(|handle| !handle.is_finished());
        for _ in 0..missing {
            let inner = Arc::clone(&self.inner);
            let handle = thread::spawn(move || run_replenish(inner));
            handles.push(handle);
        }
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_replenish(inner: Arc<PoolInner>) {
    let result = WorkerHandle::spawn(&inner.config, inner.cgroup_root.as_ref(), inner.namespaces);
    match result {
        Ok(mut worker) => {
            inner.metrics.record_spawn();
            if inner.shutdown.load(Ordering::SeqCst) {
                worker.terminate();
            } else {
                lock(&inner.workers).push(worker);
            }
        }
        Err(error) => inner.metrics.record_spawn_error(error),
    }
    let mut pending = lock(&inner.pending);
    *pending = pending.saturating_sub(1);
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
