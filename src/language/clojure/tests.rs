use super::*;
use crate::language::provider::TokenKind;

fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
    spans
        .iter()
        .find(|span| span.range.contains(&col))
        .map(|span| span.kind)
}

#[test]
fn descriptor_claims_clojure_files() {
    let descriptor = ClojureProvider.descriptor();
    assert_eq!(descriptor.id, LanguageId::Clojure);
    for extension in ["clj", "cljs", "cljc", "edn"] {
        assert!(descriptor.extensions.contains(&extension));
    }
    assert!(descriptor.project_markers.contains(&"deps.edn"));
}

#[test]
fn highlights_special_forms_keywords_functions_and_strings() {
    let (spans, _) = ClojureProvider.highlight(
        "(defn greet [name] (println \"hi\" name)) ; comment",
        HighlightState::default(),
    );
    assert_eq!(kind_at(&spans, 1), Some(TokenKind::Keyword)); // defn
    assert_eq!(kind_at(&spans, 7), Some(TokenKind::Plain)); // greet
    assert_eq!(kind_at(&spans, 22), Some(TokenKind::Function)); // println
    assert_eq!(kind_at(&spans, 31), Some(TokenKind::String)); // "hi"
    assert_eq!(kind_at(&spans, 40), Some(TokenKind::Comment)); // ; comment

    let (spans, _) = ClojureProvider.highlight(":user/name nil true", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Constant)); // :user/name
    assert_eq!(kind_at(&spans, 11), Some(TokenKind::Constant)); // nil
    assert_eq!(kind_at(&spans, 15), Some(TokenKind::Constant)); // true
}

#[test]
fn highlights_regex_char_literals_and_dispatch_macros() {
    let (spans, _) =
        ClojureProvider.highlight(r#"#"\d+" \) #_(defn fake [] 1)"#, HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::String)); // regex
    assert_eq!(kind_at(&spans, 7), Some(TokenKind::String)); // \)
    assert_eq!(kind_at(&spans, 10), Some(TokenKind::Macro)); // #_

    let (spans, _) = ClojureProvider.highlight("`(foo ~x)", HighlightState::default());
    assert_eq!(kind_at(&spans, 0), Some(TokenKind::Operator)); // `
    assert_eq!(kind_at(&spans, 6), Some(TokenKind::Operator)); // ~
}

#[test]
fn multi_line_strings_carry_across_lines() {
    let (first, state) = ClojureProvider.highlight("(def text \"first", HighlightState::default());
    assert_eq!(kind_at(&first, 10), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::MultiLineString { indented: false });
    let (second, state) = ClojureProvider.highlight("second\")", HighlightState { ..state });
    assert_eq!(kind_at(&second, 0), Some(TokenKind::String));
    assert_eq!(state.mode, LexMode::None);
}

#[test]
fn symbols_cover_namespaces_vars_functions_macros_and_types() {
    let text = "\
(ns example.core)
(def answer 42)
(defonce started? true)
(defn greet [name] name)
(defn- private-helper [] 1)
(defmacro with-thing [x] x)
(defprotocol Shape (area [this]))
(defrecord Circle [radius])
(deftype Point [x y])
(definterface Greeter)
(defmulti area :type)
(defmethod area :circle [this] 3.14)
";
    let symbols = clojure_symbols(text);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "example.core",
            "answer",
            "started?",
            "greet",
            "private-helper",
            "with-thing",
            "Shape",
            "Circle",
            "Point",
            "Greeter",
            "area"
        ]
    );
    assert_eq!(symbols[0].kind, SymbolKind::Module);
    assert_eq!(symbols[1].kind, SymbolKind::Variable);
    assert_eq!(symbols[2].kind, SymbolKind::Constant);
    assert_eq!(symbols[3].kind, SymbolKind::Function);
    assert_eq!(symbols[5].kind, SymbolKind::Macro);
    assert_eq!(symbols[6].kind, SymbolKind::Trait);
    assert_eq!(symbols[7].kind, SymbolKind::Struct);
    assert_eq!(symbols[9].kind, SymbolKind::Interface);
}

#[test]
fn symbols_ignore_nested_forms_and_literals() {
    let text = "\
(ns main)
#_(defn fake [] 1)
(def message \"(defn also-fake [] 1)\")
(defn real [] (let [x 1] x))
(comment (defn commented [] 1))
";
    let names: Vec<String> = clojure_symbols(text)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(names, vec!["main", "message", "real"]);
}

#[test]
fn diagnostics_report_unbalanced_delimiters() {
    let diagnostics = ClojureProvider.diagnostics("(defn broken [x] (+ x 1)");
    assert!(!diagnostics.is_empty());
    assert!(
        ClojureProvider
            .diagnostics("(defn fine [x] (+ x 1))")
            .is_empty()
    );
}

#[test]
fn completes_special_forms_types_constants_and_functions() {
    let completions = ClojureProvider.completions("", 0, 0);
    assert!(completions.iter().any(|item| item.label == "defn"));
    assert!(completions.iter().any(|item| item.label == "String"));
    assert!(completions.iter().any(|item| item.label == "nil"));
    assert!(completions.iter().any(|item| item.label == "reduce"));
}

#[test]
fn hovers_special_forms_types_and_definitions() {
    let text = "(defn main [] (println))\n";
    let keyword = ClojureProvider.hover(text, 0, 1).expect("keyword hover");
    assert_eq!(keyword.title, "defn");
    let definition = ClojureProvider.hover(text, 0, 7).expect("definition hover");
    assert!(definition.title.contains("main"));
}

#[test]
fn navigates_to_definitions_and_references() {
    let text = "(defn helper [] 1)\n(helper)\n";
    assert_eq!(
        ClojureProvider
            .definition(text, 1, 2)
            .map(|symbol| symbol.name),
        Some("helper".to_string())
    );
    assert_eq!(ClojureProvider.references(text, 1, 2).len(), 2);
}

#[test]
fn detects_clojure_files_and_project_markers() {
    let dir = std::env::temp_dir().join(format!("kemori-clojure-detect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "core.clj",
        "view.cljs",
        "shared.cljc",
        "data.edn",
        "task.bb",
    ] {
        let path = dir.join(name);
        std::fs::write(&path, "(ns example.core)\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Clojure, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
