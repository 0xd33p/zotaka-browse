use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, Delimiter, ParseError, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, parse_important,
};
use selectors::parser::{SelectorList, SelectorParseErrorKind};

use super::selector::{CssSelectorImpl, parse_selector_list};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub value: String,
    pub important: bool,
    pub sequence: u32,
}

#[derive(Debug)]
pub struct Rule {
    pub selectors: SelectorList<CssSelectorImpl>,
    pub declarations: Vec<Declaration>,
    pub order: u32,
}

#[derive(Debug, Default)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

pub fn parse_stylesheet(css: &str, order: &mut u32) -> Stylesheet {
    let mut input = Parser::new(css);
    let mut parser = StylesheetRuleParser;
    let mut sheet = Stylesheet::default();
    let iteration = StyleSheetParser::new(&mut input, &mut parser);
    for item in iteration {
        let Ok(parsed) = item else {
            continue;
        };
        match parsed {
            Parsed::Style(mut rule) => {
                rule.order = *order;
                *order += 1;
                sheet.rules.push(rule);
            }
            Parsed::AtRule => {}
        }
    }
    sheet
}

pub fn parse_declarations(css: &str) -> Vec<Declaration> {
    let mut input = Parser::new(css);
    let mut collector = DeclarationCollector::default();
    RuleBodyParser::new(&mut input, &mut collector)
        .filter_map(Result::ok)
        .collect()
}

enum Parsed {
    Style(Rule),
    AtRule,
}

struct StylesheetRuleParser;

impl<'i> QualifiedRuleParser<'i> for StylesheetRuleParser {
    type Prelude = SelectorList<CssSelectorImpl>;
    type QualifiedRule = Parsed;
    type Error = SelectorParseErrorKind;

    fn parse_prelude(
        &mut self,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        parse_selector_list(input)
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Self::QualifiedRule, ParseError<Self::Error>> {
        let declarations = parse_rule_block(input);
        Ok(Parsed::Style(Rule {
            selectors: prelude,
            declarations,
            order: 0,
        }))
    }
}

impl<'i> AtRuleParser<'i> for StylesheetRuleParser {
    type Prelude = ();
    type AtRule = Parsed;
    type Error = SelectorParseErrorKind;

    fn parse_block(
        &mut self,
        _prelude: Self::Prelude,
        _start: &ParserState,
        _input: &mut Parser<'i>,
    ) -> Result<Self::AtRule, ParseError<Self::Error>> {
        Ok(Parsed::AtRule)
    }

    fn parse_prelude(
        &mut self,
        _name: CowRcStr<'i>,
        _input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        Ok(())
    }
}

#[derive(Default)]
struct DeclarationCollector {
    next: u32,
}

impl<'i> DeclarationParser<'i> for DeclarationCollector {
    type Declaration = Declaration;
    type Error = ();

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<Self::Declaration, ParseError<Self::Error>> {
        let start = input.position();
        input.parse_until_before(Delimiter::Bang, |input| {
            while input.next().is_ok() {}
            Ok(())
        })?;
        let value = input.slice_from(start).trim().to_owned();
        let important = input.try_parse(parse_important).is_ok();
        input.expect_exhausted()?;
        let name = if name.starts_with("--") {
            name.to_string()
        } else {
            name.to_ascii_lowercase()
        };
        if value.is_empty() && !name.starts_with("--") {
            return Err(ParseError::unexpected_token());
        }
        let sequence = self.next;
        self.next += 1;
        Ok(Declaration {
            name,
            value,
            important,
            sequence,
        })
    }
}

impl<'i> AtRuleParser<'i> for DeclarationCollector {
    type Prelude = ();
    type AtRule = Declaration;
    type Error = ();
}

impl<'i> QualifiedRuleParser<'i> for DeclarationCollector {
    type Prelude = ();
    type QualifiedRule = Declaration;
    type Error = ();
}

impl<'i> RuleBodyItemParser<'i, Declaration, ()> for DeclarationCollector {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        false
    }
}

fn parse_rule_block(input: &mut Parser<'_>) -> Vec<Declaration> {
    let mut collector = DeclarationCollector::default();
    RuleBodyParser::new(input, &mut collector)
        .filter_map(Result::ok)
        .collect()
}
