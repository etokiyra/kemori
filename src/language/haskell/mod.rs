//! Haskell provider.
//!
//! Built-in and offline: `--` line comments, nested `{- … -}` block comments,
//! `{-# … #-}` pragmas, regular strings, character literals, keywords, types,
//! numbers and operators. The symbol outline covers modules, data/newtype/type
//! declarations, classes and top-level functions/values. Structural diagnostics
//! reuse the shared delimiter checker. The Haskell Language Server supplies
//! semantic navigation and completion when installed; Fourmolu formats.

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
    "as",
    "case",
    "class",
    "data",
    "default",
    "deriving",
    "do",
    "else",
    "family",
    "forall",
    "foreign",
    "hiding",
    "if",
    "import",
    "in",
    "infix",
    "infixl",
    "infixr",
    "instance",
    "let",
    "mdo",
    "module",
    "newtype",
    "of",
    "pattern",
    "qualified",
    "role",
    "safe",
    "static",
    "stock",
    "then",
    "type",
    "unsafe",
    "via",
    "where",
];

const CONSTANTS: &[&str] = &[
    "False", "True", "Nothing", "Just", "Left", "Right", "LT", "EQ", "GT",
];

const BUILTINS: &[&str] = &[
    "Applicative",
    "Bool",
    "Bounded",
    "Char",
    "Double",
    "Either",
    "Enum",
    "Eq",
    "FilePath",
    "Float",
    "Floating",
    "Foldable",
    "Fractional",
    "Functor",
    "IO",
    "Int",
    "Integer",
    "Integral",
    "Maybe",
    "Monad",
    "Monoid",
    "Num",
    "Ord",
    "Ordering",
    "Read",
    "Semigroup",
    "Show",
    "String",
    "Traversable",
    "Word",
];

const FUNCTIONS: &[(&str, &str)] = &[
    ("all", "Whether every element satisfies a predicate."),
    ("and", "Conjunction of a list of booleans."),
    ("any", "Whether any element satisfies a predicate."),
    (
        "break",
        "Split at the first element satisfying a predicate.",
    ),
    ("concat", "Flatten a list of lists."),
    ("concatMap", "Map and concatenate the results."),
    (
        "const",
        "A function that always returns its first argument.",
    ),
    ("drop", "Drop the first n elements."),
    ("elem", "Whether a value occurs in a list."),
    ("error", "Abort evaluation with a message."),
    ("filter", "Keep elements that satisfy a predicate."),
    ("flip", "Swap the first two arguments of a function."),
    ("foldl", "Fold from the left."),
    ("foldr", "Fold from the right."),
    ("fmap", "Map over a functor."),
    ("getLine", "Read a line from standard input."),
    ("head", "The first element of a non-empty list."),
    ("id", "The identity function."),
    ("init", "All but the last element."),
    ("last", "The last element of a non-empty list."),
    ("length", "The length of a finite list."),
    ("lines", "Split a string into lines."),
    ("lookup", "Look up a key in an association list."),
    ("map", "Transform every element of a list."),
    ("maximum", "The largest element of a non-empty list."),
    ("minimum", "The smallest element of a non-empty list."),
    ("notElem", "Whether a value does not occur in a list."),
    ("null", "Whether a list is empty."),
    ("otherwise", "A guard that always succeeds."),
    ("print", "Print a value followed by a newline."),
    ("product", "Product of a list of numbers."),
    ("pure", "Lift a value into an applicative functor."),
    ("putStrLn", "Write a string and a newline."),
    ("read", "Parse a value from a string."),
    ("readFile", "Read a file as a string."),
    ("return", "Lift a value into a monad."),
    ("reverse", "Reverse a list."),
    ("sequence", "Evaluate a list of actions from left to right."),
    ("show", "Render a value as a string."),
    (
        "span",
        "Split at the longest prefix satisfying a predicate.",
    ),
    ("sum", "Sum a list of numbers."),
    ("tail", "All but the first element."),
    ("take", "Take the first n elements."),
    ("traverse", "Map an effectful function over a structure."),
    ("undefined", "A value that aborts when evaluated."),
    ("unlines", "Join lines with newlines."),
    ("unwords", "Join words with spaces."),
    ("words", "Split a string into words."),
    ("writeFile", "Write a string to a file."),
    ("zip", "Pair up two lists."),
    ("zipWith", "Combine two lists with a function."),
];

