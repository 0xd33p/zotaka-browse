use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, parse_document};

use super::Dom;
use super::arena::DomArena;

pub fn parse_html(html: &str) -> Dom {
    let parser = parse_document(DomArena::new(), ParseOpts::default());
    parser.one(html)
}
