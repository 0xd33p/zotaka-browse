use serde_json::json;
use zotaka_protocol::{ActResult, ErrorCode, ObserveResult, SessionEvent, verbs};

use super::{observe, send};
use crate::support::{FixtureServer, act_result, error_of, find_ref, open, snapshot, start_daemon};

#[test]
fn observe_returns_events_and_delta_since_revision_and_is_empty_when_unchanged() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/observe.html"));
    let base = opened.revision;

    let empty: ObserveResult = observe(&daemon, &opened.session, base)
        .into_result()
        .expect("observe result");
    assert_eq!(empty.revision, base);
    assert_eq!(empty.since, base);
    assert!(empty.events.is_empty(), "{:?}", empty.events);
    assert!(empty.delta.added.is_empty());
    assert!(empty.delta.removed.is_empty());
    assert!(empty.delta.changed.is_empty());
    assert!(!empty.truncated);

    let go = find_ref(&snapshot(&daemon, &opened.session).snapshot, "button", "Go");
    let clicked: ActResult = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "click", "ref": go.clone() }]),
    );
    assert!(clicked.revision > base, "{clicked:?}");

    let observed: ObserveResult = observe(&daemon, &opened.session, base)
        .into_result()
        .expect("observe result");
    assert_eq!(observed.revision, clicked.revision);
    assert_eq!(observed.since, base);
    assert!(!observed.truncated);
    assert!(
        observed.events.iter().any(
            |event| matches!(event, SessionEvent::Action { op, ok: true, .. } if op == "click")
        ),
        "{:?}",
        observed.events
    );
    let action_event = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Action {
                op,
                reference,
                role,
                name,
                url,
                ok,
                status,
                duration_ms,
                ..
            } if op == "click" => Some((
                reference.clone(),
                role.clone(),
                name.clone(),
                url.clone(),
                *ok,
                status.clone(),
                *duration_ms,
            )),
            _ => None,
        })
        .expect("click action event");
    assert_eq!(action_event.0.as_deref(), Some(go.as_str()));
    assert_eq!(action_event.1, "button");
    assert_eq!(action_event.2, "Go");
    assert_eq!(action_event.3, server.url("/observe.html"));
    assert!(action_event.4);
    assert_eq!(action_event.5, "ok");
    assert!(action_event.6 >= 1, "duration {}ms", action_event.6);
    let action_json = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Action { op, .. } if op == "click" => serde_json::to_value(event).ok(),
            _ => None,
        })
        .expect("click action json");
    for field in ["role", "name", "url", "status", "durationMs", "ok", "ref"] {
        assert!(
            action_json.get(field).is_some(),
            "missing {field}: {action_json}"
        );
    }
    assert_eq!(action_json["role"], "button");
    assert_eq!(action_json["name"], "Go");
    assert_eq!(action_json["status"], "ok");
    let console_event = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Console {
                id,
                level,
                message,
                at_ms,
                ..
            } => Some((*id, *level, message.as_str(), *at_ms)),
            _ => None,
        })
        .expect("console event");
    assert_eq!(console_event.0, 1);
    assert_eq!(console_event.2, "clicked");
    let network_event = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Network {
                id,
                url,
                method,
                kind,
                status,
                duration_ms,
                ..
            } if url.ends_with("/fetch-data.json") => Some((
                *id,
                url.as_str(),
                method.as_str(),
                kind.as_str(),
                *status,
                *duration_ms,
            )),
            _ => None,
        })
        .expect("network event");
    assert_eq!(network_event.2, "GET");
    assert_eq!(network_event.3, "fetch");
    assert_eq!(network_event.4, 200);
    assert!(
        observed.delta.changed.iter().any(|change| {
            change.before.contains("paragraph \"idle\"")
                && change.after.contains("paragraph \"changed\"")
        }),
        "{:?}",
        observed.delta
    );
    let envelope = serde_json::to_value(&observed).expect("observe envelope");
    for field in [
        "session",
        "url",
        "title",
        "generation",
        "revision",
        "since",
        "delta",
        "events",
        "truncated",
    ] {
        assert!(envelope.get(field).is_some(), "missing {field}");
    }
    let first_event = &envelope["events"][0];
    assert!(first_event.get("type").is_some(), "{first_event}");

    let after: ObserveResult = observe(&daemon, &opened.session, clicked.revision)
        .into_result()
        .expect("observe result");
    assert!(after.events.is_empty(), "{:?}", after.events);
    assert!(after.delta.added.is_empty());
    assert!(after.delta.removed.is_empty());
    assert!(after.delta.changed.is_empty());
    assert!(!after.truncated);

    let moved: ActResult = act_result(
        &daemon,
        &opened.session,
        json!([{ "op": "navigate", "args": { "url": server.url("/fixture.html") } }]),
    );
    assert!(moved.revision > clicked.revision);
    let navigation: ObserveResult = observe(&daemon, &opened.session, clicked.revision)
        .into_result()
        .expect("observe result");
    let navigation_event = navigation
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Navigation {
                url,
                title,
                generation,
                ..
            } => Some((url.as_str(), title.as_str(), *generation)),
            _ => None,
        })
        .expect("navigation event");
    assert_eq!(navigation_event.0, server.url("/fixture.html"));
    assert_eq!(navigation_event.1, "Zotaka Fixture");
    assert_eq!(navigation_event.2, moved.generation);
    let navigate_action = navigation
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Action {
                op,
                role,
                name,
                url,
                status,
                ok,
                duration_ms,
                ..
            } if op == "navigate" => Some((
                role.clone(),
                name.clone(),
                url.clone(),
                status.clone(),
                *ok,
                *duration_ms,
            )),
            _ => None,
        })
        .expect("navigate action event");
    assert_eq!(navigate_action.0, "page");
    assert_eq!(navigate_action.1, "Zotaka Fixture");
    assert_eq!(navigate_action.2, server.url("/fixture.html"));
    assert_eq!(navigate_action.3, "ok");
    assert!(navigate_action.4);
    assert!(navigate_action.5 >= 1, "duration {}ms", navigate_action.5);
    assert!(navigation.delta.previous_revision == Some(clicked.revision));
    assert!(!navigation.delta.added.is_empty());
    let navigation_envelope = serde_json::to_value(&navigation).expect("navigation observe");
    let nav_event = navigation_envelope["events"]
        .as_array()
        .expect("events")
        .iter()
        .find(|event| event["type"] == "navigation")
        .expect("navigation event json");
    for field in ["revision", "url", "title", "generation"] {
        assert!(
            nav_event.get(field).is_some(),
            "missing {field}: {nav_event}"
        );
    }
}

