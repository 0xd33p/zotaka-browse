use std::borrow::Borrow;
use std::fmt;

use cssparser::{ParseError, Parser, ToCss};
use precomputed_hash::PrecomputedHash;
use selectors::context::{
    MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode,
    SelectorCaches,
};
use selectors::matching::matches_selector;
use selectors::parser::{
    NonTSPseudoClass, ParseRelative, Parser as SelectorParser, PseudoElement, Selector,
    SelectorImpl, SelectorList, SelectorParseErrorKind,
};
use selectors::visitor::SelectorVisitor;

use crate::dom::{Dom, NodeId};

mod element;
use element::CssElement;

#[derive(Clone, Debug, Eq, PartialEq, Hash, Default)]
pub struct CssAtom(pub String);

impl CssAtom {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for CssAtom {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl Borrow<str> for CssAtom {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for CssAtom {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl PrecomputedHash for CssAtom {
    fn precomputed_hash(&self) -> u32 {
        let mut hash = 2_166_136_261u32;
        for byte in self.0.as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(16_777_619);
        }
        hash
    }
}

impl ToCss for CssAtom {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        dest.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NeverPseudoClass;

impl ToCss for NeverPseudoClass {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        dest.write_str("never")
    }
}

impl NonTSPseudoClass for NeverPseudoClass {
    fn is_active_or_hover(&self) -> bool {
        false
    }

    fn is_user_action_state(&self) -> bool {
        false
    }

    fn visit<V>(&self, _visitor: &mut V) -> bool
    where
        V: SelectorVisitor,
        <V as SelectorVisitor>::Impl: SelectorImpl<NonTSPseudoClass = Self>,
    {
        true
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NeverPseudoElement {}

impl ToCss for NeverPseudoElement {
    fn to_css<W>(&self, _dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        match *self {}
    }
}

impl PseudoElement for NeverPseudoElement {}

#[derive(Clone, Copy, Debug, Default)]
pub struct CssSelectorImpl;

impl SelectorImpl for CssSelectorImpl {
    type ExtraMatchingData<'a> = ();
    type AttrValue = CssAtom;
    type Identifier = CssAtom;
    type LocalName = CssAtom;
    type NamespaceUrl = CssAtom;
    type NamespacePrefix = CssAtom;
    type BorrowedNamespaceUrl = str;
    type BorrowedLocalName = str;
    type NonTSPseudoClass = NeverPseudoClass;
    type PseudoElement = NeverPseudoElement;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CssSelectorParser;

impl<'i> SelectorParser<'i> for CssSelectorParser {
    type Impl = CssSelectorImpl;
    type Error = SelectorParseErrorKind;
}

pub fn parse_selector_list<'i>(
    input: &mut Parser<'i>,
) -> Result<SelectorList<CssSelectorImpl>, ParseError<SelectorParseErrorKind>> {
    SelectorList::parse(&CssSelectorParser, input, ParseRelative::No)
}

pub struct Matcher {
    caches: SelectorCaches,
}

impl Matcher {
    pub fn new() -> Self {
        Self {
            caches: SelectorCaches::default(),
        }
    }

    pub fn matches(&mut self, dom: &Dom, id: NodeId, selector: &Selector<CssSelectorImpl>) -> bool {
        let mut context = MatchingContext::new(
            MatchingMode::Normal,
            None,
            &mut self.caches,
            QuirksMode::NoQuirks,
            NeedsSelectorFlags::No,
            MatchingForInvalidation::No,
        );
        matches_selector(selector, 0, None, CssElement::new(dom, id), &mut context)
    }
}

impl Default for Matcher {
    fn default() -> Self {
        Self::new()
    }
}

pub fn parse_query(selector: &str) -> Result<Vec<Selector<CssSelectorImpl>>, String> {
    let mut input = Parser::new(selector);
    let list = parse_selector_list(&mut input).map_err(|_| "invalid selector".to_owned())?;
    input
        .expect_exhausted()
        .map_err(|_| "invalid selector".to_owned())?;
    Ok(list.slice().to_vec())
}
