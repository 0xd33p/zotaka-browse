use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotResult {
    pub session: String,
    pub url: String,
    pub title: String,
    pub generation: u64,
    pub snapshot: String,
}
