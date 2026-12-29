use taffy::TaffyTree;
use taffy::style::Style;
use taffy::style_helpers::{FromPercent, TaffyAuto};

use super::style::{taffy_style, text_leaf_style};
use crate::css::style::{ComputedStyle, Display, StyleMap};
use crate::dom::{Dom, NodeId};

pub struct NodeContext {
    pub text: String,
    pub style_node: NodeId,
}

pub struct TextLeaf {
    pub taffy_node: taffy::NodeId,
    pub text: String,
    pub style_node: NodeId,
    pub mapped_nodes: Vec<NodeId>,
}

pub struct BuiltTree {
    pub tree: TaffyTree<NodeContext>,
    pub root: taffy::NodeId,
    pub element_nodes: Vec<(NodeId, taffy::NodeId)>,
    pub text_leaves: Vec<TextLeaf>,
}

pub fn build(dom: &Dom, styles: &StyleMap) -> Option<BuiltTree> {
    let root_element = dom
        .children(dom.document())
        .into_iter()
        .find(|child| dom.is_element(*child))?;
    let mut built = BuiltTree {
        tree: TaffyTree::new(),
        root: taffy::NodeId::from(0u64),
        element_nodes: Vec::new(),
        text_leaves: Vec::new(),
    };
    let root = build_element(dom, root_element, styles, &mut built)?;
    built.root = root;
    Some(built)
}

fn build_element(
    dom: &Dom,
    id: NodeId,
    styles: &StyleMap,
    built: &mut BuiltTree,
) -> Option<taffy::NodeId> {
    let style = styles.get(&id)?;
    if style.display == Display::None {
        return None;
    }
    let flex_or_grid = matches!(style.display, Display::Flex | Display::Grid);
    let mut children = Vec::new();
    let mut inline_text = String::new();
    let mut inline_nodes = Vec::new();
    for child in dom.children(id) {
        if let Some(text) = dom.text_of(child) {
            if flex_or_grid {
                if let Some(node) = text_leaf(&text, vec![child], id, styles, built) {
                    children.push(node);
                }
            } else {
                inline_text.push_str(&text);
                inline_nodes.push(child);
            }
            continue;
        }
        if !dom.is_element(child) {
            continue;
        }
        let Some(child_style) = styles.get(&child) else {
            continue;
        };
        if child_style.display == Display::None {
            continue;
        }
        let block_like =
            child_style.display.is_block_level() || child_style.display == Display::InlineBlock;
        if flex_or_grid || block_like {
            flush_inline(
                &mut inline_text,
                &mut inline_nodes,
                id,
                styles,
                built,
                &mut children,
            );
            if let Some(node) = build_element(dom, child, styles, built) {
                children.push(node);
            }
        } else {
            collect_inline(dom, child, styles, &mut inline_nodes, &mut inline_text);
        }
    }
    flush_inline(
        &mut inline_text,
        &mut inline_nodes,
        id,
        styles,
        built,
        &mut children,
    );
    let layout = if children.is_empty() {
        built.tree.new_leaf(taffy_style(style)).ok()?
    } else {
        built
            .tree
            .new_with_children(taffy_style(style), &children)
            .ok()?
    };
    built.element_nodes.push((id, layout));
    Some(layout)
}

fn flush_inline(
    text: &mut String,
    nodes: &mut Vec<NodeId>,
    style_node: NodeId,
    styles: &StyleMap,
    built: &mut BuiltTree,
    children: &mut Vec<taffy::NodeId>,
) {
    if text.trim().is_empty() {
        text.clear();
        nodes.clear();
        return;
    }
    let taken = std::mem::take(text);
    let mapped = std::mem::take(nodes);
    if let Some(node) = text_leaf(&taken, mapped, style_node, styles, built) {
        children.push(node);
    }
}

fn text_leaf(
    raw: &str,
    mapped_nodes: Vec<NodeId>,
    style_node: NodeId,
    _styles: &StyleMap,
    built: &mut BuiltTree,
) -> Option<taffy::NodeId> {
    let text = collapse(raw);
    if text.is_empty() {
        return None;
    }
    let context = NodeContext {
        text: text.clone(),
        style_node,
    };
    let node = built
        .tree
        .new_leaf_with_context(text_leaf_style(), context)
        .ok()?;
    built.text_leaves.push(TextLeaf {
        taffy_node: node,
        text,
        style_node,
        mapped_nodes,
    });
    Some(node)
}

fn collect_inline(
    dom: &Dom,
    id: NodeId,
    styles: &StyleMap,
    mapped: &mut Vec<NodeId>,
    text: &mut String,
) {
    if let Some(node_text) = dom.text_of(id) {
        text.push_str(&node_text);
        mapped.push(id);
        return;
    }
    let local = dom.local_name(id).unwrap_or_default();
    if matches!(
        local.as_str(),
        "script" | "style" | "template" | "noscript" | "head" | "title" | "meta" | "link"
    ) {
        return;
    }
    if styles
        .get(&id)
        .is_some_and(|style| style.display == Display::None)
    {
        return;
    }
    mapped.push(id);
    for child in dom.children(id) {
        collect_inline(dom, child, styles, mapped, text);
    }
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn root_style(style: &ComputedStyle) -> Style {
    let mut result = taffy_style(style);
    if result.size.width == taffy::style::Dimension::AUTO {
        result.size.width = taffy::style::Dimension::from_percent(1.0);
    }
    result
}
