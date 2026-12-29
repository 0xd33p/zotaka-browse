use base64::Engine as _;
use zotaka_protocol::{
    ErrorCode, ProtocolError, Request, Response, ScreenshotParams, ScreenshotResult, WorkerRequest,
    WorkerResponse,
};

use crate::daemon::{Daemon, lock_session, parse_params};

impl Daemon {
    pub fn handle_screenshot(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: ScreenshotParams = if request.params.is_null() {
            ScreenshotParams::default()
        } else {
            match parse_params(&request.params, "screenshot") {
                Ok(params) => params,
                Err(error) => {
                    return Response::failure(error.with_context(session_context.as_deref(), 0));
                }
            }
        };
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "screenshot requires a session id",
            ));
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown session: {session_id}"),
                )
                .session(session_id),
            );
        };
        let mut session = lock_session(&session_arc);
        session.touch();
        let generation_before = session.generation;
        let worker_request = WorkerRequest::Screenshot {
            annotate: params.annotate,
            highlight_ref: params.highlight_ref,
        };
        let response = self.worker_call(&session_id, &mut session, &worker_request);
        match response {
            Ok(WorkerResponse::Screenshot {
                url,
                title,
                generation,
                width,
                height,
                png,
                annotations,
                highlight_box,
                next_ref,
            }) => {
                session.url = url.clone();
                session.title = title.clone();
                session.generation = generation;
                session.ref_floor = session.ref_floor.max(next_ref);
                session.paints += 1;
                self.metrics.record_paint();
                let image_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
                Response::success(&ScreenshotResult {
                    session: session_id,
                    url,
                    title,
                    generation,
                    revision: session.revision,
                    width,
                    height,
                    format: "png".to_owned(),
                    image_base64,
                    annotations,
                    highlight_box,
                })
            }
            Ok(other) => Response::failure(
                ProtocolError::new(
                    ErrorCode::Internal,
                    format!("unexpected worker response: {other:?}"),
                )
                .with_context(Some(&session_id), generation_before),
            ),
            Err(error) => Response::failure(error),
        }
    }
}
