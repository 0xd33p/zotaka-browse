use std::collections::HashMap;

use crate::dom::NodeId;

pub(crate) struct Refs {
    map: HashMap<NodeId, u64>,
    next: u64,
}

impl Refs {
    pub(crate) fn new() -> Self {
        Self {
            map: HashMap::new(),
            next: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.map.clear();
    }

    pub(crate) fn reseed(&mut self, floor: u64) {
        if floor > self.next {
            self.next = floor;
        }
    }

    pub(crate) fn next(&self) -> u64 {
        self.next
    }

    pub(crate) fn assign(&mut self, node: NodeId) -> u64 {
        if let Some(existing) = self.map.get(&node) {
            return *existing;
        }
        self.next += 1;
        let number = self.next;
        self.map.insert(node, number);
        number
    }

    pub(crate) fn node_for(&self, number: u64) -> Option<NodeId> {
        self.map
            .iter()
            .find_map(|(node, value)| (*value == number).then_some(*node))
    }
}
