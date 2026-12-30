use zotaka_protocol::{ProtocolError, ReadExtract, SessionOp, SessionReply};

use super::{PageRuntime, ReadOutcome};
use crate::host::{FetchBridge, FetchOutcome, SessionBridge, WebRequest};

impl PageRuntime {
    pub fn read<F, S>(
        &mut self,
        extract: ReadExtract,
        fetch: &mut F,
        session: &mut S,
    ) -> Result<ReadOutcome, ProtocolError>
    where
        F: FnMut(WebRequest) -> FetchOutcome,
        S: FnMut(SessionOp) -> SessionReply,
    {
        self.host.set_fetch(Some(FetchBridge::new(fetch)));
        self.host.set_session(Some(SessionBridge::new(session)));
        self.flush_lifecycle();
        self.host.set_session(None);
        self.host.set_fetch(None);
        let mut page = self.host.page.borrow_mut();
        let content = match extract {
            ReadExtract::Markdown => page.read_markdown(),
            ReadExtract::Text => page.read_text(),
        };
        Ok(ReadOutcome {
            url: page.url().to_owned(),
            title: page.title(),
            generation: page.generation(),
            content,
        })
    }
}
