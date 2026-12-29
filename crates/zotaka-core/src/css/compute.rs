use super::apply::{ApplyContext, apply_property, font_size_from_raw};
use super::cascade::{collect_winners, computed_custom, winner_value};
use super::parse::{Rule, parse_stylesheet};
use super::selector::Matcher;
use super::style::{ComputedStyle, StyleMap};
use crate::dom::{Dom, NodeId};

pub const VIEWPORT_WIDTH: f32 = 1280.0;
pub const VIEWPORT_HEIGHT: f32 = 800.0;

pub fn compute_styles(dom: &Dom) -> StyleMap {
    let sheet = collect_stylesheets(dom);
    let mut matcher = Matcher::new();
    let mut styles = StyleMap::new();
    let initial = ComputedStyle::initial();
    walk(
        dom,
        dom.document(),
        &initial,
        16.0,
        &sheet.rules,
        &mut matcher,
        &mut styles,
    );
    styles
}

fn collect_stylesheets(dom: &Dom) -> super::parse::Stylesheet {
    let mut css = Vec::new();
    collect_style_text(dom, dom.document(), &mut css);
    let mut rules = Vec::new();
    let mut order = 1u32;
    for text in css {
        let sheet = parse_stylesheet(&text, &mut order);
        rules.extend(sheet.rules);
    }
    super::parse::Stylesheet { rules }
}

fn collect_style_text(dom: &Dom, id: NodeId, output: &mut Vec<String>) {
    if dom.local_name(id).as_deref() == Some("style") {
        output.push(dom.raw_text(id));
        return;
    }
    if !dom.is_element(id) && id != dom.document() {
        return;
    }
    for child in dom.children(id) {
        collect_style_text(dom, child, output);
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(
    dom: &Dom,
    id: NodeId,
    parent: &ComputedStyle,
    root_font_size: f32,
    rules: &[Rule],
    matcher: &mut Matcher,
    styles: &mut StyleMap,
) {
    if !dom.is_element(id) {
        for child in dom.children(id) {
            walk(dom, child, parent, root_font_size, rules, matcher, styles);
        }
        return;
    }
    let style = compute_element(dom, id, parent, root_font_size, rules, matcher);
    let child_root = if dom.local_name(id).as_deref() == Some("html") {
        style.font_size
    } else {
        root_font_size
    };
    for child in dom.children(id) {
        walk(dom, child, &style, child_root, rules, matcher, styles);
    }
    styles.insert(id, style);
}

fn compute_element(
    dom: &Dom,
    id: NodeId,
    parent: &ComputedStyle,
    root_font_size: f32,
    rules: &[Rule],
    matcher: &mut Matcher,
) -> ComputedStyle {
    let local = dom.local_name(id).unwrap_or_default();
    let is_html = local == "html";
    let mut style = ComputedStyle::inherited_from(parent);
    let winners = collect_winners(dom, id, rules, matcher);
    computed_custom(&mut style, &parent.custom, &winners);
    let font_root = if is_html { 16.0 } else { root_font_size };
    if let Some(raw) = winner_value(&winners, "font-size", &style.custom)
        && let Some(size) = font_size_from_raw(
            &raw,
            parent.font_size,
            font_root,
            VIEWPORT_WIDTH,
            VIEWPORT_HEIGHT,
        )
    {
        style.font_size = size;
    }
    let effective_root = if is_html {
        style.font_size
    } else {
        root_font_size
    };
    let context = ApplyContext {
        font_size: style.font_size,
        root_font_size: effective_root,
        viewport_width: VIEWPORT_WIDTH,
        viewport_height: VIEWPORT_HEIGHT,
    };
    for winner in super::cascade::ordered_winners(&winners) {
        let name = &winner.declaration.name;
        if name == "font-size" || name.starts_with("--") {
            continue;
        }
        apply(&mut style, name, &winner.declaration.value, &context);
    }
    style
}

fn apply(style: &mut ComputedStyle, name: &str, raw: &str, context: &ApplyContext) {
    let Some(value) = super::vars::substitute_vars(raw, &style.custom, 0) else {
        return;
    };
    apply_property(style, name, &value, context);
}
