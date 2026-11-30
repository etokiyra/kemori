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
fn descriptor_claims_svelte_files() {
    let descriptor = SvelteProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Svelte);
    assert!(descriptor.extensions.contains(&"svelte"));
}

#[test]
fn highlights_tags_blocks_and_embedded_script() {
    let (spans, _) =
        SvelteProvider.highlight("<h1>{#if ok}Hello{/if}</h1>", HighlightState::default());
    assert_eq!(kind_at(&spans, 1), Some(TokenKind::Type)); // h1
    assert_eq!(kind_at(&spans, 4), Some(TokenKind::Macro)); // {#if ok}
    assert_eq!(kind_at(&spans, 17), Some(TokenKind::Macro)); // {/if}

    let (first, state) =
        SvelteProvider.highlight("<script lang=\"ts\">", HighlightState::default());
    assert_eq!(state.embed, crate::language::provider::Embed::Script);
    assert!(!first.is_empty());
    let (second, state) = SvelteProvider.highlight(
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
<h1 id=\"title\">{#if ok}{title}{/if}</h1>
<script lang=\"ts\">
export let name: string
const count = 1
function greet() {}
</script>
";
    let symbols = SvelteProvider.symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["title", "name", "count", "greet"]);
    assert_eq!(symbols[0].kind, SymbolKind::Key);
    assert_eq!(symbols[1].kind, SymbolKind::Variable);
    assert_eq!(symbols[2].kind, SymbolKind::Constant);
    assert_eq!(symbols[3].kind, SymbolKind::Function);
    assert_eq!(symbols[3].line, 4);
}

#[test]
fn diagnostics_report_template_tag_imbalance() {
    let diagnostics = SvelteProvider.diagnostics("<div><span></div>");
    assert!(!diagnostics.is_empty());
    assert!(
        SvelteProvider
            .diagnostics("<div><span></span></div>")
            .is_empty()
    );
}

#[test]
fn completes_svelte_blocks_and_runes() {
    let completions = SvelteProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "#if"));
    assert!(completions.iter().any(|item| item.label == "@html"));
    assert!(completions.iter().any(|item| item.label == "$state"));
    assert!(completions.iter().any(|item| item.label == "div"));
}

#[test]
fn hovers_and_navigates_to_script_definitions() {
    let text = "<script>\nfunction greet() {}\n</script>\n";
    let hover = SvelteProvider.hover(text, 1, 10).expect("definition hover");
    assert!(hover.title.contains("greet"));
    assert_eq!(
        SvelteProvider
            .definition(text, 1, 10)
            .map(|symbol| symbol.name),
        Some("greet".to_string())
    );
}

#[test]
fn detects_svelte_files() {
    let dir = std::env::temp_dir().join(format!("kemori-svelte-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("App.svelte");
    std::fs::write(&path, "<h1>Hello</h1>\n").unwrap();
    let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
    assert_eq!(detected.language, LanguageId::Svelte);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn formats_svelte_with_prettier_when_installed() {
    if !crate::language::format::is_available("prettier") {
        return;
    }
    let outcome = SvelteProvider.format(
        std::path::Path::new("App.svelte"),
        "<script>let name=\"world\"</script>\n<h1>Hello {name}</h1>\n",
    );
    match outcome {
        FormatOutcome::Formatted(formatted) => {
            assert!(
                formatted.contains("let name = \"world\";"),
                "formatted: {formatted:?}"
            );
            assert!(
                formatted.contains("Hello {name}"),
                "formatted: {formatted:?}"
            );
        }
        other => panic!("expected prettier to format, got {other:?}"),
    }
}
