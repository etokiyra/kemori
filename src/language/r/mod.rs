//! R language provider.
//!
//! R is expression-oriented: `#` comments, quoted and raw strings, `<-`
//! assignment, `%op%` infix operators, formulas and a large library of functions.
//! The provider highlights those forms, outlines top-level assignments and class
//! definitions, completes keywords/base functions, and checks delimiter balance.
//! The R language server (`languageserver`) is discovered when R and the package
//! are installed; Kemori does not provision an R runtime.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const KEYWORDS: &[&str] = &[
    "if", "else", "repeat", "while", "function", "for", "in", "next", "break", "return", "library",
    "require", "stop", "warning", "tryCatch", "switch",
];

const CONSTANTS: &[&str] = &[
    "TRUE",
    "FALSE",
    "NULL",
    "NA",
    "NA_integer_",
    "NA_real_",
    "NA_character_",
    "NA_complex_",
    "Inf",
    "NaN",
];

const BASE_FUNCTIONS: &[(&str, &str)] = &[
    ("c", "Combine values into a vector."),
    ("list", "Build a list."),
    ("data.frame", "Build a data frame."),
    ("print", "Print a value."),
    ("cat", "Concatenate and print."),
    ("paste", "Concatenate strings with a separator."),
    ("paste0", "Concatenate strings without a separator."),
    ("length", "Length of a vector or list."),
    ("seq", "Generate a sequence."),
    ("rep", "Repeat values."),
    ("mean", "Arithmetic mean."),
    ("sum", "Sum values."),
    ("min", "Minimum value."),
    ("max", "Maximum value."),
    ("lapply", "Apply a function over a list."),
    ("sapply", "Simplify the result of lapply."),
    ("vapply", "Apply a function with a checked return type."),
    ("apply", "Apply a function over array margins."),
    ("read.csv", "Read a CSV file."),
    ("write.csv", "Write a data frame to CSV."),
    ("readRDS", "Read an R data file."),
    ("saveRDS", "Write an R data file."),
    ("source", "Evaluate an R file."),
    ("setwd", "Change the working directory."),
    ("getwd", "Current working directory."),
    ("nrow", "Number of rows."),
    ("ncol", "Number of columns."),
    ("names", "Names of an object."),
    ("head", "First elements of an object."),
    ("tail", "Last elements of an object."),
    ("str", "Display the structure of an object."),
    ("summary", "Summarise an object."),
];

pub struct RProvider;

impl LanguageProvider for RProvider {
    fn id(&self) -> LanguageId {
        LanguageId::R
    }

