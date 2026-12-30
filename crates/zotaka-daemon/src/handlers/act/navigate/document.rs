use std::time::Instant;

use url::Url;
use zotaka_protocol::{ErrorCode, NavigationTarget, ProtocolError, header_value};

use crate::challenge;
use crate::daemon::Daemon;
use crate::diagnostics::NetworkCall;
use crate::fetch::{self, FetchCookies, FetchMethod, FetchOptions, prepare_body};
use crate::session::Session;

pub(super) struct FetchedDocument {
    pub final_url: String,
    pub body: Vec<u8>,
    pub content_type: Option<String>,
    pub body_len: u64,
    pub detected: Option<&'static str>,
}

pub(super) enum DocumentOutcome {
    Loaded(FetchedDocument),
    Download,
}

pub(super) fn fetch_document(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    target: &NavigationTarget,
    fetch_url: &str,
    previous_page_url: &str,
    is_post: bool,
) -> Result<DocumentOutcome, ProtocolError> {
    let method = if is_post {
        FetchMethod::Post
    } else {
        FetchMethod::Get
    };
    let prepared = prepare_body(
        method,
        target.body.as_deref(),
        target.content_type.as_deref(),
        &target.parts,
        &session.uploads,
        daemon.config.max_request_body_bytes,
    )?;
    let cookies = FetchCookies {
        jar: session.state.cookies.clone(),
        top_level: true,
        site_source: previous_page_url.to_owned(),
    };
    let request_id = session.activity.begin(fetch_url);
    let started = Instant::now();
    let fetched = fetch::fetch_resource(
        fetch_url,
        cookies,
        FetchOptions {
            method,
            body: prepared.bytes.as_deref(),
            content_type: prepared.content_type.as_deref(),
            headers: &[],
            accept_language: &daemon.config.accept_language,
            max_body_bytes: None,
        },
    );
    session.activity.finish(request_id);
    fetched.apply_cookies(&mut session.state.cookies);
    let fetched = match fetched.resource {
        Ok(fetched) => fetched,
        Err(error) => {
            session.record_network(NetworkCall {
                method: method.as_str(),
                kind: "document",
                url: fetch_url,
                started,
                status: 0,
                bytes: 0,
                error: Some(error.message.clone()),
            });
            return Err(error);
        }
    };
    let final_url = preserve_fragment(fetch_url, &fetched.url);
    let body_len = fetched.body.len() as u64;
    let detected = challenge::detect(fetched.status, &fetched.headers, &fetched.body);
    let http_failure = !(200..300).contains(&fetched.status) && detected.is_none();
    session.record_network(NetworkCall {
        method: method.as_str(),
        kind: "document",
        url: &final_url,
        started,
        status: fetched.status,
        bytes: body_len,
        error: http_failure.then(|| format!("http status: {}", fetched.status)),
    });
    if http_failure {
        let retryable = fetched.status >= 500 || matches!(fetched.status, 408 | 429);
        return Err(ProtocolError::new(
            ErrorCode::FetchFailed,
            format!("fetch failed: http status: {}", fetched.status),
        )
        .retryable(retryable));
    }
    if detected.is_none()
        && let Some(filename) = fetch::attachment_filename(&fetched.headers, &final_url)
    {
        session.record_download(&final_url, filename, fetched.status, body_len, started);
        return Ok(DocumentOutcome::Download);
    }
    if daemon.config.disk_max_bytes > 0
        && session.disk_bytes.saturating_add(body_len) > daemon.config.disk_max_bytes
    {
        return Err(daemon.quota_error(
            session_id,
            session.generation,
            format!(
                "session disk quota exceeded: {} bytes requested over limit {}",
                session.disk_bytes.saturating_add(body_len),
                daemon.config.disk_max_bytes
            ),
        ));
    }
    let content_type = header_value(&fetched.headers, "content-type").map(str::to_owned);
    Ok(DocumentOutcome::Loaded(FetchedDocument {
        final_url,
        body: fetched.body,
        content_type,
        body_len,
        detected,
    }))
}

fn preserve_fragment(requested: &str, fetched: &str) -> String {
    let Ok(requested_url) = Url::parse(requested) else {
        return fetched.to_owned();
    };
    let Some(fragment) = requested_url.fragment() else {
        return fetched.to_owned();
    };
    let Ok(mut fetched_url) = Url::parse(fetched) else {
        return fetched.to_owned();
    };
    if fetched_url.fragment().is_none() {
        fetched_url.set_fragment(Some(fragment));
        return fetched_url.to_string();
    }
    fetched.to_owned()
}
