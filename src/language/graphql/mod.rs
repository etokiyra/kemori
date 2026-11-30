//! GraphQL language provider.
//!
//! Covers executable documents (queries, mutations, subscriptions, fragments)
//! and schema definitions. Highlighting is lexical, symbols come from the
//! definition keywords, and brace/parenthesis diagnostics reuse the shared
//! delimiter checker. The pinned Prettier installation formats `.graphql`
//! files; the official GraphQL language server is not wired because it requires
//! a `graphql-config` file, which would violate Kemori's zero-config rule.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const KEYWORDS: &[(&str, &str)] = &[
    ("query", "Read data with a query operation."),
    ("mutation", "Change data with a mutation operation."),
    ("subscription", "Subscribe to a stream of events."),
    ("fragment", "Define a reusable selection set."),
    ("on", "Bind a fragment or inline fragment to a type."),
    ("type", "Define an object type."),
    ("interface", "Define an interface type."),
    ("union", "Define a union type."),
    ("enum", "Define an enum type."),
    ("input", "Define an input object type."),
    ("scalar", "Define a custom scalar."),
    ("schema", "Describe the schema's root operation types."),
    ("extend", "Extend an existing type or schema."),
    ("directive", "Define a directive."),
    ("implements", "Declare the interfaces a type implements."),
    (
        "repeatable",
        "Allow a directive to be applied more than once.",
    ),
];

const DIRECTIVES: &[(&str, &str)] = &[
    ("include", "Include this field when the condition is true."),
    ("skip", "Skip this field when the condition is true."),
    ("deprecated", "Mark a schema element as deprecated."),
    ("specifiedBy", "Point a scalar at its specification URL."),
];

pub struct GraphqlProvider;

impl LanguageProvider for GraphqlProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Graphql
    }

    fn display_name(&self) -> &'static str {
        "GraphQL"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Graphql,
            extensions: &["graphql", "gql", "graphqls"],
            project_markers: &[],
            file_names: &[],
            shebangs: &[],
            content_hints: &[],
        }
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::SyntaxHighlighting,
            Capability::Diagnostics,
            Capability::DocumentSymbols,
            Capability::Completion,
            Capability::Hover,
            Capability::Formatting,
        ]
    }

    fn format(&self, path: &std::path::Path, text: &str) -> crate::language::format::FormatOutcome {
        crate::language::format::graphql(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("prettier")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        graphql_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        KEYWORDS
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    "GraphQL keyword".to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .chain(DIRECTIVES.iter().map(|(name, doc)| {
                Completion::new(format!("@{name}"), CompletionKind::Keyword).with_metadata(
                    "GraphQL directive".to_string(),
                    doc.to_string(),
                    None,
                )
            }))
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if let Some((name, doc)) = KEYWORDS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                *name,
                None,
                vec![doc.to_string()],
            ));
        }
        if let Some(symbol) = self
            .symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
        {
            let source = text.lines().nth(symbol.line).unwrap_or("").trim();
            return Some(crate::language::hover::Hover::new(
                format!("{} {word}", symbol.kind.label()),
                Some(symbol.kind),
                vec![source.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &self.symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "#"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut next = HighlightState::default();
        let mut i = 0;

        if state.mode == (LexMode::MultiLineString { indented: false }) {
            if let Some(end) = find_triple(&chars, 0) {
                push(&mut spans, 0, end, TokenKind::String);
                i = end;
            } else {
                push(&mut spans, 0, len, TokenKind::String);
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::MultiLineString { indented: false },
                        ..Default::default()
                    },
                );
            }
        }

        while i < len {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '#' {
                push(&mut spans, i, len, TokenKind::Comment);
                break;
            }
            if c == '"' {
                if chars[i..].starts_with(&['"', '"', '"']) {
                    if let Some(end) = find_triple(&chars, i + 3) {
                        push(&mut spans, i, end, TokenKind::String);
                        i = end;
                    } else {
                        push(&mut spans, i, len, TokenKind::String);
                        next.mode = LexMode::MultiLineString { indented: false };
                        break;
                    }
                } else {
                    let end = quoted_end(&chars, i, len);
                    push(&mut spans, i, end, TokenKind::String);
                    i = end;
                }
                continue;
            }
            if c == '$' {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Constant);
                continue;
            }
            if c == '@' {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Attribute);
                continue;
            }
            if c == '.' && chars.get(i + 1) == Some(&'.') && chars.get(i + 2) == Some(&'.') {
                push(&mut spans, i, i + 3, TokenKind::Operator);
                i += 3;
                continue;
            }
            if matches!(
                c,
                '{' | '}' | '(' | ')' | '[' | ']' | ':' | '!' | '|' | '=' | '&'
            ) {
                push(&mut spans, i, i + 1, TokenKind::Operator);
                i += 1;
                continue;
            }
            if c.is_ascii_digit()
                || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
            {
                let start = i;
                i += 1;
                while i < len
                    && (chars[i].is_ascii_digit()
                        || matches!(chars[i], '.' | 'e' | 'E' | '+' | '-'))
                {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Number);
                continue;
            }
            if c.is_ascii_alphabetic() || c == '_' {
                let start = i;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let kind = if KEYWORDS.iter().any(|(name, _)| *name == word) {
                    Some(TokenKind::Keyword)
                } else if matches!(word.as_str(), "true" | "false" | "null") {
                    Some(TokenKind::Constant)
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    Some(TokenKind::Type)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    push(&mut spans, start, i, kind);
                }
                continue;
            }
            i += 1;
        }

        (spans, next)
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

