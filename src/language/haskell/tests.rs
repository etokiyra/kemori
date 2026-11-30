use super::*;

fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
    spans
        .iter()
        .find(|span| span.range.contains(&col))
        .map(|span| span.kind)
}

#[test]
fn descriptor_claims_haskell_files() {
    let descriptor = HaskellProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Haskell);
    assert!(descriptor.extensions.contains(&"hs"));
    assert!(descriptor.extensions.contains(&"lhs"));
    assert!(descriptor.extensions.contains(&"hs-boot"));
    assert!(descriptor.project_markers.contains(&"stack.yaml"));
}

#[test]
fn highlights_keywords_types_strings_and_operators() {
    let (spans, _) = HaskellProvider.highlight(
        "module Main where\nmain :: IO ()",
        HighlightState::default(),
    );
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Keyword));
    assert_eq!(kind_at(&spans, 7), Some(TokenKind::Type)); // Main
    assert_eq!(kind_at(&spans, 12), Some(TokenKind::Keyword)); // where
    assert_eq!(kind_at(&spans, 18), Some(TokenKind::Plain)); // main
    assert_eq!(kind_at(&spans, 23), Some(TokenKind::Operator)); // ::
    assert_eq!(kind_at(&spans, 26), Some(TokenKind::Type)); // IO

    let (spans, _) = HaskellProvider.highlight("name = \"Haskell\"", HighlightState::default());
    assert_eq!(kind_at(&spans, 7), Some(TokenKind::String));
    let (spans, _) = HaskellProvider.highlight("x = 'a'", HighlightState::default());
    assert_eq!(kind_at(&spans, 4), Some(TokenKind::String));
}

#[test]
fn nested_block_comments_and_pragmas_carry_across_lines() {
    let (first, state) = HaskellProvider.highlight("{- outer {- inner", HighlightState::default());
    assert_eq!(kind_at(&first, 0), Some(TokenKind::Comment));
    assert_eq!(state.block_comment_depth, 2);
    let (second, state) = HaskellProvider.highlight("still -} done -}", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::Comment));
    assert!(!state.in_block_comment);

    let (first, state) =
        HaskellProvider.highlight("{-# LANGUAGE OverloadedStrings", HighlightState::default());
    assert_eq!(kind_at(&first, 0), Some(TokenKind::Macro));
    assert_eq!(state.mode, LexMode::Pragma);
    let (second, state) =
        HaskellProvider.highlight("    ScopedTypeVariables #-}", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::Macro));
    assert_eq!(state.mode, LexMode::None);
}

#[test]
fn line_comments_win_but_arrow_operators_do_not() {
    let (spans, _) = HaskellProvider.highlight("-- comment", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Comment));
    let (spans, _) = HaskellProvider.highlight("x --> y", HighlightState::default());
    assert_eq!(kind_at(&spans, 2), Some(TokenKind::Operator));
    assert!(!spans.iter().any(|span| span.kind == TokenKind::Comment));
}

#[test]
fn symbols_cover_modules_types_classes_and_top_level_names() {
    let text = "\
module Data.Example where
import Data.List
data Person = Person { name :: String }
newtype Age = Age Int
type Alias = String
class (Eq a) => Container a where
  empty :: a
  insert :: Int -> a -> a
main :: IO ()
main = putStrLn \"hi\"
helper x = x + 1
";
    let symbols = haskell_symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "Data.Example",
            "Person",
            "Age",
            "Alias",
            "Container",
            "main",
            "helper"
        ]
    );
    assert_eq!(symbols[0].kind, SymbolKind::Module);
    assert_eq!(symbols[1].kind, SymbolKind::Struct);
    assert_eq!(symbols[4].kind, SymbolKind::Trait);
    assert_eq!(symbols[5].kind, SymbolKind::Function);
    assert_eq!(symbols[6].kind, SymbolKind::Function);
}

#[test]
fn symbols_ignore_local_definitions_and_literals() {
    let text = "\
module Main where
value = let local = 1 in local
{- data Fake = Fake -}
message = \"data Nope = Nope\"
";
    let names: Vec<String> = haskell_symbols(text)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(names, vec!["Main", "value", "message"]);
}

#[test]
fn symbols_skip_data_instances() {
    let symbols = haskell_symbols("data instance F Int = F Int\n");
    assert!(symbols.is_empty());
}

#[test]
fn literate_haskell_uses_only_code_lines() {
    let text = "\
A prose paragraph with an unbalanced ( parenthesis.

> module Main where
> main :: IO ()
> main = return ()

More prose with another ).
";
    let names: Vec<String> = haskell_symbols(text)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(names, vec!["Main", "main"]);
    assert!(HaskellProvider.diagnostics(text).is_empty());
}

#[test]
fn diagnostics_report_unbalanced_delimiters() {
    let diagnostics = HaskellProvider.diagnostics("main = putStrLn (show 1");
    assert!(!diagnostics.is_empty());
    assert!(
        HaskellProvider
            .diagnostics("main = putStrLn (show 1)")
            .is_empty()
    );
}

#[test]
fn completes_keywords_types_constants_and_functions() {
    let completions = HaskellProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "where"));
    assert!(completions.iter().any(|item| item.label == "Maybe"));
    assert!(completions.iter().any(|item| item.label == "True"));
    assert!(completions.iter().any(|item| item.label == "foldr"));
}

#[test]
fn hovers_keywords_types_and_definitions() {
    let text = "module Main where\nmain :: IO ()\n";
    let keyword = HaskellProvider.hover(text, 0, 1).expect("keyword hover");
    assert_eq!(keyword.title, "module");
    let definition = HaskellProvider.hover(text, 1, 1).expect("definition hover");
    assert!(definition.title.contains("main"));
}

#[test]
fn navigates_to_definitions_and_references() {
    let text = "module Main where\nmain = helper\nhelper = 1\n";
    assert_eq!(
        HaskellProvider
            .definition(text, 2, 1)
            .map(|symbol| symbol.name),
        Some("helper".to_string())
    );
    assert_eq!(HaskellProvider.references(text, 2, 1).len(), 2);
}

#[test]
fn navigates_to_primed_definitions() {
    let text = "module Main where\nfoldr' = 1\nvalue = foldr'\n";
    let symbols = haskell_symbols(text);
    assert!(symbols.iter().any(|symbol| symbol.name == "foldr'"));
    assert_eq!(
        HaskellProvider
            .definition(text, 2, 10)
            .map(|symbol| symbol.name),
        Some("foldr'".to_string())
    );
}

#[test]
fn detects_haskell_files_and_project_markers() {
    let dir = std::env::temp_dir().join(format!("kemori-haskell-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["Main.hs", "Literate.lhs", "Main.hs-boot"] {
        let path = dir.join(name);
        std::fs::write(&path, "module Main where\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Haskell, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
