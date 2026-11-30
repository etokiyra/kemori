//! INI-style configuration provider.
//!
//! Covers INI files and the closely related `.cfg`, `.properties`,
//! `.editorconfig` and Git config forms: `;`/`#` comments, `[sections]`,
//! `key = value` and `key: value` entries. The provider is deliberately
//! lexical; it outlines sections and keys and catches malformed section headers,
//! duplicate keys and unterminated quoted values.

use crate::language::completion::{Completion, CompletionKind};
use crate::language::data::push_merged;
use crate::language::detection::LanguageDescriptor;
use crate::language::diagnostics::{Diagnostic, Severity, TextPos};
use crate::language::id::LanguageId;
use crate::language::provider::{
    Capability, HighlightSpan, HighlightState, LanguageProvider, TokenKind,
};
use crate::language::symbols::{Symbol, SymbolKind};

const BOOLEANS: &[&str] = &[
    "true", "false", "yes", "no", "on", "off", "null", "none", "True", "False", "Yes", "No", "On",
    "Off",
];

pub struct IniProvider;

impl LanguageProvider for IniProvider {
    fn id(&self) -> LanguageId {
        LanguageId::Ini
    }

    fn display_name(&self) -> &'static str {
        "INI"
    }

    fn descriptor(&self) -> LanguageDescriptor {
        LanguageDescriptor {
            id: LanguageId::Ini,
            extensions: &["ini", "cfg", "properties", "cnf"],
            project_markers: &[],
            // `.conf` is deliberately not claimed broadly: nginx, Apache and
            // systemd configurations are not INI. Known INI-style names are
            // matched exactly instead.
            file_names: &[
                ".editorconfig",
                ".gitconfig",
                ".gitmodules",
                "php-fpm.conf",
                "supervisord.conf",
                "mpd.conf",
            ],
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

    fn diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        ini_diagnostics(text)
    }

    fn symbols(&self, text: &str) -> Vec<Symbol> {
        ini_symbols(text)
    }

    fn completions(&self, _text: &str, _line: usize, _col: usize) -> Vec<Completion> {
        [
            ("[section]", "Section header", "[${1:section}]"),
            ("key = value", "Key/value entry", "${1:key} = ${2:value}"),
            ("; comment", "Comment", "; ${1:comment}"),
        ]
        .into_iter()
        .map(|(label, detail, body)| {
            Completion::new(label, CompletionKind::Keyword).with_metadata(
                detail.to_string(),
                body.to_string(),
                None,
            )
        })
        .collect()
    }

    fn hover(&self, text: &str, line: usize, col: usize) -> Option<crate::language::hover::Hover> {
        let word = crate::language::symbols::word_at(text, line, col)?;
        let source = text.lines().nth(line)?.trim();
        if let Some(name) = source
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            && name.trim() == word
        {
            return Some(crate::language::hover::Hover::new(
                format!("section [{word}]"),
                Some(SymbolKind::Heading),
                vec![source.to_string()],
            ));
        }
        if let Some((key, value)) = entry(source)
            && key == word
        {
            let mut body = vec![source.to_string()];
            if !value.is_empty() {
                body.push(format!("value: {value}"));
            }
            return Some(crate::language::hover::Hover::new(
                format!("key {word}"),
                Some(SymbolKind::Key),
                body,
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
        let first = chars.iter().position(|c| !c.is_whitespace());
        let Some(first) = first else {
            return (spans, HighlightState::default());
        };

        if matches!(chars[first], ';' | '#' | '!') {
            push(&mut spans, first, len, TokenKind::Comment);
            return (spans, HighlightState::default());
        }

        if chars[first] == '[' {
            if let Some(close) = chars[first..].iter().position(|c| *c == ']') {
                let close = first + close;
                push(&mut spans, first, first + 1, TokenKind::Operator);
                push(&mut spans, first + 1, close, TokenKind::Type);
                push(&mut spans, close, close + 1, TokenKind::Operator);
            } else {
                push(&mut spans, first, len, TokenKind::Type);
            }
            return (spans, HighlightState::default());
        }

        if let Some((key, _value, separator)) = split_entry(&chars, first, len) {
            let key_end = trim_end(&chars, key, separator);
            push(&mut spans, key, key_end, TokenKind::Attribute);
            if separator < len {
                push(&mut spans, separator, separator + 1, TokenKind::Operator);
                highlight_value(
                    &chars,
                    trim_start(&chars, separator + 1, len),
                    len,
                    &mut spans,
                );
            }
        }

        (spans, HighlightState::default())
    }
}

fn push(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start < end {
        push_merged(spans, HighlightSpan::new(start, end, kind));
    }
}

fn trim_start(chars: &[char], mut start: usize, end: usize) -> usize {
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    start
}

fn trim_end(chars: &[char], start: usize, mut end: usize) -> usize {
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    end
}

/// Key, value and separator positions for an INI entry.
fn split_entry(chars: &[char], start: usize, end: usize) -> Option<(usize, usize, usize)> {
    let mut i = start;
    let mut escaped = false;
    while i < end {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '=' || c == ':' {
            let value = trim_start(chars, i + 1, end);
            return Some((start, value, i));
        }
        i += 1;
    }
    None
}

fn highlight_value(chars: &[char], start: usize, end: usize, spans: &mut Vec<HighlightSpan>) {
    let mut i = start;
    while i < end {
        let c = chars[i];
        if c == '"' || c == '\'' {
            let quote = c;
            let mut j = i + 1;
            while j < end && chars[j] != quote {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let stop = (j + 1).min(end);
            push(spans, i, stop, TokenKind::String);
            i = stop;
            continue;
        }
        if c == '$' && chars.get(i + 1) == Some(&'{') {
            let mut j = i + 2;
            while j < end && chars[j] != '}' {
                j += 1;
            }
            let stop = (j + 1).min(end);
            push(spans, i, stop, TokenKind::Macro);
            i = stop;
            continue;
        }
        if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let number_start = i;
            i += 1;
            while i < end && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | '_' | '-')) {
                i += 1;
            }
            push(spans, number_start, i, TokenKind::Number);
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let word_start = i;
            while i < end && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[word_start..i].iter().collect();
            if BOOLEANS.iter().any(|candidate| *candidate == word) {
                push(spans, word_start, i, TokenKind::Constant);
            }
            continue;
        }
        i += 1;
    }
}

fn entry(line: &str) -> Option<(String, String)> {
    let chars: Vec<char> = line.chars().collect();
    let start = trim_start(&chars, 0, chars.len());
    let (key, value, separator) = split_entry(&chars, start, chars.len())?;
    let key: String = chars[key..trim_end(&chars, key, separator)]
        .iter()
        .collect();
    let value: String = chars[value..trim_end(&chars, value, chars.len())]
        .iter()
        .collect();
    Some((key, value))
}

fn ini_symbols(text: &str) -> Vec<Symbol> {
    let mut found = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty()
            || trimmed.starts_with(';')
            || trimmed.starts_with('#')
            || trimmed.starts_with('!')
        {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        if let Some(rest) = trimmed.strip_prefix('[')
            && let Some(close) = rest.find(']')
        {
            let name = rest[..close].trim();
            if !name.is_empty() {
                found.push(Symbol::new(
                    name.to_string(),
                    SymbolKind::Heading,
                    line_no,
                    indent + 1,
                ));
            }
            continue;
        }
        if let Some((key, _)) = entry(trimmed)
            && !key.is_empty()
        {
            found.push(Symbol::new(key, SymbolKind::Key, line_no, indent));
        }
    }
    found
}

fn ini_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut section = String::new();
    let mut keys: Vec<(String, String)> = Vec::new();

    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty()
            || trimmed.starts_with(';')
            || trimmed.starts_with('#')
            || trimmed.starts_with('!')
        {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        if let Some(rest) = trimmed.strip_prefix('[') {
            let Some(close) = rest.find(']') else {
                diagnostics.push(Diagnostic::new(
                    TextPos::new(line_no, indent),
                    TextPos::new(line_no, line.chars().count()),
                    Severity::Error,
                    "section header is missing `]`",
                ));
                continue;
            };
            section = rest[..close].trim().to_string();
            continue;
        }

        let chars: Vec<char> = trimmed.chars().collect();
        let start = trim_start(&chars, 0, chars.len());
        let Some((key_start, value_start, separator)) = split_entry(&chars, start, chars.len())
        else {
            continue;
        };
        let key_end = trim_end(&chars, key_start, separator);
        let key: String = chars[key_start..key_end].iter().collect();
        if key.is_empty() {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, indent),
                TextPos::new(line_no, indent + separator - key_start + 1),
                Severity::Warning,
                "entry has no key before its separator",
            ));
            continue;
        }
        if keys
            .iter()
            .any(|(seen_section, seen_key)| seen_section == &section && seen_key == &key)
        {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, indent),
                TextPos::new(line_no, indent + key.chars().count()),
                Severity::Warning,
                format!("key `{key}` is defined more than once in this section"),
            ));
        } else {
            keys.push((section.clone(), key.clone()));
        }

        let value = &chars[value_start..];
        if let Some(&quote @ ('"' | '\'')) = value.first()
            && !value[1..].contains(&quote)
        {
            diagnostics.push(Diagnostic::new(
                TextPos::new(line_no, indent + value_start),
                TextPos::new(line_no, line.chars().count()),
                Severity::Warning,
                "quoted value is missing its closing quote",
            ));
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlighted(line: &str) -> Vec<(String, TokenKind)> {
        let chars: Vec<char> = line.chars().collect();
        IniProvider
            .highlight(line, HighlightState::default())
            .0
            .into_iter()
            .map(|span| (chars[span.range.clone()].iter().collect(), span.kind))
            .collect()
    }

    #[test]
    fn descriptor_recognises_ini_files() {
        let descriptor = IniProvider.descriptor();
        assert_eq!(descriptor.id, LanguageId::Ini);
        assert!(descriptor.extensions.contains(&"ini"));
        assert!(descriptor.extensions.contains(&"cfg"));
        assert!(descriptor.extensions.contains(&"properties"));
        assert!(descriptor.extensions.contains(&"cnf"));
        assert!(descriptor.file_names.contains(&".editorconfig"));
        assert!(!descriptor.extensions.contains(&"conf"));
    }

    #[test]
    fn highlights_comments_sections_keys_and_values() {
        let spans = highlighted("; comment");
        assert_eq!(spans[0].1, TokenKind::Comment);

        let spans = highlighted("[server]");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "server" && *kind == TokenKind::Type)
        );

        let spans = highlighted(r#"name = "demo""#);
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "name" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "\"demo\"" && *kind == TokenKind::String)
        );

        let spans = highlighted("enabled = true");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "true" && *kind == TokenKind::Constant)
        );
        let spans = highlighted("port = 8080");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "8080" && *kind == TokenKind::Number)
        );
    }

    #[test]
    fn highlights_colon_separators_and_variables() {
        let spans = highlighted("path: ${HOME}/data");
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "path" && *kind == TokenKind::Attribute)
        );
        assert!(
            spans
                .iter()
                .any(|(text, kind)| text == "${HOME}" && *kind == TokenKind::Macro)
        );
    }

    #[test]
    fn outlines_sections_and_keys() {
        let text = "[server]\nhost = localhost\nport = 8080\n\n[client]\nhost = example\n";
        let symbols = ini_symbols(text);
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert_eq!(names, vec!["server", "host", "port", "client", "host"]);
        assert_eq!(symbols[0].kind, SymbolKind::Heading);
        assert_eq!(symbols[1].kind, SymbolKind::Key);
    }

    #[test]
    fn diagnoses_missing_brackets_empty_keys_and_duplicates() {
        let missing = ini_diagnostics("[server\nhost = x\n");
        assert!(
            missing
                .iter()
                .any(|diagnostic| diagnostic.message.contains("missing `]`"))
        );
        let empty = ini_diagnostics("= value\n");
        assert!(
            empty
                .iter()
                .any(|diagnostic| diagnostic.message.contains("no key"))
        );
        let duplicate = ini_diagnostics("[a]\nx = 1\nx = 2\n");
        assert!(
            duplicate
                .iter()
                .any(|diagnostic| diagnostic.message.contains("more than once"))
        );
        assert!(ini_diagnostics("[a]\nx = 1\n[b]\nx = 2\n").is_empty());
        assert!(ini_diagnostics("flag\n").is_empty());
    }

    #[test]
    fn diagnoses_unterminated_quotes() {
        let diagnostics = ini_diagnostics("name = \"demo\n");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("closing quote"))
        );
        assert!(ini_diagnostics("name = \"demo\"\n").is_empty());
    }

    #[test]
    fn offers_section_and_entry_completions() {
        let completions = IniProvider.completions("", 0, 0);
        assert!(completions.iter().any(|item| item.label == "[section]"));
        assert!(completions.iter().any(|item| item.label == "key = value"));
    }

    #[test]
    fn hovers_sections_and_keys() {
        let text = "[server]\nhost = localhost\n";
        let section = IniProvider.hover(text, 0, 2).expect("section hover");
        assert_eq!(section.title, "section [server]");
        let key = IniProvider.hover(text, 1, 1).expect("key hover");
        assert_eq!(key.title, "key host");
        assert!(key.body.iter().any(|line| line.contains("localhost")));
    }

    #[test]
    fn detects_ini_cfg_and_editorconfig() {
        let dir = std::env::temp_dir().join(format!("kemori-ini-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in [
            ("settings.ini", "[a]\nx = 1\n"),
            ("setup.cfg", "[metadata]\nname = demo\n"),
            (".editorconfig", "root = true\n"),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            let detected = crate::language::LanguageService::builtin().detect_file(&path, &[]);
            assert_eq!(
                detected.language,
                LanguageId::Ini,
                "{name} should be detected as INI"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
