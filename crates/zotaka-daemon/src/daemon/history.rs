use zotaka_protocol::Delta;

use super::delta::{TreeLines, diff_trees};
use crate::diagnostics::OBSERVE_REVISION_RETENTION;
use crate::session::Session;

#[derive(Debug, Clone)]
pub struct RevisionState {
    pub revision: u64,
    pub generation: u64,
    pub url: String,
    pub title: String,
    pub tree: TreeLines,
}

pub fn remember_revision(session: &mut Session, revision: u64, bumped: bool) {
    if !bumped {
        return;
    }
    let Some(baseline) = &session.baseline else {
        return;
    };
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
    let baseline = session.baseline.as_ref()?;
    let empty = TreeLines::default();
    let old_tree = if since == 0 {
        &empty
    } else {
        &session
            .revision_history
            .iter()
            .find(|state| state.revision == since)?
            .tree
    };
    let (added, removed, changed, truncated) = diff_trees(old_tree, &baseline.tree);
    Some(Delta {
        revision: session.revision,
        previous_revision: Some(since),
        added,
        removed,
        changed,
        truncated,
    })
}
