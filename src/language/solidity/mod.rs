//! Solidity language provider.
//!
//! Highlights NatSpec/line/block comments, pragmas, imports, declarations,
//! types, modifiers, literals and punctuation; outlines contracts, interfaces,
//! libraries, structs, enums, functions, modifiers, events and errors; and checks
//! delimiter balance. The pinned Nomic Foundation language server adds semantic
//! completion, hover and navigation, and Prettier with the Solidity plugin
//! formats contracts.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const KEYWORDS: &[(&str, &str)] = &[
    ("pragma", "Configure the compiler for this source unit."),
    ("import", "Import declarations from another source unit."),
    ("contract", "Define a contract."),
    ("interface", "Define an interface."),
    ("library", "Define a library."),
    ("abstract", "Mark a contract as abstract."),
    ("function", "Define a function."),
    ("modifier", "Define a modifier."),
    ("constructor", "Run code when the contract is deployed."),
    ("fallback", "Receive calls that match no function."),
    ("receive", "Receive plain Ether transfers."),
    ("event", "Declare an event."),
    ("error", "Declare a custom error."),
    ("struct", "Define a struct."),
    ("enum", "Define an enum."),
    ("mapping", "Declare a key/value mapping."),
    ("returns", "Declare a function's return values."),
    ("return", "Return from a function."),
    ("if", "Conditional branch."),
    ("else", "Alternative branch."),
    ("for", "Counted loop."),
    ("while", "Conditional loop."),
    ("do", "Body of a do-while loop."),
    ("break", "Leave the current loop."),
    ("continue", "Skip to the next loop iteration."),
    ("emit", "Emit an event."),
    ("revert", "Abort and revert state changes."),
    ("require", "Abort unless a condition holds."),
    ("assert", "Abort on an invariant violation."),
    ("using", "Attach library functions to a type."),
    ("is", "Declare inheritance or interface conformance."),
    ("virtual", "Allow a function to be overridden."),
    ("override", "Override a base function."),
    ("immutable", "Set a variable once at construction."),
    ("constant", "Compile-time constant."),
    ("indexed", "Index an event parameter."),
    ("anonymous", "Declare an anonymous event."),
    ("payable", "Allow a function or address to receive Ether."),
    ("view", "Promise not to modify state."),
    ("pure", "Promise not to read or modify state."),
    ("external", "Callable from outside the contract."),
    ("public", "Callable from inside and outside."),
    (
        "internal",
        "Callable from this contract and derived contracts.",
    ),
    ("private", "Callable only from this contract."),
    ("memory", "Store data in memory."),
    ("storage", "Reference persistent storage."),
    ("calldata", "Read-only call data."),
    ("assembly", "Inline Yul assembly."),
    ("unchecked", "Disable arithmetic overflow checks."),
    ("try", "Attempt an external call."),
    ("catch", "Handle a failed external call."),
];

const TYPES: &[&str] = &[
    "address", "bool", "string", "bytes", "byte", "int", "uint", "fixed", "ufixed", "function",
];

const UNITS: &[&str] = &[
    "wei", "gwei", "ether", "seconds", "minutes", "hours", "days", "weeks",
];

pub struct SolidityProvider;

