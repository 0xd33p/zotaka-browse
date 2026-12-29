use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Once};

use zotaka_protocol::{PageError, PageErrorKind};

pub(crate) mod errors;
mod eval;
mod exec;
mod modules;

pub use eval::{FetchResolveRun, TruthyRun};

use crate::bindings;
use crate::host::{Host, HostGuard, SIGNAL_HEAP, SIGNAL_NONE};

pub const STARTUP_SNAPSHOT: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/startup_snapshot.bin"));

pub fn startup_snapshot_bytes() -> usize {
    STARTUP_SNAPSHOT.len()
}

static INIT: Once = Once::new();

pub fn init_v8() {
    INIT.call_once(|| {
        v8::V8::set_flags_from_string("--single-threaded");
        v8::V8::initialize_platform(v8::new_single_threaded_default_platform(false).make_shared());
        v8::V8::initialize();
    });
}

struct HeapWatch {
    handle: v8::IsolateHandle,
    signal: Arc<AtomicU8>,
}

unsafe extern "C" fn near_heap_limit(
    data: *mut c_void,
    current_heap_limit: usize,
    _initial_heap_limit: usize,
) -> usize {
    let watch = unsafe { &*(data as *const HeapWatch) };
    let _ =
        watch
            .signal
            .compare_exchange(SIGNAL_NONE, SIGNAL_HEAP, Ordering::SeqCst, Ordering::SeqCst);
    watch.handle.terminate_execution();
    current_heap_limit.saturating_mul(2)
}

pub struct IsolateState {
    isolate: v8::OwnedIsolate,
    context: v8::Global<v8::Context>,
    _heap_watch: Box<HeapWatch>,
}

pub enum RunStatus {
    Ok,
    Exception(PageError),
    Terminated(u8),
}

pub struct TimerRun {
    pub fired: bool,
    pub error: Option<PageError>,
    pub terminated: Option<u8>,
}

pub struct LifecycleRun {
    pub progress: bool,
    pub error: Option<PageError>,
    pub terminated: Option<u8>,
}

pub enum ActionRun {
    Json(String),
    Error(PageError),
    Terminated(u8),
}

impl IsolateState {
    pub fn create(host: &Host, heap_max_bytes: u64) -> Result<Self, String> {
        let limit = heap_max_bytes.max(1024 * 1024) as usize;
        let params = v8::Isolate::create_params()
            .snapshot_blob(v8::StartupData::from(STARTUP_SNAPSHOT))
            .heap_limits(0, limit);
        let mut isolate = v8::Isolate::new(params);
        let handle = isolate.thread_safe_handle();
        let heap_watch = Box::new(HeapWatch {
            handle,
            signal: Arc::clone(&host.signal),
        });
        isolate.add_near_heap_limit_callback(
            near_heap_limit,
            &*heap_watch as *const HeapWatch as *mut c_void,
        );
        isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        modules::install_callbacks(&mut isolate);
        let guard = HostGuard::enter(host);
        let (context, snapshot_loaded) = {
            v8::scope!(let scope, &mut isolate);
            let context = v8::Context::new(scope, Default::default());
            let loaded = {
                let scope = &mut v8::ContextScope::new(scope, context);
                let global = context.global(scope);
                let key = v8::String::new(scope, "__zotakaSnapshot").expect("marker key");
                let loaded = global
                    .get(scope, key.into())
                    .is_some_and(|value| value.is_boolean() && value.is_true());
                if loaded {
                    bindings::install(scope, global);
                }
                loaded
            };
            (v8::Global::new(scope, context), loaded)
        };
        drop(guard);
        if !snapshot_loaded {
            return Err("V8 startup snapshot did not load the page bootstrap".to_owned());
        }
        host.snapshot_loaded.set(true);
        Ok(Self {
            isolate,
            context,
            _heap_watch: heap_watch,
        })
    }

    pub fn handle(&self) -> v8::IsolateHandle {
        self.isolate.thread_safe_handle()
    }

    pub fn cancel_termination(&mut self) {
        self.isolate.cancel_terminate_execution();
    }
}

pub fn termination_error(signal: u8, timeout_ms: u32) -> PageError {
    if signal == SIGNAL_HEAP {
        PageError::new(PageErrorKind::HeapLimit, "JavaScript heap limit exceeded")
    } else {
        PageError::new(
            PageErrorKind::Timeout,
            format!("script execution timed out after {timeout_ms} ms"),
        )
    }
}
