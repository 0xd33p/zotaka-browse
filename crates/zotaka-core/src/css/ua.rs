const BLOCK_ELEMENTS: &[&str] = &[
    "html",
    "body",
    "div",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "header",
    "main",
    "nav",
    "footer",
    "section",
    "article",
    "aside",
    "form",
    "blockquote",
    "figure",
    "figcaption",
    "pre",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "dl",
    "dt",
    "dd",
    "hr",
    "fieldset",
    "legend",
    "address",
];

const NONE_ELEMENTS: &[&str] = &[
    "head", "title", "meta", "link", "style", "script", "template", "noscript", "base", "param",
    "source", "track",
];

const INLINE_BLOCK_ELEMENTS: &[&str] = &["img", "input", "button", "select", "textarea"];

pub fn declarations(local: &str) -> Vec<(&'static str, &'static str)> {
    let mut result = Vec::new();
    if NONE_ELEMENTS.contains(&local) {
        result.push(("display", "none"));
        return result;
    }
    if local == "li" || BLOCK_ELEMENTS.contains(&local) {
        result.push(("display", "block"));
    } else if INLINE_BLOCK_ELEMENTS.contains(&local) {
        result.push(("display", "inline-block"));
    } else {
        result.push(("display", "inline"));
    }
    match local {
        "body" => result.push(("margin", "8px")),
        "p" => result.push(("margin", "1em 0")),
        "ul" | "ol" => {
            result.push(("margin", "1em 0"));
            result.push(("padding-left", "40px"));
        }
        "h1" => result.extend([
            ("font-size", "2em"),
            ("font-weight", "700"),
            ("margin", "0.67em 0"),
        ]),
        "h2" => result.extend([
            ("font-size", "1.5em"),
            ("font-weight", "700"),
            ("margin", "0.83em 0"),
        ]),
        "h3" => result.extend([
            ("font-size", "1.17em"),
            ("font-weight", "700"),
            ("margin", "1em 0"),
        ]),
        "h4" => result.extend([("font-weight", "700"), ("margin", "1.33em 0")]),
        "h5" => result.extend([
            ("font-size", "0.83em"),
            ("font-weight", "700"),
            ("margin", "1.67em 0"),
        ]),
        "h6" => result.extend([
            ("font-size", "0.67em"),
            ("font-weight", "700"),
            ("margin", "2.33em 0"),
        ]),
        "blockquote" | "figure" => result.push(("margin", "1em 40px")),
        "a" => result.push(("color", "#0000ee")),
        _ => {}
    }
    result
}
