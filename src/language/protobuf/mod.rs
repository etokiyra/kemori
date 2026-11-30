//! Protocol Buffer provider.
//!
//! Covers `.proto` schemas: comments (line and block), `syntax`/`package`/
//! `import`/`option`, messages, enums, services, RPCs, `oneof` and map fields.
//! Messages, enums, services and RPCs become symbols; structural delimiter
//! diagnostics reuse the shared checker, and the pinned Protols server adds
//! completion, hover, navigation and rename. Formatting runs through the
//! discovered `clang-format`.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const KEYWORDS: &[(&str, &str)] = &[
    ("syntax", "Declare the protobuf syntax version."),
    ("edition", "Select a protobuf edition."),
    ("package", "Declare the protobuf package."),
    ("import", "Import another .proto file."),
    ("option", "Set a file, message, field or service option."),
    ("message", "Define a message."),
    ("enum", "Define an enum."),
    ("service", "Define a service."),
    ("rpc", "Define a remote procedure call."),
    ("returns", "Declare an RPC's response type."),
    ("oneof", "Declare a group where at most one field is set."),
    ("map", "Declare a map field."),
    ("repeated", "Repeat a field zero or more times."),
    ("optional", "Mark a field as explicitly optional."),
    ("required", "Mark a proto2 field as required."),
    ("reserved", "Reserve field numbers or names."),
    ("extend", "Extend another message."),
    ("extensions", "Declare a range of extension numbers."),
    ("group", "Declare a proto2 group."),
    ("stream", "Stream requests or responses in an RPC."),
    ("public", "Re-export an import."),
    ("weak", "Import a weak dependency."),
];

const SCALARS: &[&str] = &[
    "double", "float", "int32", "int64", "uint32", "uint64", "sint32", "sint64", "fixed32",
    "fixed64", "sfixed32", "sfixed64", "bool", "string", "bytes",
];

pub struct ProtobufProvider;

