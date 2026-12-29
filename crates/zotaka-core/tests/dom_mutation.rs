use zotaka_core::Page;
use zotaka_protocol::SnapshotOptions;

const URL: &str = "http://127.0.0.1:9/page.html";

fn page_with(html: &str) -> Page {
    let mut page = Page::new();
    page.load(URL, html.as_bytes()).unwrap();
    page
}

#[test]
fn scripts_are_collected_in_document_order_with_attributes() {
    let page = page_with(
        r#"<html><head><script type="module" src="/app.js"></script></head><body>
        <script>let a = 1;</script>
        <script type="application/json">{"x":1}</script>
        <script src=" /lib.js "></script>
        </body></html>"#,
    );
    let scripts = page.dom().scripts();
    assert_eq!(scripts.len(), 3);
    assert!(scripts[0].module);
    assert_eq!(scripts[0].src.as_deref(), Some("/app.js"));
    assert!(!scripts[1].module);
    assert_eq!(scripts[1].src, None);
    assert_eq!(scripts[1].inline, "let a = 1;");
    assert_eq!(scripts[2].src.as_deref(), Some("/lib.js"));
}

#[test]
fn dom_mutation_updates_title_body_and_snapshot() {
    let mut page = page_with(
        "<html><head><title>Before</title></head><body><main><p id=\"lead\">Old</p></main></body></html>",
    );
    let dom = page.dom_mut();
    dom.set_document_title("After");
    let body = dom.find_element("body").unwrap();
    dom.set_inner_html(
        body,
        "<h1>Rewritten</h1><ul><li class=\"item\">One</li><li class=\"item\">Two</li></ul>",
    );
    let item = dom.query_selector(body, "li.item").unwrap().unwrap();
    dom.set_attribute(item, "id", "first");
    assert_eq!(dom.query_selector_all(body, "li").unwrap().len(), 2);
    assert_eq!(dom.find_by_id("first"), Some(item));
    let added = dom.create_element("p").unwrap();
    dom.set_text_content(added, "Added text");
    dom.append_child(body, added);
    assert!(dom.inner_html(body).contains("<h1>Rewritten</h1>"));
    assert!(dom.inner_html(body).contains("<p>Added text</p>"));
    assert_eq!(page.title(), "After");
    let snapshot = page.snapshot(&SnapshotOptions::default()).unwrap();
    assert_eq!(snapshot.title, "After");
    assert!(snapshot.text.contains("title: After"));
    assert!(snapshot.text.contains("heading \"Rewritten\""));
    assert!(snapshot.text.contains("paragraph \"Added text\""));
    assert!(snapshot.text.contains("listitem \"One\""));
}

#[test]
fn invalid_selector_is_an_error_and_remove_attribute_works() {
    let mut page = page_with("<html><body><div id=\"target\" data-x=\"1\">Hi</div></body></html>");
    let dom = page.dom_mut();
    let body = dom.find_element("body").unwrap();
    assert!(dom.query_selector(body, ">>bad").is_err());
    let target = dom.find_by_id("target").unwrap();
    assert_eq!(dom.attribute(target, "data-x").as_deref(), Some("1"));
    dom.remove_attribute(target, "data-x");
    assert_eq!(dom.attribute(target, "data-x"), None);
}
