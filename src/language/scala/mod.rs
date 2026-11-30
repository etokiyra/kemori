//! Scala provider.
//!
//! Built-in and offline: `//` and nested `/* … */` comments, regular strings,
//! Scala 3 triple-quoted strings, character literals, annotations, keywords,
//! types, numbers and operators. The symbol outline covers packages, classes,
//! traits, objects, enums, methods and values. Structural diagnostics reuse the
//! shared delimiter checker. Metals supplies semantic navigation and completion
//! when it is installed; Kemori does not provision a JVM or Metals itself.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::{push_merged, scan_number, scan_quoted};
use crate::language::detection::LanguageDescriptor;
use crate::language::format::FormatOutcome;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Location, Symbol, SymbolKind, word_at};

use std::path::Path;

const KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "case",
    "catch",
    "class",
    "def",
    "derives",
    "do",
    "else",
    "end",
    "enum",
    "export",
    "extends",
    "extension",
    "false",
    "final",
    "finally",
    "for",
    "forSome",
    "given",
    "if",
    "implicit",
    "import",
    "inline",
    "lazy",
    "match",
    "new",
    "null",
    "object",
    "opaque",
    "open",
    "override",
    "package",
    "private",
    "protected",
    "return",
    "sealed",
    "super",
    "then",
    "this",
    "throw",
    "trait",
    "transparent",
    "true",
    "try",
    "type",
    "using",
    "val",
    "var",
    "while",
    "with",
    "yield",
];

const BUILTINS: &[&str] = &[
    "Any",
    "AnyRef",
    "AnyVal",
    "Array",
    "BigDecimal",
    "BigInt",
    "Boolean",
    "Byte",
    "Char",
    "Double",
    "Either",
    "Failure",
    "Float",
    "Future",
    "Int",
    "Left",
    "List",
    "Long",
    "Map",
    "None",
    "Nothing",
    "Null",
    "Option",
    "Right",
    "Seq",
    "Set",
    "Short",
    "Some",
    "String",
    "Success",
    "Try",
    "Unit",
    "Vector",
];

const PREDEFINED_FUNCTIONS: &[(&str, &str)] = &[
    ("apply", "Apply a value as a function."),
    ("assert", "Fail unless the condition holds."),
    ("copy", "Copy a case class with changed fields."),
    ("filter", "Keep the elements that satisfy a predicate."),
    ("flatMap", "Map and flatten the results."),
    ("foldLeft", "Fold from the left with an accumulator."),
    ("foreach", "Run a function for each element."),
    ("getOrElse", "Return the contained value or a default."),
    ("identity", "Return its argument unchanged."),
    ("map", "Transform each element."),
    ("mkString", "Join a collection into a string."),
    ("println", "Print a line to standard output."),
    ("print", "Print to standard output."),
    ("require", "Fail unless the condition holds."),
    ("toString", "Render a value as a string."),
];

pub struct ScalaProvider;

