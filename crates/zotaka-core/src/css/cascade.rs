use std::collections::BTreeMap;

use super::parse::{Declaration, Rule};
use super::selector::Matcher;
use super::style::ComputedStyle;
use super::vars::substitute_vars;
use crate::dom::{Dom, NodeId};

pub const INLINE_SPECIFICITY: u32 = 1 << 30;
const UA_ORDER: u32 = 0;
const CUSTOM_ATTEMPTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Priority {
    pub important: bool,
    pub specificity: u32,
    pub order: u32,
    pub sequence: u32,
}

pub struct Winner {
    pub priority: Priority,
    pub declaration: Declaration,
}

pub fn collect_winners(
    dom: &Dom,
    id: NodeId,
    rules: &[Rule],
    matcher: &mut Matcher,
) -> BTreeMap<String, Winner> {
    let mut winners = BTreeMap::new();
    let local = dom.local_name(id).unwrap_or_default();
    for (name, value) in super::ua::declarations(&local) {
        insert(
            &mut winners,
            Declaration {
                name: name.to_owned(),
                value: value.to_owned(),
                important: false,
                sequence: 0,
            },
            Priority {
                important: false,
                specificity: 0,
                order: UA_ORDER,
                sequence: 0,
            },
        );
    }
    for rule in rules {
        let specificity = matching_specificity(dom, id, rule, matcher);
        let Some(specificity) = specificity else {
            continue;
        };
        for declaration in &rule.declarations {
            insert(
                &mut winners,
                declaration.clone(),
                Priority {
                    important: declaration.important,
                    specificity,
                    order: rule.order,
                    sequence: declaration.sequence,
                },
            );
        }
    }
    if let Some(inline) = dom.attribute(id, "style") {
        for declaration in super::parse::parse_declarations(&inline) {
            insert(
                &mut winners,
                Declaration {
                    important: declaration.important,
                    ..declaration
                },
                Priority {
                    important: declaration.important,
                    specificity: INLINE_SPECIFICITY,
                    order: u32::MAX - 1,
                    sequence: declaration.sequence,
                },
            );
        }
    }
    winners
}

fn matching_specificity(dom: &Dom, id: NodeId, rule: &Rule, matcher: &mut Matcher) -> Option<u32> {
    rule.selectors
        .slice()
        .iter()
        .filter(|selector| matcher.matches(dom, id, selector))
        .map(|selector| selector.specificity())
        .max()
}

fn insert(winners: &mut BTreeMap<String, Winner>, declaration: Declaration, priority: Priority) {
    let replace = winners
        .get(&declaration.name)
        .is_none_or(|existing| priority >= existing.priority);
    if replace {
        winners.insert(
            declaration.name.clone(),
            Winner {
                priority,
                declaration,
            },
        );
    }
}

pub fn ordered_winners(winners: &BTreeMap<String, Winner>) -> Vec<&Winner> {
    let mut ordered: Vec<&Winner> = winners.values().collect();
    ordered.sort_by_key(|winner| winner.priority);
    ordered
}

pub fn resolve_custom_properties(
    winners: &BTreeMap<String, Winner>,
    inherited: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut map = inherited.clone();
    for (name, winner) in winners {
        if name.starts_with("--") {
            map.insert(name.clone(), winner.declaration.value.clone());
        }
    }
    for _ in 0..CUSTOM_ATTEMPTS {
        let mut changed = false;
        let keys: Vec<String> = map.keys().cloned().collect();
        for key in keys {
            let Some(value) = map.get(&key).cloned() else {
                continue;
            };
            if !value.contains("var(") {
                continue;
            }
            if let Some(resolved) = substitute_vars(&value, &map, 0)
                && resolved != value
            {
                map.insert(key, resolved);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    map.retain(|_, value| !value.contains("var("));
    map
}

pub fn computed_custom(
    style: &mut ComputedStyle,
    inherited: &BTreeMap<String, String>,
    winners: &BTreeMap<String, Winner>,
) {
    let map = resolve_custom_properties(winners, inherited);
    style.custom = map;
}

pub fn winner_value(
    winners: &BTreeMap<String, Winner>,
    name: &str,
    custom: &BTreeMap<String, String>,
) -> Option<String> {
    let winner = winners.get(name)?;
    substitute_vars(&winner.declaration.value, custom, 0)
}
