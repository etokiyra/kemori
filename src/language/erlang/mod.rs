//! Erlang provider.
//!
//! Built-in and offline: `%` comments, strings, quoted atoms, `$` character
//! literals, macros, attributes, numbers and operators. The symbol outline
//! covers modules, records, types, specs, callbacks, macros and function
//! clauses. Structural diagnostics reuse the shared delimiter checker. ELP
//! supplies semantic navigation and efmt formats.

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

const KEYWORDS: &[&str] = &[
    "after", "andalso", "begin", "band", "bnot", "bor", "bsl", "bsr", "bxor", "case", "catch",
    "div", "end", "fun", "if", "maybe", "not", "of", "orelse", "receive", "rem", "try", "when",
    "with",
];

const CONSTANTS: &[&str] = &["false", "ok", "true", "undefined"];

const BUILTIN_FUNCTIONS: &[(&str, &str)] = &[
    ("apply", "Apply a function to an argument list."),
    ("atom_to_binary", "Convert an atom to a binary."),
    ("binary_to_atom", "Convert a binary to an atom."),
    ("byte_size", "Size of a binary in bytes."),
    ("element", "Element of a tuple."),
    ("float", "Convert a number to a float."),
    ("hd", "Head of a list."),
    ("integer_to_list", "Convert an integer to a string."),
    ("iolist_to_binary", "Flatten an iolist into a binary."),
    ("is_atom", "Whether a value is an atom."),
    ("is_binary", "Whether a value is a binary."),
    ("is_integer", "Whether a value is an integer."),
    ("is_list", "Whether a value is a list."),
    ("is_map", "Whether a value is a map."),
    ("is_pid", "Whether a value is a process identifier."),
    ("length", "Length of a list."),
    ("list_to_atom", "Convert a string to an atom."),
    ("list_to_binary", "Convert a string to a binary."),
    ("list_to_integer", "Convert a string to an integer."),
    ("map_size", "Number of keys in a map."),
    ("max", "Larger of two values."),
    ("min", "Smaller of two values."),
    ("node", "Name of the local node."),
    ("now", "Current Erlang timestamp."),
    ("self", "Process identifier of the caller."),
    ("setelement", "Replace an element of a tuple."),
    ("size", "Size of a tuple or binary."),
    ("spawn", "Create a new process."),
    ("term_to_binary", "Serialise a term to a binary."),
    ("tl", "Tail of a list."),
    ("tuple_size", "Number of elements in a tuple."),
];

pub struct ErlangProvider;

impl LanguageProvider for ErlangProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Erlang
    }

    fn display_name(&self) -> &'static str {
        "Erlang"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Erlang,
            extensions: &["erl", "hrl", "escript", "xrl", "yrl"],
            project_markers: &["rebar.config", "erlang.mk", "Emakefile"],
            file_names: &["rebar.config", "Emakefile"],
            shebangs: &[],
            content_hints: &["-module(", "-export(", "-record(", "rebar3"],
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
        erlang_symbols(text)
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = erlang_word_at(text, line, col)?;
        erlang_symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match erlang_word_at(text, line, col) {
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
            CONSTANTS
                .iter()
                .map(|word| Completion::new(*word, CompletionKind::Constant)),
        );
        completions.extend(BUILTIN_FUNCTIONS.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "erlang module function".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::efmt(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("efmt")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = erlang_word_at(text, line, col)?;
        if KEYWORDS.iter().any(|keyword| *keyword == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                None,
                vec!["Erlang keyword".to_string()],
            ));
        }
        if let Some((_, doc)) = BUILTIN_FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Function),
                vec![doc.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &erlang_symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "%"
    }

    fn highlight(&self, line: &str, state: HighlightState) -> (Vec<HighlightSpan>, HighlightState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut i = 0;

        if let LexMode::Quoted(quote) = state.mode {
            let (end, closed) = scan_quoted_body(&chars, 0, quote);
            if end > 0 {
                push_merged(&mut spans, HighlightSpan::new(0, end, TokenKind::String));
            }
            if !closed {
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::Quoted(quote),
                        ..Default::default()
                    },
                );
            }
            i = end;
        }

        while i < len {
            let c = chars[i];
            let next = chars.get(i + 1).copied();

            if c == '%' {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }
            if c == '"' || c == '\'' {
                let (end, closed) = scan_quoted_body(&chars, i + 1, c);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                if !closed {
                    return (
                        spans,
                        HighlightState {
                            mode: LexMode::Quoted(c),
                            ..Default::default()
                        },
                    );
                }
                i = end;
                continue;
            }
            if c == '$' {
                let mut j = i + 1;
                if j < len {
                    if chars[j] == '\\' && j + 1 < len {
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::String));
                i = j;
                continue;
            }
            if c == '?' {
                let mut j = i + 1;
                while j < len && is_ident_continue(chars[j]) {
                    j += 1;
                }
                push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::Macro));
                i = j;
                continue;
            }
            if c == '-' && next.is_some_and(is_ident_start) {
                let mut j = i + 1;
                while j < len && is_ident_continue(chars[j]) {
                    j += 1;
                }
                let word: String = chars[i + 1..j].iter().collect();
                if ATTRIBUTES.contains(&word.as_str()) {
                    push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::Keyword));
                    i = j;
                    continue;
                }
            }
            if c.is_ascii_digit() {
                let end = scan_erlang_number(&chars, i);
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
                let kind = if KEYWORDS.contains(&word.as_str()) {
                    TokenKind::Keyword
                } else if CONSTANTS.contains(&word.as_str()) {
                    TokenKind::Constant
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
                    | '<'
                    | '>'
                    | '!'
                    | '&'
                    | '|'
                    | '^'
                    | ':'
                    | ';'
                    | ','
                    | '.'
                    | '~'
                    | '#'
                    | '@'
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

const ATTRIBUTES: &[&str] = &[
    "behaviour",
    "callback",
    "compile",
    "define",
    "else",
    "endif",
    "export",
    "file",
    "ifdef",
    "ifndef",
    "import",
    "include",
    "include_lib",
    "module",
    "opaque",
    "record",
    "spec",
    "type",
    "undef",
];

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@')
}

/// Scan the body of a quoted string or atom for its closing delimiter.
fn scan_quoted_body(chars: &[char], from: usize, quote: char) -> (usize, bool) {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            c if c == quote => return (i + 1, true),
            _ => i += 1,
        }
    }
    (chars.len(), false)
}

