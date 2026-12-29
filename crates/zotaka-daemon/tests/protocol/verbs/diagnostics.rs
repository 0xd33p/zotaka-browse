use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, ObserveResult, verbs};

use super::{console, download, network, observe, send};
use crate::support::{FixtureServer, act_result, error_of, open, snapshot, start_daemon};

fn find_ref(snapshot: &str, role: &str, name: &str) -> String {
    for line in snapshot.lines() {
        if !line.contains(&format!("- {role} ")) || !line.contains(name) {
            continue;
        }
        if let Some(start) = line.find("[ref=") {
            let rest = &line[start + 5..];
            if let Some(end) = rest.find(']') {
                return rest[..end].to_owned();
            }
        }
    }
    panic!("missing ref for {role} {name} in:\n{snapshot}");
}

#[test]
fn console_network_and_download_return_typed_json_with_ids_and_timings() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();

    let opened = open(&daemon, &server.url("/diagnostics.html"));
    let console_result: Value = console(&daemon, &opened.session)
        .into_result()
        .expect("console result");
    assert_eq!(console_result["session"], opened.session);
    let messages = console_result["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 4, "{console_result}");
    let expected = [
        ("log", "log-entry"),
        ("info", "info-entry"),
        ("warn", "warn-entry"),
        ("error", "error-entry"),
    ];
    for (index, (level, message)) in expected.iter().enumerate() {
        let entry = &messages[index];
        assert_eq!(entry["id"], (index as u64) + 1);
        assert_eq!(entry["level"], *level);
        assert_eq!(entry["message"], *message);
        assert!(entry["atMs"].is_u64(), "{entry}");
    }

    let network_result: Value = network(&daemon, &opened.session)
        .into_result()
        .expect("network result");
    assert_eq!(network_result["session"], opened.session);
    let requests = network_result["requests"].as_array().expect("requests");
    assert!(requests.len() >= 4, "{network_result}");
    let mut previous_id = 0u64;
    for request in requests {
        let id = request["id"].as_u64().expect("id");
        assert!(id > previous_id, "{network_result}");
        previous_id = id;
        assert_eq!(request["method"], "GET");
        assert!(
            request["url"]
                .as_str()
                .is_some_and(|url| url.starts_with("http://"))
        );
        assert!(request["kind"].is_string());
        assert!(request["status"].is_u64());
        assert!(request["bytes"].is_u64());
        assert!(request["startedMs"].is_u64());
        assert!(request["durationMs"].is_u64());
    }
    let document = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/diagnostics.html"))
        })
        .expect("document request");
    assert_eq!(document["kind"], "document");
    assert_eq!(document["status"], 200);
    assert!(document["bytes"].as_u64().unwrap_or(0) > 0);
    let script = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/external-script.js"))
        })
        .expect("script request");
    assert_eq!(script["kind"], "script");
    let slow = requests
        .iter()
        .find(|request| {
            request["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/slow"))
        })
        .expect("slow fetch request");
    assert_eq!(slow["kind"], "fetch");
    assert_eq!(slow["status"], 200);
    assert!(slow["durationMs"].as_u64().unwrap_or(0) >= 100, "{slow}");

    let downloaded = open(&daemon, &server.url("/download.html"));
    let link = find_ref(
        &snapshot(&daemon, &downloaded.session).snapshot,
        "link",
        "Download report",
    );
    let clicked = act_result(
        &daemon,
        &downloaded.session,
        json!([{ "op": "click", "ref": link }]),
    );
    assert_eq!(clicked.url, server.url("/download.html"));
    assert_eq!(clicked.title, "Download Fixture");
    let download_result: Value = download(&daemon, &downloaded.session)
        .into_result()
        .expect("download result");
    assert_eq!(download_result["session"], downloaded.session);
    let downloads = download_result["downloads"].as_array().expect("downloads");
    assert_eq!(downloads.len(), 1, "{download_result}");
    let record = &downloads[0];
    assert_eq!(record["id"], 1);
    assert_eq!(record["url"], server.url("/download"));
    assert_eq!(record["filename"], "report.txt");
    assert_eq!(record["status"], 200);
    assert_eq!(record["bytes"], "download body".len() as u64);
    assert!(record["startedMs"].is_u64());
    assert!(record["durationMs"].is_u64());
    let network_after: Value = network(&daemon, &downloaded.session)
        .into_result()
        .expect("network result");
    assert!(
        network_after["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .any(|request| request["url"] == server.url("/download")),
        "{network_after}"
    );

    for (verb, response) in [
        (
            verbs::CONSOLE,
            send(&daemon, verbs::CONSOLE, None, Value::Null),
        ),
        (
            verbs::NETWORK,
            send(&daemon, verbs::NETWORK, None, Value::Null),
        ),
        (
            verbs::DOWNLOAD,
            send(&daemon, verbs::DOWNLOAD, None, Value::Null),
        ),
    ] {
        let error = error_of(response);
        assert_eq!(error.code, ErrorCode::MalformedRequest, "{verb}");
    }
    for (verb, response) in [
        (verbs::CONSOLE, console(&daemon, "s999")),
        (verbs::NETWORK, network(&daemon, "s999")),
        (verbs::DOWNLOAD, download(&daemon, "s999")),
    ] {
        let error = error_of(response);
        assert_eq!(error.code, ErrorCode::NotFound, "{verb}");
    }
}

