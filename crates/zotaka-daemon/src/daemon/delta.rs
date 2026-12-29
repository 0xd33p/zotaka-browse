use std::collections::BTreeMap;

use zotaka_protocol::{Delta, DeltaChange};

use crate::diagnostics::OBSERVE_REVISION_RETENTION;
use crate::session::{PageBaseline, Session};

const MAX_DELTA_ENTRIES: usize = 200;

#[derive(Debug, Clone)]
pub struct RevisionState {
    pub revision: u64,
    pub generation: u64,
    pub url: String,
    pub title: String,
    pub tree: TreeLines,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeLines {
    pub lines: Vec<String>,
    refs: BTreeMap<String, String>,
    texts: Vec<String>,
}

impl TreeLines {
    pub fn parse(tree: &str) -> Self {
        let mut parsed = Self::default();
        for line in tree.lines() {
            if line.trim().is_empty() {
                continue;
            }
            parsed.lines.push(line.to_owned());
            match ref_token(line) {
                Some(reference) => {
                    parsed.refs.insert(reference.to_owned(), line.to_owned());
                }
                None => parsed.texts.push(line.to_owned()),
            }
        }
        parsed
    }

    fn same_as(&self, other: &Self) -> bool {
        self.lines == other.lines
    }
}

pub fn record_observation(
    session: &mut Session,
    tree: &str,
    generation: u64,
    url: &str,
    title: &str,
    executed: bool,
) -> Delta {
    let parsed = TreeLines::parse(tree);
    let state_changed = match &session.baseline {
        Some(baseline) => {
            baseline.generation != generation
                || baseline.url != url
                || baseline.title != title
                || !baseline.tree.same_as(&parsed)
        }
        None => true,
    };
    let bumped = state_changed
        || executed
        || session.baseline.is_none()
        || !session.pending_events.is_empty();
    let revision = if bumped {
        session.revision + 1
    } else {
        session.revision
    };
    let delta = match &session.baseline {
        Some(baseline) if !state_changed => {
            let delta = Delta {
                revision,
                previous_revision: Some(baseline.revision),
                added: Vec::new(),
                removed: Vec::new(),
                changed: Vec::new(),
                truncated: false,
            };
            if bumped {
                let mut updated = baseline.clone();
                updated.revision = revision;
                session.baseline = Some(updated);
            }
            delta
        }
        Some(baseline) if baseline.generation == generation => {
            let (added, removed, changed, truncated) = diff_trees(&baseline.tree, &parsed);
            let delta = Delta {
                revision,
                previous_revision: Some(baseline.revision),
                added,
                removed,
                changed,
                truncated,
            };
            replace_baseline(session, &parsed, revision, generation, url, title);
            delta
        }
        Some(baseline) => {
            let (added, truncated) = capped(parsed.lines.clone());
            let delta = Delta {
                revision,
                previous_revision: Some(baseline.revision),
                added,
                removed: Vec::new(),
                changed: Vec::new(),
                truncated,
            };
            replace_baseline(session, &parsed, revision, generation, url, title);
            delta
        }
        None => {
            let (added, truncated) = capped(parsed.lines.clone());
            let delta = Delta {
                revision,
                previous_revision: None,
                added,
                removed: Vec::new(),
                changed: Vec::new(),
                truncated,
            };
            replace_baseline(session, &parsed, revision, generation, url, title);
            delta
        }
    };
    session.revision = revision;
    session.commit_pending_events(revision);
    if bumped && let Some(baseline) = &session.baseline {
        session.revision_history.push_back(RevisionState {
            revision,
            generation: baseline.generation,
            url: baseline.url.clone(),
            title: baseline.title.clone(),
            tree: baseline.tree.clone(),
        });
        while session.revision_history.len() > OBSERVE_REVISION_RETENTION {
            session.revision_history.pop_front();
        }
    }
    delta
}

pub fn delta_since(session: &Session, since: u64) -> Option<Delta> {
    if since == session.revision {
        return Some(Delta {
            revision: session.revision,
            previous_revision: Some(since),
            added: Vec::new(),
            removed: Vec::new(),
            changed: Vec::new(),
            truncated: false,
        });
    }
    let old = session
        .revision_history
        .iter()
        .find(|state| state.revision == since)?;
    let baseline = session.baseline.as_ref()?;
    let (added, removed, changed, truncated) = diff_trees(&old.tree, &baseline.tree);
    Some(Delta {
        revision: session.revision,
        previous_revision: Some(since),
        added,
        removed,
        changed,
        truncated,
    })
}

fn replace_baseline(
    session: &mut Session,
    tree: &TreeLines,
    revision: u64,
    generation: u64,
    url: &str,
    title: &str,
) {
    session.baseline = Some(PageBaseline {
        revision,
        generation,
        url: url.to_owned(),
        title: title.to_owned(),
        tree: tree.clone(),
    });
}

fn diff_trees(
    old: &TreeLines,
    new: &TreeLines,
) -> (Vec<String>, Vec<String>, Vec<DeltaChange>, bool) {
    let mut added = Vec::new();
    let mut changed = Vec::new();
    for line in &new.lines {
        if let Some(reference) = ref_token(line) {
            match old.refs.get(reference) {
                Some(before) => {
                    if before != line {
                        changed.push(DeltaChange {
                            reference: reference.to_owned(),
                            before: before.clone(),
                            after: line.clone(),
                        });
                    }
                }
                None => added.push(line.clone()),
            }
        }
    }
    let mut removed = Vec::new();
    for line in &old.lines {
        if let Some(reference) = ref_token(line)
            && !new.refs.contains_key(reference)
        {
            removed.push(line.clone());
        }
    }
    let old_texts = count_texts(&old.texts);
    let new_texts = count_texts(&new.texts);
    let mut seen_new: BTreeMap<&str, usize> = BTreeMap::new();
    for line in &new.texts {
        let occurrence = seen_new.entry(line.as_str()).or_insert(0);
        *occurrence += 1;
        if *occurrence > old_texts.get(line.as_str()).copied().unwrap_or(0) {
            added.push(line.clone());
        }
    }
    let mut seen_old: BTreeMap<&str, usize> = BTreeMap::new();
    for line in &old.texts {
        let occurrence = seen_old.entry(line.as_str()).or_insert(0);
        *occurrence += 1;
        if *occurrence > new_texts.get(line.as_str()).copied().unwrap_or(0) {
            removed.push(line.clone());
        }
    }
    let (added, added_cut) = capped(added);
    let (removed, removed_cut) = capped(removed);
    let changed_len = changed.len();
    let (changed, changed_cut) = cap_changes(changed);
    (
        added,
        removed,
        changed,
        added_cut || removed_cut || changed_cut || changed_len > MAX_DELTA_ENTRIES,
    )
}

fn count_texts(texts: &[String]) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for text in texts {
        *counts.entry(text.as_str()).or_insert(0) += 1;
    }
    counts
}

fn capped(mut lines: Vec<String>) -> (Vec<String>, bool) {
    let truncated = lines.len() > MAX_DELTA_ENTRIES;
    lines.truncate(MAX_DELTA_ENTRIES);
    (lines, truncated)
}

fn cap_changes(mut changes: Vec<DeltaChange>) -> (Vec<DeltaChange>, bool) {
    let truncated = changes.len() > MAX_DELTA_ENTRIES;
    changes.truncate(MAX_DELTA_ENTRIES);
    (changes, truncated)
}

fn ref_token(line: &str) -> Option<&str> {
    let start = line.find("[ref=")? + 5;
    let rest = &line[start..];
    let end = rest.find(']')?;
    let token = &rest[..end];
    (!token.is_empty()).then_some(token)
}
