use super::{PageKind, allowed_url, html_links, select_pages, valid_document};
use url::Url;

#[test]
fn homepage_discovers_bounded_official_pages() -> Result<(), Box<dyn std::error::Error>> {
    let html = br#"<a href="/endpoints/chat-completions/">Chat</a><a href='/endpoints/responses/'>Responses</a><a href="/endpoints/systemone/">SystemOne</a><a href="/endpoints/files-api/">Files</a><a href="/guides/authentication/">Auth</a><a href="/guides/structured-output/">Structured Output</a><a href="https://evil.example/endpoints/chat-completions/">evil</a><a href="http://docs.subq.ai/endpoints/files-api/">plain</a><a data-href="/chat/">not a link</a>"#;
    let base = Url::parse("https://docs.subq.ai/")?;
    let pages = select_pages(&html_links(html, &base));
    assert_eq!(pages.len(), 6);
    assert_eq!(
        pages
            .iter()
            .map(|(kind, _)| kind.id)
            .collect::<Vec<_>>()
            .join(","),
        "chat,responses,systemone,files,auth,structured-output"
    );
    for input in [
        "https://docs.subq.ai.evil.example/chat",
        "https://user@docs.subq.ai/chat",
        "http://docs.subq.ai/chat",
        "https://docs.subq.ai:8443/chat",
    ] {
        assert!(!allowed_url(&Url::parse(input)?));
    }
    let unmatched = select_pages(&[]);
    assert!(unmatched.is_empty());
    assert_eq!(html_links(&vec![b'a'; 2_049], &base), Vec::<Url>::new());
    let many_links = "<a href='/chat/'>".repeat(520);
    assert_eq!(html_links(many_links.as_bytes(), &base).len(), 512);
    Ok(())
}

#[test]
fn only_relevant_html_pages_support_document_assertions() {
    let responses = PageKind::new("responses", &["responses"]);
    assert!(valid_document(
        responses,
        Some("text/html; charset=utf-8"),
        b"<!doctype html><html><h1>Responses API</h1></html>"
    ));
    assert!(!valid_document(
        responses,
        Some("application/json"),
        br#"{"error":"not found"}"#
    ));
    assert!(!valid_document(
        responses,
        Some("text/html"),
        b"<!doctype html><html><h1>Generic error</h1></html>"
    ));
}
