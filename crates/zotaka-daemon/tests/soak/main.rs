mod harness;

use serde_json::json;
use tempfile::tempdir;

use crate::harness::{
    MEMORY_GROWTH_LIMIT_BYTES, SESSION_PSS_BUDGET_BYTES, STEADY_STATE_GROWTH_LIMIT_BYTES,
    SoakDaemon, leftover_cgroups, percentile, read_pss_bytes, settle_pool, total_pss_bytes,
};

#[path = "../shared/fixture_server.rs"]
mod server;

use server::FixtureServer;

const DEFAULT_SESSIONS: usize = 1000;

#[test]
#[ignore = "manual 1000-session soak; run with cargo test --test soak -- --ignored --nocapture"]
fn soak_1000_sessions_leaves_no_leaked_workers_and_flat_memory() {
    let sessions = std::env::var("ZOTAKA_SOAK_SESSIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_SESSIONS);
    let server = FixtureServer::start();
    let url = server.url("/fixture.html");
    let dir = tempdir().expect("tempdir");
    let socket = dir.path().join("zotakad.sock");
    let mut daemon = SoakDaemon::start(socket);
    let daemon_pid = daemon.pid();
    let posture = daemon.result(json!({ "verb": "daemon.status" }));
    let warm_target = posture["pool"]["target"].as_u64().expect("target") as usize;
    settle_pool(&daemon, warm_target);
    let mut samples = Vec::new();
    let mut session_pss = Vec::with_capacity(sessions);
    let baseline = total_pss_bytes(daemon_pid, warm_target);
    samples.push((0usize, baseline));
    for index in 1..=sessions {
        let act = daemon.result(json!({
            "verb": "act",
            "params": { "ops": [ { "op": "navigate", "args": { "url": url } } ] }
        }));
        let session = act["session"].as_str().expect("session id").to_owned();
        let status = daemon.result(json!({
            "verb": "session.status",
            "session": session
        }));
        let worker_pid = status["worker_pid"].as_i64().expect("worker pid") as i32;
        session_pss.push(read_pss_bytes(worker_pid).unwrap_or(0));
        let snapshot = daemon.result(json!({ "verb": "snapshot", "session": session }));
        assert!(
            snapshot["snapshot"]
                .as_str()
                .is_some_and(|text| text.contains("Zotaka Fixture")),
            "session {session} snapshot missing"
        );
        let closed = daemon.result(json!({ "verb": "session.close", "session": session }));
        assert_eq!(closed["closed"], true);
        if index % 250 == 0 {
            settle_pool(&daemon, warm_target);
            samples.push((index, total_pss_bytes(daemon_pid, warm_target)));
        }
    }
    settle_pool(&daemon, warm_target);
    let final_status = daemon.result(json!({ "verb": "daemon.status" }));
    let final_children = harness::child_pids(daemon_pid).len();
    let final_sessions = final_status["sessions"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);
    let metrics = &final_status["metrics"];
    let cgroups = leftover_cgroups(&final_status, daemon_pid);
    let min_pss = session_pss.iter().copied().min().unwrap_or(0);
    let p50_pss = percentile(&session_pss, 50);
    let p95_pss = percentile(&session_pss, 95);
    let max_pss = session_pss.iter().copied().max().unwrap_or(0);
    println!(
        "soak sessions={sessions} worker_spawns={} warm_starts={} cold_starts={} crashes={}",
        metrics["worker_spawns"],
        metrics["warm_starts"],
        metrics["cold_starts"],
        metrics["worker_crashes"]
    );
    println!(
        "soak workers={final_children} target_warm_spares={warm_target} sessions_left={final_sessions} leftover_cgroups={cgroups}"
    );
    println!(
        "soak session_worker_pss_bytes min={min_pss} p50={p50_pss} p95={p95_pss} max={max_pss} budget_p95={SESSION_PSS_BUDGET_BYTES}"
    );
    for (session_count, pss) in &samples {
        println!("soak tree_pss_bytes at {session_count} sessions = {pss}");
    }
    assert_eq!(final_children, warm_target, "leaked worker processes");
    assert_eq!(final_sessions, 0, "leaked sessions");
    assert_eq!(
        cgroups, warm_target,
        "leaked cgroup leaf directories beyond live workers"
    );
    assert_eq!(metrics["worker_crashes"], 0);
    assert_eq!(metrics["sessions_created"], sessions as u64);
    assert!(
        p95_pss <= SESSION_PSS_BUDGET_BYTES,
        "session worker PSS p95 {p95_pss} exceeds budget {SESSION_PSS_BUDGET_BYTES}"
    );
    let first = samples.first().map(|(_, pss)| *pss).unwrap_or(0);
    let steady = samples
        .iter()
        .find(|(count, _)| *count >= 250)
        .map(|(_, pss)| *pss)
        .unwrap_or(first);
    let last = samples.last().map(|(_, pss)| *pss).unwrap_or(0);
    assert!(
        last <= steady + STEADY_STATE_GROWTH_LIMIT_BYTES,
        "tree PSS grew from steady state {steady} to {last} over the soak"
    );
    assert!(
        last <= first + MEMORY_GROWTH_LIMIT_BYTES,
        "tree PSS grew from {first} to {last} over the soak"
    );
    println!("soak passed");
    daemon.shutdown();
}
