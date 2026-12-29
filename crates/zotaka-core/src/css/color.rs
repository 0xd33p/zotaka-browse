use std::fmt;
use std::sync::OnceLock;

use style::context::QuirksMode;
use style::parser::ParserContext;
use style::stylesheets::{Namespaces, Origin, UrlExtraData};
use style::values::specified::color::Color as StyloColor;
use style_traits::ParsingMode;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("transparent") {
            return Some(Self::TRANSPARENT);
        }
        let url_data = base_url();
        let context = ParserContext::new(
            Origin::Author,
            url_data,
            None,
            ParsingMode::DEFAULT,
            QuirksMode::NoQuirks,
            std::borrow::Cow::Owned(Namespaces::default()),
            None,
            None,
            Default::default(),
        );
        let mut input = cssparser::Parser::new(raw);
        let parsed = StyloColor::parse_and_compute(&context, &mut input, None).ok()?;
        let absolute = parsed
            .resolve_to_absolute(&style::color::AbsoluteColor::BLACK)
            .into_srgb_legacy();
        let [r, g, b, a] = *absolute.raw_components();
        Some(Self {
            r: channel(r),
            g: channel(g),
            b: channel(b),
            a: channel(a),
        })
    }

    pub fn is_transparent(self) -> bool {
        self.a == 0
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn to_css(self) -> String {
        if self.a == 255 {
            return format!("rgb({}, {}, {})", self.r, self.g, self.b);
        }
        let alpha = f32::from(self.a) / 255.0;
        let text = format!("{alpha:.3}");
        let alpha = text.trim_end_matches('0').trim_end_matches('.');
        format!("rgba({}, {}, {}, {alpha})", self.r, self.g, self.b)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

fn base_url() -> &'static UrlExtraData {
    static URL: OnceLock<UrlExtraData> = OnceLock::new();
    URL.get_or_init(|| UrlExtraData::from(Url::parse("http://localhost/").expect("static URL")))
}

fn channel(value: f32) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}
