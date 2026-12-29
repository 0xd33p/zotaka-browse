mod style;
mod text;
mod tree;

use std::collections::{BTreeMap, HashMap};

pub(crate) use text::{FONT_DATA, TextEngine, TextLayout};

use taffy::AvailableSpace;
use taffy::geometry::Size;

use crate::css::style::StyleMap;
use crate::css::{VIEWPORT_HEIGHT, VIEWPORT_WIDTH};
use crate::dom::{Dom, NodeId};

use tree::{BuiltTree, NodeContext};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub style_node: NodeId,
    pub text: String,
    pub layout: LayoutBox,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutMap {
    pub boxes: BTreeMap<NodeId, LayoutBox>,
    pub text: BTreeMap<NodeId, TextLayout>,
    pub text_runs: Vec<TextRun>,
}

pub fn compute_layout(dom: &Dom, styles: &StyleMap, engine: &mut TextEngine) -> LayoutMap {
    let Some(mut built) = tree::build(dom, styles) else {
        return LayoutMap::default();
    };
    if let Some(root_style) = styles.get(&root_dom_id(dom, &built)) {
        let style = tree::root_style(root_style);
        let _ = built.tree.set_style(built.root, style);
    }
    let _ = built.tree.compute_layout_with_measure(
        built.root,
        Size {
            width: AvailableSpace::Definite(VIEWPORT_WIDTH),
            height: AvailableSpace::Definite(VIEWPORT_HEIGHT),
        },
        |inputs, _node_id, node_context, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| measure(known, available, node_context, engine, styles),
            )
        },
    );
    collect_boxes(&built, styles, engine)
}

fn root_dom_id(dom: &Dom, built: &BuiltTree) -> NodeId {
    for (dom_id, taffy_id) in &built.element_nodes {
        if *taffy_id == built.root {
            return *dom_id;
        }
    }
    dom.document()
}

fn measure(
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    node_context: Option<&mut NodeContext>,
    engine: &mut TextEngine,
    styles: &StyleMap,
) -> Size<f32> {
    let Some(text_context) = node_context else {
        return Size::ZERO;
    };
    let Some(style) = styles.get(&text_context.style_node) else {
        return Size::ZERO;
    };
    let max_width = known.width.or(match available.width {
        AvailableSpace::Definite(width) => Some(width),
        AvailableSpace::MinContent => Some(1.0),
        AvailableSpace::MaxContent => None,
    });
    let layout = engine.layout(&text_context.text, style, max_width);
    let width = known.width.unwrap_or(layout.width);
    let height = known.height.unwrap_or(layout.height);
    Size { width, height }
}

fn collect_boxes(built: &BuiltTree, styles: &StyleMap, engine: &mut TextEngine) -> LayoutMap {
    let mut map = LayoutMap::default();
    let mut element_by_taffy = HashMap::new();
    for (dom_id, taffy_id) in &built.element_nodes {
        element_by_taffy.insert(*taffy_id, *dom_id);
    }
    let mut taffy_boxes = HashMap::new();
    walk(
        &built.tree,
        built.root,
        0.0,
        0.0,
        &element_by_taffy,
        &mut taffy_boxes,
        &mut map,
    );
    for leaf in &built.text_leaves {
        let Some(box_) = taffy_boxes.get(&leaf.taffy_node).copied() else {
            continue;
        };
        let Some(style) = styles.get(&leaf.style_node) else {
            continue;
        };
        let max_width = (box_.width > 0.0).then_some(box_.width);
        let layout = engine.layout(&leaf.text, style, max_width);
        map.text_runs.push(TextRun {
            style_node: leaf.style_node,
            text: leaf.text.clone(),
            layout: box_,
        });
        for node in &leaf.mapped_nodes {
            map.boxes.insert(*node, box_);
            map.text.insert(*node, layout.clone());
        }
    }
    map
}

fn walk(
    tree: &taffy::TaffyTree<NodeContext>,
    node: taffy::NodeId,
    parent_x: f32,
    parent_y: f32,
    element_by_taffy: &HashMap<taffy::NodeId, NodeId>,
    taffy_boxes: &mut HashMap<taffy::NodeId, LayoutBox>,
    map: &mut LayoutMap,
) {
    let Ok(layout) = tree.layout(node) else {
        return;
    };
    let x = parent_x + layout.location.x;
    let y = parent_y + layout.location.y;
    let box_ = LayoutBox {
        x,
        y,
        width: layout.size.width,
        height: layout.size.height,
    };
    taffy_boxes.insert(node, box_);
    if let Some(dom_id) = element_by_taffy.get(&node) {
        map.boxes.insert(*dom_id, box_);
    }
    if let Ok(children) = tree.children(node) {
        for child in children {
            walk(tree, child, x, y, element_by_taffy, taffy_boxes, map);
        }
    }
}
