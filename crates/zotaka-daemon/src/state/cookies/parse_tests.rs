use super::SameSite;
use super::parse::{default_path, parse_cookie_string, parse_http_date};

#[test]
fn http_date_parses_imf_fixdate_and_epoch() {
    assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
    assert_eq!(
        parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT"),
        Some(1_445_412_480)
    );
    assert_eq!(parse_http_date("not a date"), None);
}

#[test]
fn cookie_string_parses_attributes() {
    let parsed = parse_cookie_string(
        "sid=alpha; Path=/app; Domain=.Example.Test; Max-Age=60; Secure; HttpOnly; SameSite=Strict",
    )
    .expect("parsed");
    assert_eq!(parsed.name, "sid");
    assert_eq!(parsed.value, "alpha");
    assert_eq!(parsed.path.as_deref(), Some("/app"));
    assert_eq!(parsed.domain.as_deref(), Some("example.test"));
    assert_eq!(parsed.max_age, Some(60));
    assert!(parsed.secure);
    assert!(parsed.http_only);
    assert_eq!(parsed.same_site, Some(SameSite::Strict));
    assert!(parse_cookie_string("no-equals").is_none());
    assert!(parse_cookie_string("=value").is_none());
    assert_eq!(default_path("/app/page"), "/app");
    assert_eq!(default_path("/"), "/");
}
