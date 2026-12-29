use zotaka_core::Snapshot;
use zotaka_protocol::{ProtocolError, SnapshotOptions};

use crate::backend::{LocalPageHost, PageHost};

pub struct Session {
    host: Box<dyn PageHost>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            host: Box::new(LocalPageHost::new()),
        }
    }

    pub fn navigate(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError> {
        self.host.navigate(url, body)
    }

    pub fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError> {
        self.host.snapshot(options)
    }

    pub fn generation(&self) -> u64 {
        self.host.generation()
    }

    pub fn url(&self) -> String {
        self.host.url()
    }

    pub fn title(&self) -> String {
        self.host.title()
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