    fn display_name(&self) -> &'static str {
        "R"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::R,
            extensions: &["r"],
            project_markers: &["DESCRIPTION"],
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
        ]
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        r_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        KEYWORDS
            .iter()
            .map(|name| Completion::new(*name, CompletionKind::Keyword))
            .chain(
                CONSTANTS
                    .iter()
                    .map(|name| Completion::new(*name, CompletionKind::Constant)),
            )
            .chain(BASE_FUNCTIONS.iter().map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Function).with_metadata(
                    "base R function".to_string(),
                    doc.to_string(),
                    None,
                )
            }))
            .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        if KEYWORDS.iter().any(|name| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                None,
                vec!["R keyword".to_string()],
            ));
        }
        if let Some((_, doc)) = BASE_FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Function),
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

    fn highlight(
        &self,
        line: &str,
        _state: HighlightState,
    ) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;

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
            if c == '%' {
                let start = i;
                i += 1;
                while i < len && chars[i] != '%' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Operator);
                continue;
            }
            if chars[i..].starts_with(&['<', '<', '-'])
                || chars[i..].starts_with(&['-', '>', '>'])
                || chars[i..].starts_with(&['<', '-'])
                || chars[i..].starts_with(&['-', '>'])
                || chars[i..].starts_with(&[':', ':', ':'])
                || chars[i..].starts_with(&[':', ':'])
                || chars[i..].starts_with(&['=', '='])
                || chars[i..].starts_with(&['!', '='])
                || chars[i..].starts_with(&['<', '='])
                || chars[i..].starts_with(&['>', '='])
                || chars[i..].starts_with(&['&', '&'])
                || chars[i..].starts_with(&['|', '|'])
                || chars[i..].starts_with(&['|', '>'])
            {
                let width = chars[i..]
                    .iter()
                    .take_while(|c| matches!(c, '<' | '>' | '-' | ':' | '=' | '!' | '&' | '|'))
                    .count();
                let width = width.max(1);
                push(&mut spans, i, i + width, TokenKind::Operator);
                i += width;
                continue;
            }
            if chars[i..].starts_with(&['r', '"']) || chars[i..].starts_with(&['r', '\'']) {
                let quote = chars[i + 1];
                let mut j = i + 2;
                while j < len && chars[j] != quote {
                    j += 1;
                }
                let stop = (j + 1).min(len);
                push(&mut spans, i, stop, TokenKind::String);
                i = stop;
                continue;
            }
            if c.is_ascii_digit()
                || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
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
                '{' | '}'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '='
                    | ','
                    | ';'
                    | '?'
                    | '+'
                    | '-'
                    | '*'
                    | '/'
                    | '^'
                    | '~'
                    | '$'
                    | '@'
                    | '&'
                    | '|'
                    | '!'
                    | ':'
                    | '\\'
            ) {
                push(&mut spans, i, i + 1, TokenKind::Operator);
                i += 1;
                continue;
            }
            if c.is_ascii_alphabetic() || c == '.' || c == '_' {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_'))
                {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let mut look = i;
                while look < len && chars[look].is_whitespace() {
                    look += 1;
                }
                let kind = if KEYWORDS.iter().any(|name| *name == word) {
                    Some(TokenKind::Keyword)
                } else if CONSTANTS.iter().any(|name| *name == word) {
                    Some(TokenKind::Constant)
                } else if chars.get(look) == Some(&'(') {
                    Some(TokenKind::Function)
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

fn r_symbols(text: &str) -> Vec<Symbol> {
    let mut found: Vec<Symbol> = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();

        // Class definitions use a quoted name inside a call.
        if trimmed.starts_with("setClass(") || trimmed.starts_with("setGeneric(") {
            if let Some(open) = trimmed.find('"')
                && let Some(close) = trimmed[open + 1..].find('"')
            {
                let name = &trimmed[open + 1..open + 1 + close];
                if !name.is_empty() && !found.iter().any(|symbol| symbol.name == name) {
                    found.push(Symbol::new(
                        name,
                        SymbolKind::Type,
                        line_no,
                        indent + open + 1,
                    ));
                }
            }
            continue;
        }

        let mut chars = trimmed.char_indices().peekable();
        let Some((start, first)) = chars.next() else {
            continue;
        };
        if !(first.is_ascii_alphabetic() || first == '.' || first == '_') {
            continue;
        }
        let mut end = start + first.len_utf8();
        while let Some(&(index, c)) = chars.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_') {
                end = index + c.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let name = &trimmed[start..end];
        if found.iter().any(|symbol| symbol.name == name) {
            continue;
        }
        let rest = trimmed[end..].trim_start();
        let Some(rhs) = rest
            .strip_prefix("<<-")
            .or_else(|| rest.strip_prefix("<-"))
            .or_else(|| rest.strip_prefix('=').filter(|rhs| !rhs.starts_with('=')))
        else {
            continue;
        };
        let kind = if rhs.contains("function") {
            SymbolKind::Function
        } else if rhs.contains("R6Class") || rhs.contains("setRefClass") {
            SymbolKind::Type
        } else {
            SymbolKind::Variable
        };
        found.push(Symbol::new(name, kind, line_no, indent + start));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        RProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_r_files() {
        let descriptor = RProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::R);
        assert!(descriptor.extensions.contains(&"r"));
        assert!(descriptor.project_markers.contains(&"DESCRIPTION"));
        assert!(descriptor.file_names.is_empty());
    }

    #[test]
    fn highlights_assignment_keywords_strings_and_functions() {
        let spans = highlighted("x <- mean(c(1, 2, 3))");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "<-" && *kind == TokenKind::Operator)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "mean" && *kind == TokenKind::Function)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "c" && *kind == TokenKind::Function)
        );

        let spans = highlighted(r#"message <- "hello # not a comment""#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"hello # not a comment\""
                    && *kind == TokenKind::String)
        );
        let spans = highlighted("if (TRUE) NULL");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "if" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "TRUE" && *kind == TokenKind::Constant)
        );
    }

    #[test]
    fn highlights_comments_and_percent_operators() {
        let spans = highlighted("# comment");
        assert_eq!(spans[0].1, TokenKind::Comment);
        let spans = highlighted("x %in% y");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "%in%" && *kind == TokenKind::Operator)
        );
    }

    #[test]
    fn outlines_assignments_functions_and_classes() {
        let text =
            "x <- 1\nf <- function(a) a + 1\nPerson <- R6Class(\"Person\")\nsetClass(\"Point\")\n";
        let symbols = r_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["x", "f", "Person", "Point"]);
        assert_eq!(symbols[0].kind, SymbolKind::Variable);
        assert_eq!(symbols[1].kind, SymbolKind::Function);
        assert_eq!(symbols[2].kind, SymbolKind::Type);
    }

    #[test]
    fn outlines_tight_assignments() {
        let text = "y<-2\ng<-function(x)x\n";
        let symbols = r_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["y", "g"]);
        assert_eq!(symbols[1].kind, SymbolKind::Function);
        assert!(r_symbols("x == 1\n").is_empty());
    }

    #[test]
    fn diagnoses_unbalanced_delimiters() {
        let diagnostics = RProvider.diagnostics("f <- function(x) {\n");
        assert!(!diagnostics.is_empty());
        assert!(
            RProvider
                .diagnostics("f <- function(x) { x + 1 }\n")
                .is_empty()
        );
    }

    #[test]
    fn completes_keywords_functions_and_constants() {
        let completions = RProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "function"));
        assert!(completions.iter().any(|item| item.label == "mean"));
        assert!(completions.iter().any(|item| item.label == "TRUE"));
    }

    #[test]
    fn hovers_functions_and_definitions() {
        let text = "f <- function(x) x\n";
        let function = RProvider.hover(text, 0, 1).expect("definition hover");
        assert!(function.title.contains("f"));
        let keyword = RProvider.hover(text, 0, 6).expect("keyword hover");
        assert_eq!(keyword.title, "function");
    }

    #[test]
    fn detects_r_files_and_project_markers() {
        let dir = std::env::temp_dir().join(format!("kemori-r-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["script.R", "analysis.r"] {
            let path = dir.join(name);
            std::fs::write(&path, "x <- 1\n").unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(detected.language, LanguageId::R, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
