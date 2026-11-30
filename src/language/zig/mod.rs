//! Zig language provider.
//!
//! Zig's surface syntax is small enough for a lexical provider: `//` comments,
//! quoted and multiline strings, `@builtin` calls, primitive types, declarations
//! and punctuation. Declarations become symbols, delimiter balance is checked
//! with the shared helper, and the pinned `zls` server adds semantic completion,
//! hover and navigation. Formatting uses the Zig toolchain's `zig fmt`.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const KEYWORDS: &[&str] = &[
    "align",
    "allowzero",
    "and",
    "anyframe",
    "anytype",
    "asm",
    "async",
    "await",
    "break",
    "callconv",
    "catch",
    "comptime",
    "const",
    "continue",
    "defer",
    "else",
    "enum",
    "errdefer",
    "error",
    "export",
    "extern",
    "fn",
    "for",
    "if",
    "inline",
    "linksection",
    "noalias",
    "noinline",
    "nosuspend",
    "not",
    "opaque",
    "or",
    "orelse",
    "packed",
    "pub",
    "resume",
    "return",
    "struct",
    "suspend",
    "switch",
    "test",
    "threadlocal",
    "try",
    "union",
    "unreachable",
    "usingnamespace",
    "var",
    "volatile",
    "while",
];

const TYPES: &[&str] = &[
    "bool",
    "void",
    "noreturn",
    "type",
    "anyerror",
    "anyframe",
    "anytype",
    "isize",
    "usize",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "f16",
    "f32",
    "f64",
    "f80",
    "f128",
    "c_char",
    "c_short",
    "c_ushort",
    "c_int",
    "c_uint",
    "c_long",
    "c_ulong",
    "c_longlong",
    "c_ulonglong",
    "c_longdouble",
];

const BUILTINS: &[&str] = &[
    "@abs",
    "@alignCast",
    "@alignOf",
    "@as",
    "@atomicLoad",
    "@atomicRmw",
    "@atomicStore",
    "@bitCast",
    "@branchHint",
    "@call",
    "@cmpxchgStrong",
    "@cmpxchgWeak",
    "@compileError",
    "@compileLog",
    "@embedFile",
    "@enumFromInt",
    "@errorName",
    "@errorReturnTrace",
    "@exp",
    "@extern",
    "@field",
    "@fieldParentPtr",
    "@floatFromInt",
    "@floor",
    "@hasDecl",
    "@hasField",
    "@import",
    "@intCast",
    "@intFromEnum",
    "@intFromFloat",
    "@log",
    "@max",
    "@memcpy",
    "@memset",
    "@min",
    "@mod",
    "@mulWithOverflow",
    "@offsetOf",
    "@panic",
    "@ptrCast",
    "@ptrFromInt",
    "@reduce",
    "@rem",
    "@round",
    "@select",
    "@setEvalBranchQuota",
    "@setRuntimeSafety",
    "@shuffle",
    "@sin",
    "@sizeOf",
    "@splat",
    "@sqrt",
    "@tagName",
    "@This",
    "@trunc",
    "@typeInfo",
    "@typeName",
    "@unionInit",
    "@Vector",
];

pub struct ZigProvider;

