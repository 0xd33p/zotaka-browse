use zotaka_protocol::{
    PageError, PageErrorKind, ProtocolError, SessionOp, SessionReply, decode_text, header_value,
};

use super::script_loader::{inline_source_name, resolve_url};
use super::{
    MAX_EXTERNAL_SCRIPTS, NavigateOutcome, PageRuntime, ScriptSettings, internal_error,
    validate_script_resource,
};
use crate::host::{FetchBridge, FetchOutcome, FetchedResource, SessionBridge};

impl PageRuntime {
    pub fn load_and_run<F>(
        &mut self,
        url: &str,
        body: &[u8],
        settings: ScriptSettings,
        fetch: &mut F,
    ) -> Result<NavigateOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
    {
        self.load_and_run_with_content_type(url, body, None, settings, fetch)
    }

    pub fn load_and_run_with_content_type<F>(
        &mut self,
        url: &str,
        body: &[u8],
        content_type: Option<&str>,
        settings: ScriptSettings,
        fetch: &mut F,
    ) -> Result<NavigateOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)]) -> Result<FetchedResource, String>,
    {
        let mut adapted =
            |url: &str, headers: &[(String, String)], _kind: &str, _defer: bool| match fetch(
                url, headers,
            ) {
                Ok(resource) => FetchOutcome::Ready(resource),
                Err(message) => FetchOutcome::Failed(message),
            };
        let mut no_session =
            |_: SessionOp| SessionReply::Error("session state is unavailable".to_owned());
        self.load_and_run_seeded_with_session(
            url,
            body,
            content_type,
            settings,
            0,
            &mut adapted,
            &mut no_session,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_and_run_seeded_with_session<F, S>(
        &mut self,
        url: &str,
        body: &[u8],
        content_type: Option<&str>,
        settings: ScriptSettings,
        ref_floor: u64,
        fetch: &mut F,
        session: &mut S,
    ) -> Result<NavigateOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
        S: FnMut(SessionOp) -> SessionReply,
    {
        self.settings = settings;
        {
            let mut page = self.host.page.borrow_mut();
            page.load_with_ref_floor_and_content_type(url, body, content_type, ref_floor)?;
        }
        self.host.clear_activity();
        self.isolate = None;
        self.host.reset_navigation();
        self.ensure_isolate().map_err(internal_error)?;
        self.host.set_fetch(Some(FetchBridge::new(fetch)));
        self.host.set_session(Some(SessionBridge::new(session)));
        let scripts = self.host.page.borrow().dom().scripts();
        let mut external_count = 0usize;
        for (index, script) in scripts.iter().enumerate() {
            if script.importmap {
                let source = inline_source_name(url, index);
                let parsed = self
                    .host
                    .loader
                    .borrow_mut()
                    .import_map
                    .parse_into(&script.inline, url);
                if let Err(message) = parsed {
                    self.host
                        .record_error(PageError::new(PageErrorKind::SyntaxError, message).at(
                            Some(source),
                            None,
                            None,
                        ));
                }
                continue;
            }
            if script.module {
                self.load_module_script(url, index, script);
                self.flush_lifecycle();
                continue;
            }
            let (code, source_name) = match &script.src {
                Some(src) => {
                    external_count += 1;
                    if external_count > MAX_EXTERNAL_SCRIPTS {
                        self.host.record_network_error(
                            format!("external script limit exceeded: {MAX_EXTERNAL_SCRIPTS}"),
                            src.clone(),
                        );
                        continue;
                    }
                    let resolved = match resolve_url(url, src) {
                        Ok(resolved) => resolved,
                        Err(error) => {
                            self.host.record_network_error(error, src.clone());
                            continue;
                        }
                    };
                    let fetched = match self.host.fetch_resource(&resolved, &[], "script") {
                        Ok(fetched) => fetched,
                        Err(error) => {
                            self.host.record_network_error(error, resolved);
                            continue;
                        }
                    };
                    if let Err(error) =
                        validate_script_resource(&fetched, "external script", &resolved)
                    {
                        self.host.record_error(error);
                        continue;
                    }
                    let name = if fetched.url.is_empty() {
                        resolved
                    } else {
                        fetched.url
                    };
                    (
                        decode_text(
                            &fetched.body,
                            header_value(&fetched.headers, "content-type"),
                        ),
                        name,
                    )
                }
                None => (script.inline.clone(), inline_source_name(url, index)),
            };
            self.run_source(&code, &source_name);
            self.flush_lifecycle();
        }
        self.drain_timers();
        self.flush_lifecycle();
        let reload = self.host.take_reload_request();
        self.host.set_session(None);
        self.host.set_fetch(None);
        let page = self.host.page.borrow();
        Ok(NavigateOutcome {
            url: page.url().to_owned(),
            title: page.title(),
            generation: page.generation(),
            page_errors: self.host.page_errors(),
            console: self.host.console_messages(),
            reload,
        })
    }
}
