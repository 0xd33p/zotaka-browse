use zotaka_protocol::{
    ErrorCode, ProtocolError, ReadExtract, ReadParams, ReadResult, Request, Response,
    WorkerRequest, WorkerResponse,
};

use crate::daemon::{Daemon, lock_session, parse_params};

impl Daemon {
    pub fn handle_read(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: ReadParams = match parse_params(&request.params, "read") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        let extract_name = params.extract.unwrap_or_else(|| "markdown".to_owned());
        let Some(extract) = ReadExtract::from_name(&extract_name) else {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::Unsupported,
                    format!("unsupported read extract: {extract_name}"),
                )
                .with_context(session_context.as_deref(), 0),
            );
        };
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "read requires a session id",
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
        let request = WorkerRequest::Read { extract };
        let response = self.worker_call(&session_id, &mut session, &request);
        match response {
            Ok(WorkerResponse::Read {
                url,
                title,
                generation,
                content,
            }) => {
                session.url = url.clone();
                session.title = title.clone();
                session.generation = generation;
                Response::success(&ReadResult {
                    session: session_id,
                    url,
                    title,
                    generation,
                    revision: session.revision,
                    extract: extract.as_name().to_owned(),
                    content,
                })
            }
            Ok(other) => Response::failure(
                ProtocolError::new(
                    ErrorCode::Internal,
                    format!("unexpected worker response: {other:?}"),
                )
                .with_context(Some(&session_id), session.generation),
            ),
            Err(error) => Response::failure(error),
        }
    }
}
