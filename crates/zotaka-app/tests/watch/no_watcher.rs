use std::time::Duration;

use serde_json::json;
use zotaka_app::watch::Watcher;

use super::{act_ok, wait_frame};
use crate::support::{
    Daemon, FixtureServer, daemon_status, ref_of, session_status, snapshot, snapshot_line,
    wait_until,
};

#[test]
fn worker_paints_nothing_without_a_watcher_or_unselected_session() {
    let server = FixtureServer::start();
    let daemon = Daemon::start();
    let client = daemon.client();
    let opened = act_ok(
        &client,
        None,
        json!([{ "op": "navigate", "args": { "url": server.url("/app.html") } }]),
    );
    let session = opened.session.clone();
    let snap = snapshot(&client, &session);
    let button_ref = ref_of(snapshot_line(&snap.snapshot, "button", "Run Action"));

    let mut watcher = Watcher::spawn(daemon.socket_path().to_path_buf(), None);
    assert!(wait_until(Duration::from_secs(3), || {
        watcher.shared().sessions().len() == 1
    }));
    std::thread::sleep(Duration::from_millis(650));
    let _ = act_ok(
        &client,
        Some(&session),
        json!([{ "op": "click", "ref": button_ref }]),
    );
    std::thread::sleep(Duration::from_millis(650));
    assert_eq!(session_status(&client, &session)["paints"], 0);
    assert_eq!(daemon_status(&client)["metrics"]["paints"], 0);
    assert_eq!(watcher.shared().watch().timeline.rows.len(), 0);

    watcher.select(Some(session.clone()));
    let _ = wait_frame(watcher.frames(), Duration::from_secs(6), |_| true);
    assert!(
        session_status(&client, &session)["paints"]
            .as_u64()
            .expect("paints")
            >= 1
    );
    watcher.stop();
    std::thread::sleep(Duration::from_millis(200));
    let settled = session_status(&client, &session)["paints"]
        .as_u64()
        .expect("paints");
    let _ = act_ok(
        &client,
        Some(&session),
        json!([{ "op": "click", "ref": button_ref }]),
    );
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(
        session_status(&client, &session)["paints"]
            .as_u64()
            .expect("paints"),
        settled
    );
}
