use super::*;

#[test]
fn parsing_attributes_and_matching_respect_scope() {
    let mut jar = CookieJar::default();
    jar.apply_set_cookie(
        "sid=alpha; Path=/app; Domain=example.test; HttpOnly; SameSite=Strict",
        "http://www.example.test/app/page",
    );
    assert_eq!(
        jar.matching_header("http://www.example.test/app/next", false, true, true),
        Some("sid=alpha".to_owned())
    );
    assert!(
        jar.matching_header("http://www.example.test/app/next", false, false, true)
            .is_none()
    );
    assert!(
        jar.matching_header("http://www.example.test/other/next", false, true, true)
            .is_none()
    );
    assert_eq!(
        jar.document_cookies("http://www.example.test/app/next"),
        String::new()
    );
    let info = jar.cookies_info();
    assert_eq!(info.len(), 1);
    assert_eq!(info[0].domain, "example.test");
    assert!(info[0].http_only);
    assert!(!info[0].host_only);
    assert_eq!(info[0].same_site, "strict");
}

#[test]
fn expiry_and_samesite_filtering_work() {
    let mut jar = CookieJar::default();
    jar.apply_set_cookie("gone=1; Path=/; Max-Age=0", "http://127.0.0.1/");
    jar.apply_set_cookie("strict=1; Path=/; SameSite=Strict", "http://127.0.0.1/");
    jar.apply_set_cookie("lax=1; Path=/; SameSite=Lax", "http://127.0.0.1/");
    jar.apply_set_cookie("none=1; Path=/; SameSite=None", "http://127.0.0.1/");
    assert!(
        jar.cookies_info()
            .iter()
            .all(|cookie| cookie.name != "gone")
    );
    assert_eq!(
        jar.matching_header("http://127.0.0.1/", false, false, true),
        Some("none=1".to_owned())
    );
    assert_eq!(
        jar.matching_header("http://127.0.0.1/", true, false, true),
        Some("lax=1; none=1".to_owned())
    );
    assert_eq!(
        jar.matching_header("http://127.0.0.1/", true, false, false),
        Some("none=1".to_owned())
    );
    assert_eq!(
        jar.matching_header("http://127.0.0.1/", false, true, true),
        Some("lax=1; none=1; strict=1".to_owned())
    );
    assert_eq!(
        jar.document_cookies("http://127.0.0.1/"),
        "lax=1; none=1; strict=1"
    );
}

#[test]
fn deleting_and_http_only_overwrite_rules_apply_to_document_cookie() {
    let mut jar = CookieJar::default();
    jar.apply_set_cookie("guard=secret; Path=/; HttpOnly", "http://127.0.0.1/");
    jar.set_document_cookie("http://127.0.0.1/", "guard=changed; Path=/");
    assert_eq!(jar.document_cookies("http://127.0.0.1/"), "");
    assert_eq!(
        jar.legacy_map().get("guard").map(String::as_str),
        Some("secret")
    );
    jar.set_document_cookie("http://127.0.0.1/", "temp=1; Path=/");
    assert_eq!(jar.document_cookies("http://127.0.0.1/"), "temp=1");
    jar.set_document_cookie("http://127.0.0.1/", "temp=gone; Path=/; Max-Age=0");
    assert_eq!(jar.document_cookies("http://127.0.0.1/"), "");
    jar.set_document_cookie("http://127.0.0.1/", "secure=1; Path=/; Secure");
    assert_eq!(jar.document_cookies("http://127.0.0.1/"), "");
    assert_eq!(
        jar.legacy_map().keys().cloned().collect::<Vec<_>>(),
        vec!["guard".to_owned(), "secure".to_owned()]
    );
}