/// Scan Erlang numbers, including `Base#Digits` and exponents.
fn scan_erlang_number(chars: &[char], start: usize) -> usize {
    let mut end = scan_number(chars, start);
    if chars.get(end) == Some(&'#') {
        end += 1;
        while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
            end += 1;
        }
    }
    end
}

/// The identifier at `(line, col)`, including Erlang's `@` in atoms.
fn erlang_word_at(text: &str, line: usize, col: usize) -> Option<String> {
    let source = text.lines().nth(line)?;
    let chars: Vec<char> = source.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut start = col.min(chars.len().saturating_sub(1));
    if !is_ident_continue(chars[start]) {
        if start == 0 || !is_ident_continue(chars[start - 1]) {
            return None;
        }
        start -= 1;
    }
    let mut from = start;
    while from > 0 && is_ident_continue(chars[from - 1]) {
        from -= 1;
    }
    let mut to = start;
    while to + 1 < chars.len() && is_ident_continue(chars[to + 1]) {
        to += 1;
    }
    Some(chars[from..=to].iter().collect())
}

/// Top-level declarations, with strings and comments masked out.
fn erlang_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let mut state = HighlightState::default();
    for (row, line) in text.lines().enumerate() {
        let (spans, next) = ErlangProvider.highlight(line, state);
        state = next;
        let mut chars: Vec<char> = line.chars().collect();
        for span in &spans {
            let is_quoted_atom =
                span.kind == TokenKind::String && chars.get(span.range.start) == Some(&'\'');
            if matches!(span.kind, TokenKind::String | TokenKind::Comment) && !is_quoted_atom {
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
        if let Some(symbol) = erlang_line_symbol(&chars, row)
            && !symbols
                .iter()
                .any(|existing: &Symbol| existing.name == symbol.name)
        {
            symbols.push(symbol);
        }
    }
    symbols
}

fn erlang_line_symbol(chars: &[char], row: usize) -> Option<Symbol> {
    let text: String = chars.iter().collect();
    let trimmed = text.trim_start();
    let offset = text.chars().take_while(|c| c.is_whitespace()).count();
    if let Some(rest) = trimmed.strip_prefix('-') {
        return attribute_symbol(rest, row, offset + 1);
    }
    function_symbol(trimmed, row, offset)
}

fn attribute_symbol(rest: &str, row: usize, offset: usize) -> Option<Symbol> {
    let head_end = rest
        .find(|c: char| c.is_whitespace() || c == '(')
        .unwrap_or(rest.len());
    let head = &rest[..head_end];
    let remainder = &rest[head_end..];
    let kind = match head {
        "module" => SymbolKind::Module,
        "record" => SymbolKind::Struct,
        "define" => SymbolKind::Macro,
        "type" | "opaque" => SymbolKind::Type,
        "spec" | "callback" => SymbolKind::Function,
        _ => return None,
    };
    let (prefix, text) = trim_attribute_prefix(remainder);
    let (column, name) = attribute_name(text, offset + head_end + prefix)?;
    Some(Symbol::new(name, kind, row, column))
}

/// Skip whitespace and one opening parenthesis, returning the byte count taken.
fn trim_attribute_prefix(text: &str) -> (usize, &str) {
    let mut count = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() || c == '(' {
            count += c.len_utf8();
            rest = &rest[c.len_utf8()..];
        } else {
            break;
        }
    }
    (count, rest)
}

/// The first atom inside an attribute argument list, with its column.
fn attribute_name(text: &str, column: usize) -> Option<(usize, String)> {
    if let Some(rest) = text.strip_prefix('\'') {
        let end = rest.find('\'')?;
        return Some((column, rest[..end].to_string()));
    }
    let end = text
        .find(|c: char| !is_ident_continue(c))
        .unwrap_or(text.len());
    if end == 0 {
        return None;
    }
    Some((column, text[..end].to_string()))
}

fn function_symbol(text: &str, row: usize, offset: usize) -> Option<Symbol> {
    let end = text.find('(')?;
    let raw = &text[..end];
    let name = raw.trim_matches('\'').trim();
    if name.is_empty() || (!raw.starts_with('\'') && !raw.chars().all(is_ident_continue)) {
        return None;
    }
    let has_clause = text.contains("->");
    if !has_clause {
        return None;
    }
    Some(Symbol::new(name, SymbolKind::Function, row, offset))
}

#[cfg(test)]
mod tests;
