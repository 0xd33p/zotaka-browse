use zotaka_core::Page;
use zotaka_protocol::{WorkerRequest, WorkerResponse, WorkerStatus};

pub struct IsolateSlot;

impl IsolateSlot {
    pub fn new() -> Self {
        Self
    }
}

impl Default for IsolateSlot {
    fn default() -> Self {
        Self::new()
    }
}

struct WorkerPage {
    page: Page,
    _isolate: IsolateSlot,
}

impl WorkerPage {
    fn new() -> Self {
        Self {
            page: Page::new(),
            _isolate: IsolateSlot::new(),
        }
    }
}

pub struct WorkerEngine {
    pages: Vec<WorkerPage>,
    active: usize,
}

impl WorkerEngine {
    pub fn new() -> Self {
        Self {
            pages: vec![WorkerPage::new()],
            active: 0,
        }
    }

    pub fn isolate_slots(&self) -> u32 {
        self.pages.len() as u32
    }

    pub fn handle(&mut self, request: WorkerRequest) -> WorkerResponse {
        match request {
            WorkerRequest::Navigate { url, body } => self.navigate(&url, &body),
            WorkerRequest::Snapshot { options } => self.snapshot(&options),
            WorkerRequest::OpenPage => self.open_page(),
            WorkerRequest::Status => WorkerResponse::Status(WorkerStatus {
                tabs: self.pages.len() as u32,
                isolate_slots: self.isolate_slots(),
                threads: 1,
            }),
            WorkerRequest::Shutdown => WorkerResponse::Bye,
        }
    }

    fn navigate(&mut self, url: &str, body: &[u8]) -> WorkerResponse {
        let index = self.active;
        match self.pages[index].page.load(url, body) {
            Ok(()) => {
                let page = &self.pages[index].page;
                WorkerResponse::Navigated {
                    url: page.url().to_owned(),
                    title: page.title().to_owned(),
                    generation: page.generation(),
                }
            }
            Err(error) => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
        }
    }

    fn snapshot(&mut self, options: &zotaka_protocol::SnapshotOptions) -> WorkerResponse {
        let index = self.active;
        match self.pages[index].page.snapshot(options) {
            Ok(snapshot) => WorkerResponse::Snapshot {
                url: snapshot.url,
                title: snapshot.title,
                generation: snapshot.generation,
                text: snapshot.text,
            },
            Err(error) => WorkerResponse::Error {
                code: error.code,
                message: error.message,
            },
        }
    }

    fn open_page(&mut self) -> WorkerResponse {
        self.pages.push(WorkerPage::new());
        self.active = self.pages.len() - 1;
        WorkerResponse::PageOpened {
            tabs: self.pages.len() as u32,
        }
    }
}

impl Default for WorkerEngine {
    fn default() -> Self {
        Self::new()
    }
}
