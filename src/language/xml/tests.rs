use super::*;

fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
    let chars: Vec<char> = line.chars().collect();
    XmlProvider
        .highlight(line, HighlightState::default())
        .0
        .into_iter()
        .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
        .collect()
}

#[test]
fn descriptor_recognises_xml_files() {
    let descriptor = XmlProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Xml);
    assert!(descriptor.extensions.contains(&"xml"));
    assert!(descriptor.extensions.contains(&"xsd"));
    assert!(descriptor.extensions.contains(&"svg"));
}

#[test]
fn highlights_tags_attributes_and_text() {
    let spans = highlighted(r#"<project name="demo" version='1'>"#);
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "project" && *kind == TokenKind::Type)
    );
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "name" && *kind == TokenKind::Attribute)
    );
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "\"demo\"" && *kind == TokenKind::String)
    );
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "<" && *kind == TokenKind::Operator)
    );
}

#[test]
fn highlights_comments_cdata_and_entities() {
    let spans = highlighted("<!-- note -->");
    assert_eq!(spans[0].1, TokenKind::Comment);
    let spans = highlighted("<![CDATA[raw < text]]>");
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "<![CDATA[raw < text]]>" && *kind == TokenKind::String)
    );
    let spans = highlighted("<a>&amp;</a>");
    assert!(
        spans
            .iter()
            .any(|(text, kind)| text == "&amp;" && *kind == TokenKind::Constant)
    );
}

#[test]
fn carries_comments_and_tags_across_lines() {
    let (_, state) = XmlProvider.highlight("<!-- start", HighlightState::default());
    assert!(state.in_block_comment);
    let (spans, state) = XmlProvider.highlight("end -->", state);
    assert_eq!(state, HighlightState::default());
    assert_eq!(spans[0].kind, TokenKind::Comment);

    let (_, state) = XmlProvider.highlight("<element attr=\"value\"", HighlightState::default());
    assert_eq!(state.mode, LexMode::JsxTag);
    let (spans, state) = XmlProvider.highlight("    other=\"two\">", state);
    assert_eq!(state.mode, LexMode::None);
    assert!(spans.iter().any(|span| span.kind == TokenKind::Attribute));
}

#[test]
fn outlines_keyed_elements_and_the_root() {
    let text =
        "<config>\n  <server id=\"alpha\" />\n  <server id=\"beta\" host=\"x\" />\n</config>\n";
    let symbols = xml_symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["config", "alpha", "beta"]);
}

#[test]
fn diagnoses_unclosed_and_mismatched_tags() {
    let missing = xml_diagnostics("<root>\n  <child>\n");
    assert!(
        missing
            .iter()
            .any(|diagnostic| diagnostic.message.contains("unclosed"))
    );
    let mismatch = xml_diagnostics("<root></other>\n");
    assert!(
        mismatch
            .iter()
            .any(|diagnostic| diagnostic.message.contains("does not match"))
    );
    let stray = xml_diagnostics("</orphan>\n");
    assert!(
        stray
            .iter()
            .any(|diagnostic| diagnostic.message.contains("no open tag"))
    );
    assert!(xml_diagnostics("<root>\n  <child />\n</root>\n").is_empty());
}

#[test]
fn ignores_comments_and_cdata_inside_diagnostics() {
    let text = "<root>\n<!-- <not-a-tag> -->\n<![CDATA[</not-a-tag>]]>\n</root>\n";
    assert!(xml_diagnostics(text).is_empty());
}

#[test]
fn offers_document_constructs() {
    let completions = XmlProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "<?xml?>"));
    assert!(completions.iter().any(|item| item.label == "<!-- -->"));
    assert!(completions.iter().any(|item| item.label == "<![CDATA[]]>"));
}

#[test]
fn hovers_elements() {
    let text = "<root>\n  <child id=\"one\" />\n</root>\n";
    let hover = XmlProvider.hover(text, 1, 4).expect("element hover");
    assert_eq!(hover.title, "<child>");
    assert!(
        hover
            .body
            .iter()
            .any(|line| line.contains("element <child>"))
    );
}

#[test]
fn detects_xml_files_by_extension() {
    let dir = std::env::temp_dir().join(format!("kemori-xml-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pom.xml");
    std::fs::write(&path, "<project xmlns=\"http://maven.apache.org\"/>\n").unwrap();
    let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
    assert_eq!(detected.language, LanguageId::Xml);
    let _ = std::fs::remove_dir_all(&dir);
}
