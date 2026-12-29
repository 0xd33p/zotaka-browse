use zotaka_protocol::PageError;

pub(crate) struct PageErrors {
    accumulated: Vec<PageError>,
    current: Vec<PageError>,
}

impl PageErrors {
    pub(crate) fn new() -> Self {
        Self {
            accumulated: Vec::new(),
            current: Vec::new(),
        }
    }

    pub(crate) fn same_document(&mut self, errors: Vec<PageError>) {
        self.current = errors;
    }

    pub(crate) fn navigated(&mut self, errors: Vec<PageError>) {
        let previous = std::mem::take(&mut self.current);
        self.accumulated.extend(previous);
        self.current = errors;
    }

    pub(crate) fn take_all(&mut self) -> Vec<PageError> {
        let mut all = std::mem::take(&mut self.accumulated);
        all.append(&mut self.current);
        all
    }
}