impl LanguageProvider for ProtobufProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Protobuf
    }

    fn display_name(&self) -> &'static str {
        "Protobuf"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Protobuf,
            extensions: &["proto"],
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
        crate::language::format::clang_format(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("clang-format")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        proto_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        KEYWORDS
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    "protobuf keyword".to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .chain(SCALARS.iter().map(|name| {
                Completion::new(*name, CompletionKind::Type).with_metadata(
                    "protobuf scalar".to_string(),
                    String::new(),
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
        if SCALARS.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                Some(SymbolKind::Type),
                vec!["protobuf scalar type".to_string()],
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
        "//"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut next = HighlightState::default();
        let mut i = 0;

        if state.in_block_comment {
            if let Some(end) = find_seq(&chars, 0, "*/") {
                push(&mut spans, 0, end, TokenKind::Comment);
                i = end;
            } else {
                push(&mut spans, 0, len, TokenKind::Comment);
                return (
                    spans,
                    HighlightState {
                        in_block_comment: true,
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
            if chars[i..].starts_with(&['/', '/']) {
                push(&mut spans, i, len, TokenKind::Comment);
                break;
            }
            if chars[i..].starts_with(&['/', '*']) {
                if let Some(end) = find_seq(&chars, i, "*/") {
                    push(&mut spans, i, end, TokenKind::Comment);
                    i = end;
                } else {
                    push(&mut spans, i, len, TokenKind::Comment);
                    next.in_block_comment = true;
                    break;
                }
                continue;
            }
            if c == '"' || c == '\'' {
                let quote = c;
                let mut j = i + 1;
                while j < len && chars[j] != quote {
                    if chars[j] == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let stop = (j + 1).min(len);
                push(&mut spans, i, stop, TokenKind::String);
                i = stop;
                continue;
            }
            if c.is_ascii_digit()
                || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
            {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_'))
                {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Number);
                continue;
            }
            if matches!(
                c,
                '{' | '}' | '(' | ')' | '[' | ']' | '=' | ';' | ',' | '<' | '>'
            ) {
                push(&mut spans, i, i + 1, TokenKind::Operator);
                i += 1;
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
                } else if SCALARS.iter().any(|name| *name == word) {
                    Some(TokenKind::Type)
                } else if matches!(word.as_str(), "true" | "false") {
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

fn find_seq(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    let mut i = from;
    while i + needle.len() <= chars.len() {
        if chars[i..i + needle.len()] == needle[..] {
            return Some(i + needle.len());
        }
        i += 1;
    }
    None
}

fn proto_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    let mut in_block = false;

    for (line_no, line) in text.lines().enumerate() {
        if in_block {
            if line.contains("*/") {
                in_block = false;
            }
            continue;
        }
        if line.contains("/*") && !line.contains("*/") {
            in_block = true;
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let words = words(trimmed);
        let Some((keyword, _)) = words.first() else {
            continue;
        };
        let kind = match keyword.as_str() {
            "message" => SymbolKind::Struct,
            "enum" => SymbolKind::Enum,
            "service" => SymbolKind::Interface,
            "rpc" => SymbolKind::Function,
            _ => continue,
        };
        let Some((raw_name, offset)) = words.get(1) else {
            continue;
        };
        let name = raw_name
            .trim_end_matches(['{', '(', ':', ';', ','])
            .trim_start_matches('@');
        if name.is_empty() || found.iter().any(|symbol| symbol.name == name) {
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
        ProtobufProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_proto_files() {
        let descriptor = ProtobufProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Protobuf);
        assert!(descriptor.extensions.contains(&"proto"));
    }

    #[test]
    fn highlights_keywords_scalars_fields_and_strings() {
        let spans = highlighted(r#"message User { string name = 1; }"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "message" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "User" && *kind == TokenKind::Type)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "string" && *kind == TokenKind::Type)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "1" && *kind == TokenKind::Number)
        );

        let spans = highlighted(r#"option java_package = "com.example";"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"com.example\"" && *kind == TokenKind::String)
        );
    }

    #[test]
    fn highlights_line_and_block_comments() {
        let spans = highlighted("// line");
        assert_eq!(spans[0].1, TokenKind::Comment);
        let (_, state) = ProtobufProvider.highlight("/* start", HighlightState::default());
        assert!(state.in_block_comment);
        let (spans, state) = ProtobufProvider.highlight("end */", state);
        assert!(!state.in_block_comment);
        assert_eq!(spans[0].kind, TokenKind::Comment);
    }

    #[test]
    fn outlines_messages_enums_services_and_rpcs() {
        let text = "message User {\n  string name = 1;\n}\nenum Role { ADMIN = 0; }\nservice Users {\n  rpc Get (User) returns (User);\n}\n";
        let symbols = proto_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["User", "Role", "Users", "Get"]);
        assert_eq!(symbols[0].kind, SymbolKind::Struct);
        assert_eq!(symbols[1].kind, SymbolKind::Enum);
        assert_eq!(symbols[2].kind, SymbolKind::Interface);
        assert_eq!(symbols[3].kind, SymbolKind::Function);
    }

    #[test]
    fn diagnoses_unbalanced_delimiters() {
        let diagnostics = ProtobufProvider.diagnostics("message User {\n  string name = 1;\n");
        assert!(!diagnostics.is_empty());
        assert!(
            ProtobufProvider
                .diagnostics("message User { string name = 1; }\n")
                .is_empty()
        );
    }

    #[test]
    fn completes_keywords_and_scalars() {
        let completions = ProtobufProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "message"));
        assert!(completions.iter().any(|item| item.label == "rpc"));
        assert!(completions.iter().any(|item| item.label == "string"));
    }

    #[test]
    fn hovers_keywords_scalars_and_definitions() {
        let text = "message User { string name = 1; }\n";
        let keyword = ProtobufProvider.hover(text, 0, 2).expect("keyword hover");
        assert_eq!(keyword.title, "message");
        let scalar = ProtobufProvider.hover(text, 0, 18).expect("scalar hover");
        assert_eq!(scalar.title, "string");
        let definition = ProtobufProvider.hover(text, 0, 9).expect("message hover");
        assert!(definition.title.contains("User"));
    }

    #[test]
    fn detects_proto_files_by_extension() {
        let dir = std::env::temp_dir().join(format!("kemori-proto-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("user.proto");
        std::fs::write(&path, "syntax = \"proto3\";\nmessage User {}\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Protobuf);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
