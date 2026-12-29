use std::fmt;

use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::context::MatchingContext;
use selectors::{Element, OpaqueElement};

use super::{CssAtom, CssSelectorImpl, NeverPseudoClass, NeverPseudoElement};
use crate::dom::{Dom, NodeId};

#[derive(Clone, Copy)]
pub struct CssElement<'a> {
    dom: &'a Dom,
    id: NodeId,
}

impl fmt::Debug for CssElement<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CssElement")
            .field("id", &self.id)
            .finish()
    }
}

impl<'a> CssElement<'a> {
    pub fn new(dom: &'a Dom, id: NodeId) -> Self {
        Self { dom, id }
    }

    fn element_parent(self) -> Option<Self> {
        let mut current = self.dom.parent(self.id);
        while let Some(id) = current {
            if self.dom.is_element(id) {
                return Some(Self { dom: self.dom, id });
            }
            current = self.dom.parent(id);
        }
        None
    }

    fn element_siblings(self) -> Vec<NodeId> {
        let Some(parent) = self.dom.parent(self.id) else {
            return Vec::new();
        };
        self.dom
            .children(parent)
            .into_iter()
            .filter(|child| self.dom.is_element(*child))
            .collect()
    }
}

impl Element for CssElement<'_> {
    type Impl = CssSelectorImpl;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.dom.node_ref(self.id))
    }

    fn parent_element(&self) -> Option<Self> {
        self.element_parent()
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        let siblings = self.element_siblings();
        let index = siblings.iter().position(|id| *id == self.id)?;
        index.checked_sub(1).map(|previous| Self {
            dom: self.dom,
            id: siblings[previous],
        })
    }

    fn next_sibling_element(&self) -> Option<Self> {
        let siblings = self.element_siblings();
        let index = siblings.iter().position(|id| *id == self.id)?;
        siblings.get(index + 1).map(|next| Self {
            dom: self.dom,
            id: *next,
        })
    }

    fn first_element_child(&self) -> Option<Self> {
        self.dom
            .children(self.id)
            .into_iter()
            .find(|child| self.dom.is_element(*child))
            .map(|id| Self { dom: self.dom, id })
    }

    fn is_html_element_in_html_document(&self) -> bool {
        true
    }

    fn has_local_name(&self, local_name: &str) -> bool {
        self.dom
            .local_name(self.id)
            .is_some_and(|name| name.eq_ignore_ascii_case(local_name))
    }

    fn has_namespace(&self, namespace: &str) -> bool {
        namespace.is_empty()
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.dom.local_name(self.id) == other.dom.local_name(other.id)
    }

    fn attr_matches(
        &self,
        namespace: &NamespaceConstraint<&CssAtom>,
        local_name: &CssAtom,
        operation: &AttrSelectorOperation<&CssAtom>,
    ) -> bool {
        if let NamespaceConstraint::Specific(url) = namespace
            && !url.as_str().is_empty()
        {
            return false;
        }
        let Some(value) = self.dom.attribute(self.id, local_name.as_str()) else {
            return false;
        };
        operation.eval_str(&value)
    }

    fn match_non_ts_pseudo_class(
        &self,
        _pseudo_class: &NeverPseudoClass,
        _context: &mut MatchingContext<CssSelectorImpl>,
    ) -> bool {
        false
    }

    fn match_pseudo_element(
        &self,
        _pseudo_element: &NeverPseudoElement,
        _context: &mut MatchingContext<CssSelectorImpl>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, _flags: selectors::matching::ElementSelectorFlags) {}

    fn is_link(&self) -> bool {
        self.has_local_name("a") && self.dom.has_attribute(self.id, "href")
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &CssAtom, case_sensitivity: CaseSensitivity) -> bool {
        self.dom
            .attribute(self.id, "id")
            .is_some_and(|value| case_sensitivity.eq(value.as_bytes(), id.as_str().as_bytes()))
    }

    fn has_class(&self, name: &CssAtom, case_sensitivity: CaseSensitivity) -> bool {
        self.dom.attribute(self.id, "class").is_some_and(|classes| {
            classes
                .split_whitespace()
                .any(|class| case_sensitivity.eq(class.as_bytes(), name.as_str().as_bytes()))
        })
    }

    fn has_custom_state(&self, _name: &CssAtom) -> bool {
        false
    }

    fn imported_part(&self, _name: &CssAtom) -> Option<CssAtom> {
        None
    }

    fn is_part(&self, _name: &CssAtom) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        self.dom.children(self.id).into_iter().all(|child| {
            if self.dom.is_element(child) {
                false
            } else {
                self.dom.text_of(child).is_none_or(|text| text.is_empty())
            }
        })
    }

    fn is_root(&self) -> bool {
        self.element_parent().is_none()
    }

    fn add_element_unique_hashes(&self, _filter: &mut selectors::bloom::BloomFilter) -> bool {
        false
    }
}
