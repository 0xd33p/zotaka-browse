use zotaka_core::Snapshot;
use zotaka_protocol::{ProtocolError, SnapshotOptions};

use crate::backend::{LocalPageBackend, PageBackend};

pub struct Session {
    backend: Box<dyn PageBackend>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            backend: Box::new(LocalPageBackend::new()),
        }
    }

    pub fn navigate(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError> {
        self.backend.navigate(url, body)
    }

    pub fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError> {
        self.backend.snapshot(options)
    }

    pub fn generation(&self) -> u64 {
        self.backend.generation()
    }

    pub fn url(&self) -> String {
        self.backend.url()
    }

    pub fn title(&self) -> String {
        self.backend.title()
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