impl LanguageProvider for ZigProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Zig
    }

    fn display_name(&self) -> &'static str {
        "Zig"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Zig,
            extensions: &["zig", "zon"],
            project_markers: &["build.zig"],
            file_names: &["build.zig", "build.zig.zon"],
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

    fn format(
        &self,
        _path: &std::path::Path,
        text: &str,
    ) -> crate::language::format::FormatOutcome {
        crate::language::format::zig(text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("zig")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        zig_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        KEYWORDS
            .iter()
            .map(|name| Completion::new(*name, CompletionKind::Keyword))
            .chain(
                TYPES
                    .iter()
                    .map(|name| Completion::new(*name, CompletionKind::Type)),
            )
            .chain(
                BUILTINS
                    .iter()
                    .map(|name| Completion::new(*name, CompletionKind::Function)),
            )
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if KEYWORDS.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                None,
                vec!["Zig keyword".to_string()],
            ));
        }
        if TYPES.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                Some(SymbolKind::Type),
                vec!["Zig primitive type".to_string()],
            ));
        }
        if BUILTINS.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                Some(SymbolKind::Function),
                vec!["Zig builtin".to_string()],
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

    fn highlight(
        &self,
        line: &str,
        _state: HighlightState,
    ) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;

        // A line beginning with `\\` is a Zig multiline string literal.
        let first = chars.iter().position(|c| !c.is_whitespace());
        if let Some(first) = first
            && chars[first..].starts_with(&['\\', '\\'])
        {
            push(&mut spans, first, len, TokenKind::String);
            return (spans, HighlightState::default());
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
            if c == '@' {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Macro);
                continue;
            }
            if c.is_ascii_digit() {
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
                '{' | '}'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '='
                    | ';'
                    | ','
                    | ':'
                    | '.'
                    | '?'
                    | '+'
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
                    | '~'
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
                let kind = if KEYWORDS.iter().any(|name| *name == word) {
                    Some(TokenKind::Keyword)
                } else if TYPES.iter().any(|name| *name == word) {
                    Some(TokenKind::Type)
                } else if matches!(word.as_str(), "true" | "false" | "null" | "undefined") {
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

        (spans, HighlightState::default())
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

fn zig_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let words = words(trimmed);
        let Some((index, keyword)) = words
            .iter()
            .enumerate()
            .find(|(_, (word, _))| matches!(word.as_str(), "fn" | "const" | "var" | "test"))
            .map(|(index, (word, _))| (index, word))
        else {
            continue;
        };
        let Some((raw_name, offset)) = words.get(index + 1) else {
            continue;
        };
        let (name, kind) = if keyword == "test" {
            (
                raw_name
                    .trim_matches('"')
                    .split('"')
                    .next()
                    .unwrap_or("")
                    .to_string(),
                SymbolKind::Function,
            )
        } else {
            let name = raw_name
                .split(['(', '=', ':', ',', '{', ';'])
                .next()
                .unwrap_or("")
                .to_string();
            let kind = if keyword == "fn" {
                SymbolKind::Function
            } else if line.split_once('=').is_some_and(|(_, rhs)| {
                ["struct", "enum", "union", "error", "opaque"]
                    .iter()
                    .any(|keyword| rhs.split_whitespace().any(|word| word == *keyword))
            }) {
                SymbolKind::Type
            } else if keyword == "const" {
                SymbolKind::Constant
            } else {
                SymbolKind::Variable
            };
            (name, kind)
        };
        if name.is_empty() || name == "_" || name == "self" {
            continue;
        }
        if found.iter().any(|symbol| symbol.name == name) {
            continue;
        }
        found.push(Symbol::new(name, kind, line_no, indent + offset));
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
        ZigProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_zig_files() {
        let descriptor = ZigProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Zig);
        assert!(descriptor.extensions.contains(&"zig"));
        assert!(descriptor.extensions.contains(&"zon"));
        assert!(descriptor.project_markers.contains(&"build.zig"));
    }

    #[test]
    fn highlights_keywords_types_builtins_and_strings() {
        let spans = highlighted("const x: u32 = @intCast(42);");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "const" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "u32" && *kind == TokenKind::Type)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "@intCast" && *kind == TokenKind::Macro)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "42" && *kind == TokenKind::Number)
        );

        let spans = highlighted(r#"const s = "hello // not a comment";"#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"hello // not a comment\""
                    && *kind == TokenKind::String)
        );
    }

    #[test]
    fn highlights_comments_and_multiline_strings() {
        let spans = highlighted("// comment");
        assert_eq!(spans[0].1, TokenKind::Comment);
        let spans = highlighted("    \\\\multiline");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\\\\multiline" && *kind == TokenKind::String)
        );
    }

    #[test]
    fn outlines_functions_types_and_tests() {
        let text = "const std = @import(\"std\");\npub const Point = struct {\n    x: f32,\n};\npub fn main() void {}\ntest \"adds\" {}\n";
        let symbols = zig_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["std", "Point", "main", "adds"]);
        assert_eq!(symbols[0].kind, SymbolKind::Constant);
        assert_eq!(symbols[1].kind, SymbolKind::Type);
        assert_eq!(symbols[2].kind, SymbolKind::Function);
    }

    #[test]
    fn diagnoses_unbalanced_delimiters() {
        let diagnostics = ZigProvider.diagnostics("fn main() void {\n");
        assert!(!diagnostics.is_empty());
        assert!(ZigProvider.diagnostics("fn main() void {}\n").is_empty());
    }

    #[test]
    fn completes_keywords_types_and_builtins() {
        let completions = ZigProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "fn"));
        assert!(completions.iter().any(|item| item.label == "u32"));
        assert!(completions.iter().any(|item| item.label == "@import"));
    }

    #[test]
    fn hovers_keywords_types_and_definitions() {
        let text = "pub const Point = struct { x: f32 };\n";
        let keyword = ZigProvider.hover(text, 0, 1).expect("keyword hover");
        assert_eq!(keyword.title, "pub");
        let type_hover = ZigProvider.hover(text, 0, 31).expect("type hover");
        assert_eq!(type_hover.title, "f32");
        let definition = ZigProvider.hover(text, 0, 11).expect("definition hover");
        assert!(definition.title.contains("Point"));
    }

    #[test]
    fn detects_zig_files_by_extension() {
        let dir = std::env::temp_dir().join(format!("kemori-zig-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("main.zig");
        std::fs::write(&path, "pub fn main() void {}\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Zig);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
