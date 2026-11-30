//! Clojure provider.
//!
//! Built-in and offline: `;` comments, strings, regex literals, character
//! literals, keywords, dispatch macros (`#_`, `#(` …), numbers, symbols and
//! operators. The symbol outline covers namespaces, vars, functions, macros,
//! protocols, records/types and multimethods. Structural diagnostics reuse the
//! shared delimiter checker. clojure-lsp supplies semantic navigation and
//! cljfmt formats.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::{push_merged, scan_number};
use crate::language::detection::LanguageDescriptor;
use crate::language::format::FormatOutcome;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Location, Symbol, SymbolKind};

use std::path::Path;

const SPECIAL_FORMS: &[&str] = &[
    "async",
    "binding",
    "case",
    "catch",
    "comment",
    "cond",
    "condp",
    "declare",
    "def",
    "definterface",
    "defmacro",
    "defmethod",
    "defmulti",
    "defn",
    "defn-",
    "defonce",
    "defprotocol",
    "defrecord",
    "defstruct",
    "deftype",
    "defer",
    "do",
    "finally",
    "fn",
    "go",
    "go-loop",
    "if",
    "if-let",
    "if-not",
    "if-some",
    "import",
    "in-ns",
    "let",
    "letfn",
    "loop",
    "new",
    "ns",
    "quote",
    "recur",
    "refer",
    "require",
    "set!",
    "throw",
    "try",
    "use",
    "var",
    "when",
    "when-let",
    "when-not",
    "when-some",
    "with-open",
    "with-redefs",
];

const CONSTANTS: &[&str] = &["false", "nil", "true"];

const BUILTIN_TYPES: &[&str] = &[
    "Atom",
    "Boolean",
    "Character",
    "Double",
    "Exception",
    "Float",
    "Integer",
    "Keyword",
    "List",
    "Long",
    "Map",
    "Number",
    "Object",
    "PersistentArrayMap",
    "PersistentHashSet",
    "PersistentList",
    "PersistentVector",
    "Seq",
    "Set",
    "String",
    "Symbol",
    "Throwable",
    "Vector",
];

const CORE_FUNCTIONS: &[(&str, &str)] = &[
    (
        "assoc",
        "Return a collection with a key associated to a value.",
    ),
    ("assoc-in", "Associate a value at a nested path."),
    ("atom", "Create an atom holding a value."),
    ("conj", "Add elements to a collection."),
    ("count", "Number of items in a collection."),
    ("deref", "Dereference an atom, ref or future."),
    ("dissoc", "Remove a key from a map."),
    ("filter", "Keep items that satisfy a predicate."),
    ("first", "The first item of a sequence."),
    ("get", "Look up a key in a collection."),
    ("get-in", "Look up a value at a nested path."),
    ("into", "Pour one collection into another."),
    ("keys", "The keys of a map."),
    ("map", "Transform every item of a collection."),
    ("mapv", "Map into a vector."),
    ("merge", "Merge maps from left to right."),
    ("nth", "The item at an index."),
    ("prn", "Print values readably."),
    ("println", "Print values with a newline."),
    ("range", "Generate a range of numbers."),
    ("reduce", "Reduce a collection with a function."),
    ("remove", "Drop items that satisfy a predicate."),
    ("reset!", "Set an atom to a new value."),
    ("rest", "All but the first item of a sequence."),
    ("seq", "A sequence over a collection."),
    ("str", "Concatenate values as a string."),
    ("swap!", "Update an atom with a function."),
    ("update", "Update a value in a collection."),
    ("update-in", "Update a value at a nested path."),
    ("vals", "The values of a map."),
    ("vec", "Turn a collection into a vector."),
];

pub struct ClojureProvider;

