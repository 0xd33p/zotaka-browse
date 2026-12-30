use std::collections::BTreeMap;

use url::Url;
use zotaka_protocol::StorageKind;

pub const MAX_STORAGE_BYTES: usize = 64 * 1024;

#[derive(Debug)]
pub enum StorageImportError {
    Malformed(String),
    Quota(String),
}

#[derive(Debug, Clone, Default)]
pub struct SessionStorage {
    pub local: BTreeMap<String, BTreeMap<String, String>>,
    pub session: BTreeMap<String, BTreeMap<String, String>>,
}

impl SessionStorage {
    pub fn entries(&self, kind: StorageKind, url: &str) -> Result<Vec<(String, String)>, String> {
        let origin = origin_of(url)?;
        let map = match kind {
            StorageKind::Local => &self.local,
            StorageKind::Session => &self.session,
        };
        Ok(map
            .get(&origin)
            .map(|origin_map| {
                origin_map
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn get(&self, kind: StorageKind, url: &str, key: &str) -> Result<Option<String>, String> {
        let origin = origin_of(url)?;
        let map = match kind {
            StorageKind::Local => &self.local,
            StorageKind::Session => &self.session,
        };
        Ok(map
            .get(&origin)
            .and_then(|origin_map| origin_map.get(key).cloned()))
    }

    pub fn set(
        &mut self,
        kind: StorageKind,
        url: &str,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let origin = origin_of(url)?;
        let new_size = key.len() + value.len();
        let existing_size = match kind {
            StorageKind::Local => self
                .local
                .get(&origin)
                .and_then(|origin_map| origin_map.get(key))
                .map(|old| key.len() + old.len()),
            StorageKind::Session => self
                .session
                .get(&origin)
                .and_then(|origin_map| origin_map.get(key))
                .map(|old| key.len() + old.len()),
        }
        .unwrap_or(0);
        let total = self
            .total_bytes()
            .saturating_sub(existing_size)
            .saturating_add(new_size);
        if total > MAX_STORAGE_BYTES {
            return Err(format!(
                "storage quota exceeded: {total} bytes over limit {MAX_STORAGE_BYTES}"
            ));
        }
        let map = match kind {
            StorageKind::Local => &mut self.local,
            StorageKind::Session => &mut self.session,
        };
        map.entry(origin)
            .or_default()
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    pub fn remove(&mut self, kind: StorageKind, url: &str, key: &str) -> Result<(), String> {
        let origin = origin_of(url)?;
        let map = match kind {
            StorageKind::Local => &mut self.local,
            StorageKind::Session => &mut self.session,
        };
        if let Some(origin_map) = map.get_mut(&origin) {
            origin_map.remove(key);
            if origin_map.is_empty() {
                map.remove(&origin);
            }
        }
        Ok(())
    }

    pub fn clear(&mut self, kind: StorageKind, url: &str) -> Result<(), String> {
        let origin = origin_of(url)?;
        let map = match kind {
            StorageKind::Local => &mut self.local,
            StorageKind::Session => &mut self.session,
        };
        map.remove(&origin);
        Ok(())
    }

    pub fn import_local(
        &mut self,
        origins: &BTreeMap<String, BTreeMap<String, String>>,
    ) -> Result<(), StorageImportError> {
        let mut next = self.local.clone();
        for (origin, entries) in origins {
            let canonical =
                origin_of(&format!("{origin}/")).map_err(StorageImportError::Malformed)?;
            if canonical != *origin {
                return Err(StorageImportError::Malformed(format!(
                    "invalid origin: {origin}"
                )));
            }
            if entries.is_empty() {
                continue;
            }
            let target = next.entry(origin.clone()).or_default();
            for (key, value) in entries {
                target.insert(key.clone(), value.clone());
            }
        }
        let total = bytes_of(&next).saturating_add(bytes_of(&self.session));
        if total > MAX_STORAGE_BYTES {
            return Err(StorageImportError::Quota(format!(
                "storage quota exceeded: {total} bytes over limit {MAX_STORAGE_BYTES}"
            )));
        }
        self.local = next;
        Ok(())
    }

    fn total_bytes(&self) -> usize {
        bytes_of(&self.local).saturating_add(bytes_of(&self.session))
    }
}

fn bytes_of(store: &BTreeMap<String, BTreeMap<String, String>>) -> usize {
    store
        .values()
        .flat_map(|origin_map| origin_map.iter())
        .map(|(key, value)| key.len() + value.len())
        .sum()
}

pub fn origin_of(url: &str) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|_| "invalid document URL".to_owned())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(format!("unsupported URL scheme: {}", parsed.scheme()));
    }
    Ok(parsed.origin().ascii_serialization())
}