#[test]
fn console_network_download_and_observe_retention_limits_are_enforced() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();

    let opened = open(&daemon, &server.url("/console-bulk.html?round=1"));
    let base = opened.revision;
    for round in 2..=4 {
        act_result(
            &daemon,
            &opened.session,
            json!([{
                "op": "navigate",
                "args": { "url": server.url(&format!("/console-bulk.html?round={round}")) }
            }]),
        );
    }
    let console_result: Value = console(&daemon, &opened.session)
        .into_result()
        .expect("console result");
    let messages = console_result["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 100, "console retention cap");
    assert_eq!(messages.first().expect("first")["id"], 181);
    assert_eq!(messages.last().expect("last")["id"], 280);
    for pair in messages.windows(2) {
        assert_eq!(
            pair[1]["id"].as_u64().unwrap(),
            pair[0]["id"].as_u64().unwrap() + 1
        );
    }
    let observed: ObserveResult = observe(&daemon, &opened.session, base)
        .into_result()
        .expect("observe result");
    assert_eq!(observed.events.len(), 200, "event retention cap");
    assert!(observed.truncated, "eviction after since marks truncated");
    assert!(observed.events.iter().all(|event| event.revision() > base));
    let delta_for_base: ObserveResult = observe(&daemon, &opened.session, base)
        .into_result()
        .expect("observe baseline");
    assert!(delta_for_base.delta.previous_revision == Some(base));

    let network_open = open(&daemon, &server.url("/network-bulk.html?round=1"));
    for round in 2..=5 {
        act_result(
            &daemon,
            &network_open.session,
            json!([{
                "op": "navigate",
                "args": { "url": server.url(&format!("/network-bulk.html?round={round}")) }
            }]),
        );
    }
    let network_result: Value = network(&daemon, &network_open.session)
        .into_result()
        .expect("network result");
    let requests = network_result["requests"].as_array().expect("requests");
    assert_eq!(requests.len(), 100, "network retention cap");
    assert_eq!(requests.first().expect("first")["id"], 6);
    assert_eq!(requests.last().expect("last")["id"], 105);

    let downloaded = open(&daemon, &server.url("/download.html"));
    let link = find_ref(
        &snapshot(&daemon, &downloaded.session).snapshot,
        "link",
        "Download report",
    );
    let clicks: Vec<Value> = (0..21)
        .map(|_| json!({ "op": "click", "ref": link }))
        .collect();
    act_result(&daemon, &downloaded.session, Value::Array(clicks));
    let download_result: Value = download(&daemon, &downloaded.session)
        .into_result()
        .expect("download result");
    let downloads = download_result["downloads"].as_array().expect("downloads");
    assert_eq!(downloads.len(), 20, "download retention cap");
    assert_eq!(downloads.first().expect("first")["id"], 2);
    assert_eq!(downloads.last().expect("last")["id"], 21);
}