impl LanguageProvider for ScalaProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Scala
    }

    fn display_name(&self) -> &'static str {
        "Scala"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Scala,
            extensions: &["scala", "sc", "sbt"],
            project_markers: &["build.sbt", "build.sc"],
            file_names: &[],
            shebangs: &[],
            content_hints: &["def ", "object ", "trait ", "class ", "package "],
        }
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::SyntaxHighlighting,
            Capability::Diagnostics,
            Capability::DocumentSymbols,
            Capability::GotoDefinition,
            Capability::GotoReference,
            Capability::Completion,
            Capability::Hover,
            Capability::Formatting,
        ]
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        scala_symbols(text)
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = word_at(text, line, col)?;
        scala_symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match word_at(text, line, col) {
            Some(word) => crate::language::symbols::locations_of_word(text, &word),
            None => Vec::new(),
        }
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        let mut completions: Vec<Completion> = KEYWORDS
            .iter()
            .map(|word| Completion::new(*word, CompletionKind::Keyword))
            .collect();
        completions.extend(
            BUILTINS
                .iter()
                .map(|word| Completion::new(*word, CompletionKind::Type)),
        );
        completions.extend(PREDEFINED_FUNCTIONS.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "Scala method".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::scalafmt(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("scalafmt")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = word_at(text, line, col)?;
        if KEYWORDS.iter().any(|keyword| *keyword == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                None,
                vec!["Scala keyword".to_string()],
            ));
        }
        if BUILTINS.iter().any(|builtin| *builtin == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                Some(SymbolKind::Type),
                vec!["Scala standard-library type".to_string()],
            ));
        }
        if let Some((_, doc)) = PREDEFINED_FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Method),
                vec![doc.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &scala_symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "//"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;

        if state.in_block_comment || state.block_comment_depth > 0 {
            let (end, depth) = scan_block_comment(&chars, 0, state.block_comment_depth.max(1));
            if end > 0 {
                push_merged(&mut spans, HighlightSpan::new(0, end, TokenKind::Comment));
            }
            if depth > 0 {
                return (
                    spans,
                    HighlightState {
                        in_block_comment: true,
                        block_comment_depth: depth,
                        ..Default::default()
                    },
                );
            }
            i = end;
        }

        if matches!(state.mode, LexMode::MultiLineString { .. }) {
            let (end, closed) = scan_triple_quote(&chars, 0);
            if end > 0 {
                push_merged(&mut spans, HighlightSpan::new(0, end, TokenKind::String));
            }
            if !closed {
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::MultiLineString { indented: false },
                        ..Default::default()
                    },
                );
            }
            i = end;
        }

        while i < len {
            let c = chars[i];
            let next = chars.get(i + 1).copied();

            if c == '/' && next == Some('/') {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }
            if c == '/' && next == Some('*') {
                let (end, depth) = scan_block_comment(&chars, i, 0);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Comment));
                if depth > 0 {
                    return (
                        spans,
                        HighlightState {
                            in_block_comment: true,
                            block_comment_depth: depth,
                            ..Default::default()
                        },
                    );
                }
                i = end;
                continue;
            }

            // Scala 3 triple-quoted strings can span lines.
            if c == '"' && next == Some('"') && chars.get(i + 2) == Some(&'"') {
                let (end, closed) = scan_triple_quote(&chars, i + 3);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                if !closed {
                    return (
                        spans,
                        HighlightState {
                            mode: LexMode::MultiLineString { indented: false },
                            ..Default::default()
                        },
                    );
                }
                i = end;
                continue;
            }
            if c == '"' || c == '\'' {
                let end = scan_quoted(&chars, i, c);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                i = end;
                continue;
            }

            if c == '@' && chars.get(i + 1).is_some_and(|c| is_ident_start(*c)) {
                let mut j = i + 1;
                while j < len && is_ident_continue(chars[j]) {
                    j += 1;
                }
                push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::Attribute));
                i = j;
                continue;
            }

            if c.is_ascii_digit() {
                let end = scan_number(&chars, i);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Number));
                i = end;
                continue;
            }

            if is_ident_start(c) {
                let mut j = i;
                while j < len && is_ident_continue(chars[j]) {
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                let mut look = j;
                while look < len && chars[look].is_whitespace() {
                    look += 1;
                }
                let kind = if KEYWORDS.contains(&word.as_str()) {
                    TokenKind::Keyword
                } else if BUILTINS.contains(&word.as_str()) {
                    TokenKind::Type
                } else if chars.get(look) == Some(&'(') {
                    TokenKind::Function
                } else if word.chars().next().is_some_and(char::is_uppercase) {
                    TokenKind::Type
                } else {
                    TokenKind::Plain
                };
                push_merged(&mut spans, HighlightSpan::new(i, j, kind));
                i = j;
                continue;
            }

            if matches!(
                c,
                '=' | '+'
                    | '-'
                    | '*'
                    | '/'
                    | '%'
                    | '<'
                    | '>'
                    | '!'
                    | '&'
                    | '|'
                    | '^'
                    | '?'
                    | ':'
                    | ';'
                    | ','
                    | '.'
                    | '~'
                    | '#'
                    | '\\'
            ) {
                push_merged(
                    &mut spans,
                    HighlightSpan::new(i, i + 1, TokenKind::Operator),
                );
            }
            i += 1;
        }

        (spans, HighlightState::default())
    }
}

/// Scan a (possibly resumed) nested block comment.
///
/// The returned depth is zero when the comment closed and positive when the
/// line ended inside it.
fn scan_block_comment(chars: &[char], from: usize, mut depth: u8) -> (usize, u8) {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == '/' && chars[i + 1] == '*' {
            depth = depth.saturating_add(1);
            i += 2;
        } else if chars[i] == '*' && chars[i + 1] == '/' {
            depth = depth.saturating_sub(1);
            i += 2;
            if depth == 0 {
                return (i, 0);
            }
        } else {
            i += 1;
        }
    }
    (chars.len(), depth)
}

/// Scan for the closing `"""` of a triple-quoted string.
fn scan_triple_quote(chars: &[char], from: usize) -> (usize, bool) {
    let mut i = from;
    while i + 2 < chars.len() {
        if chars[i] == '"' && chars[i + 1] == '"' && chars[i + 2] == '"' {
            return (i + 3, true);
        }
        i += 1;
    }
    (chars.len(), false)
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphanumeric()
}

