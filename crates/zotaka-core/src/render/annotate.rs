use tiny_skia::Pixmap;
use zotaka_protocol::{ScreenshotAnnotation, ScreenshotBox};

use super::fill_rect;
use super::text::draw_label;
use crate::css::StyleMap;
use crate::css::style::Display;
use crate::dom::{Dom, NodeId};
use crate::layout::LayoutMap;
use crate::refs::Refs;
use crate::snapshot::roles::RoleKind;
use crate::snapshot::{compact_name, roles};

const BADGE_BACKGROUND: [u8; 4] = [211, 47, 47, 255];
const BADGE_TEXT: [u8; 4] = [255, 255, 255, 255];
const BADGE_HEIGHT: f32 = 16.0;

struct Target {
    node: NodeId,
    role: &'static str,
    name: String,
    bounds: ScreenshotBox,
}

pub(super) fn label_interactive(
    canvas: &mut Pixmap,
    dom: &Dom,
    styles: &StyleMap,
    layout: &LayoutMap,
    refs: &mut Refs,
) -> Vec<ScreenshotAnnotation> {
    let mut targets = Vec::new();
    collect(dom, dom.document(), styles, layout, &mut targets);
    let max_width = canvas.width() as f32;
    let max_height = canvas.height() as f32;
    let mut annotations = Vec::with_capacity(targets.len());
    for target in targets {
        let number = annotations.len() as u32 + 1;
        let ref_number = refs.assign(target.node);
        let label = number.to_string();
        let width = 9.0 + label.len() as f32 * 7.0;
        let x = target.bounds.x.clamp(0.0, (max_width - width).max(0.0));
        let y = target
            .bounds
            .y
            .clamp(0.0, (max_height - BADGE_HEIGHT).max(0.0));
        fill_rect(canvas, x, y, width, BADGE_HEIGHT, BADGE_BACKGROUND);
        draw_label(canvas, &label, x + 4.0, y + 12.0, 12.0, BADGE_TEXT);
        annotations.push(ScreenshotAnnotation {
            number,
            reference: format!("e{ref_number}"),
            role: target.role.to_owned(),
            name: target.name,
            bounds: target.bounds,
        });
    }
    annotations
}

fn collect(
    dom: &Dom,
    node: NodeId,
    styles: &StyleMap,
    layout: &LayoutMap,
    targets: &mut Vec<Target>,
) {
    if dom.is_element(node) {
        if styles
            .get(&node)
            .is_some_and(|style| style.display == Display::None)
        {
            return;
        }
        let info = roles::classify(dom, node);
        if info.kind == RoleKind::Skip {
            return;
        }
        if roles::is_interactive(info.role)
            && let Some(bounds) = layout.boxes.get(&node).copied()
            && bounds.width > 0.0
            && bounds.height > 0.0
        {
            let name = compact_name(&roles::accessible_name(dom, node, info.role));
            targets.push(Target {
                node,
                role: info.role,
                name,
                bounds: ScreenshotBox {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: bounds.height,
                },
            });
        }
    }
    for child in dom.children(node) {
        if dom.is_element(child) {
            collect(dom, child, styles, layout, targets);
        }
    }
}
