mod classify;
mod name;

use crate::dom::{Dom, NodeId};

pub(crate) use classify::{classify, has_structured_child, is_interactive};
pub(crate) use name::accessible_name;

fn non_empty_attribute(dom: &Dom, id: NodeId, name: &str) -> Option<String> {
    dom.attribute(id, name)
        .filter(|value| !value.trim().is_empty())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoleKind {
    Leaf,
    TextContainer,
    Container,
    Transparent,
    Label,
    Skip,
}

#[derive(Debug, Clone)]
pub(crate) struct RoleInfo {
    pub(crate) role: &'static str,
    pub(crate) kind: RoleKind,
    pub(crate) level: Option<u32>,
}

impl RoleInfo {
    pub(super) fn new(role: &'static str, kind: RoleKind) -> Self {
        Self {
            role,
            kind,
            level: None,
        }
    }

    pub(super) fn heading(level: u32) -> Self {
        Self {
            role: "heading",
            kind: RoleKind::Leaf,
            level: Some(level),
        }
    }

    pub(super) fn skip() -> Self {
        Self::new("", RoleKind::Skip)
    }

    pub(super) fn transparent() -> Self {
        Self::new("", RoleKind::Transparent)
    }
}
