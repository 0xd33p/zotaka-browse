use std::fs;
use std::io::BufReader;
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use zotaka_protocol::worker_frame::{read_frame, write_frame};
use zotaka_protocol::{WorkerReady, WorkerRequest, WorkerResponse};

struct WorkerUnderTest {
    stream: UnixStream,
    reader: BufReader<UnixStream>,
    ready: WorkerReady,
    pid: u32,
    child: std::process::Child,
}

fn start_worker() -> WorkerUnderTest {
    let (parent, child) = UnixStream::pair().expect("socketpair");
    let child_fd = child.into_raw_fd();
    let mut command = Command::new(env!("CARGO_BIN_EXE_zotaka-worker"));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(child_fd, 3) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if child_fd != 3 {
                libc::close(child_fd);
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("spawn worker");
    let pid = child.id();
    let mut reader = BufReader::new(parent.try_clone().expect("clone stream"));
    let ready = match read_frame::<_, WorkerResponse>(&mut reader).expect("ready frame") {
        WorkerResponse::Ready(ready) => ready,
        other => panic!("unexpected handshake: {other:?}"),
    };
    WorkerUnderTest {
        stream: parent,
        reader,
        ready,
        pid,
        child,
    }
}

impl WorkerUnderTest {
    fn call(&mut self, request: &WorkerRequest) -> WorkerResponse {
        write_frame(&mut self.stream, request).expect("write request");
        read_frame(&mut self.reader).expect("read response")
    }

    fn stop(mut self) {
        let response = self.call(&WorkerRequest::Shutdown);
        assert_eq!(response, WorkerResponse::Bye);
        let status = self.child.wait().expect("wait worker");
        assert!(status.success());
    }
}

#[test]
fn worker_process_applies_landlock_seccomp_and_confines_all_threads() {
    let worker = start_worker();
    assert_eq!(
        worker.ready.protocol_version,
        zotaka_protocol::worker::WORKER_PROTOCOL_VERSION
    );
    assert_eq!(worker.ready.threads, 3);
    assert_eq!(worker.ready.isolate_slots, 1);
    assert!(worker.ready.js_snapshot_bytes > 0);
    assert!(worker.ready.js_snapshot_loaded);
    assert!(worker.ready.page_create_us > 0);
    assert_eq!(worker.ready.seccomp_mode, 2);
    assert!(worker.ready.fork_denied);
    assert!(worker.ready.socket_denied);
    assert!(worker.ready.exec_denied);
    if worker.ready.landlock_abi.is_some() {
        assert!(worker.ready.landlock_open_denied);
    } else {
        eprintln!("landlock unavailable in this environment; filesystem denial not asserted");
    }
    let status = fs::read_to_string(format!("/proc/{}/status", worker.pid)).expect("status");
    assert!(status_field(&status, "Seccomp").as_deref() == Some("2"));
    assert!(status_field(&status, "NoNewPrivs").as_deref() == Some("1"));
    let tasks = fs::read_dir(format!("/proc/{}/task", worker.pid)).expect("task dir");
    assert_eq!(tasks.count(), 3);
    for task in fs::read_dir(format!("/proc/{}/task", worker.pid)).expect("task dir") {
        let task = task.expect("task entry");
        let status = fs::read_to_string(task.path().join("status")).expect("task status");
        assert_eq!(status_field(&status, "Seccomp").as_deref(), Some("2"));
        assert_eq!(status_field(&status, "NoNewPrivs").as_deref(), Some("1"));
    }
    worker.stop();
}

fn status_field(status: &str, name: &str) -> Option<String> {
    status.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key == name).then(|| value.trim().to_owned())
    })
}

#[test]
fn worker_busy_script_is_terminated_by_watchdog() {
    let mut worker = start_worker();
    let response = worker.call(&WorkerRequest::Navigate {
        url: "http://example.test/busy".to_owned(),
        body: b"<html><head><title>Busy</title></head><body><h1>Hi</h1><script>while(true){}</script></body></html>".to_vec(),
        content_type: None,
        script_timeout_ms: 200,
        heap_max_bytes: 64 * 1024 * 1024,
        ref_floor: 0,
    });
    println!("busy response: {response:?}");
    match response {
        WorkerResponse::Navigated {
            title, page_errors, ..
        } => {
            assert_eq!(title, "Busy");
            assert_eq!(page_errors.len(), 1);
        }
        other => panic!("unexpected: {other:?}"),
    }
    worker.stop();
}

#[test]
fn worker_handles_requests_and_exits_on_shutdown() {
    let mut worker = start_worker();
    let response = worker.call(&WorkerRequest::Navigate {
        url: "http://example.test/page".to_owned(),
        body: b"<html><head><title>Sandboxed</title></head><body><h1>Hi</h1></body></html>"
            .to_vec(),
        content_type: None,
        script_timeout_ms: 1000,
        heap_max_bytes: 64 * 1024 * 1024,
        ref_floor: 0,
    });
    match response {
        WorkerResponse::Navigated {
            url,
            title,
            generation,
            ..
        } => {
            assert_eq!(url, "http://example.test/page");
            assert_eq!(title, "Sandboxed");
            assert_eq!(generation, 1);
        }
        other => panic!("unexpected navigate response: {other:?}"),
    }
    let snapshot = worker.call(&WorkerRequest::Snapshot {
        options: Default::default(),
    });
    match snapshot {
        WorkerResponse::Snapshot { text, .. } => {
            assert!(text.contains("title: Sandboxed"));
            assert!(text.contains("heading \"Hi\""));
        }
        other => panic!("unexpected snapshot response: {other:?}"),
    }
    worker.stop();
}