pub struct HaskellProvider;

impl LanguageProvider for HaskellProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Haskell
    }

    fn display_name(&self) -> &'static str {
        "Haskell"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Haskell,
            extensions: &["hs", "lhs", "hs-boot"],
            project_markers: &["stack.yaml", "cabal.project", "package.yaml", "hie.yaml"],
            file_names: &[],
            shebangs: &[],
            content_hints: &["module ", "import ", "data ", "main ::", "where"],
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
        crate::language::diagnostics::check_delimiters(self, &haskell_code_only(text))
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        haskell_symbols(text)
    }

    fn definition(&self, text: &str, line: usize, col: usize) -> Option<Symbol> {
        let word = haskell_word_at(text, line, col)?;
        haskell_symbols(text)
            .into_iter()
            .find(|symbol| symbol.name == word)
    }

    fn references(&self, text: &str, line: usize, col: usize) -> Vec<Location> {
        match haskell_word_at(text, line, col) {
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
                "Prelude function".to_string(),
                doc.to_string(),
                None,
            )
        }));
        completions
    }

    fn format(&self, path: &Path, text: &str) -> FormatOutcome {
        crate::language::format::fourmolu(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("fourmolu")
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = haskell_word_at(text, line, col)?;
        if KEYWORDS.iter().any(|keyword| *keyword == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                None,
                vec!["Haskell keyword".to_string()],
            ));
        }
        if BUILTINS.iter().any(|builtin| *builtin == word) {
            return Some(crate::language::hover::Hover::new(
                word,
                Some(SymbolKind::Type),
                vec!["Haskell standard-library type".to_string()],
            ));
        }
        if let Some((_, doc)) = FUNCTIONS.iter().find(|(name, _)| *name == word) {
            return Some(crate::language::hover::Hover::new(
                word.to_string(),
                Some(SymbolKind::Function),
                vec![doc.to_string()],
            ));
        }
        crate::language::hover::describe(text, line, col, &haskell_symbols(text))
    }

    fn line_comment(&self) -> &'static str {
        "--"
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

        if matches!(state.mode, LexMode::Pragma) {
            let (end, closed) = scan_pragma(&chars, 0);
            if end > 0 {
                push_merged(&mut spans, HighlightSpan::new(0, end, TokenKind::Macro));
            }
            if !closed {
                return (
                    spans,
                    HighlightState {
                        mode: LexMode::Pragma,
                        ..Default::default()
                    },
                );
            }
            i = end;
        }

        while i < len {
            let c = chars[i];
            let next = chars.get(i + 1).copied();

            // `--` starts a comment unless it is really an operator (`-->`).
            if c == '-' && next == Some('-') && !chars.get(i + 2).is_some_and(|c| is_symbol(*c)) {
                push_merged(&mut spans, HighlightSpan::new(i, len, TokenKind::Comment));
                break;
            }
            if c == '{' && next == Some('-') && chars.get(i + 2) == Some(&'#') {
                let (end, closed) = scan_pragma(&chars, i + 3);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::Macro));
                if !closed {
                    return (
                        spans,
                        HighlightState {
                            mode: LexMode::Pragma,
                            ..Default::default()
                        },
                    );
                }
                i = end;
                continue;
            }
            if c == '{' && next == Some('-') {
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

            if c == '"' {
                let end = scan_quoted(&chars, i, c);
                push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                i = end;
                continue;
            }
            if c == '\'' && chars.get(i + 1).is_some() {
                // A character literal, not the apostrophe in an identifier.
                let end = scan_quoted(&chars, i, c);
                if chars.get(end.saturating_sub(1)) == Some(&'\'') {
                    push_merged(&mut spans, HighlightSpan::new(i, end, TokenKind::String));
                    i = end;
                    continue;
                }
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

            if is_symbol(c) {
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

/// The identifier at `(line, col)`, including Haskell primes (`foldr'`).
fn haskell_word_at(text: &str, line: usize, col: usize) -> Option<String> {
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

fn is_ident_continue(c: char) -> bool {
    c == '_' || c == '\'' || c.is_alphanumeric()
}

/// Characters that make up Haskell operators and punctuation.
fn is_symbol(c: char) -> bool {
    matches!(
        c,
        '!' | '#'
            | '$'
            | '%'
            | '&'
            | '*'
            | '+'
            | '.'
            | '/'
            | '<'
            | '='
            | '>'
            | '?'
            | '@'
            | '\\'
            | '^'
            | '|'
            | '-'
            | '~'
            | ':'
            | ';'
            | ','
    )
}

/// Scan a (possibly resumed) nested block comment.
fn scan_block_comment(chars: &[char], from: usize, mut depth: u8) -> (usize, u8) {
    let mut i = from;
    while i + 1 < chars.len() {
        if chars[i] == '{' && chars[i + 1] == '-' {
            depth = depth.saturating_add(1);
            i += 2;
        } else if chars[i] == '-' && chars[i + 1] == '}' {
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

/// Scan for the closing `#-}` of a block pragma.
fn scan_pragma(chars: &[char], from: usize) -> (usize, bool) {
    let mut i = from;
    while i + 2 < chars.len() {
        if chars[i] == '#' && chars[i + 1] == '-' && chars[i + 2] == '}' {
            return (i + 3, true);
        }
        i += 1;
    }
    (chars.len(), false)
}

/// Top-level declarations, with comments, strings and pragmas masked out.
fn haskell_symbols(text: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let prefixes = haskell_prefixes(text);
    let code = haskell_code_only(text);
    let mut state = HighlightState::default();
    for (row, line) in code.lines().enumerate() {
        let Some(prefix) = prefixes.get(row).copied().flatten() else {
            state = HighlightState::default();
            continue;
        };
        let (spans, next) = HaskellProvider.highlight(line, state);
        state = next;
        let mut chars: Vec<char> = line.chars().collect();
        for span in &spans {
            if matches!(
                span.kind,
                TokenKind::String | TokenKind::Comment | TokenKind::Macro
            ) {
                for index in span.range.clone() {
                    if let Some(c) = chars.get_mut(index) {
                        *c = ' ';
                    }
                }
            }
        }
        if chars.iter().take_while(|c| c.is_whitespace()).count() != prefix {
            continue;
        }
        for symbol in haskell_line_symbols(&chars, row) {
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

/// The Bird-track/LaTeX prefix width for each line, or `None` outside code.
///
/// Ordinary `.hs` files yield `Some(0)` for every line. Literate Haskell is
/// recognised by Bird tracks (`>`) or `\begin{code}` … `\end{code}` blocks.
fn haskell_prefixes(text: &str) -> Vec<Option<usize>> {
    let lines: Vec<&str> = text.lines().collect();
    let bird = lines.iter().any(|line| line.starts_with("> "));
    let latex = lines.iter().any(|line| line.trim() == "\\begin{code}");
    if !bird && !latex {
        return vec![Some(0); lines.len()];
    }
    let mut in_code = false;
    lines
        .iter()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed == "\\begin{code}" {
                in_code = true;
                return None;
            }
            if trimmed == "\\end{code}" {
                in_code = false;
                return None;
            }
            if line.starts_with('>') {
                Some(if line.starts_with("> ") { 2 } else { 1 })
            } else if in_code {
                Some(0)
            } else {
                None
            }
        })
        .collect()
}

/// Whether `text` uses literate Haskell (Bird tracks or LaTeX code blocks).
///
/// Fourmolu's GHC parser does not accept literate input, so formatting checks
/// this before invoking it.
pub(crate) fn is_literate(text: &str) -> bool {
    text.lines()
        .any(|line| line.starts_with("> ") || line.trim() == "\\begin{code}")
}

/// The document with prose and literate markers replaced by spaces.
///
/// Lengths and line numbers are preserved so diagnostics point at the same
/// coordinates as the original buffer.
fn haskell_code_only(text: &str) -> String {
    let prefixes = haskell_prefixes(text);
    let mut out = String::with_capacity(text.len());
    for (line, prefix) in text.lines().zip(prefixes) {
        match prefix {
            Some(prefix) => {
                out.push_str(&" ".repeat(prefix));
                if let Some(rest) = line.get(prefix..) {
                    out.push_str(rest);
                }
            }
            None => out.push_str(&" ".repeat(line.chars().count())),
        }
        out.push('\n');
    }
    out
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

fn haskell_line_symbols(chars: &[char], row: usize) -> Vec<Symbol> {
    let tokens = tokens(chars);
    let Some((_, first)) = tokens.first() else {
        return Vec::new();
    };
    let first = first.as_str();
    let mut out = Vec::new();

    match first {
        "module" => {
            if let Some((column, name)) = tokens.get(1)
                && let Some(name) = qualified_identifier(name)
            {
                out.push(Symbol::new(name, SymbolKind::Module, row, *column));
            }
        }
        "data" | "newtype" => {
            let mut index = 1;
            if tokens.get(index).is_some_and(|(_, word)| word == "family") {
                index += 1;
            }
            if tokens
                .get(index)
                .is_some_and(|(_, word)| word == "instance")
            {
                return out;
            }
            if let Some((column, name)) = tokens.get(index)
                && let Some(name) = identifier(name)
            {
                out.push(Symbol::new(name, SymbolKind::Struct, row, *column));
            }
        }
        "type" => {
            let mut index = 1;
            if tokens.get(index).is_some_and(|(_, word)| word == "family") {
                index += 1;
            }
            if !tokens
                .get(index)
                .is_some_and(|(_, word)| word == "instance" || word == "role")
                && let Some((column, name)) = tokens.get(index)
                && let Some(name) = identifier(name)
            {
                out.push(Symbol::new(name, SymbolKind::Type, row, *column));
            }
        }
        "class" => {
            if let Some((column, name)) = class_name(&tokens[1..]) {
                out.push(Symbol::new(name, SymbolKind::Trait, row, column));
            }
        }
        "pattern" => {
            if let Some((column, name)) = tokens.get(1)
                && let Some(name) = identifier(name)
            {
                out.push(Symbol::new(name, SymbolKind::Type, row, *column));
            }
        }
        "import" | "instance" | "foreign" | "infix" | "infixl" | "infixr" | "default"
        | "deriving" | "where" => {}
        _ => {
            if let Some((column, name)) = tokens.first()
                && let Some(name) = identifier(name)
            {
                let is_signature = tokens
                    .get(1)
                    .is_some_and(|(_, next)| next.starts_with("::"));
                let is_binding = tokens
                    .get(1)
                    .is_some_and(|(_, next)| next == "=" || next == "|");
                let has_binding = tokens.iter().any(|(_, word)| word == "=");
                let has_arguments = has_binding
                    && tokens.len() > 2
                    && !tokens
                        .get(1)
                        .is_some_and(|(_, next)| next == "=" || next == "|");
                let kind = if is_signature {
                    Some(SymbolKind::Function)
                } else if is_binding {
                    Some(SymbolKind::Variable)
                } else if has_arguments && name.chars().next().is_some_and(char::is_lowercase) {
                    Some(SymbolKind::Function)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    out.push(Symbol::new(name, kind, row, *column));
                }
            }
        }
    }
    out
}

/// The name of a class, skipping an optional context before `=>`.
fn class_name(tokens: &[(usize, String)]) -> Option<(usize, String)> {
    let start = tokens
        .iter()
        .position(|(_, word)| word == "=>")
        .map_or(0, |index| index + 1);
    let (column, raw) = tokens.get(start)?;
    let name = identifier(raw)?;
    Some((*column, name))
}

/// A dotted module name such as `Data.Text.IO`.
fn qualified_identifier(token: &str) -> Option<String> {
    let name: String = token
        .chars()
        .take_while(|c| is_ident_continue(*c) || *c == '.')
        .collect();
    (!name.is_empty() && !name.starts_with('.')).then_some(name)
}

/// The leading identifier of a declaration token.
fn identifier(token: &str) -> Option<String> {
    let name: String = token
        .chars()
        .take_while(|c| is_ident_continue(*c))
        .collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests;
