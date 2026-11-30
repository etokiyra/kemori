//! Julia provider.
//!
//! Built-in and offline: `#` line comments, nested `#= … =#` block comments,
//! strings (including `"""` triple strings), command literals, character
//! literals, macros, keywords, types, numbers and operators. The symbol outline
//! covers modules, structs, abstract/primitive types, functions, macros and
//! top-level constants/bindings. Structural diagnostics reuse the shared
//! delimiter checker. LanguageServer.jl supplies semantic navigation when
//! installed; `jlfmt` formats when JuliaFormatter's CLI app is installed.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::{push_merged, scan_number, scan_quoted};
use crate::language::detection::LanguageDescriptor;
use crate::language::format::FormatOutcome;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, LexMode, TokenKind,
};
use crate::language::symbols::{Location, Symbol, SymbolKind};

use std::path::Path;

const KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "baremodule",
    "begin",
    "break",
    "catch",
    "const",
    "continue",
    "do",
    "else",
    "elseif",
    "end",
    "export",
    "finally",
    "for",
    "function",
    "global",
    "if",
    "import",
    "in",
    "let",
    "local",
    "macro",
    "module",
    "mutable",
    "outer",
    "primitive",
    "public",
    "quote",
    "return",
    "struct",
    "try",
    "type",
    "using",
    "where",
    "while",
];

const CONSTANTS: &[&str] = &["false", "missing", "nothing", "true"];

const BUILTINS: &[&str] = &[
    "AbstractArray",
    "AbstractDict",
    "AbstractString",
    "Any",
    "Array",
    "Bool",
    "Channel",
    "Char",
    "Dict",
    "Exception",
    "Float16",
    "Float32",
    "Float64",
    "Function",
    "IO",
    "IOStream",
    "Int",
    "Int8",
    "Int16",
    "Int32",
    "Int64",
    "Integer",
    "Matrix",
    "Missing",
    "NamedTuple",
    "Nothing",
    "Number",
    "Pair",
    "Ptr",
    "Real",
    "Ref",
    "Set",
    "String",
    "Symbol",
    "Task",
    "Tuple",
    "Type",
    "UInt",
    "UInt8",
    "UInt16",
    "UInt32",
    "UInt64",
    "Union",
    "Vector",
];

const FUNCTIONS: &[(&str, &str)] = &[
    ("append!", "Append elements to a collection."),
    ("collect", "Materialise an iterator as an array."),
    (
        "eachindex",
        "Iterate over the valid indices of a collection.",
    ),
    ("enumerate", "Pair each element with its index."),
    ("error", "Raise an error with a message."),
    ("filter", "Keep elements that satisfy a predicate."),
    ("foldl", "Fold a collection from the left."),
    ("join", "Join strings with a delimiter."),
    ("length", "Number of elements in a collection."),
    ("map", "Transform every element of a collection."),
    ("open", "Open a file or stream."),
    ("parse", "Parse a value from a string."),
    ("print", "Print a value to standard output."),
    ("println", "Print a value and a newline."),
    ("push!", "Add an element to a collection."),
    ("range", "Construct a range of values."),
    ("read", "Read bytes or parse a value."),
    ("reduce", "Reduce a collection with an operator."),
    ("show", "Render a value for display."),
    ("size", "Dimensions of an array."),
    ("sort", "Sort a collection."),
    ("sort!", "Sort a collection in place."),
    ("split", "Split a string on a delimiter."),
    ("string", "Convert values to a string."),
    ("sum", "Sum the elements of a collection."),
    ("throw", "Throw an exception."),
    ("write", "Write bytes or a string."),
    ("zeros", "Allocate an array filled with zeros."),
    ("ones", "Allocate an array filled with ones."),
    ("zip", "Iterate over several collections in parallel."),
];

pub struct JuliaProvider;

