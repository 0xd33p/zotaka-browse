use super::{Dom, NodeId};

impl Dom {
    pub fn query_selector(&self, root: NodeId, selector: &str) -> Result<Option<NodeId>, String> {
        let mut matches = self.query_selector_all(root, selector)?;
        Ok((!matches.is_empty()).then(|| matches.remove(0)))
    }

    pub fn query_selector_all(&self, root: NodeId, selector: &str) -> Result<Vec<NodeId>, String> {
        if !self.has_node(root) {
            return Ok(Vec::new());
        }
        let parsed = crate::css::selector::parse_query(selector)?;
        let mut matcher = crate::css::selector::Matcher::new();
        let mut found = Vec::new();
        let mut stack: Vec<NodeId> = self.children(root).into_iter().rev().collect();
        while let Some(id) = stack.pop() {
            if self.is_element(id) {
                if parsed
                    .iter()
                    .any(|selector| matcher.matches(self, id, selector))
                {
                    found.push(id);
                }
                stack.extend(self.children(id).into_iter().rev());
            }
        }
        Ok(found)
    }
}
