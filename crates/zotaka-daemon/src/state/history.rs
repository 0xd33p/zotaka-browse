use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub document_url: String,
    pub state: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
    pub index: Option<usize>,
    #[serde(default)]
    pub documents: Vec<String>,
    #[serde(default)]
    pub document_index: Option<usize>,
}

impl History {
    pub fn current(&self) -> Option<&HistoryEntry> {
        self.index.and_then(|index| self.entries.get(index))
    }

    pub fn resolve_navigation(&self, requested_url: &str) -> (String, bool) {
        if let Some(current) = self.current()
            && (current.url == requested_url || current.document_url == requested_url)
        {
            return (current.url.clone(), true);
        }
        (requested_url.to_owned(), false)
    }

    pub fn push_navigation(&mut self, url: &str) {
        self.push_document(url);
        self.entries.clear();
        self.entries.push(HistoryEntry {
            url: url.to_owned(),
            document_url: url.to_owned(),
            state: "null".to_owned(),
        });
        self.index = Some(0);
    }

    fn push_document(&mut self, url: &str) {
        match self.document_index {
            Some(index) => self.documents.truncate(index + 1),
            None => self.documents.clear(),
        }
        self.documents.push(url.to_owned());
        self.document_index = Some(self.documents.len() - 1);
    }

    pub fn reload_commit(&mut self, url: &str) {
        if let Some(document_index) = self.document_index
            && let Some(document) = self.documents.get_mut(document_index)
        {
            *document = url.to_owned();
        }
        let Some(index) = self.index else {
            self.entries.clear();
            self.entries.push(HistoryEntry {
                url: url.to_owned(),
                document_url: url.to_owned(),
                state: "null".to_owned(),
            });
            self.index = Some(0);
            return;
        };
        if let Some(entry) = self.entries.get_mut(index) {
            entry.url = url.to_owned();
            entry.document_url = url.to_owned();
        }
    }

    pub fn back_target(&self) -> Option<(usize, String)> {
        let index = self.document_index?;
        let target = index.checked_sub(1)?;
        self.documents.get(target).map(|url| (target, url.clone()))
    }

    pub fn forward_target(&self) -> Option<(usize, String)> {
        let index = self.document_index?;
        let target = index + 1;
        self.documents.get(target).map(|url| (target, url.clone()))
    }

    pub fn commit_traversal(&mut self, target: usize, url: &str) {
        if target >= self.documents.len() {
            return;
        }
        self.documents[target] = url.to_owned();
        self.document_index = Some(target);
        self.entries.clear();
        self.entries.push(HistoryEntry {
            url: url.to_owned(),
            document_url: url.to_owned(),
            state: "null".to_owned(),
        });
        self.index = Some(0);
    }

    pub fn push(&mut self, url: &str, state: &str) {
        let (index, document_url) = match self.current() {
            Some(current) => (self.index.unwrap_or(0), current.document_url.clone()),
            None => (0, url.to_owned()),
        };
        if self.entries.is_empty() {
            self.entries.clear();
        } else {
            self.entries.truncate(index + 1);
        }
        self.entries.push(HistoryEntry {
            url: url.to_owned(),
            document_url,
            state: state.to_owned(),
        });
        self.index = Some(self.entries.len() - 1);
    }

    pub fn replace(&mut self, url: &str, state: &str) {
        let Some(index) = self.index else {
            self.push(url, state);
            return;
        };
        if let Some(entry) = self.entries.get_mut(index) {
            entry.url = url.to_owned();
            entry.state = state.to_owned();
        }
    }

    pub fn go(&mut self, delta: i64) -> Option<HistoryEntry> {
        let current = self.index?;
        let target = i64::try_from(current).ok()?.checked_add(delta)?;
        let target = usize::try_from(target).ok()?;
        if target >= self.entries.len() || target == current {
            return None;
        }
        self.index = Some(target);
        self.entries.get(target).cloned()
    }

    pub fn state(&self) -> &str {
        self.current()
            .map(|entry| entry.state.as_str())
            .unwrap_or("null")
    }

    pub fn length(&self) -> u64 {
        self.entries.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_push_replace_and_traversal_work() {
        let mut history = History::default();
        assert_eq!(history.length(), 0);
        assert_eq!(history.state(), "null");
        history.push_navigation("http://a.test/one");
        assert_eq!(history.length(), 1);
        history.push("http://a.test/two", "{\"step\":2}");
        assert_eq!(history.length(), 2);
        assert_eq!(history.state(), "{\"step\":2}");
        history.replace("http://a.test/three", "{\"step\":3}");
        assert_eq!(history.state(), "{\"step\":3}");
        assert_eq!(history.length(), 2);
        let back = history.go(-1).expect("back");
        assert_eq!(back.url, "http://a.test/one");
        assert_eq!(back.state, "null");
        assert!(history.go(-1).is_none());
        history.push("http://a.test/new", "null");
        assert_eq!(history.length(), 2);
        assert_eq!(history.current().expect("current").url, "http://a.test/new");
        assert_eq!(
            history.resolve_navigation("http://a.test/elsewhere"),
            ("http://a.test/elsewhere".to_owned(), false)
        );
        assert_eq!(
            history.resolve_navigation("http://a.test/new"),
            ("http://a.test/new".to_owned(), true)
        );
        assert_eq!(
            history.resolve_navigation("http://a.test/one"),
            ("http://a.test/new".to_owned(), true)
        );
    }

    #[test]
    fn reload_preserves_state_and_url() {
        let mut history = History::default();
        history.push_navigation("http://a.test/state");
        history.push("http://a.test/state?step=2", "{\"step\":2}");
        assert_eq!(
            history.resolve_navigation("http://a.test/state"),
            ("http://a.test/state?step=2".to_owned(), true)
        );
        history.reload_commit("http://a.test/state?step=2");
        assert_eq!(history.state(), "{\"step\":2}");
        assert_eq!(
            history.current().expect("current").url,
            "http://a.test/state?step=2"
        );
    }
}
