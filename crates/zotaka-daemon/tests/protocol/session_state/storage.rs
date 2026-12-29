use zotaka_protocol::ActResult;

use crate::support::{FixtureServer, navigate, open, snapshot, start_daemon, storage};

#[test]
fn storage_api_scopes_by_origin_and_clear_and_quota_work() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let act = open(&daemon, &server.url("/storage.html"));
    assert!(act.page_errors.is_empty(), "{:?}", act.page_errors);
    assert_eq!(act.title, "Storage Done");
    let result = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"len=2\"",
        "- paragraph \"alpha=1\"",
        "- paragraph \"key0=alpha\"",
        "- paragraph \"afterRemove=null:1\"",
        "- paragraph \"prop=3:3\"",
        "- paragraph \"session=x\"",
        "- paragraph \"keys=beta,gamma\"",
    ] {
        assert!(
            result.snapshot.contains(expected),
            "missing {expected} in:\n{}",
            result.snapshot
        );
    }
    let origin = server.url("");
    let stored = storage(&daemon, &act.session);
    assert_eq!(stored["localStorage"][origin.as_str()]["beta"], "2");
    assert_eq!(stored["localStorage"][origin.as_str()]["gamma"], "3");
    assert_eq!(stored["sessionStorage"][origin.as_str()]["tmp"], "x");

    let other = navigate(
        &daemon,
        Some(&act.session),
        &server.localhost_url("/storage-probe.html"),
    )
    .into_result::<ActResult>()
    .expect("other origin");
    assert_eq!(other.title, "Storage Probe");
    let other_snapshot = snapshot(&daemon, &act.session);
    assert!(
        other_snapshot
            .snapshot
            .contains("- paragraph \"probeLocal=null\""),
        "{}",
        other_snapshot.snapshot
    );
    assert!(
        other_snapshot
            .snapshot
            .contains("- paragraph \"probeByProperty=undefined\""),
        "{}",
        other_snapshot.snapshot
    );
    assert!(
        other_snapshot
            .snapshot
            .contains("- paragraph \"probeSession=null\""),
        "{}",
        other_snapshot.snapshot
    );

    let back = navigate(
        &daemon,
        Some(&act.session),
        &server.url("/storage-read.html"),
    )
    .into_result::<ActResult>()
    .expect("back to origin");
    assert_eq!(back.title, "Storage Read");
    let back_snapshot = snapshot(&daemon, &act.session);
    for expected in [
        "- paragraph \"beta=2\"",
        "- paragraph \"gamma=3\"",
        "- paragraph \"tmp=x\"",
    ] {
        assert!(
            back_snapshot.snapshot.contains(expected),
            "missing {expected}"
        );
    }

    let cleared = navigate(
        &daemon,
        Some(&act.session),
        &server.url("/storage-clear.html"),
    )
    .into_result::<ActResult>()
    .expect("clear");
    assert_eq!(cleared.title, "Storage Cleared");
    assert!(
        snapshot(&daemon, &act.session)
            .snapshot
            .contains("- paragraph \"cleared=0:0\"")
    );
    let stored = storage(&daemon, &act.session);
    assert!(
        stored["localStorage"]
            .as_object()
            .expect("local")
            .is_empty()
    );
    assert!(
        stored["sessionStorage"]
            .as_object()
            .expect("session")
            .is_empty()
    );

    let quota = open(&daemon, &server.url("/storage-quota.html"));
    assert_eq!(quota.title, "Quota Done");
    assert!(quota.page_errors.is_empty(), "{:?}", quota.page_errors);
    let quota_snapshot = snapshot(&daemon, &quota.session);
    assert!(
        quota_snapshot
            .snapshot
            .contains("- paragraph \"quota=QuotaExceededError\""),
        "{}",
        quota_snapshot.snapshot
    );
    assert!(
        quota_snapshot.snapshot.contains("- paragraph \"big=null\""),
        "{}",
        quota_snapshot.snapshot
    );
}