impl LanguageProvider for ClojureProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Clojure
    }

    fn display_name(&self) -> &'static str {
        "Clojure"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Clojure,
            extensions: &["clj", "cljs", "cljc", "cljx", "edn", "bb"],
            project_markers: &["deps.edn", "project.clj", "shadow-cljs.edn", "bb.edn"],
            file_names: &[],
            shebangs: &[],
            content_hints: &["(ns ", "(def", "(defn ", "(require "],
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
        clojure_symbols(text)
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = clojure_word_at(text, line, col)?;
        clojure_symbols(text).into_iter().find(|symbol| {
            symbol.name == word
                || symbol.name == word.rsplit('/').next().unwrap_or(&word)
                || symbol.name == word.rsplit('.').next().unwrap_or(&word)
        })
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match clojure_word_at(text, line, col) {
            Some(word) => crate::language::symbols::locations_of_word(text, &word),
            None => Vec::new(),
        }
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        let mut completions: Vec<Completion> = SPECIAL_FORMS
            .iter()
            .map(|word| Completion::new(*word, CompletionKind::Keyword))
            .collect();
        completions.extend(
            BUILTIN_TYPES
                .iter()
                .map(|word| Completion::new(*word, CompletionKind::Type)),
        );
        completions.extend(
            CONSTANTS
                .iter()
                .map(|word| Completion::new(*word, CompletionKind::Constant)),
        );
        completions.extend(CORE_FUNCTIONS.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "clojure.core function".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::cljfmt(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("cljfmt")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = clojure_word_at(text, line, col)?;
        if SPECIAL_FORMS.iter().any(|form| *form == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                None,
                vec!["Clojure special form".to_string()],
            ));
        }
        if BUILTIN_TYPES.iter().any(|builtin| *builtin == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                Some(SymbolKind::Type),
                vec!["Clojure runtime type".to_string()],
            ));
        }
        if let Some((_, doc)) = CORE_FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Function),
                vec![doc.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &clojure_symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        ";"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;

        if matches!(state.mode, LexMode::MultiLineString { .. }) {
            let (end, closed) = scan_string_body(&chars, 0);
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

            if c == ';' {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }

            // Character literals such as `\(` or `\newline`.
            if c == '\\' && next.is_some_and(|c| !c.is_whitespace()) {
                let mut j = i + 1;
                if is_delimiter(chars[j]) {
                    j += 1;
                } else {
                    while j < len && !chars[j].is_whitespace() && !is_delimiter(chars[j]) {
                        j += 1;
                    }
                }
                push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::String));
                i = j;
                continue;
            }

            // Regex literals: the `#` belongs to the literal.
            if c == '#' && next == Some('"') {
                let (end, closed) = scan_string_body(&chars, i + 2);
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
            if c == '"' {
                let (end, closed) = scan_string_body(&chars, i + 1);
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

            // Dispatch macros: #_ #( #{ #? #' #^ ## …
            if c == '#' {
                let end = if next.is_some_and(|c| {
                    matches!(
                        c,
                        '_' | '(' | '{' | '?' | '\'' | '^' | '!' | '=' | '<' | '>'
                    )
                }) {
                    i + 2
                } else {
                    i + 1
                };
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Macro));
                i = end;
                continue;
            }

            if c == ':' {
                let mut j = i + 1;
                if chars.get(j) == Some(&':') {
                    j += 1;
                }
                while j < len && is_symbol_char(chars[j]) {
                    j += 1;
                }
                let kind = if j > i + 1 {
                    TokenKind::Constant
                } else {
                    TokenKind::Operator
                };
                push_merged(&mut spans, HighlightSpan::new(i, j, kind));
                i = j;
                continue;
            }

            if c.is_ascii_digit()
                || (c == '-'
                    && next.is_some_and(|c| c.is_ascii_digit())
                    && !chars
                        .get(i.wrapping_sub(1))
                        .is_some_and(|c| is_symbol_char(*c)))
            {
                let end = scan_number(&chars, i);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Number));
                i = end;
                continue;
            }

            if is_symbol_start(c) {
                let mut j = i;
                while j < len && is_symbol_char(chars[j]) {
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                let base = word.rsplit(['/', '.']).next().unwrap_or(&word);
                let kind = if SPECIAL_FORMS.contains(&word.as_str()) {
                    TokenKind::Keyword
                } else if CONSTANTS.contains(&word.as_str()) {
                    TokenKind::Constant
                } else if CORE_FUNCTIONS.iter().any(|(name, _)| *name == base) {
                    TokenKind::Function
                } else if BUILTIN_TYPES.contains(&base)
                    || word.chars().next().is_some_and(char::is_uppercase)
                {
                    TokenKind::Type
                } else if word.chars().all(is_operator_char) {
                    TokenKind::Operator
                } else {
                    TokenKind::Plain
                };
                push_merged(&mut spans, HighlightSpan::new(i, j, kind));
                i = j;
                continue;
            }

            if matches!(
                c,
                '(' | ')' | '[' | ']' | '{' | '}' | '\'' | '@' | '`' | '~' | '^' | '&'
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

fn is_delimiter(c: char) -> bool {
    matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | ';')
}

fn is_operator_char(c: char) -> bool {
    matches!(
        c,
        '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '!' | '?' | '&' | '|' | '^' | '~' | '@'
    )
}

fn is_symbol_start(c: char) -> bool {
    c == '_'
        || c == '*'
        || c == '+'
        || c == '-'
        || c == '!'
        || c == '?'
        || c == '<'
        || c == '>'
        || c == '='
        || c == '/'
        || c.is_alphabetic()
}

fn is_symbol_char(c: char) -> bool {
    is_symbol_start(c) || c.is_alphanumeric() || matches!(c, '.' | '\'' | '#' | '$' | ':')
}

/// Scan the body of a string for its closing quote.
fn scan_string_body(chars: &[char], from: usize) -> (usize, bool) {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '"' => return (i + 1, true),
            _ => i += 1,
        }
    }
    (chars.len(), false)
}

