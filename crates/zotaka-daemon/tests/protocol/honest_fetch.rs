use serde_json::json;
use zotaka_protocol::{ErrorCode, HumanReason, ReadResult, Request, verbs};

use crate::support::{
    FixtureServer, error_of, navigate, open, session_status, snapshot, start_daemon,
    start_daemon_with_args,
};

const USER_AGENT: &str = concat!("ZotakaBrowse/", env!("CARGO_PKG_VERSION"));

#[test]
fn legacy_charsets_decode_for_navigation_and_subresources() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let cases = [
        ("/charset-windows-1252", "Café Windows", "naïve façade"),
        ("/charset-iso-8859-1", "Price € 5", "Café ISO"),
        ("/charset-utf16le", "Café UTF16", "wide page"),
        ("/charset-meta", "Meta Café", "meta body"),
        ("/charset-meta-http-equiv", "Equiv Café", "equiv body"),
        ("/charset-utf16le-header", "Header UTF16", "utf16 header"),
        ("/charset-fallback", "Fallback Café", "fallback body"),
    ];
    for (path, title, body) in cases {
        let opened = open(&daemon, &server.url(path));
        assert_eq!(opened.title, title, "path: {path}");
        let result = snapshot(&daemon, &opened.session);
        assert!(
            result
                .snapshot
                .contains(&format!("- heading \"{title}\" [level=1]")),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
        assert!(
            result.snapshot.contains(body),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
        let read: ReadResult = daemon
            .request(&Request::new(
                verbs::READ,
                Some(opened.session.clone()),
                json!({ "extract": "text" }),
            ))
            .into_result()
            .expect("read result");
        assert!(
            read.content.contains(body),
            "path: {path}, read: {}",
            read.content
        );
    }

    let replacement = open(&daemon, &server.url("/invalid-utf8"));
    assert_eq!(replacement.title, "Bad \u{fffd} byte");
    let result = snapshot(&daemon, &replacement.session);
    assert!(
        result.snapshot.contains("bad \u{fffd} byte"),
        "{}",
        result.snapshot
    );

    let script = open(&daemon, &server.url("/charset-script.html"));
    assert_eq!(script.title, "Charset Script");
    let result = snapshot(&daemon, &script.session);
    assert!(
        result.snapshot.contains("Café script"),
        "{}",
        result.snapshot
    );

    let fetched = open(&daemon, &server.url("/charset-fetch.html"));
    assert_eq!(fetched.title, "Charset Fetch");
    let result = snapshot(&daemon, &fetched.session);
    assert!(
        result.snapshot.contains("Café fetch"),
        "{}",
        result.snapshot
    );
}

#[test]
fn default_headers_are_honest_and_accept_language_is_configurable() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    for path in ["/request-headers", "/fetch-headers.html"] {
        let opened = open(&daemon, &server.url(path));
        let result = snapshot(&daemon, &opened.session);
        assert!(
            result
                .snapshot
                .contains(&format!("user-agent={USER_AGENT}")),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
        assert!(
            result.snapshot.contains("accept=text/html"),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
        assert!(
            result.snapshot.contains("accept-language=en-US,en;q=0.9"),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
        for forbidden in ["Chrome", "Mozilla", "Safari", "Headless"] {
            assert!(
                !result.snapshot.contains(forbidden),
                "path: {path} claimed {forbidden}: {}",
                result.snapshot
            );
        }
    }

    let (_override_dir, overridden) =
        start_daemon_with_args(&["--accept-language", "fr-FR,fr;q=0.8"]);
    let opened = open(&overridden, &server.url("/request-headers"));
    let result = snapshot(&overridden, &opened.session);
    assert!(
        result.snapshot.contains("accept-language=fr-FR,fr;q=0.8"),
        "{}",
        result.snapshot
    );
    let fetched = open(&overridden, &server.url("/fetch-headers.html"));
    let result = snapshot(&overridden, &fetched.session);
    assert!(
        result.snapshot.contains("accept-language=fr-FR,fr;q=0.8"),
        "{}",
        result.snapshot
    );
}

#[test]
fn challenge_fixtures_return_needs_human_with_vendor_and_keep_page_inspectable() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let cases = [
        (
            "/challenge/cloudflare",
            "cloudflare",
            "Just a moment...",
            "Checking your browser",
        ),
        (
            "/challenge/cloudflare-header",
            "cloudflare",
            "Blocked",
            "Verification",
        ),
        (
            "/challenge/datadome",
            "datadome",
            "DataDome Challenge",
            "Access check",
        ),
        (
            "/challenge/akamai",
            "akamai",
            "Akamai Bot Manager",
            "Please wait",
        ),
        (
            "/challenge/human",
            "human",
            "HUMAN Verification",
            "Press and hold",
        ),
        (
            "/challenge/recaptcha",
            "recaptcha",
            "Verify",
            "Complete the check",
        ),
        ("/challenge/recaptcha-sorry", "recaptcha", "Sorry", "Sorry"),
    ];
    for (path, vendor, title, heading) in cases {
        let url = server.url(path);
        let response = navigate(&daemon, None, &url);
        let error = error_of(response);
        assert_eq!(error.code, ErrorCode::NeedsHuman, "path: {path}");
        assert_eq!(
            error.human_reason(),
            Some(HumanReason::Challenge),
            "path: {path}"
        );
        assert_eq!(error.human_vendor(), Some(vendor), "path: {path}");
        assert!(!error.retryable, "path: {path}");
        assert!(error.message.contains(vendor), "path: {path}");
        let session = error.session.clone().expect("error session");
        let state = error.state.as_ref().expect("error state");
        assert_eq!(state.url, url, "path: {path}");
        assert_eq!(state.title, title, "path: {path}");
        let status = session_status(&daemon, &session);
        assert_eq!(status["needs_human"]["reason"], "challenge", "path: {path}");
        assert_eq!(status["needs_human"]["vendor"], vendor, "path: {path}");
        let result = snapshot(&daemon, &session);
        assert_eq!(result.title, title, "path: {path}");
        assert!(
            result
                .snapshot
                .contains(&format!("- heading \"{heading}\" [level=1]")),
            "path: {path}, snapshot:\n{}",
            result.snapshot
        );
    }
}

#[test]
fn non_challenge_403_and_429_keep_fetch_failed() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    for (path, retryable) in [
        ("/forbidden", false),
        ("/forbidden-cdn", false),
        ("/rate-limited", true),
    ] {
        let error = error_of(navigate(&daemon, None, &server.url(path)));
        assert_eq!(error.code, ErrorCode::FetchFailed, "path: {path}");
        assert_eq!(error.retryable, retryable, "path: {path}");
        assert!(error.human_reason().is_none(), "path: {path}");
        assert!(error.human_vendor().is_none(), "path: {path}");
    }
}

#[test]
fn ordinary_login_page_with_embedded_captcha_widgets_loads_as_content() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/ordinary-login"));
    assert_eq!(opened.title, "Login");
    let result = snapshot(&daemon, &opened.session);
    assert!(
        result.snapshot.contains("- heading \"Login\" [level=1]"),
        "{}",
        result.snapshot
    );
    assert!(
        result
            .snapshot
            .contains("Please verify your account while checking your Login details."),
        "{}",
        result.snapshot
    );
    assert!(session_status(&daemon, &opened.session)["needs_human"].is_null());
}

