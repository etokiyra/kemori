use super::*;
use crate::language::provider::TokenKind;

fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
    spans
        .iter()
        .find(|span| span.range.contains(&col))
        .map(|span| span.kind)
}

#[test]
fn descriptor_claims_julia_files() {
    let descriptor = JuliaProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Julia);
    assert!(descriptor.extensions.contains(&"jl"));
    assert!(descriptor.project_markers.contains(&"Project.toml"));
}

#[test]
fn highlights_keywords_types_strings_macros_and_numbers() {
    let (spans, _) = JuliaProvider.highlight(
        "function add(x::Int)::Int\n    return x + 1\nend",
        HighlightState::default(),
    );
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Keyword)); // function
    assert_eq!(kind_at(&spans, 9), Some(TokenKind::Plain)); // add
    assert_eq!(kind_at(&spans, 16), Some(TokenKind::Type)); // Int
    assert_eq!(kind_at(&spans, 30), Some(TokenKind::Keyword)); // return
    assert_eq!(kind_at(&spans, 43), Some(TokenKind::Keyword)); // end

    let (spans, _) = JuliaProvider.highlight("x = println(\"hello\")", HighlightState::default());
    assert_eq!(kind_at(&spans, 5), Some(TokenKind::Plain)); // println
    assert_eq!(kind_at(&spans, 13), Some(TokenKind::String));

    let (spans, _) = JuliaProvider.highlight("@time 1 + 2", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Macro));
    assert_eq!(kind_at(&spans, 6), Some(TokenKind::Number));
    assert_eq!(kind_at(&spans, 10), Some(TokenKind::Number));
}

#[test]
fn block_comments_nest_and_triple_strings_carry_across_lines() {
    let (first, state) = JuliaProvider.highlight("#= outer #= inner", HighlightState::default());
    assert_eq!(kind_at(&first, 0), Some(TokenKind::Comment));
    assert_eq!(state.block_comment_depth, 2);
    let (second, state) =
        JuliaProvider.highlight("still =# done =# x = 1", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::Comment));
    assert!(!state.in_block_comment);

    let (first, state) = JuliaProvider.highlight("text = \"\"\"first", HighlightState::default());
    assert_eq!(kind_at(&first, 7), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::MultiLineString { indented: false });
    let (second, state) = JuliaProvider.highlight("last\"\"\"", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::None);
}

#[test]
fn char_and_command_literals_are_strings() {
    let (spans, _) = JuliaProvider.highlight("c = 'x'", HighlightState::default());
    assert_eq!(kind_at(&spans, 4), Some(TokenKind::String));
    let (spans, _) = JuliaProvider.highlight("cmd = `ls -l`", HighlightState::default());
    assert_eq!(kind_at(&spans, 6), Some(TokenKind::String));
}

#[test]
fn transpose_is_an_operator_not_an_identifier() {
    let (spans, _) = JuliaProvider.highlight("y = x'", HighlightState::default());
    assert_eq!(kind_at(&spans, 4), Some(TokenKind::Plain)); // x
    assert_eq!(kind_at(&spans, 5), Some(TokenKind::Operator)); // '

    let (spans, _) = JuliaProvider.highlight("x!=y", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Plain)); // x
    assert_eq!(kind_at(&spans, 1), Some(TokenKind::Operator)); // !=

    let (spans, _) = JuliaProvider.highlight("x' + y'", HighlightState::default());
    assert!(!spans.iter().any(|span| span.kind == TokenKind::String));
}

#[test]
fn symbols_cover_modules_types_functions_macros_and_constants() {
    let text = "\
module Example
mutable struct Point{T}
    x::T
end
abstract type Shape end
primitive type UInt24 24 end
function area(p::Point)
    p.x * p.x
end
macro twice(ex)
    :($(ex); $(ex))
end
const LIMIT = 10
add(x, y) = x + y
@inline fast(x) = x + 1
value = 42
";
    let symbols = julia_symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "Example", "Point", "Shape", "UInt24", "area", "twice", "LIMIT", "add", "fast", "value"
        ]
    );
    assert_eq!(symbols[0].kind, SymbolKind::Module);
    assert_eq!(symbols[1].kind, SymbolKind::Struct);
    assert_eq!(symbols[2].kind, SymbolKind::Type);
    assert_eq!(symbols[4].kind, SymbolKind::Function);
    assert_eq!(symbols[5].kind, SymbolKind::Macro);
    assert_eq!(symbols[6].kind, SymbolKind::Constant);
    assert_eq!(symbols[9].kind, SymbolKind::Variable);
}

#[test]
fn symbols_ignore_literals_comments_and_fields() {
    let text = "\
module Main
# struct Fake end
message = \"function nope() end\"
a == b
struct Real
    field::Int
end
";
    let names: Vec<String> = julia_symbols(text)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(names, vec!["Main", "message", "Real"]);
}

#[test]
fn diagnostics_report_unbalanced_delimiters() {
    let diagnostics = JuliaProvider.diagnostics("f(x = (1");
    assert!(!diagnostics.is_empty());
    assert!(JuliaProvider.diagnostics("f(x) = (1)").is_empty());
}

#[test]
fn completes_keywords_types_constants_and_functions() {
    let completions = JuliaProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "function"));
    assert!(completions.iter().any(|item| item.label == "Vector"));
    assert!(completions.iter().any(|item| item.label == "nothing"));
    assert!(completions.iter().any(|item| item.label == "println"));
}

#[test]
fn hovers_keywords_types_and_definitions() {
    let text = "function main() end\n";
    let keyword = JuliaProvider.hover(text, 0, 1).expect("keyword hover");
    assert_eq!(keyword.title, "function");
    let definition = JuliaProvider.hover(text, 0, 10).expect("definition hover");
    assert!(definition.title.contains("main"));
}

#[test]
fn navigates_to_definitions_and_references() {
    let text = "function helper() end\nvalue = helper\n";
    assert_eq!(
        JuliaProvider
            .definition(text, 1, 9)
            .map(|symbol| symbol.name),
        Some("helper".to_string())
    );
    assert_eq!(JuliaProvider.references(text, 1, 9).len(), 2);
}

#[test]
fn detects_julia_files_and_project_markers() {
    let dir = std::env::temp_dir().join(format!("kemori-julia-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["Main.jl", "script.jl"] {
        let path = dir.join(name);
        std::fs::write(&path, "module Main end\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Julia, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
