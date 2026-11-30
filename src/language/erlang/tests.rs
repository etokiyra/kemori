use super::*;
use crate::language::provider::TokenKind;

fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
    spans
        .iter()
        .find(|span| span.range.contains(&col))
        .map(|span| span.kind)
}

#[test]
fn descriptor_claims_erlang_files() {
    let descriptor = ErlangProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Erlang);
    for extension in ["erl", "hrl", "escript", "xrl", "yrl"] {
        assert!(descriptor.extensions.contains(&extension));
    }
    assert!(descriptor.project_markers.contains(&"rebar.config"));
}

#[test]
fn highlights_attributes_keywords_macros_strings_and_numbers() {
    let (spans, _) =
        ErlangProvider.highlight("-module(example). % comment", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Keyword)); // -module
    assert_eq!(kind_at(&spans, 8), Some(TokenKind::Plain)); // example
    assert_eq!(kind_at(&spans, 18), Some(TokenKind::Comment));

    let (spans, _) = ErlangProvider.highlight(
        "case ?MODULE of ok -> \"yes\"; _ -> $a end",
        HighlightState::default(),
    );
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Keyword)); // case
    assert_eq!(kind_at(&spans, 5), Some(TokenKind::Macro)); // ?MODULE
    assert_eq!(kind_at(&spans, 16), Some(TokenKind::Constant)); // ok
    assert_eq!(kind_at(&spans, 22), Some(TokenKind::String)); // "yes"
    assert_eq!(kind_at(&spans, 34), Some(TokenKind::String)); // $a
    assert_eq!(kind_at(&spans, 37), Some(TokenKind::Keyword)); // end

    let (spans, _) = ErlangProvider.highlight("X = 16#FF + 1.5.", HighlightState::default());
    assert_eq!(kind_at(&spans, 4), Some(TokenKind::Number)); // 16#FF
    assert_eq!(kind_at(&spans, 12), Some(TokenKind::Number)); // 1.5
}

#[test]
fn symbols_cover_modules_records_macros_types_specs_and_functions() {
    let text = "\
-module(example).
-export([greet/1]).
-record(person, {name, age}).
-define(MAX, 10).
-type id() :: integer().
-spec greet(term()) -> ok.
greet(Name) -> io:format(\"~p~n\", [Name]).
'quoted-name'(X) -> X.
";
    let symbols = erlang_symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["example", "person", "MAX", "id", "greet", "quoted-name"]
    );
    assert_eq!(symbols[0].kind, SymbolKind::Module);
    assert_eq!(symbols[1].kind, SymbolKind::Struct);
    assert_eq!(symbols[2].kind, SymbolKind::Macro);
    assert_eq!(symbols[3].kind, SymbolKind::Type);
    assert_eq!(symbols[4].kind, SymbolKind::Function);
    assert_eq!(symbols[5].kind, SymbolKind::Function);
}

#[test]
fn symbols_ignore_comments_strings_and_exports() {
    let text = "\
% -module(fake).
-define(TEXT, \"-module(nope).\").
-export([greet/0]).
greet() -> ok.
blob() -> \"start
-module(fake).
end\".
";
    let names: Vec<String> = erlang_symbols(text)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(names, vec!["TEXT", "greet", "blob"]);
}

#[test]
fn symbols_support_quoted_module_atoms() {
    let symbols = erlang_symbols("-module('my-module').\n");
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name, "my-module");
    assert_eq!(symbols[0].kind, SymbolKind::Module);
}

#[test]
fn multi_line_strings_carry_across_lines() {
    let (first, state) = ErlangProvider.highlight("Text = \"line one", HighlightState::default());
    assert_eq!(kind_at(&first, 7), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::Quoted('"'));
    let (second, state) = ErlangProvider.highlight("line two\".", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::None);
}

#[test]
fn diagnostics_report_unbalanced_delimiters() {
    let diagnostics = ErlangProvider.diagnostics("foo() -> (1");
    assert!(!diagnostics.is_empty());
    assert!(ErlangProvider.diagnostics("foo() -> (1).").is_empty());
}

#[test]
fn completes_keywords_constants_and_functions() {
    let completions = ErlangProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "case"));
    assert!(completions.iter().any(|item| item.label == "true"));
    assert!(completions.iter().any(|item| item.label == "length"));
}

#[test]
fn hovers_keywords_and_definitions() {
    let text = "greet(Name) -> Name.\n";
    let keyword = ErlangProvider.hover(text, 0, 0).expect("definition hover");
    assert!(keyword.title.contains("greet"));
    let text = "case X of ok -> ok end.\n";
    let keyword = ErlangProvider.hover(text, 0, 1).expect("keyword hover");
    assert_eq!(keyword.title, "case");
}

#[test]
fn navigates_to_definitions_and_references() {
    let text = "greet(X) -> helper(X).\nhelper(X) -> X.\n";
    assert_eq!(
        ErlangProvider
            .definition(text, 1, 1)
            .map(|symbol| symbol.name),
        Some("helper".to_string())
    );
    assert_eq!(ErlangProvider.references(text, 1, 1).len(), 2);
}

#[test]
fn detects_erlang_files_and_project_markers() {
    let dir = std::env::temp_dir().join(format!("kemori-erlang-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["app.erl", "app.hrl", "run.escript", "scanner.xrl"] {
        let path = dir.join(name);
        std::fs::write(&path, "-module(example).\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Erlang, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
