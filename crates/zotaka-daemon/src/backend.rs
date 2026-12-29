use zotaka_core::{Page, Snapshot};
use zotaka_protocol::{ProtocolError, SnapshotOptions};

pub trait PageBackend: Send {
    fn navigate(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError>;
    fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError>;
    fn generation(&self) -> u64;
    fn url(&self) -> String;
    fn title(&self) -> String;
}

pub struct LocalPageBackend {
    page: Page,
}

impl LocalPageBackend {
    pub fn new() -> Self {
        Self { page: Page::new() }
    }
}

impl Default for LocalPageBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PageBackend for LocalPageBackend {
    fn navigate(&mut self, url: &str, body: &[u8]) -> Result<(), ProtocolError> {
        self.page.load(url, body)
    }

    fn snapshot(&mut self, options: &SnapshotOptions) -> Result<Snapshot, ProtocolError> {
        self.page.snapshot(options)
    }

    fn generation(&self) -> u64 {
        self.page.generation()
    }

    fn url(&self) -> String {
        self.page.url().to_owned()
    }

    fn title(&self) -> String {
        self.page.title().to_owned()
    }
}