impl LanguageProvider for JuliaProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Julia
    }

    fn display_name(&self) -> &'static str {
        "Julia"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Julia,
            extensions: &["jl"],
            project_markers: &["Project.toml", "JuliaProject.toml"],
            file_names: &[],
            shebangs: &[],
            content_hints: &["function ", "struct ", "module ", "using ", "end"],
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
        julia_symbols(text)
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = julia_word_at(text, line, col)?;
        julia_symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match julia_word_at(text, line, col) {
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
        completions.extend(
            CONSTANTS
                .iter()
                .map(|word| Completion::new(*word, CompletionKind::Constant)),
        );
        completions.extend(FUNCTIONS.iter().map(|(name, doc)| {
            Completion::new(*name, CompletionKind::Function).with_metadata(
                "Julia function".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::jlfmt(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("jlfmt")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = julia_word_at(text, line, col)?;
        if KEYWORDS.iter().any(|keyword| *keyword == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                None,
                vec!["Julia keyword".to_string()],
            ));
        }
        if BUILTINS.iter().any(|builtin| *builtin == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                Some(SymbolKind::Type),
                vec!["Julia standard-library type".to_string()],
            ));
        }
        if let Some((_, doc)) = FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                format!("{word}()"),
                Some(SymbolKind::Function),
                vec![doc.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &julia_symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "#"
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

            if c == '#' && next == Some('=') {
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
            if c == '#' {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }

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
            if c == '"' {
                let end = scan_quoted(&chars, i, c);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                i = end;
                continue;
            }
            if c == '`' {
                let end = scan_quoted(&chars, i, c);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                i = end;
                continue;
            }
            if c == '\'' {
                let end = scan_quoted(&chars, i, c);
                let content = end.saturating_sub(i + 2);
                let is_char = end > i + 1
                    && chars.get(end.saturating_sub(1)) == Some(&'\'')
                    && (content == 1 || (content > 1 && chars.get(i + 1) == Some(&'\\')));
                if is_char {
                    push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                    i = end;
                    continue;
                }
            }

            if c == '@' && next == Some('.') {
                push_merged(&mut spans, HighlightSpan::new(i, i + 2, TokenKind::Macro));
                i += 2;
                continue;
            }
            if c == '@' && chars.get(i + 1).is_some_and(|c| is_ident_start(*c)) {
                let mut j = i + 1;
                while j < len && is_ident_continue(chars[j]) {
                    j += 1;
                }
                push_merged(&mut spans, HighlightSpan::new(i, j, TokenKind::Macro));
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
                    if chars[j] == '!' && chars.get(j + 1) == Some(&'=') {
                        break;
                    }
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                let kind = if KEYWORDS.contains(&word.as_str()) {
                    TokenKind::Keyword
                } else if CONSTANTS.contains(&word.as_str()) {
                    TokenKind::Constant
                } else if BUILTINS.contains(&word.as_str())
                    || word.chars().next().is_some_and(char::is_uppercase)
                {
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
                    | '\\'
                    | '^'
                    | '%'
                    | '<'
                    | '>'
                    | '!'
                    | '&'
                    | '|'
                    | '?'
                    | ':'
                    | ';'
                    | ','
                    | '.'
                    | '~'
                    | '$'
                    | '@'
                    | '\''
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

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c == '!' || c.is_alphanumeric()
}

/// Scan a (possibly resumed) nested `#= … =#` block comment.
fn scan_block_comment(chars: &[char], from: usize, mut depth: u8) -> (usize, u8) {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == '#' && chars[i + 1] == '=' {
            depth = depth.saturating_add(1);
            i += 2;
        } else if chars[i] == '=' && chars[i + 1] == '#' {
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

/// The identifier under the cursor, including Julia's trailing `!`.
fn julia_word_at(text: &str, line: usize, col: usize) -> Option<String> {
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
        if chars[to + 1] == '!' && chars.get(to + 2) == Some(&'=') {
            break;
        }
        to += 1;
    }
    Some(chars[from..=to].iter().collect())
}

/// Top-level declarations, with strings and comments masked out.
fn julia_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let mut state = HighlightState::default();
    for (row, line) in text.lines().enumerate() {
        let (spans, next) = JuliaProvider.highlight(line, state);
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
        for symbol in julia_line_symbols(&chars, row) {
            if !symbols
                .iter()
                .any(|existing: &Symbol| existing.name == symbol.name)
            {
                symbols.push(symbol);
            }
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

fn julia_line_symbols(chars: &[char], row: usize) -> Vec<Symbol> {
    let tokens = tokens(chars);
    let mut out = Vec::new();
    for (index, (_column, word)) in tokens.iter().enumerate() {
        let word = word.as_str();
        let (kind, next) = match word {
            "module" | "baremodule" => (SymbolKind::Module, index + 1),
            "struct" => (SymbolKind::Struct, index + 1),
            "type"
                if tokens
                    .get(index.wrapping_sub(1))
                    .is_some_and(|(_, previous)| {
                        previous == "abstract" || previous == "primitive"
                    }) =>
            {
                (SymbolKind::Type, index + 1)
            }
            "function" => (SymbolKind::Function, index + 1),
            "macro" => (SymbolKind::Macro, index + 1),
            "const" => (SymbolKind::Constant, index + 1),
            _ => continue,
        };
        if let Some((name_col, raw)) = tokens.get(next)
            && let Some(name) = if kind == SymbolKind::Module {
                qualified_declaration_name(raw)
            } else {
                declaration_name(raw)
            }
        {
            let kind = if kind == SymbolKind::Constant && raw.contains('(') {
                SymbolKind::Function
            } else {
                kind
            };
            out.push(Symbol::new(name, kind, row, *name_col));
        }
        if kind == SymbolKind::Struct || kind == SymbolKind::Function {
            break;
        }
    }
    if !out.is_empty() {
        return out;
    }

    // Short function definitions and top-level assignments.
    for (index, (column, token)) in tokens.iter().enumerate() {
        let Some(name) = declaration_name(token) else {
            continue;
        };
        if token.contains('(') && tokens.iter().any(|(_, word)| word == "=") {
            out.push(Symbol::new(name, SymbolKind::Function, row, *column));
            break;
        }
        if !token.starts_with('@') && tokens.get(index + 1).is_some_and(|(_, word)| word == "=") {
            out.push(Symbol::new(name, SymbolKind::Variable, row, *column));
            break;
        }
    }
    out
}

/// A dotted module name such as `Base.Iterators`.
fn qualified_declaration_name(token: &str) -> Option<String> {
    let name: String = token
        .chars()
        .take_while(|c| is_ident_continue(*c) || *c == '.')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The leading name of a declaration token (`foo(x)`, `Foo{T}`, `Base.foo`).
fn declaration_name(token: &str) -> Option<String> {
    let token = token.trim_start_matches('@');
    let token = token.rsplit('.').next().unwrap_or(token);
    let name: String = token
        .chars()
        .take_while(|c| is_ident_continue(*c))
        .collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests;
