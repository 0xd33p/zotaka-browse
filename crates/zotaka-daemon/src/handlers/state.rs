use serde_json::json;
use zotaka_protocol::{ErrorCode, ProtocolError, Request, Response};

use crate::daemon::{Daemon, lock_session};
use crate::state::{StateDocument, StateError};

impl Daemon {
    pub fn handle_state_export(&self, request: Request) -> Response {
        let (session_id, session_arc) = match self.require_session(&request, "state.export") {
            Ok(found) => found,
            Err(error) => return Response::failure(error),
        };
        let mut session = lock_session(&session_arc);
        let document = session.state.document(&session_id);
        Response::success(&document)
    }

    pub fn handle_state_import(&self, request: Request) -> Response {
        let (session_id, session_arc) = match self.require_session(&request, "state.import") {
            Ok(found) => found,
            Err(error) => return Response::failure(error),
        };
        let document: StateDocument = match serde_json::from_value(request.params) {
            Ok(document) => document,
            Err(_) => {
                return Response::failure(
                    ProtocolError::new(ErrorCode::MalformedRequest, "invalid state document")
                        .session(session_id),
                );
            }
        };
        let mut session = lock_session(&session_arc);
        match session.state.apply_document(&document) {
            Ok(applied) => Response::success(&json!({
                "session": session_id,
                "imported": true,
                "cookies": applied.cookies,
                "local_storage_origins": applied.local_origins,
            })),
            Err(StateError::Malformed(message)) => Response::failure(
                ProtocolError::new(ErrorCode::MalformedRequest, message).session(session_id),
            ),
            Err(StateError::Quota(message)) => {
                Response::failure(self.quota_error(&session_id, session.generation, message))
            }
            Err(StateError::Io(message)) => Response::failure(
                ProtocolError::new(ErrorCode::Internal, message).session(session_id),
            ),
        }
    }
}