/// Declarations for the outline, with strings and comments masked out first.
fn scala_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let mut state = HighlightState::default();
    for (row, line) in text.lines().enumerate() {
        let (spans, next) = ScalaProvider.highlight(line, state);
        state = next;
        let mut chars: Vec<char> = line.chars().collect();
        for span in &spans {
            if matches!(span.kind, TokenKind::String | TokenKind::Comment) {
                for index in span.range.clone() {
                    if let Some(c) = chars.get_mut(index) {
                        *c = ' ';
                    }
                }
            }
        }
        symbols.extend(scala_line_symbols(&chars, row));
    }
    symbols
}

/// Tokens on a line as `(character column, text)`.
fn tokens(chars: &[char]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        if start < i {
            out.push((start, chars[start..i].iter().collect()));
        }
    }
    out
}

fn scala_line_symbols(chars: &[char], row: usize) -> Vec<Symbol> {
    let tokens = tokens(chars);
    let mut symbols = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let (_, word) = &tokens[index];
        let word = word.as_str();
        if word.starts_with('@')
            || MODIFIERS.contains(&word)
            || word.starts_with("private[")
            || word.starts_with("protected[")
        {
            index += 1;
            continue;
        }
        let (kind, name_index) = match word {
            "package"
                if tokens
                    .get(index + 1)
                    .is_some_and(|(_, next)| next == "object") =>
            {
                (SymbolKind::Module, index + 2)
            }
            "package" => (SymbolKind::Module, index + 1),
            "class" => (SymbolKind::Struct, index + 1),
            "trait" => (SymbolKind::Trait, index + 1),
            "object" => (SymbolKind::Struct, index + 1),
            "enum" => (SymbolKind::Enum, index + 1),
            "def" => (SymbolKind::Function, index + 1),
            "val" | "var" | "given" => (SymbolKind::Variable, index + 1),
            "type" => (SymbolKind::Type, index + 1),
            _ => {
                index += 1;
                continue;
            }
        };
        let Some((name_col, raw_name)) = tokens.get(name_index) else {
            break;
        };
        let name = if kind == SymbolKind::Module {
            qualified_identifier(raw_name)
        } else {
            identifier(raw_name)
        };
        if !name.is_empty() {
            symbols.push(Symbol::new(name, kind, row, *name_col));
        }
        index = name_index + 1;
    }
    symbols
}

/// Modifiers that can precede a declaration without changing its kind.
const MODIFIERS: &[&str] = &[
    "case",
    "final",
    "sealed",
    "abstract",
    "override",
    "implicit",
    "inline",
    "transparent",
    "lazy",
    "open",
    "opaque",
    "infix",
    "export",
    "using",
];

/// The leading identifier of a declaration token.
fn identifier(token: &str) -> String {
    let mut chars = token.chars().peekable();
    if chars.peek() == Some(&'`') {
        chars.next();
        let name: String = chars.take_while(|c| *c != '`').collect();
        return name;
    }
    chars
        .take_while(|c| is_ident_continue(*c))
        .collect::<String>()
}

