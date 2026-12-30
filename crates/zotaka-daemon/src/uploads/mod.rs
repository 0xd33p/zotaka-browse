mod mime;
mod multipart;

use std::collections::BTreeMap;
use std::path::PathBuf;

use zotaka_protocol::UploadFileInfo;

pub use mime::mime_for_path;
pub use multipart::{BuiltMultipart, build_multipart};

#[derive(Debug, Clone)]
pub struct UploadedFile {
    pub path: PathBuf,
    pub info: UploadFileInfo,
}

#[derive(Debug, Clone, Default)]
pub struct UploadRegistry {
    entries: BTreeMap<u64, UploadedFile>,
    last_id: u64,
}

impl UploadRegistry {
    pub fn next_id(&self) -> u64 {
        self.last_id.saturating_add(1)
    }

    pub fn commit(&mut self, files: Vec<UploadedFile>) {
        for file in files {
            self.last_id = self.last_id.max(file.info.id);
            self.entries.insert(file.info.id, file);
        }
    }

    pub fn get(&self, id: u64) -> Option<&UploadedFile> {
        self.entries.get(&id)
    }
}
