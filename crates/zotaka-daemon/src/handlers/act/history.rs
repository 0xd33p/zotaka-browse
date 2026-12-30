use zotaka_protocol::{ErrorCode, NavigationTarget, ProtocolError};

use super::navigate::{NavigationMode, apply_navigation, apply_navigation_mode};
use crate::daemon::Daemon;
use crate::handlers::PageErrors;
use crate::session::Session;

pub(super) fn apply_back(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    let Some((target, url)) = session.state.history.back_target() else {
        return Ok(());
    };
    apply_navigation_mode(
        daemon,
        session_id,
        session,
        NavigationTarget::get(url),
        errors,
        NavigationMode::Traverse { target },
    )
}

pub(super) fn apply_forward(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    let Some((target, url)) = session.state.history.forward_target() else {
        return Ok(());
    };
    apply_navigation_mode(
        daemon,
        session_id,
        session,
        NavigationTarget::get(url),
        errors,
        NavigationMode::Traverse { target },
    )
}

pub(super) fn apply_reload(
    daemon: &Daemon,
    session_id: &str,
    session: &mut Session,
    errors: &mut PageErrors,
) -> Result<(), ProtocolError> {
    if session.url.is_empty() {
        return Err(ProtocolError::new(
            ErrorCode::NotFound,
            "reload requires a loaded page",
        ));
    }
    let url = session.url.clone();
    apply_navigation(
        daemon,
        session_id,
        session,
        NavigationTarget::get(url),
        errors,
    )
}
