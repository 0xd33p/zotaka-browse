use std::sync::Mutex;

use serde_json::Value;
use url::Url;
use zotaka_protocol::{
    ActParams, ActResult, ActionRequest, ErrorCode, ProtocolError, Request, Response,
    WorkerRequest, WorkerResponse,
};

use crate::daemon::{Daemon, lock_session, parse_params};
use crate::fetch;
use crate::session::Session;
use crate::state::same_site;

impl Daemon {
    pub fn handle_act(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: ActParams = match parse_params(&request.params, "act") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        if params.ops.is_empty() {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::MalformedRequest,
                    "act requires at least one operation",
                )
                .with_context(session_context.as_deref(), 0),
            );
        }
        let (session_id, session_arc, created) = match request.session {
            Some(id) => match self.session_arc(&id) {
                Some(existing) => (id, existing, false),
                None => {
                    return Response::failure(
                        ProtocolError::new(ErrorCode::NotFound, format!("unknown session: {id}"))
                            .session(id),
                    );
                }
            },
            None => {
                let (id, arc) = self.create_session();
                (id, arc, true)
            }
        };
        let outcome = self.apply_act(&session_id, &session_arc, params.ops);
        match outcome {
            Ok(result) => Response::success(&result),
            Err(error) => {
                if created {
                    self.close_session_by_id(&session_id);
                }
                Response::failure(error)
            }
        }
    }

    fn apply_act(
        &self,
        session_id: &str,
        session_arc: &Mutex<Session>,
        ops: Vec<ActionRequest>,
    ) -> Result<ActResult, ProtocolError> {
        let mut session = lock_session(session_arc);
        session.touch();
        let mut page_errors = Vec::new();
        for action in ops {
            let result = match action.op.as_str() {
                "navigate" => {
                    self.apply_navigate(session_id, &mut session, action, &mut page_errors)
                }
                other => Err(ProtocolError::new(
                    ErrorCode::Unsupported,
                    format!("action is not supported yet: {other}"),
                )),
            };
            if let Err(error) = result {
                let error = if error.session.is_none() {
                    error.with_context(Some(session_id), session.generation)
                } else {
                    error
                };
                return Err(error);
            }
        }
        Ok(ActResult {
            session: session_id.to_owned(),
            url: session.url.clone(),
            title: session.title.clone(),
            generation: session.generation,
            delta: Value::Null,
            settled: true,
            pending_requests: Vec::new(),
            page_errors,
        })
    }

    fn apply_navigate(
        &self,
        session_id: &str,
        session: &mut Session,
        action: ActionRequest,
        page_errors: &mut Vec<zotaka_protocol::PageError>,
    ) -> Result<(), ProtocolError> {
        let url = action
            .args
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                ProtocolError::new(ErrorCode::MalformedRequest, "navigate requires args.url")
            })?
            .to_owned();
        let mut next_url = url;
        let mut reload_budget = 1u32;
        loop {
            let (fetch_url, reload) = session.state.history.resolve_navigation(&next_url);
            let previous_page_url = if session.url.is_empty() {
                session
                    .state
                    .history
                    .current()
                    .map(|entry| entry.url.clone())
                    .unwrap_or_default()
            } else {
                session.url.clone()
            };
            let same_site_request =
                !previous_page_url.is_empty() && same_site(&previous_page_url, &fetch_url);
            let cookie_header = session
                .state
                .cookie_header(&fetch_url, true, same_site_request);
            let fetched = fetch::fetch(&fetch_url, cookie_header.as_deref())?;
            let final_url = preserve_fragment(&fetch_url, &fetched.url);
            let body_len = fetched.body.len() as u64;
            if self.config.disk_max_bytes > 0
                && session.disk_bytes.saturating_add(body_len) > self.config.disk_max_bytes
            {
                return Err(self.quota_error(
                    session_id,
                    session.generation,
                    format!(
                        "session disk quota exceeded: {} bytes requested over limit {}",
                        session.disk_bytes.saturating_add(body_len),
                        self.config.disk_max_bytes
                    ),
                ));
            }
            for header in &fetched.set_cookies {
                session.state.cookies.apply_set_cookie(header, &final_url);
            }
            if reload {
                session.state.history.reload_commit(&final_url);
            } else {
                session.state.history.push_navigation(&final_url);
            }
            session.url = final_url.clone();
            let worker_request = WorkerRequest::Navigate {
                url: final_url,
                body: fetched.body,
                script_timeout_ms: self.config.script_timeout_ms,
                heap_max_bytes: self.config.js_heap_max_bytes,
            };
            let response = self.worker_call(session_id, session, &worker_request)?;
            match response {
                WorkerResponse::Navigated {
                    url,
                    title,
                    generation,
                    page_errors: errors,
                    console: _,
                    reload: reload_requested,
                } => {
                    session.url = url.clone();
                    session.title = title;
                    session.generation = generation;
                    page_errors.extend(errors);
                    session.disk_bytes = session.disk_bytes.saturating_add(body_len);
                    if reload_requested && reload_budget > 0 {
                        reload_budget -= 1;
                        next_url = url;
                        continue;
                    }
                    return Ok(());
                }
                other => {
                    return Err(ProtocolError::new(
                        ErrorCode::Internal,
                        format!("unexpected worker response: {other:?}"),
                    )
                    .with_context(Some(session_id), session.generation));
                }
            }
        }
    }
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
