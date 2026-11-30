use super::*;
use crate::language::provider::TokenKind;
use crate::language::symbols::SymbolKind;

fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
    spans
        .iter()
        .find(|span| span.range.contains(&col))
        .map(|span| span.kind)
}

#[test]
fn descriptor_claims_vue_files() {
    let descriptor = VueProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Vue);
    assert!(descriptor.extensions.contains(&"vue"));
}

#[test]
fn highlights_template_and_embedded_script() {
    let (spans, _) = VueProvider.highlight(
        "<template><div id=\"app\">{{ msg }}</div></template>",
        HighlightState::default(),
    );
    assert_eq!(kind_at(&spans, 1), Some(TokenKind::Type)); // template
    assert_eq!(kind_at(&spans, 11), Some(TokenKind::Type)); // div

    let (first, state) = VueProvider.highlight("<script setup>", HighlightState::default());
    assert_eq!(state.embed, crate::language::provider::Embed::Script);
    assert!(!first.is_empty());
    let (second, state) = VueProvider.highlight(
        "const msg = \"hi\"",
        HighlightState {
            embed: state.embed,
            ..Default::default()
        },
    );
    assert_eq!(kind_at(&second, 0), Some(TokenKind::Keyword)); // const
    assert_eq!(kind_at(&second, 12), Some(TokenKind::String)); // "hi"
    assert_eq!(state.embed, crate::language::provider::Embed::Script);
}

#[test]
fn symbols_combine_template_ids_and_script_declarations() {
    let text = "\
<template>
  <div id=\"app\"></div>
</template>
<script setup lang=\"ts\">
interface User { name: string }
const count = 1
function greet(name: string) { return name }
class Store {}
</script>
";
    let symbols = VueProvider.symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["app", "User", "count", "greet", "Store"]);
    assert_eq!(symbols[0].kind, SymbolKind::Key);
    assert_eq!(symbols[1].kind, SymbolKind::Interface);
    assert_eq!(symbols[2].kind, SymbolKind::Constant);
    assert_eq!(symbols[3].kind, SymbolKind::Function);
    assert_eq!(symbols[3].line, 6);
}

#[test]
fn diagnostics_report_template_tag_imbalance() {
    let diagnostics = VueProvider.diagnostics("<template><div></template>");
    assert!(!diagnostics.is_empty());
    assert!(
        VueProvider
            .diagnostics("<template><div></div></template>")
            .is_empty()
    );
}

#[test]
fn completes_html_tags_vue_directives_and_composition_api() {
    let completions = VueProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "template"));
    assert!(completions.iter().any(|item| item.label == "v-if"));
    assert!(completions.iter().any(|item| item.label == "defineProps"));
}

#[test]
fn hovers_and_navigates_to_script_definitions() {
    let text = "<script setup>\nfunction greet() {}\n</script>\n";
    let hover = VueProvider.hover(text, 1, 10).expect("definition hover");
    assert!(hover.title.contains("greet"));
    assert_eq!(
        VueProvider
            .definition(text, 1, 10)
            .map(|symbol| symbol.name),
        Some("greet".to_string())
    );
}

#[test]
fn formats_vue_with_prettier_when_installed() {
    if !crate::language::format::is_available("prettier") {
        return;
    }
    let outcome = VueProvider.format(
        std::path::Path::new("App.vue"),
        "<template><div>{{msg}}</div></template>\n<script setup>\nconst msg=\"hi\"\n</script>\n",
    );
    match outcome {
        FormatOutcome::Formatted(formatted) => {
            assert!(formatted.contains("{{ msg }}"), "formatted: {formatted:?}");
            assert!(
                formatted.contains("const msg = \"hi\";"),
                "formatted: {formatted:?}"
            );
        }
        other => panic!("expected prettier to format, got {other:?}"),
    }
}

#[test]
fn detects_vue_files() {
    let dir = std::env::temp_dir().join(format!("kemori-vue-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("App.vue");
    std::fs::write(&path, "<template><div></div></template>\n").unwrap();
    let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
    assert_eq!(detected.language, LanguageId::Vue);
    let _ = std::fs::remove_dir_all(&dir);
}
