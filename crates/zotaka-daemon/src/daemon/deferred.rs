use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use zotaka_protocol::FetchDelivery;

use crate::daemon::bridge::{FetchContext, finish_subresource_fetch};
use crate::fetch::{self, FetchCookies, FetchMethod, FetchOptions, FetchOutcome};
use crate::session::Session;

pub struct DeferredFetch {
    request_id: u64,
    activity_id: u64,
    url: String,
    kind: String,
    method: FetchMethod,
    started: Instant,
    receiver: Receiver<FetchOutcome>,
}

#[derive(Default)]
pub struct DeferredFetches {
    entries: Vec<DeferredFetch>,
}

impl DeferredFetches {
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        request_id: u64,
        activity_id: u64,
        url: String,
        kind: String,
        method: FetchMethod,
        body: Option<Vec<u8>>,
        content_type: Option<String>,
        started: Instant,
        cookies: FetchCookies,
        headers: Vec<(String, String)>,
        accept_language: String,
    ) {
        let (sender, receiver) = channel();
        let target = url.clone();
        std::thread::spawn(move || {
            let result = fetch::fetch_resource(
                &target,
                cookies,
                FetchOptions {
                    method,
                    body: body.as_deref(),
                    content_type: content_type.as_deref(),
                    headers: &headers,
                    accept_language: &accept_language,
                    max_body_bytes: None,
                },
            );
            let _ = sender.send(result);
        });
        self.entries.push(DeferredFetch {
            request_id,
            activity_id,
            url,
            kind,
            method,
            started,
            receiver,
        });
    }

    pub fn drain(&mut self, session: &mut Session, disk_max_bytes: u64) -> Vec<FetchDelivery> {
        let mut deliveries = Vec::new();
        let mut remaining = Vec::new();
        for entry in self.entries.drain(..) {
            match entry.receiver.try_recv() {
                Ok(outcome) => {
                    session.activity.finish(entry.activity_id);
                    let delivery = complete(
                        session,
                        disk_max_bytes,
                        entry.request_id,
                        &entry.url,
                        &entry.kind,
                        entry.method.as_str(),
                        entry.started,
                        outcome,
                    );
                    deliveries.push(delivery);
                }
                Err(TryRecvError::Empty) => remaining.push(entry),
                Err(TryRecvError::Disconnected) => {
                    session.activity.finish(entry.activity_id);
                    deliveries.push(FetchDelivery {
                        request_id: entry.request_id,
                        url: entry.url,
                        status: 0,
                        status_text: String::new(),
                        headers: Vec::new(),
                        body: Vec::new(),
                        error: Some("fetch worker stopped".to_owned()),
                    });
                }
            }
        }
        self.entries = remaining;
        deliveries
    }

    pub fn abandon(&mut self, session: &mut Session) {
        for entry in self.entries.drain(..) {
            session.activity.finish(entry.activity_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn complete(
    session: &mut Session,
    disk_max_bytes: u64,
    request_id: u64,
    url: &str,
    kind: &str,
    method: &str,
    started: Instant,
    outcome: FetchOutcome,
) -> FetchDelivery {
    outcome.apply_cookies(&mut session.state.cookies);
    let origin = session.created_at;
    let mut context = FetchContext {
        state: &mut session.state,
        disk_bytes: &mut session.disk_bytes,
        disk_max_bytes,
        activity: &mut session.activity,
        diagnostics: &mut session.diagnostics,
        pending_events: &mut session.pending_events,
        page_url: &session.url,
        origin,
    };
    match finish_subresource_fetch(&mut context, url, kind, method, started, outcome.resource) {
        Ok(resource) => FetchDelivery {
            request_id,
            url: resource.url,
            status: resource.status,
            status_text: resource.status_text,
            headers: resource.headers,
            body: resource.body,
            error: None,
        },
        Err(message) => FetchDelivery {
            request_id,
            url: url.to_owned(),
            status: 0,
            status_text: String::new(),
            headers: Vec::new(),
            body: Vec::new(),
            error: Some(message),
        },
    }
}