fn find_triple(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 2 < chars.len() {
        if chars[i..].starts_with(&['"', '"', '"']) {
            return Some(i + 3);
        }
        i += 1;
    }
    None
}

fn quoted_end(chars: &[char], start: usize, end: usize) -> usize {
    let mut i = start + 1;
    while i < end {
        match chars[i] {
            '\\' => i += 2,
            '"' => return (i + 1).min(end),
            _ => i += 1,
        }
    }
    end
}

fn graphql_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    let mut in_block = false;

    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let triple = trimmed.matches("\"\"\"").count();
        if in_block {
            if triple % 2 == 1 {
                in_block = false;
            }
            continue;
        }
        if triple % 2 == 1 {
            in_block = true;
            continue;
        }
        if triple > 0 || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let words = words(trimmed);
        let mut index = 0;
        if words.first().is_some_and(|(word, _)| word == "extend") {
            index = 1;
        }
        let Some((keyword, _)) = words.get(index) else {
            continue;
        };
        let kind = match keyword.as_str() {
            "type" | "interface" | "input" | "enum" | "union" | "scalar" => SymbolKind::Type,
            "query" | "mutation" | "subscription" | "fragment" => SymbolKind::Function,
            "directive" => SymbolKind::Key,
            _ => continue,
        };
        let Some((raw_name, offset)) = words.get(index + 1) else {
            continue;
        };
        let name = raw_name
            .trim_start_matches('@')
            .trim_end_matches(['{', '(', '[', ':', '!', ',']);
        if name.is_empty() || name == "{" || found.iter().any(|symbol| symbol.name == name) {
            continue;
        }
        found.push(Symbol::new(
            name.to_string(),
            kind,
            line_no,
            indent + offset,
        ));
    }

    found
}

/// Whitespace-separated words with their character offsets in `line`.
fn words(line: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (index, c) in line.chars().enumerate() {
        if c.is_whitespace() {
            if let Some(start) = start.take() {
                let word = line.chars().skip(start).take(index - start).collect();
                out.push((word, start));
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(start) = start {
        let word = line.chars().skip(start).collect();
        out.push((word, start));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        GraphqlProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_graphql_files() {
        let descriptor = GraphqlProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Graphql);
        assert!(descriptor.extensions.contains(&"graphql"));
        assert!(descriptor.extensions.contains(&"gql"));
        assert!(descriptor.extensions.contains(&"graphqls"));
    }

    #[test]
    fn highlights_operations_variables_directives_and_types() {
        let spans = highlighted("query User($id: ID!) @include(if: $flag) { user }");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "query" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "$id" && *kind == TokenKind::Constant)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "@include" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "ID" && *kind == TokenKind::Type)
        );
    }

    #[test]
    fn highlights_strings_comments_and_blocks() {
        let spans = highlighted(r#"field(arg: "value") # note"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"value\"" && *kind == TokenKind::String)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "# note" && *kind == TokenKind::Comment)
        );

        let (_, state) = GraphqlProvider.highlight("\"\"\"first", HighlightState::default());
        assert_eq!(state.mode, LexMode::MultiLineString { indented: false });
        let (spans, state) = GraphqlProvider.highlight("second\"\"\"", state);
        assert_eq!(state.mode, LexMode::None);
        assert_eq!(spans[0].kind, TokenKind::String);
    }

    #[test]
    fn outlines_schema_and_operations() {
        let text = "schema { query: Query }\nextend type User implements Node {\n  id: ID!\n}\nquery CurrentUser { me { id } }\nfragment UserFields on User { id }\ndirective @auth on FIELD_DEFINITION\n";
        let symbols = graphql_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["User", "CurrentUser", "UserFields", "auth"]);
        assert_eq!(symbols[0].kind, SymbolKind::Type);
        assert_eq!(symbols[1].kind, SymbolKind::Function);
    }

    #[test]
    fn diagnoses_unbalanced_delimiters() {
        let diagnostics = GraphqlProvider.diagnostics("query Q { user { id }\n");
        assert!(!diagnostics.is_empty());
        assert!(
            GraphqlProvider
                .diagnostics("query Q { user { id } }\n")
                .is_empty()
        );
    }

    #[test]
    fn completes_keywords_and_directives() {
        let completions = GraphqlProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "query"));
        assert!(completions.iter().any(|item| item.label == "type"));
        assert!(completions.iter().any(|item| item.label == "@include"));
    }

    #[test]
    fn hovers_keywords_and_definitions() {
        let text = "type User { id: ID }\n";
        let keyword = GraphqlProvider.hover(text, 0, 2).expect("keyword hover");
        assert_eq!(keyword.title, "type");
        let definition = GraphqlProvider.hover(text, 0, 7).expect("type hover");
        assert_eq!(definition.title, "type User");
    }

    #[test]
    fn detects_graphql_files_by_extension() {
        let dir =
            std::env::temp_dir().join(format!("kemori-graphql-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["schema.graphql", "query.gql", "schema.graphqls"] {
            let path = dir.join(name);
            std::fs::write(&path, "type Query { hello: String }\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(detected.language, LanguageId::Graphql, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