#[test]
fn ordinary_article_mentioning_challenge_phrases_and_vendors_loads_as_content() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/ordinary-article"));
    assert_eq!(opened.title, "Security Article");
    let result = snapshot(&daemon, &opened.session);
    assert!(
        result
            .snapshot
            .contains("unusual traffic, human verification, and access denied"),
        "{}",
        result.snapshot
    );
    assert!(
        result
            .snapshot
            .contains("Cloudflare, Turnstile, DataDome, Akamai, HUMAN, PerimeterX, and reCAPTCHA"),
        "{}",
        result.snapshot
    );
    assert!(session_status(&daemon, &opened.session)["needs_human"].is_null());
}

#[test]
fn cloudflare_hosted_page_with_beacon_loads_as_content() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/ordinary-cloudflare"));
    assert_eq!(opened.title, "Cloudflare Hosted");
    let result = snapshot(&daemon, &opened.session);
    assert!(
        result.snapshot.contains("Cloudflare Hosted"),
        "{}",
        result.snapshot
    );
    assert!(
        result
            .snapshot
            .contains("Please verify the documentation while checking the guide."),
        "{}",
        result.snapshot
    );
    assert!(session_status(&daemon, &opened.session)["needs_human"].is_null());
}

#[test]
fn ordinary_article_with_challenge_prose_in_title_and_body_loads_as_content() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/ordinary-challenge-prose"));
    assert_eq!(opened.title, "Cloudflare challenge and Akamai Bot Manager");
    let result = snapshot(&daemon, &opened.session);
    assert!(
        result
            .snapshot
            .contains("Cloudflare challenge and Akamai Bot Manager"),
        "{}",
        result.snapshot
    );
    let read: ReadResult = daemon
        .request(&Request::new(
            verbs::READ,
            Some(opened.session.clone()),
            json!({ "extract": "text" }),
        ))
        .into_result()
        .expect("read result");
    for expected in [
        "Cloudflare challenge and Akamai Bot Manager",
        "human challenge trials",
        "edgesuite.net",
        "Reference #18",
        "DataDome Challenge",
        "PerimeterX Challenge",
        "reCAPTCHA Challenge",
        "Just a moment...",
    ] {
        assert!(
            read.content.contains(expected),
            "missing {expected:?} in read:\n{}",
            read.content
        );
    }
    assert!(session_status(&daemon, &opened.session)["needs_human"].is_null());
}

#[test]
fn ordinary_page_mentioning_cdn_and_captcha_vendors_loads_as_content() {
    let server = FixtureServer::start();
    let (_dir, daemon) = start_daemon();
    let opened = open(&daemon, &server.url("/ordinary-cdn"));
    assert_eq!(opened.title, "CDN Guide");
    let result = snapshot(&daemon, &opened.session);
    assert!(result.snapshot.contains("CDN Guide"), "{}", result.snapshot);
    assert!(
        result
            .snapshot
            .contains("Cloudflare, Akamai, DataDome, and PerimeterX protect many sites."),
        "{}",
        result.snapshot
    );
    assert!(session_status(&daemon, &opened.session)["needs_human"].is_null());
}