impl LanguageProvider for SolidityProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Solidity
    }

    fn display_name(&self) -> &'static str {
        "Solidity"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Solidity,
            extensions: &["sol"],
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
        crate::language::format::solidity(path, text)
    }

    fn formatter(&self) -> Option<&'static str> {
        Some("prettier")
    }

    fn diagnostics(&self, text: &str) -> Vec<crate::language::diagnostics::Diagnostic> {
        crate::language::diagnostics::check_delimiters(self, text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        solidity_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        KEYWORDS
            .iter()
            .map(|(name, doc)| {
                Completion::new(*name, CompletionKind::Keyword).with_metadata(
                    "Solidity keyword".to_string(),
                    doc.to_string(),
                    None,
                )
            })
            .chain(TYPES.iter().map(|name| {
                Completion::new(*name, CompletionKind::Type).with_metadata(
                    "Solidity type".to_string(),
                    String::new(),
                    None,
                )
            }))
            .chain(UNITS.iter().map(|name| {
                Completion::new(*name, CompletionKind::Constant).with_metadata(
                    "time or Ether unit".to_string(),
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
        if TYPES.iter().any(|name| *name == word)
            || word.starts_with("uint")
            || word.starts_with("int")
            || word.starts_with("bytes")
        {
            return Some(crate::language::hover::Hover::new(
                word.clone(),
                Some(SymbolKind::Type),
                vec!["Solidity value type".to_string()],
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
            if c == '0' && chars.get(i + 1) == Some(&'x') {
                let start = i;
                i += 2;
                while i < len && chars[i].is_ascii_hexdigit() {
                    i += 1;
                }
                push(&mut spans, start, i, TokenKind::Number);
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
                let kind = if KEYWORDS.iter().any(|(name, _)| *name == word) {
                    Some(TokenKind::Keyword)
                } else if TYPES.iter().any(|name| *name == word)
                    || word.starts_with("uint")
                    || word.starts_with("int")
                    || word.starts_with("bytes")
                {
                    Some(TokenKind::Type)
                } else if matches!(word.as_str(), "true" | "false")
                    || UNITS.iter().any(|name| *name == word)
                {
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

fn solidity_symbols(text: &str) -> Vec<Symbol> {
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
        let mut index = 0;
        if words.first().is_some_and(|(word, _)| word == "abstract") {
            index = 1;
        }
        let Some((keyword, _)) = words.get(index) else {
            continue;
        };
        let kind = match keyword.as_str() {
            "contract" => SymbolKind::Type,
            "interface" => SymbolKind::Interface,
            "library" => SymbolKind::Module,
            "struct" => SymbolKind::Struct,
            "enum" => SymbolKind::Enum,
            "function" => SymbolKind::Function,
            "modifier" => SymbolKind::Function,
            "event" => SymbolKind::Function,
            "error" => SymbolKind::Type,
            _ => continue,
        };
        let Some((raw_name, offset)) = words.get(index + 1) else {
            continue;
        };
        let name = raw_name
            .split(['(', '{', ':', ';', ','])
            .next()
            .unwrap_or("")
            .trim_start_matches('_');
        if name.is_empty() || matches!(name, "constructor" | "fallback" | "receive") {
            continue;
        }
        if keyword == "function" && raw_name.starts_with('(') {
            continue;
        }
        if found.iter().any(|symbol| symbol.name == name) {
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
        SolidityProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_solidity_files() {
        let descriptor = SolidityProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Solidity);
        assert!(descriptor.extensions.contains(&"sol"));
    }

    #[test]
    fn highlights_contract_keywords_types_and_addresses() {
        let spans = highlighted("contract Token { address public owner; }");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "contract" && *kind == TokenKind::Keyword)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "Token" && *kind == TokenKind::Type)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "address" && *kind == TokenKind::Type)
        );

        let spans = highlighted("address a = 0x1234abcd;");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "0x1234abcd" && *kind == TokenKind::Number)
        );
    }

    #[test]
    fn highlights_comments_and_natspec() {
        let spans = highlighted("/// @notice docs");
        assert_eq!(spans[0].1, TokenKind::Comment);
        let (_, state) = SolidityProvider.highlight("/* start", HighlightState::default());
        assert!(state.in_block_comment);
        let (spans, state) = SolidityProvider.highlight("end */", state);
        assert!(!state.in_block_comment);
        assert_eq!(spans[0].kind, TokenKind::Comment);
    }

    #[test]
    fn outlines_contracts_and_functions() {
        let text = "contract Token {\n  function transfer(address to) public returns (bool) {}\n  modifier onlyOwner() {}\n  event Transfer(address indexed from);\n}\ninterface IToken {}\n";
        let symbols = solidity_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Token", "transfer", "onlyOwner", "Transfer", "IToken"]
        );
        assert_eq!(symbols[0].kind, SymbolKind::Type);
        assert_eq!(symbols[1].kind, SymbolKind::Function);
    }

    #[test]
    fn diagnoses_unbalanced_delimiters() {
        let diagnostics = SolidityProvider.diagnostics("contract A { function f() public {\n");
        assert!(!diagnostics.is_empty());
        assert!(
            SolidityProvider
                .diagnostics("contract A { function f() public {} }\n")
                .is_empty()
        );
    }

    #[test]
    fn completes_keywords_types_and_units() {
        let completions = SolidityProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "contract"));
        assert!(completions.iter().any(|item| item.label == "address"));
        assert!(completions.iter().any(|item| item.label == "ether"));
    }

    #[test]
    fn hovers_keywords_types_and_definitions() {
        let text = "contract Token { address owner; }\n";
        let keyword = SolidityProvider.hover(text, 0, 2).expect("keyword hover");
        assert_eq!(keyword.title, "contract");
        let type_hover = SolidityProvider.hover(text, 0, 19).expect("type hover");
        assert_eq!(type_hover.title, "address");
        let definition = SolidityProvider.hover(text, 0, 9).expect("contract hover");
        assert!(definition.title.contains("Token"));
    }

    #[test]
    fn detects_solidity_files_by_extension() {
        let dir =
            std::env::temp_dir().join(format!("kemori-solidity-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Token.sol");
        std::fs::write(&path, "pragma solidity ^0.8.0;\ncontract Token {}\n").unwrap();
        let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
        assert_eq!(detected.language, LanguageId::Solidity);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