/// A dotted package name such as `com.example.app`.
fn qualified_identifier(token: &str) -> String {
    token
        .chars()
        .take_while(|c| is_ident_continue(*c) || *c == '.')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_at(spans: &[HighlightSpan], col: usize) -> Option<TokenKind> {
        spans
            .iter()
            .find(|span| span.range.contains(&col))
            .map(|span| span.kind)
    }

    #[test]
    fn descriptor_claims_scala_files() {
        let descriptor = ScalaProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Scala);
        assert!(descriptor.extensions.contains(&"scala"));
        assert!(descriptor.extensions.contains(&"sc"));
        assert!(descriptor.extensions.contains(&"sbt"));
        assert!(descriptor.project_markers.contains(&"build.sbt"));
    }

    #[test]
    fn highlights_keywords_types_strings_and_functions() {
        let (spans, _) = ScalaProvider.highlight(
            "object Main { def main(args: Array[String]): Unit = println(\"hi\") }",
            HighlightState::default(),
        );
        assert_eq!(kind_at(&spans, 0), Some(TokenKind::Keyword)); // object
        assert_eq!(kind_at(&spans, 7), Some(TokenKind::Type)); // Main
        assert_eq!(kind_at(&spans, 14), Some(TokenKind::Keyword)); // def
        assert_eq!(kind_at(&spans, 29), Some(TokenKind::Type)); // Array
        assert_eq!(kind_at(&spans, 45), Some(TokenKind::Type)); // Unit
        assert_eq!(kind_at(&spans, 52), Some(TokenKind::Function)); // println
        assert_eq!(kind_at(&spans, 60), Some(TokenKind::String)); // "hi"
    }

    #[test]
    fn block_comments_nest_and_carry_across_lines() {
        let (first, state) =
            ScalaProvider.highlight("/* outer /* inner", HighlightState::default());
        assert_eq!(kind_at(&first, 0), Some(TokenKind::Comment));
        assert!(state.in_block_comment);
        assert_eq!(state.block_comment_depth, 2);

        let (second, state) =
            ScalaProvider.highlight("end */ still */ val x = 1", HighlightState { ..state });
        assert_eq!(kind_at(&second, 0), Some(TokenKind::Comment));
        assert_eq!(kind_at(&second, 16), Some(TokenKind::Keyword)); // val
        assert!(!state.in_block_comment);
    }

    #[test]
    fn triple_quoted_strings_carry_across_lines() {
        let (first, state) =
            ScalaProvider.highlight("val text = \"\"\"first", HighlightState::default());
        assert_eq!(kind_at(&first, 11), Some(TokenKind::String));
        assert_eq!(state.mode, LexMode::MultiLineString { indented: false });

        let (second, state) = ScalaProvider.highlight("still { string", HighlightState { ..state });
        assert_eq!(kind_at(&second, 0), Some(TokenKind::String));
        assert_eq!(state.mode, LexMode::MultiLineString { indented: false });

        let (third, state) = ScalaProvider.highlight("last\"\"\" + 1", HighlightState { ..state });
        assert_eq!(kind_at(&third, 0), Some(TokenKind::String));
        assert_eq!(state.mode, LexMode::None);
    }

    #[test]
    fn annotations_are_attributes_and_line_comments_win() {
        let (spans, _) =
            ScalaProvider.highlight("@tailrec def loop(): Unit = ()", HighlightState::default());
        assert_eq!(kind_at(&spans, 0), Some(TokenKind::Attribute));
        let (spans, _) = ScalaProvider.highlight("val x = 1 // comment", HighlightState::default());
        assert_eq!(kind_at(&spans, 10), Some(TokenKind::Comment));
    }

    #[test]
    fn symbols_cover_declarations_and_skip_modifiers() {
        let text = "\
package com.example
final case class User(name: String)
trait Repo[A]
object Main {
  private val count = 1
  def run(x: Int): Int = x + count
  type Id = Long
  enum Color { case Red, Blue }
}
";
        let symbols = scala_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "com.example",
                "User",
                "Repo",
                "Main",
                "count",
                "run",
                "Id",
                "Color"
            ]
        );
        assert_eq!(symbols[0].kind, SymbolKind::Module);
        assert_eq!(symbols[1].kind, SymbolKind::Struct);
        assert_eq!(symbols[2].kind, SymbolKind::Trait);
        assert_eq!(symbols[5].kind, SymbolKind::Function);
        assert_eq!(symbols[6].kind, SymbolKind::Type);
        assert_eq!(symbols[7].kind, SymbolKind::Enum);
    }

    #[test]
    fn symbols_handle_package_objects() {
        let symbols = scala_symbols("package object util {}\n");
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].name, "util");
        assert_eq!(symbols[0].kind, SymbolKind::Module);
    }

    #[test]
    fn symbols_ignore_declarations_in_comments_and_strings() {
        let text = "\
// class Fake
val message = \"object Nope\"
object Real
";
        let names: Vec<String> = scala_symbols(text)
            .into_iter()
            .map(|symbol| symbol.name)
            .collect();
        assert_eq!(names, vec!["message", "Real"]);
    }

    #[test]
    fn diagnostics_report_unbalanced_delimiters() {
        let diagnostics = ScalaProvider.diagnostics("object A { def f = (");
        assert!(!diagnostics.is_empty());
        assert!(
            ScalaProvider
                .diagnostics("object A { def f = (1) }")
                .is_empty()
        );
    }

    #[test]
    fn completes_keywords_types_and_methods() {
        let completions = ScalaProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "object"));
        assert!(completions.iter().any(|item| item.label == "Option"));
        assert!(completions.iter().any(|item| item.label == "flatMap"));
    }

    #[test]
    fn hovers_keywords_types_and_definitions() {
        let text = "object Main { val answer = 42 }\n";
        let keyword = ScalaProvider.hover(text, 0, 1).expect("keyword hover");
        assert_eq!(keyword.title, "object");
        let definition = ScalaProvider.hover(text, 0, 20).expect("definition hover");
        assert!(definition.title.contains("answer"));
    }

    #[test]
    fn navigates_to_definitions_and_references() {
        let text = "object Main { def helper = 1\nMain.helper }\n";
        assert_eq!(
            ScalaProvider
                .definition(text, 0, 21)
                .map(|symbol| symbol.name),
            Some("helper".to_string())
        );
        assert_eq!(ScalaProvider.references(text, 0, 21).len(), 2);
    }

    #[test]
    fn detects_scala_files_and_project_markers() {
        let dir = std::env::temp_dir().join(format!("kemori-scala-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["Main.scala", "script.sc", "build.sbt"] {
            let path = dir.join(name);
            std::fs::write(&path, "object Main\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(detected.language, LanguageId::Scala, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