/// The symbol at `(line, col)`, including Clojure's `- ? ! *` characters.
fn clojure_word_at(text: &str, line: usize, col: usize) -> Option<String> {
    let source = text.lines().nth(line)?;
    let chars: Vec<char> = source.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut start = col.min(chars.len().saturating_sub(1));
    if !is_symbol_char(chars[start]) {
        if start == 0 || !is_symbol_char(chars[start - 1]) {
            return None;
        }
        start -= 1;
    }
    let mut from = start;
    while from > 0 && is_symbol_char(chars[from - 1]) {
        from -= 1;
    }
    let mut to = start;
    while to + 1 < chars.len() && is_symbol_char(chars[to + 1]) {
        to += 1;
    }
    Some(chars[from..=to].iter().collect())
}

/// Top-level forms, with strings, comments and character literals masked out.
fn clojure_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let mut state = HighlightState::default();
    for (row, line) in text.lines().enumerate() {
        let (spans, next) = ClojureProvider.highlight(line, state);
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
        if chars.iter().take_while(|c| c.is_whitespace()).count() > 0 {
            continue;
        }
        if let Some(symbol) = clojure_line_symbol(&chars, row)
            && !symbols
                .iter()
                .any(|existing: &Symbol| existing.name == symbol.name)
        {
            symbols.push(symbol);
        }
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

fn clojure_line_symbol(chars: &[char], row: usize) -> Option<Symbol> {
    let tokens = tokens(chars);
    let (_, head) = tokens.first()?;
    let head = head.trim_start_matches('(');
    let (kind, start) = match head {
        "ns" => (SymbolKind::Module, 1),
        "def" => (SymbolKind::Variable, 1),
        "defonce" => (SymbolKind::Constant, 1),
        "defn" | "defn-" | "defmulti" => (SymbolKind::Function, 1),
        "defmethod" => (SymbolKind::Method, 1),
        "defmacro" => (SymbolKind::Macro, 1),
        "defprotocol" => (SymbolKind::Trait, 1),
        "defrecord" | "deftype" | "defstruct" => (SymbolKind::Struct, 1),
        "definterface" => (SymbolKind::Interface, 1),
        "declare" | "comment" => return None,
        _ => return None,
    };
    let (column, raw) = first_name(&tokens, start)?;
    let name = if kind == SymbolKind::Module {
        qualified_name(&raw)
    } else {
        symbol_name(&raw)
    }?;
    Some(Symbol::new(name, kind, row, column))
}

/// The first non-metadata token at or after `start`.
fn first_name(tokens: &[(usize, String)], start: usize) -> Option<(usize, String)> {
    let mut index = start;
    let mut in_map = false;
    while let Some((column, raw)) = tokens.get(index) {
        if in_map {
            in_map = !raw.ends_with('}');
            index += 1;
            continue;
        }
        if raw.starts_with('^') {
            if raw.contains('{') && !raw.contains('}') {
                in_map = true;
            }
            index += 1;
            if raw == "^" {
                index += 1;
            }
            continue;
        }
        if raw.starts_with('#') {
            index += 1;
            continue;
        }
        return Some((*column, raw.clone()));
    }
    None
}

fn symbol_name(token: &str) -> Option<String> {
    let name: String = token.chars().take_while(|c| is_symbol_char(*c)).collect();
    (!name.is_empty()).then_some(name)
}

fn qualified_name(token: &str) -> Option<String> {
    let name: String = token
        .chars()
        .take_while(|c| is_symbol_char(*c) || *c == '.')
        .collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests;