#[test]
fn observe_records_failed_action_status_and_error() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/observe.html"));
    let base = opened.revision;
    let failed = error_of(daemon.request(&zotaka_protocol::Request::new(
        verbs::ACT,
        Some(opened.session.clone()),
        json!({ "ops": [{ "op": "click", "ref": "e999" }] }),
    )));
    assert_eq!(failed.code, ErrorCode::StaleRef);
    let observed: ObserveResult = observe(&daemon, &opened.session, base)
        .into_result()
        .expect("observe result");
    let action = observed
        .events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Action {
                op,
                reference,
                role,
                name,
                url,
                ok,
                status,
                error,
                duration_ms,
                ..
            } if op == "click" => Some((
                reference.clone(),
                role.clone(),
                name.clone(),
                url.clone(),
                *ok,
                status.clone(),
                error.clone(),
                *duration_ms,
            )),
            _ => None,
        })
        .expect("failed action event");
    assert_eq!(action.0.as_deref(), Some("e999"));
    assert!(action.1.is_empty());
    assert!(action.2.is_empty());
    assert_eq!(action.3, server.url("/observe.html"));
    assert!(!action.4);
    assert_eq!(action.5, "stale_ref");
    assert!(
        action
            .6
            .as_deref()
            .is_some_and(|error| error.contains("stale_ref")),
        "{:?}",
        action.6
    );
    assert!(observed.delta.revision > base);
}

#[test]
fn observe_rejects_revisions_evicted_from_the_retained_history() {
    let server = FixtureServer::start();
    let (_dir, daemon) = crate::support::start_daemon_with_args(&["--settle-quiet-ms", "0"]);
    let opened = open(&daemon, &server.url("/actions-delta.html"));
    let base = opened.revision;
    let add = find_ref(
        &crate::support::snapshot(&daemon, &opened.session).snapshot,
        "button",
        "Add item",
    );
    for _ in 0..51 {
        act_result(
            &daemon,
            &opened.session,
            json!([{ "op": "hover", "ref": add }]),
        );
    }
    let current = crate::support::snapshot(&daemon, &opened.session).revision;
    assert!(current >= base + 51);
    let evicted = error_of(observe(&daemon, &opened.session, base));
    assert_eq!(evicted.code, ErrorCode::NotFound);
    assert!(
        evicted.message.contains("no longer retained"),
        "{}",
        evicted.message
    );
    let oldest = current - 49;
    let observed: ObserveResult = observe(&daemon, &opened.session, oldest)
        .into_result()
        .expect("oldest retained revision");
    assert_eq!(observed.since, oldest);
    assert_eq!(observed.revision, current);
}

#[test]
fn observe_rejects_unknown_and_malformed_revisions() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/observe.html"));
    let future = error_of(observe(&daemon, &opened.session, opened.revision + 10));
    assert_eq!(future.code, ErrorCode::NotFound);
    assert!(
        future.message.contains("unknown revision"),
        "{}",
        future.message
    );
    assert_eq!(future.session.as_deref(), Some(opened.session.as_str()));
    let from_start: ObserveResult = observe(&daemon, &opened.session, 0)
        .into_result()
        .expect("observe from revision zero");
    assert_eq!(from_start.since, 0);
    assert_eq!(from_start.revision, opened.revision);
    assert_eq!(from_start.delta.previous_revision, Some(0));
    assert!(!from_start.delta.added.is_empty());
    assert!(
        from_start
            .events
            .iter()
            .any(|event| matches!(event, SessionEvent::Navigation { .. })),
        "{:?}",
        from_start.events
    );

    let missing = error_of(send(
        &daemon,
        verbs::OBSERVE,
        Some(&opened.session),
        json!({}),
    ));
    assert_eq!(missing.code, ErrorCode::MalformedRequest);
    let malformed = error_of(send(
        &daemon,
        verbs::OBSERVE,
        Some(&opened.session),
        json!({ "since": "nope" }),
    ));
    assert_eq!(malformed.code, ErrorCode::MalformedRequest);
    let unknown_session = error_of(observe(&daemon, "s999", 1));
    assert_eq!(unknown_session.code, ErrorCode::NotFound);
    let no_session = error_of(send(&daemon, verbs::OBSERVE, None, json!({ "since": 1 })));
    assert_eq!(no_session.code, ErrorCode::MalformedRequest);
}
